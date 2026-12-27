//! Where the calendars live, behind one face: Evolution Data Server where
//! the desktop has it (GNOME's calendars, Online Accounts, CalDAV accounts
//! set up here), Hylki's own calendar files where it doesn't, and the demo's
//! made-up week.
//!
//! Every call blocks (D-Bus, disk): run it off the UI thread.

use super::edit::Change;
use super::google_colors;
use super::model::{Book, Comp};
use super::time::Zones;
use super::tree::Node;
use super::twins::{Answer, Choice, Twins};
use super::AccountNames;

/// What a calendar is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CalKind {
    /// On this computer (EDS's own, or Hylki's file).
    Local,
    /// Kept in step with a server: CalDAV, Google, Microsoft 365.
    Remote,
    /// The birthdays and anniversaries EDS reads from the address books.
    Birthdays,
    /// An `.ics` address the calendar reads from (webcal).
    Subscription,
    /// Weather, and other read-only feeds.
    Other,
}

/// One calendar or task list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CalInfo {
    pub(crate) uid: String,
    /// What it is called here: the alias given to it (#878), else its own
    /// name.
    pub(crate) name: String,
    /// Its own name, as its server or file has it.
    pub(crate) own_name: String,
    /// The account it belongs to, named as elsewhere here.
    pub(crate) account: Option<String>,
    /// The address its account schedules meetings as, the organizer of
    /// one made in it (#814). None for a calendar on this computer.
    pub(crate) address: Option<String>,
    /// `#rrggbb`.
    pub(crate) color: String,
    pub(crate) writable: bool,
    /// A task list rather than a calendar.
    pub(crate) tasks: bool,
    pub(crate) kind: CalKind,
    /// The source above it in EDS (its account), for grouping.
    pub(crate) parent: String,
    /// The provider whose server drops an event's own color (RFC 7986
    /// `COLOR`) and gives the event back in the calendar's, when it does.
    /// Google keeps one of its own all the same (`google_colors`).
    pub(crate) drops_event_color: Option<String>,
    /// Its server moves a repeating task on by itself once it is completed.
    pub(crate) repeats_tasks: bool,
}

impl CalInfo {
    /// Whether Google serves it, however it was set up.
    pub(crate) fn on_google(&self) -> bool {
        self.drops_event_color.as_deref() == Some("Google")
    }
}

impl CalInfo {
    /// "Account · Calendar", or the calendar alone.
    pub(crate) fn full_name(&self) -> String {
        match &self.account {
            Some(a) if *a != self.name => format!("{a} · {}", self.name),
            _ => self.name.clone(),
        }
    }
}

/// Where the calendars are kept for this run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Backend {
    Eds,
    Files,
    Demo,
}

/// The backend this run uses: the demo's when the app runs as a demo, EDS
/// when its calendar factory answers, Hylki's files otherwise.
pub(crate) fn backend() -> Backend {
    if std::env::var_os("HYLKI_DEMO").is_some() {
        return Backend::Demo;
    }
    if crate::contacts::calendar_factory_dest().is_some() && crate::contacts::sources_dest().is_some() {
        Backend::Eds
    } else {
        Backend::Files
    }
}

/// Whether events have somewhere to go here: Evolution Data Server, or a
/// data folder for Hylki's own calendars. Only a sandbox can have neither.
pub(crate) fn has_home() -> bool {
    crate::config::data_base().is_some() || crate::contacts::calendar_factory_dest().is_some()
}

/// Every calendar and task list in use, local ones first: those left out
/// in Settings → Accounts → Calendars aside (#800), and the second copies
/// of an account set up twice (#845).
pub(crate) fn calendars(backend: Backend, names: AccountNames) -> Result<Vec<CalInfo>, String> {
    let prefs = super::prefs::CalendarPrefs::load();
    let cals = in_use(listed(backend, names, &prefs.duplicates)?, &prefs.left_out);
    if backend == Backend::Eds {
        let google: Vec<&str> = cals.iter().filter(|c| c.on_google()).map(|c| c.uid.as_str()).collect();
        google_colors::keep(&google);
    }
    Ok(cals)
}

/// The accounts set up in more than one place whose calendars show twice,
/// and the user has not said whether they should (#845).
pub(crate) fn shown_twice(backend: Backend) -> Vec<Twins> {
    if backend != Backend::Eds {
        return Vec::new();
    }
    let registry = crate::contacts::registry_sources().unwrap_or_default();
    let registry = registry.into_iter().map(|(_, uid, data)| (uid, data)).collect();
    let mut found = super::twins::find(&registry);
    if !found.is_empty() {
        let choices = super::prefs::CalendarPrefs::load().duplicates;
        found.retain(|t| t.answer(&choices) == Answer::Unasked);
    }
    found
}

/// Whether `cal` can be left out: one kept on this computer. A server's
/// calendar is shown or hidden on its account's page instead.
pub(crate) fn can_leave_out(cal: &CalInfo) -> bool {
    matches!(cal.kind, CalKind::Local | CalKind::Birthdays)
}

/// Evolution Data Server's own calendar and task list, which it makes
/// again and will not delete.
const BUILT_IN: [&str; 2] = ["system-calendar", "system-task-list"];

/// Whether `cal` can be deleted here: a calendar on this computer other
/// than EDS's own, or a subscription.
pub(crate) fn can_delete(cal: &CalInfo) -> bool {
    match cal.kind {
        CalKind::Subscription => true,
        CalKind::Local => !BUILT_IN.contains(&cal.uid.as_str()),
        _ => false,
    }
}

fn in_use(mut cals: Vec<CalInfo>, left_out: &[String]) -> Vec<CalInfo> {
    cals.retain(|c| !(can_leave_out(c) && left_out.contains(&c.uid)));
    cals
}

/// Every calendar and task list, those left out too, for Settings.
pub(crate) fn every_calendar(backend: Backend, names: AccountNames) -> Result<Vec<CalInfo>, String> {
    listed(backend, names, &[])
}

fn listed(backend: Backend, names: AccountNames, duplicates: &[Choice]) -> Result<Vec<CalInfo>, String> {
    match backend {
        Backend::Eds => super::eds::calendars(names, duplicates).ok_or_else(crate::contacts::directory::eds_source::not_available),
        Backend::Files => Ok(aliased(super::files::calendars())),
        Backend::Demo => Ok(aliased(super::demo::calendars())),
    }
}

/// `cals` under the aliases given to them; EDS's are named as they are read.
fn aliased(mut cals: Vec<CalInfo>) -> Vec<CalInfo> {
    let mut aliases = super::prefs::CalendarPrefs::load().aliases;
    for c in &mut cals {
        if let Some(alias) = aliases.remove(&c.uid) {
            c.name = alias;
        }
    }
    cals
}

/// What a calendar holds, read.
#[derive(Debug, Clone, Default)]
pub(crate) struct Loaded {
    pub(crate) book: Book,
    pub(crate) zones: Zones,
    /// What the calendar says of itself once open, where it says.
    pub(crate) writable: Option<bool>,
    /// The bus name and object path to watch for changes (EDS only).
    pub(crate) watch: Option<(String, String)>,
    /// When the read began: a change written after it may not be in it.
    pub(crate) read_at: Option<std::time::Instant>,
}

/// Read every event of `cal`.
pub(crate) fn load(backend: Backend, cal: &CalInfo) -> Result<Loaded, String> {
    let began = std::time::Instant::now();
    let mut r = match backend {
        Backend::Eds => super::eds_cal::load(cal),
        Backend::Files => super::files::load(cal),
        Backend::Demo => Ok(super::demo::load(cal)),
    };
    if let Ok(l) = &mut r {
        l.read_at = Some(began);
        if has_google_colors(backend, cal) {
            google_colors::paint(cal, &mut l.book, &mut l.zones);
        }
    }
    r
}

/// Whether `cal`'s events have their colors from Google's own API (#756).
fn has_google_colors(backend: Backend, cal: &CalInfo) -> bool {
    backend == Backend::Eds && cal.on_google() && !cal.tasks
}

/// Ask Google which events of `cal` changed color, which EDS doesn't tell.
/// True when the calendar should be read again.
pub(crate) fn sync_colors(backend: Backend, cal: &CalInfo) -> bool {
    has_google_colors(backend, cal) && google_colors::sync(cal)
}

/// Ask `cal` to fetch what changed on its server.
pub(crate) fn refresh(backend: Backend, cal: &CalInfo) {
    if backend == Backend::Eds && cal.kind != CalKind::Local {
        super::eds_cal::refresh(cal);
    }
}

/// Have the accounts of `cals` look for calendars and task lists made on
/// their servers since. They turn up in [`calendars`] once found.
pub(crate) fn find_lists(backend: Backend, cals: &[CalInfo]) {
    if backend != Backend::Eds {
        return;
    }
    let mut accounts: Vec<&str> = cals
        .iter()
        .filter(|c| c.kind == CalKind::Remote)
        .map(|c| c.parent.as_str())
        .collect();
    accounts.sort_unstable();
    accounts.dedup();
    for account in accounts {
        super::eds_cal::find_lists(account);
    }
}

/// Run `f` each time the calendar at `bus` and `path` (see [`Loaded::watch`])
/// says its revision moved. Subscribe on the UI thread: `f` runs there.
#[allow(deprecated)] // signal_subscribe: its replacement needs gio 0.21
pub(crate) fn on_change(bus: &str, path: &str, f: impl Fn() + 'static) -> Option<gtk::gio::SignalSubscriptionId> {
    use gtk::gio;
    let conn = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
    Some(conn.signal_subscribe(
        Some(bus),
        Some("org.freedesktop.DBus.Properties"),
        Some("PropertiesChanged"),
        Some(path),
        None,
        gio::DBusSignalFlags::NONE,
        move |_, _, _, _, _, params| {
            let changed = params
                .child_value(1)
                .iter()
                .any(|e| e.child_value(0).str() == Some("Revision"));
            if changed {
                f();
            }
        },
    ))
}

/// Make `changes` to `cal`, in order. A zone an event names goes with it,
/// for a server that knows no zones of its own.
pub(crate) fn apply(backend: Backend, cal: &CalInfo, changes: &[Change]) -> Result<(), String> {
    match backend {
        Backend::Eds if has_google_colors(backend, cal) => {
            let colors = google_colors::plan(cal, changes);
            if let Err(e) = super::eds_cal::apply(cal, changes) {
                colors.drop_pending();
                return Err(e);
            }
            colors.carry_out(cal)
        }
        Backend::Eds => super::eds_cal::apply(cal, changes),
        Backend::Files => super::files::apply(cal, changes),
        Backend::Demo => super::demo::apply(cal, changes),
    }
}

/// Every component of the series `uid` in `cal`, written out whole: what
/// moving an event to another calendar copies.
pub(crate) fn whole(book: &Book, uid: &str) -> Vec<Node> {
    book.series
        .get(uid)
        .map(|s| {
            s.master
                .iter()
                .chain(s.changed.iter())
                .map(|c| c.node.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// A new calendar on this computer.
pub(crate) fn new_calendar(backend: Backend, name: &str, color: &str) -> Result<String, String> {
    match backend {
        Backend::Eds => super::eds_cal::new_local(name, color),
        Backend::Files => super::files::new_calendar(name, color),
        Backend::Demo => Ok(super::demo::new_calendar(name, color)),
    }
}

/// A calendar read from an `.ics` address, kept up to date.
pub(crate) fn subscribe(backend: Backend, url: &str, name: &str, color: &str) -> Result<String, String> {
    match backend {
        Backend::Eds => super::eds_cal::subscribe(url, name, color),
        _ => Err(crate::i18n::i18n(
            "Subscriptions need Evolution Data Server, which is not available.",
        )),
    }
}

/// Rename a calendar and give it a color. A server's calendar keeps its
/// name there; only the color changes, here and in every app that reads EDS.
pub(crate) fn set_look(backend: Backend, cal: &CalInfo, name: &str, color: &str) -> Result<(), String> {
    match backend {
        Backend::Eds => super::eds_cal::set_look(cal, name, color),
        Backend::Files => super::files::set_look(cal, name, color),
        Backend::Demo => {
            super::demo::set_look(cal, name, color);
            Ok(())
        }
    }
}

/// Remove a calendar made on this computer, or a subscription.
pub(crate) fn delete_calendar(backend: Backend, cal: &CalInfo) -> Result<(), String> {
    match backend {
        Backend::Eds => super::eds_cal::delete(cal),
        Backend::Files => super::files::delete(cal),
        Backend::Demo => {
            super::demo::delete(cal);
            Ok(())
        }
    }
}

/// `changes` made to a calendar's loaded copy, as the store will make them.
pub(crate) fn apply_local(book: &mut Book, changes: &[Change]) {
    for c in changes {
        match c {
            Change::Create(node) | Change::Replace(node) => {
                if let Some(comp) = Comp::read(node) {
                    book.add(comp);
                }
            }
            Change::Remove { uid } => {
                book.series.remove(uid);
            }
            Change::RemoveOne { uid, rid } => {
                if let Some(s) = book.series.get_mut(uid) {
                    s.changed.retain(|c| c.rid.as_ref() != Some(rid));
                    if let Some(m) = s.master.as_ref() {
                        let mut node = m.node.clone();
                        node.push(rid.line("EXDATE"));
                        if let Some(comp) = Comp::read(&node) {
                            s.master = Some(std::sync::Arc::new(comp));
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cal(uid: &str, kind: CalKind) -> CalInfo {
        CalInfo {
            uid: uid.into(),
            name: uid.into(),
            own_name: uid.into(),
            account: None,
            address: None,
            color: "#3584e4".into(),
            writable: true,
            tasks: false,
            kind,
            parent: String::new(),
            drops_event_color: None,
            repeats_tasks: false,
        }
    }

    #[test]
    fn only_calendars_on_this_computer_are_left_out() {
        let cals = vec![
            cal("system-calendar", CalKind::Local),
            cal("birthdays", CalKind::Birthdays),
            cal("work", CalKind::Remote),
            cal("mine", CalKind::Local),
        ];
        let left_out = ["system-calendar", "birthdays", "work"].map(String::from);
        let kept: Vec<String> = in_use(cals, &left_out).into_iter().map(|c| c.uid).collect();
        assert_eq!(kept, ["work", "mine"]);
    }

    #[test]
    fn eds_own_calendar_is_not_offered_for_deleting() {
        assert!(!can_delete(&cal("system-calendar", CalKind::Local)));
        assert!(can_delete(&cal("mine", CalKind::Local)));
        assert!(can_delete(&cal("feed", CalKind::Subscription)));
        assert!(!can_delete(&cal("work", CalKind::Remote)));
    }
}
