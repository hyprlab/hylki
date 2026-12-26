//! Calendars and task lists in Evolution Data Server: which ones can take a
//! new item, and writing one there.

use std::collections::HashMap;

use gtk::gio;
use gtk::glib;
use gtk::prelude::*;

use super::store::{CalInfo, CalKind};
use super::{ical, labels, twins, AccountNames, Item, ItemKind, Source};
use crate::desktop::platform::{keyfile, keyfile_value};

pub(super) const FACTORY_PATH: &str = "/org/gnome/evolution/dataserver/CalendarFactory";
pub(super) const FACTORY_IFACE: &str = "org.gnome.evolution.dataserver.CalendarFactory";
pub(super) const CALENDAR_IFACE: &str = "org.gnome.evolution.dataserver.Calendar";

/// Backends that only ever read: birthdays from Contacts, the weather, and
/// subscribed (webcal) calendars.
const READ_ONLY_BACKENDS: [&str; 3] = ["contacts", "weather", "webcal"];

/// The calendars, or the task lists, a new item can go to, the local ones
/// first, each under its account's name here. `None` when EDS is not there
/// to ask. Blocking: call it off the UI thread.
pub(crate) fn sources(kind: ItemKind, mut names: AccountNames) -> Option<Vec<Source>> {
    crate::contacts::calendar_factory_dest()?;
    let registry = crate::contacts::registry_sources()?;
    let data: HashMap<String, String> = registry
        .into_iter()
        .map(|(_, uid, data)| (uid, data))
        .collect();
    names.given = crate::contacts::contact_sources::names();
    let prefs = super::prefs::CalendarPrefs::load();
    names.aliases = prefs.aliases;
    let dropped = twins::dropped(&twins::find(&data), &prefs.duplicates);
    let labels = labels::accounts(&data, &names, &dropped);
    let mut found = sources_from(kind, &data, &names, &labels);
    found.retain(|s| !dropped.contains(&(s.uid.clone(), kind == ItemKind::Task)));
    Some(found)
}

/// [`sources`], from the registry's sources by UID.
fn sources_from(
    kind: ItemKind,
    registry: &HashMap<String, String>,
    names: &AccountNames,
    labels: &HashMap<String, String>,
) -> Vec<Source> {
    let section = section(kind);
    let mut found: Vec<(Option<String>, Source)> = Vec::new();
    for (uid, data) in registry {
        let Some(kf) = keyfile(data) else {
            continue;
        };
        if !kf.has_group(section) || kf.boolean("Data Source", "Enabled").ok() == Some(false) {
            continue;
        }
        let backend = kf.string(section, "BackendName").unwrap_or_default();
        if READ_ONLY_BACKENDS.contains(&backend.as_str()) || upgraded_reminders(data) {
            continue;
        }
        let account = match collection(data, registry) {
            Some(Collection { enabled: false, .. }) => continue,
            Some(c) => Some(labels.get(&c.uid).cloned().unwrap_or(c.uid)),
            None => None,
        };
        let own = keyfile_value(data, "Data Source", "DisplayName").unwrap_or_else(|| uid.clone());
        let own = names.calendar(uid, &own);
        let name = match &account {
            Some(a) if *a != own => format!("{a} · {own}"),
            _ => own,
        };
        found.push((
            account,
            Source {
                uid: uid.clone(),
                name,
            },
        ));
    }
    found.sort_by_key(|(account, s)| {
        (
            account.is_some(),
            account.as_ref().map(|a| a.to_lowercase()),
            s.name.to_lowercase(),
            s.uid.clone(),
        )
    });
    found.into_iter().map(|(_, s)| s).collect()
}

/// Every calendar and task list EDS has that is switched on, for the
/// calendar views: local ones first, then by account and name. The copies
/// `choices` leave out are not among them. `None` when EDS is not there to
/// ask. Blocking: call it off the UI thread.
pub(crate) fn calendars(mut names: AccountNames, choices: &[twins::Choice]) -> Option<Vec<CalInfo>> {
    crate::contacts::calendar_factory_dest()?;
    let registry = crate::contacts::registry_sources()?;
    let data: HashMap<String, String> = registry
        .into_iter()
        .map(|(_, uid, data)| (uid, data))
        .collect();
    names.given = crate::contacts::contact_sources::names();
    let prefs = super::prefs::CalendarPrefs::load();
    names.aliases = prefs.aliases;
    let twins = twins::find(&data);
    let dropped = twins::dropped(&twins, choices);
    // An account's name goes by the copies in use, whichever are listed:
    // Settings lists them all.
    let labels = labels::accounts(&data, &names, &twins::dropped(&twins, &prefs.duplicates));
    let mut found = calendars_from(&data, &names, &labels);
    found.retain(|c| !dropped.contains(&(c.uid.clone(), c.tasks)));
    Some(found)
}

/// [`calendars`], from the registry's sources by UID.
fn calendars_from(
    registry: &HashMap<String, String>,
    names: &AccountNames,
    labels: &HashMap<String, String>,
) -> Vec<CalInfo> {
    let mut found: Vec<CalInfo> = Vec::new();
    for (uid, data) in registry {
        let Some(kf) = keyfile(data) else {
            continue;
        };
        if kf.boolean("Data Source", "Enabled").ok() == Some(false) {
            continue;
        }
        for (section, tasks) in [("Calendar", false), ("Task List", true)] {
            if !kf.has_group(section) || upgraded_reminders(data) {
                continue;
            }
            let backend = kf.string(section, "BackendName").unwrap_or_default().to_string();
            let collection = collection(data, registry);
            let account = match &collection {
                Some(Collection { enabled: false, .. }) => continue,
                Some(c) => Some(labels.get(&c.uid).unwrap_or(&c.uid).clone()),
                None => None,
            };
            let address = schedules_as(data, collection.as_ref());
            let provider = collection.and_then(|c| c.provider);
            let kind = match backend.as_str() {
                "local" => CalKind::Local,
                "contacts" => CalKind::Birthdays,
                "webcal" => CalKind::Subscription,
                "weather" => CalKind::Other,
                _ => CalKind::Remote,
            };
            let own_name = keyfile_value(data, "Data Source", "DisplayName").unwrap_or_else(|| uid.clone());
            let color = kf
                .string(section, "Color")
                .ok()
                .map(|c| c.to_string())
                .filter(|c| c.starts_with('#') && c.len() >= 7)
                .map(|c| c[..7].to_string())
                .unwrap_or_else(|| super::palette_color(uid));
            found.push(CalInfo {
                uid: uid.clone(),
                // Local calendars sit under "On This Computer", which says
                // nothing the calendar's own name doesn't.
                account: account.filter(|_| kind != CalKind::Local),
                address: address.filter(|_| kind == CalKind::Remote),
                name: names.calendar(uid, &own_name),
                own_name,
                color,
                writable: !READ_ONLY_BACKENDS.contains(&backend.as_str()),
                tasks,
                kind,
                parent: keyfile_value(data, "Data Source", "Parent").unwrap_or_default(),
                drops_event_color: drops_event_color(&backend, data, provider.as_deref()),
                repeats_tasks: matches!(backend.as_str(), "microsoft365" | "ews"),
            });
        }
    }
    found.sort_by_key(|c| {
        (
            c.tasks,
            c.kind != CalKind::Local,
            match c.kind {
                CalKind::Local | CalKind::Remote => 0,
                CalKind::Subscription => 1,
                CalKind::Birthdays | CalKind::Other => 2,
            },
            c.account.as_ref().map(|a| a.to_lowercase()),
            // Two accounts of one name keep their calendars together.
            c.parent.clone(),
            c.name.to_lowercase(),
            c.uid.clone(),
        )
    });
    found
}

/// iCloud's Reminders as CalDAV still sees it: once reminders are upgraded
/// (iOS 13 and on) Apple serves them over no CalDAV at all, and leaves the
/// old list behind with a warning sign on its name and a note that says so.
/// EDS takes a task written there, but it never reaches Reminders.
fn upgraded_reminders(data: &str) -> bool {
    let host = keyfile_value(data, "Authentication", "Host").unwrap_or_default();
    let name = keyfile_value(data, "Data Source", "DisplayName").unwrap_or_default();
    host.ends_with("icloud.com") && name.contains('\u{26A0}')
}

/// The keyfile group that marks a source as a calendar or a task list.
fn section(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Event => "Calendar",
        ItemKind::Task => "Task List",
    }
}

/// The account a source belongs to.
pub(super) struct Collection {
    pub(super) uid: String,
    /// The address it signs in with.
    pub(super) identity: Option<String>,
    /// Who serves it ("iCloud", "Google"), where that is known.
    provider: Option<String>,
    /// Whether calendars are switched on for it (GOA's Calendar switch).
    pub(super) enabled: bool,
}

/// The address a server's calendar schedules meetings as (#814): its own
/// (EDS's WebDAV `EmailAddress`, the CalDAV calendar-user address), else
/// the one its account signs in with. Nextcloud signs in as a user name
/// and schedules as an address, iCloud may schedule as an alias.
fn schedules_as(data: &str, collection: Option<&Collection>) -> Option<String> {
    let looks = |a: &String| a.contains('@');
    keyfile_value(data, "WebDAV Backend", "EmailAddress")
        .map(|a| a.trim().to_string())
        .filter(looks)
        .or_else(|| collection.and_then(|c| c.identity.clone()).filter(looks))
}

/// The account collection above a source, walked up its parents.
pub(super) fn collection(data: &str, registry: &HashMap<String, String>) -> Option<Collection> {
    let mut current = data;
    for _ in 0..4 {
        let parent = keyfile_value(current, "Data Source", "Parent")?;
        let parent_data = registry.get(&parent)?;
        if let Some(kf) = keyfile(parent_data).filter(|kf| kf.has_group("Collection")) {
            let on = |group: &str, key: &str| kf.boolean(group, key).ok() != Some(false);
            return Some(Collection {
                uid: parent,
                identity: keyfile_value(parent_data, "Collection", "Identity"),
                provider: provider(parent_data),
                enabled: on("Data Source", "Enabled") && on("Collection", "CalendarEnabled"),
            });
        }
        current = parent_data;
    }
    None
}

/// Who drops an event's own color, for a calendar whose server does. Tried
/// on 2026-12-05 (#756): Google's CalDAV gives the event back without
/// `COLOR`, named or `#rrggbb`; `google_colors` goes around it. The Microsoft 365 and Exchange backends
/// carry only the fields they map, `COLOR` not among them, and read the
/// event back from the server after a save. iCloud and Nextcloud 34 keep
/// it, and Cyrus (Fastmail) stores it.
fn drops_event_color(backend: &str, data: &str, provider: Option<&str>) -> Option<String> {
    let host = keyfile_value(data, "Authentication", "Host").unwrap_or_default();
    match backend {
        "microsoft365" => Some("Microsoft 365".into()),
        "ews" => Some("Exchange".into()),
        _ if provider == Some("Google") || host.ends_with("googleusercontent.com") || host.ends_with("google.com") => {
            Some("Google".into())
        }
        _ => None,
    }
}

/// The provider of an account collection, by its backend, or for a
/// WebDAV one by its server: GNOME connects to iCloud over WebDAV.
pub(super) fn provider(data: &str) -> Option<String> {
    let url = |group: &str| keyfile_value(data, group, "CalendarUrl").unwrap_or_default();
    match keyfile_value(data, "Collection", "BackendName").as_deref() {
        Some("google") => Some("Google".into()),
        Some("microsoft365") => Some("Microsoft 365".into()),
        _ if [url("Collection"), url("GNOME Online Accounts")]
            .iter()
            .any(|u| u.contains("icloud.com")) =>
        {
            Some("iCloud".into())
        }
        _ => None,
    }
}

/// Write `item` to the calendar or task list `source_uid`. Blocking: call it
/// off the UI thread. The error is EDS's own, for the status bar.
pub(crate) fn create(source_uid: &str, item: &Item) -> Result<(), String> {
    let dest = crate::contacts::calendar_factory_dest()
        .ok_or_else(|| "Evolution Data Server is not available".to_string())?;
    let conn = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
        .map_err(|e| e.to_string())?;
    let open = match item.kind {
        ItemKind::Event => "OpenCalendar",
        ItemKind::Task => "OpenTaskList",
    };
    let reply = call(
        &conn,
        (&dest, FACTORY_PATH, FACTORY_IFACE),
        open,
        Some((source_uid,).to_variant()),
        30_000,
    )?;
    let (path, bus): (String, String) = reply
        .get()
        .ok_or_else(|| format!("unexpected reply to {open}: {}", reply.type_()))?;
    let calendar = (bus.as_str(), path.as_str(), CALENDAR_IFACE);
    // A remote calendar may go to its server for either of these.
    call(&conn, calendar, "Open", None, 60_000)?;
    let ics = ical::component(item, &ical::new_uid(), crate::datefmt::now());
    let created = call(
        &conn,
        calendar,
        "CreateObjects",
        Some((vec![ics], 0u32).to_variant()),
        60_000,
    );
    let _ = call(&conn, calendar, "Close", None, 5_000);
    created.map(|_| ())
}

/// One method call, bounded by `timeout_ms`: GIO's, as the source registry
/// is asked, so a stuck backend can't hold the thread forever.
pub(super) fn call(
    conn: &gio::DBusConnection,
    (dest, path, iface): (&str, &str, &str),
    method: &str,
    args: Option<glib::Variant>,
    timeout_ms: i32,
) -> Result<glib::Variant, String> {
    conn.call_sync(
        Some(dest),
        path,
        iface,
        method,
        args.as_ref(),
        None,
        gio::DBusCallFlags::NONE,
        timeout_ms,
        gio::Cancellable::NONE,
    )
    .map_err(|e| remote_message(&e.to_string()))
}

/// EDS's message without the D-Bus error name GIO puts in front of it.
pub(super) fn remote_message(text: &str) -> String {
    match text.strip_prefix("GDBus.Error:") {
        Some(rest) => rest.split_once(": ").map_or(rest, |(_, m)| m).to_string(),
        None => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn registry() -> HashMap<String, String> {
        [
            (
                "system-calendar",
                "[Data Source]\nDisplayName=Personal\nEnabled=true\nParent=local-stub\n\
                 [Calendar]\nBackendName=local\n",
            ),
            (
                "local-stub",
                "[Data Source]\nDisplayName=On This Computer\nEnabled=true\n",
            ),
            (
                "birthdays",
                "[Data Source]\nDisplayName=Birthdays & Anniversaries\nParent=contacts-stub\n\
                 [Calendar]\nBackendName=contacts\n",
            ),
            (
                "icloud",
                "[Data Source]\nDisplayName=iCloud\nEnabled=true\n\
                 [Collection]\nBackendName=webdav\nIdentity=ada@icloud.com\nCalendarUrl=https://caldav.icloud.com/\n\
                 [GNOME Online Accounts]\nAccountId=account_1\n",
            ),
            (
                "work",
                "[Data Source]\nDisplayName=Work\nEnabled=true\nParent=icloud\n\
                 [Calendar]\nBackendName=caldav\n",
            ),
            (
                "home",
                "[Data Source]\nDisplayName=Home\nEnabled=true\nParent=icloud\n\
                 [Calendar]\nBackendName=caldav\n",
            ),
            (
                "reminders",
                "[Data Source]\nDisplayName=Reminders\nEnabled=true\nParent=icloud\n\
                 [Task List]\nBackendName=caldav\n",
            ),
            (
                "upgraded",
                "[Data Source]\nDisplayName=Reminders \u{26A0}\u{FE0F}\nEnabled=true\nParent=icloud\n\
                 [Authentication]\nHost=p23-caldav.icloud.com\n\
                 [Task List]\nBackendName=caldav\n",
            ),
            (
                "off",
                "[Data Source]\nDisplayName=Old\nEnabled=false\nParent=icloud\n\
                 [Calendar]\nBackendName=caldav\n",
            ),
            (
                "google",
                "[Data Source]\nDisplayName=Google\nEnabled=true\n\
                 [Collection]\nBackendName=google\nIdentity=ada@gmail.com\nCalendarEnabled=false\n",
            ),
            (
                "gcal",
                "[Data Source]\nDisplayName=ada@gmail.com\nEnabled=true\nParent=google\n\
                 [Calendar]\nBackendName=caldav\n",
            ),
            (
                "holidays",
                "[Data Source]\nDisplayName=Holidays\nEnabled=true\n\
                 [Calendar]\nBackendName=webcal\n",
            ),
        ]
        .into_iter()
        .map(|(uid, data)| (uid.to_string(), data.to_string()))
        .collect()
    }

    fn listed(kind: ItemKind, registry: &HashMap<String, String>, names: &AccountNames) -> Vec<Source> {
        let labels = labels::accounts(registry, names, &HashSet::new());
        sources_from(kind, registry, names, &labels)
    }

    fn calendars_of(registry: &HashMap<String, String>, names: &AccountNames) -> Vec<CalInfo> {
        let labels = labels::accounts(registry, names, &HashSet::new());
        calendars_from(registry, names, &labels)
    }

    fn names_with(kind: ItemKind, names: &AccountNames) -> Vec<String> {
        listed(kind, &registry(), names)
            .into_iter()
            .map(|s| s.name)
            .collect()
    }

    fn names(kind: ItemKind) -> Vec<String> {
        names_with(kind, &AccountNames::default())
    }

    #[test]
    fn writable_calendars_come_local_first_with_their_account() {
        // Not the birthdays, a subscription, a disabled calendar, nor an
        // account with its calendars switched off.
        assert_eq!(
            names(ItemKind::Event),
            ["Personal", "ada@icloud.com · Home", "ada@icloud.com · Work"]
        );
    }

    #[test]
    fn task_lists_are_their_own_sources() {
        // Not the list iCloud left behind when its reminders were upgraded.
        assert_eq!(names(ItemKind::Task), ["ada@icloud.com · Reminders"]);
    }

    #[test]
    fn accounts_go_by_the_names_given_here() {
        let mut names = AccountNames::default();
        names
            .nicknames
            .insert("ada@icloud.com".into(), "Personal mail".into());
        assert_eq!(
            names_with(ItemKind::Task, &names),
            ["Personal mail · Reminders"]
        );
        // The name given in Settings → Contacts comes first.
        names.given.insert("icloud".into(), "iCloud".into());
        assert_eq!(names_with(ItemKind::Task, &names), ["iCloud · Reminders"]);
    }

    #[test]
    fn an_alias_stands_in_for_a_calendars_name_everywhere() {
        let mut prefs = crate::calendar::prefs::CalendarPrefs::default();
        prefs.set_alias("work", "Work", " Office ");
        prefs.set_alias("home", "Home", "Home");
        let names = AccountNames {
            aliases: prefs.aliases.clone(),
            ..Default::default()
        };
        assert_eq!(
            names_with(ItemKind::Event, &names),
            ["Personal", "ada@icloud.com · Home", "ada@icloud.com · Office"]
        );
        let cals = calendars_of(&registry(), &names);
        let work = cals.iter().find(|c| c.uid == "work").unwrap();
        assert_eq!((work.name.as_str(), work.own_name.as_str()), ("Office", "Work"));
        // Emptied, it goes by its own name again.
        prefs.set_alias("work", "Work", "");
        assert!(prefs.aliases.is_empty());
    }

    #[test]
    fn a_shared_address_keeps_its_nickname_to_itself() {
        let mut registry = registry();
        registry.insert(
            "m365".into(),
            "[Data Source]\nDisplayName=Microsoft 365\nEnabled=true\n\
             [Collection]\nBackendName=microsoft365\nIdentity=Ada@iCloud.com\n"
                .into(),
        );
        registry.insert(
            "m365-tasks".into(),
            "[Data Source]\nDisplayName=Tasks\nEnabled=true\nParent=m365\n\
             [Task List]\nBackendName=microsoft365\n"
                .into(),
        );
        let mut names = AccountNames::default();
        names
            .nicknames
            .insert("ada@icloud.com".into(), "Mail".into());
        let listed: Vec<String> = listed(ItemKind::Task, &registry, &names)
            .into_iter()
            .map(|s| s.name)
            .collect();
        assert_eq!(listed, ["iCloud · Reminders", "Microsoft 365 · Tasks"]);
    }

    #[test]
    fn every_calendar_is_listed_with_its_kind_and_color() {
        let mut registry = registry();
        registry.insert(
            "colored".into(),
            "[Data Source]\nDisplayName=Colored\nEnabled=true\nParent=local-stub\n\
             [Calendar]\nBackendName=local\nColor=#ff7800ff\n"
                .into(),
        );
        let cals = calendars_of(&registry, &AccountNames::default());
        let names: Vec<String> = cals.iter().map(|c| c.full_name()).collect();
        assert_eq!(
            names,
            [
                "Colored",
                "Personal",
                "ada@icloud.com · Home",
                "ada@icloud.com · Work",
                "Holidays",
                "Birthdays & Anniversaries",
                "ada@icloud.com · Reminders"
            ]
        );
        assert_eq!(cals[0].color, "#ff7800");
        let birthdays = cals.iter().find(|c| c.uid == "birthdays").unwrap();
        assert_eq!(birthdays.kind, CalKind::Birthdays);
        assert!(!birthdays.writable);
        let holidays = cals.iter().find(|c| c.uid == "holidays").unwrap();
        assert_eq!(holidays.kind, CalKind::Subscription);
        assert!(cals.iter().find(|c| c.uid == "reminders").unwrap().tasks);
    }

    #[test]
    fn google_and_microsoft_calendars_drop_an_events_color() {
        let mut registry = registry();
        registry.insert(
            "google".into(),
            "[Data Source]\nDisplayName=Google\nEnabled=true\n\
             [Collection]\nBackendName=google\nIdentity=ada@gmail.com\n"
                .into(),
        );
        registry.insert(
            "m365".into(),
            "[Data Source]\nDisplayName=Microsoft 365\nEnabled=true\n\
             [Collection]\nBackendName=microsoft365\nIdentity=ada@outlook.com\n"
                .into(),
        );
        registry.insert(
            "m365-cal".into(),
            "[Data Source]\nDisplayName=Calendar\nEnabled=true\nParent=m365\n\
             [Calendar]\nBackendName=microsoft365\n"
                .into(),
        );
        let cals = calendars_of(&registry, &AccountNames::default());
        let drops = |uid: &str| {
            cals.iter()
                .find(|c| c.uid == uid)
                .unwrap()
                .drops_event_color
                .clone()
        };
        assert_eq!(drops("gcal").as_deref(), Some("Google"));
        assert_eq!(drops("m365-cal").as_deref(), Some("Microsoft 365"));
        assert_eq!(drops("work"), None);
        assert_eq!(drops("system-calendar"), None);
    }

    /// A meeting is organized by the calendar's own account (#814): the
    /// address the calendar schedules as, else its account's sign-in.
    #[test]
    fn a_calendar_schedules_as_its_accounts_address() {
        let mut registry = registry();
        registry.insert(
            "nextcloud".into(),
            "[Data Source]\nDisplayName=Nextcloud\nEnabled=true\n\
             [Collection]\nBackendName=webdav\nIdentity=admin\n"
                .into(),
        );
        registry.insert(
            "nc-cal".into(),
            "[Data Source]\nDisplayName=Personal\nEnabled=true\nParent=nextcloud\n\
             [Calendar]\nBackendName=caldav\n\
             [WebDAV Backend]\nEmailAddress=ada@example.org\n"
                .into(),
        );
        registry.insert(
            "nc-bare".into(),
            "[Data Source]\nDisplayName=Shared\nEnabled=true\nParent=nextcloud\n\
             [Calendar]\nBackendName=caldav\n"
                .into(),
        );
        let cals = calendars_of(&registry, &AccountNames::default());
        let address = |uid: &str| cals.iter().find(|c| c.uid == uid).unwrap().address.clone();
        assert_eq!(address("work").as_deref(), Some("ada@icloud.com"));
        assert_eq!(address("nc-cal").as_deref(), Some("ada@example.org"));
        assert_eq!(address("nc-bare"), None, "a user name is no address");
        assert_eq!(address("system-calendar"), None);
        assert_eq!(address("holidays"), None);
    }

    #[test]
    fn the_dbus_error_name_is_dropped() {
        assert_eq!(
            remote_message(
                "GDBus.Error:org.gnome.evolution.dataserver.Calendar.PermissionDenied: \
                 Cannot create calendar object: Permission denied"
            ),
            "Cannot create calendar object: Permission denied"
        );
        assert_eq!(remote_message("Timeout was reached"), "Timeout was reached");
    }

    /// Writes an event and a task to a real EDS and reads them back. Only
    /// in a sealed rig whose bus can start nothing but EDS, with its own
    /// HOME and XDG dirs (`HYLKI_CAL_RIG=1`): never on a real session.
    #[test]
    #[ignore]
    fn live_rig_write() {
        if std::env::var("HYLKI_CAL_RIG").is_err() {
            return;
        }
        let read_back = |kind: ItemKind, uid: &str| -> Vec<String> {
            let dest = crate::contacts::calendar_factory_dest().unwrap();
            let conn = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).unwrap();
            let open = match kind {
                ItemKind::Event => "OpenCalendar",
                ItemKind::Task => "OpenTaskList",
            };
            let r = call(
                &conn,
                (&dest, FACTORY_PATH, FACTORY_IFACE),
                open,
                Some((uid,).to_variant()),
                30_000,
            )
            .unwrap();
            let (path, bus): (String, String) = r.get().unwrap();
            let cal = (bus.as_str(), path.as_str(), CALENDAR_IFACE);
            call(&conn, cal, "Open", None, 30_000).unwrap();
            let r = call(
                &conn,
                cal,
                "GetObjectList",
                Some(("#t",).to_variant()),
                30_000,
            )
            .unwrap();
            let (objects,): (Vec<String>,) = r.get().unwrap();
            objects
        };
        let calendars = sources(ItemKind::Event, AccountNames::default()).expect("EDS answers");
        eprintln!("calendars: {calendars:?}");
        let personal = calendars.first().expect("a calendar");
        let event = Item {
            kind: ItemKind::Event,
            summary: "Rig lunch, with notes".into(),
            notes: "From: Ada\nDate: today\n\nBring the slides".into(),
            when: super::super::When::Timed {
                start: 1_793_606_400,
                end: 1_793_610_000,
            },
            alarms: vec![15, 24 * 60],
        };
        create(&personal.uid, &event).expect("event written");
        let events = read_back(ItemKind::Event, &personal.uid);
        eprintln!("{events:#?}");
        assert!(events
            .iter()
            .any(|e| e.contains("SUMMARY:Rig lunch\\, with notes")
                && e.contains("20261102T080000Z")
                && e.contains("Bring the slides")
                && e.contains("BEGIN:VALARM")
                && e.contains("-PT15M")
                && e.contains("-P1D")));

        let lists = sources(ItemKind::Task, AccountNames::default()).expect("EDS answers");
        eprintln!("task lists: {lists:?}");
        let list = lists.first().expect("a task list");
        let task = Item {
            kind: ItemKind::Task,
            summary: "Pay the invoice".into(),
            notes: String::new(),
            when: super::super::When::Due(chrono::NaiveDate::from_ymd_opt(2026, 11, 5)),
            alarms: Vec::new(),
        };
        create(&list.uid, &task).expect("task written");
        let tasks = read_back(ItemKind::Task, &list.uid);
        eprintln!("{tasks:#?}");
        assert!(tasks.iter().any(
            |t| t.contains("SUMMARY:Pay the invoice") && t.contains("DUE;VALUE=DATE:20261105")
        ));
    }
}
