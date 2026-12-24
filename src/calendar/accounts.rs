//! The accounts calendars come from, for Settings → Calendars (#715): every
//! EDS account with calendars on (GNOME Online Accounts, CardDAV accounts
//! from Settings → Contacts, Evolution's own), and the mail accounts set up
//! in Hylki whose service keeps calendars nobody has added yet.
//!
//! Blocking (D-Bus, disk): call it off the UI thread.

use std::collections::{HashMap, HashSet};

use super::store::{CalInfo, CalKind};
use crate::desktop::platform::{keyfile, keyfile_value};

/// Where an account was set up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    /// GNOME Online Accounts.
    Online,
    /// A CardDAV account in Settings → Contacts.
    Contacts,
    /// Evolution, or GNOME Calendar.
    Evolution,
}

/// An account that brings calendars, set up somewhere else.
#[derive(Debug, Clone)]
pub(crate) struct CalAccount {
    /// Its collection's source UID.
    pub(crate) uid: String,
    pub(crate) name: String,
    pub(crate) origin: Origin,
    pub(crate) mark: &'static str,
    /// Its calendars, task lists aside: (UID, name).
    pub(crate) calendars: Vec<(String, String)>,
    /// Its task lists, (UID, name), which its switch shows and hides too.
    pub(crate) task_lists: Vec<(String, String)>,
}

/// A service whose calendars a mail account could bring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Service {
    ICloud,
    Fastmail,
    Yahoo,
    Google,
    Microsoft,
}

/// A mail account set up in Hylki whose calendars are not added yet.
#[derive(Debug, Clone)]
pub(crate) struct Suggestion {
    /// "Nickname (address)", or the address.
    pub(crate) title: String,
    pub(crate) service: Service,
    /// The name it would sign in with.
    pub(crate) user: String,
}

/// The calendars of `cals` grouped by the account above them, those of the
/// accounts in `skip` (Settings → Calendars' own) left out. `goa` is GNOME
/// Online Accounts' provider type by account ID, for the marks.
pub(crate) fn others(
    cals: &[CalInfo],
    registry: &HashMap<String, String>,
    skip: &HashSet<String>,
    goa: &HashMap<String, String>,
) -> Vec<CalAccount> {
    let mut by_parent: Vec<CalAccount> = Vec::new();
    for c in cals {
        if c.tasks || c.kind != CalKind::Remote || c.parent.is_empty() || skip.contains(&c.parent) {
            continue;
        }
        let Some(data) = registry.get(&c.parent) else {
            continue;
        };
        if !keyfile(data).is_some_and(|kf| kf.has_group("Collection")) {
            continue;
        }
        let entry = (c.uid.clone(), c.name.clone());
        if let Some(a) = by_parent.iter_mut().find(|a| a.uid == c.parent) {
            a.calendars.push(entry);
            continue;
        }
        by_parent.push(CalAccount {
            uid: c.parent.clone(),
            name: c
                .account
                .clone()
                .or_else(|| keyfile_value(data, "Data Source", "DisplayName"))
                .unwrap_or_else(|| c.parent.clone()),
            origin: origin(data),
            mark: mark(data, goa),
            calendars: vec![entry],
            task_lists: Vec::new(),
        });
    }
    for c in cals.iter().filter(|c| c.tasks) {
        if let Some(a) = by_parent.iter_mut().find(|a| a.uid == c.parent) {
            a.task_lists.push((c.uid.clone(), c.name.clone()));
        }
    }
    for a in &mut by_parent {
        a.calendars.sort_by_key(|(_, n)| n.to_lowercase());
        a.task_lists.sort_by_key(|(_, n)| n.to_lowercase());
    }
    // One set up in two places keeps its places in the list (#845).
    by_parent.sort_by_key(|a| (a.name.to_lowercase(), a.uid.clone()));
    by_parent
}

fn origin(data: &str) -> Origin {
    let Some(kf) = keyfile(data) else {
        return Origin::Evolution;
    };
    if kf.has_group("GNOME Online Accounts") {
        Origin::Online
    } else if keyfile_value(data, "Collection", "BackendName").as_deref() == Some("webdav")
        && kf.boolean("Collection", "ContactsEnabled").ok() != Some(false)
    {
        Origin::Contacts
    } else {
        Origin::Evolution
    }
}

fn mark(data: &str, goa: &HashMap<String, String>) -> &'static str {
    // GNOME Online Accounts' own sources keep the server in a group of
    // their own.
    let calendar_url = ["Collection", "GNOME Online Accounts"]
        .iter()
        .find_map(|g| keyfile_value(data, g, "CalendarUrl").filter(|u| !u.is_empty()))
        .unwrap_or_default();
    match keyfile_value(data, "Collection", "BackendName").as_deref() {
        Some("google") => return "gmail",
        Some("microsoft365" | "outlook") => return "outlook",
        _ => {}
    }
    if keyfile(data).is_some_and(|kf| kf.has_group("GNOME Online Accounts")) {
        let id = keyfile_value(data, "GNOME Online Accounts", "AccountId").unwrap_or_default();
        let host = crate::contacts::carddav::parse_url(&calendar_url)
            .map(|u| u.host.to_ascii_lowercase())
            .unwrap_or_default();
        let provider = goa.get(&id).map_or("", String::as_str);
        return match crate::contacts::contact_sources::online_mark(provider, &host) {
            "x-office-address-book-symbolic" => "x-office-calendar-symbolic",
            m => m,
        };
    }
    match keyfile_value(data, "Collection", "BackendName").as_deref() {
        Some("webdav") => crate::contacts::contact_sources::carddav_mark(&calendar_url),
        _ => "x-office-calendar-symbolic",
    }
}

/// The addresses and user names EDS accounts with calendars on sign in
/// with, lowercase: a mail account among them has its calendars already.
pub(crate) fn signed_in(registry: &HashMap<String, String>) -> HashSet<String> {
    let mut out = HashSet::new();
    for data in registry.values() {
        let Some(kf) = keyfile(data) else {
            continue;
        };
        let on = |group: &str, key: &str| kf.boolean(group, key).ok() != Some(false);
        if !kf.has_group("Collection")
            || !on("Data Source", "Enabled")
            || !on("Collection", "CalendarEnabled")
        {
            continue;
        }
        for (group, key) in [("Collection", "Identity"), ("Authentication", "User")] {
            if let Some(v) = keyfile_value(data, group, key).filter(|v| !v.trim().is_empty()) {
                out.insert(v.trim().to_lowercase());
            }
        }
    }
    out
}

/// The service an account's mail is with, when it keeps calendars too.
fn service(a: &crate::config::AccountConfig) -> Option<Service> {
    let domain = a
        .email
        .rsplit_once('@')
        .map(|(_, d)| d.to_lowercase())
        .unwrap_or_default();
    let host = format!("{} {}", a.imap_host, a.smtp_host).to_lowercase();
    let is = |domains: &[&str], hosts: &[&str]| {
        domains.iter().any(|d| domain == *d) || hosts.iter().any(|h| host.contains(h))
    };
    if is(&["icloud.com", "me.com", "mac.com"], &["mail.me.com"]) {
        Some(Service::ICloud)
    } else if is(&["fastmail.com", "fastmail.fm"], &["fastmail.com"]) {
        Some(Service::Fastmail)
    } else if domain.starts_with("yahoo.") || domain == "ymail.com" || host.contains("yahoo.com") {
        Some(Service::Yahoo)
    } else if is(&["gmail.com", "googlemail.com"], &["gmail.com"]) {
        Some(Service::Google)
    } else if a.protocol == crate::config::Protocol::Graph
        || is(
            &["outlook.com", "hotmail.com", "live.com"],
            &["office365.com", "outlook.com"],
        )
    {
        Some(Service::Microsoft)
    } else {
        None
    }
}

/// The mail accounts set up in Hylki whose service keeps calendars, and
/// whose address or user name no account with calendars signs in with.
pub(crate) fn suggestions(
    accounts: &[crate::config::AccountConfig],
    signed_in: &HashSet<String>,
) -> Vec<Suggestion> {
    let mut out: Vec<Suggestion> = Vec::new();
    for a in accounts {
        // GNOME Online Accounts' own have their Calendar switch there.
        if !a.enabled || a.is_local() || a.from_goa_list() {
            continue;
        }
        let Some(service) = service(a) else {
            continue;
        };
        let email = a.email.trim().to_lowercase();
        let user = a.username.trim().to_lowercase();
        if signed_in.contains(&email) || (!user.is_empty() && signed_in.contains(&user)) {
            continue;
        }
        if out.iter().any(|s| s.user.to_lowercase() == email) {
            continue;
        }
        let nick = a.name.trim();
        let title = if nick.is_empty() || nick.eq_ignore_ascii_case(&a.email) {
            a.email.clone()
        } else {
            format!("{nick} ({})", a.email)
        };
        // iCloud and Yahoo sign in to CalDAV with the address; Fastmail
        // with the mail's own user name.
        let user = match service {
            Service::Fastmail if !a.username.trim().is_empty() => a.username.trim().to_string(),
            _ => a.email.trim().to_string(),
        };
        out.push(Suggestion {
            title,
            service,
            user,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reg(entries: &[(&str, &str)]) -> HashMap<String, String> {
        entries
            .iter()
            .map(|(u, d)| (u.to_string(), d.to_string()))
            .collect()
    }

    fn cal(uid: &str, parent: &str, name: &str) -> CalInfo {
        CalInfo {
            uid: uid.into(),
            name: name.into(),
            own_name: name.into(),
            account: None,
            address: None,
            color: "#3584e4".into(),
            writable: true,
            tasks: false,
            kind: CalKind::Remote,
            parent: parent.into(),
            drops_event_color: None,
            repeats_tasks: false,
        }
    }

    #[test]
    fn calendars_are_grouped_by_their_account_and_its_origin() {
        let registry = reg(&[
            (
                "goa",
                "[Data Source]\nDisplayName=ann@gmail.com\n\n[Collection]\nBackendName=google\n\n\
                 [GNOME Online Accounts]\nAccountId=account_1\n",
            ),
            (
                "dav",
                "[Data Source]\nDisplayName=Work\n\n[Collection]\nBackendName=webdav\n\
                 ContactsEnabled=true\nCalendarUrl=https://caldav.fastmail.com\n",
            ),
            ("mine", "[Data Source]\nDisplayName=Mine\n\n[Collection]\nBackendName=webdav\nContactsEnabled=false\n"),
        ]);
        let cals = vec![
            cal("g2", "goa", "Holidays"),
            cal("g1", "goa", "Ann"),
            cal("d1", "dav", "Calendar"),
            cal("m1", "mine", "Home"),
        ];
        let skip: HashSet<String> = ["mine".to_string()].into();
        let found = others(&cals, &registry, &skip, &HashMap::new());
        assert_eq!(found.len(), 2);
        let goa = found.iter().find(|a| a.uid == "goa").unwrap();
        assert_eq!((goa.origin, goa.mark), (Origin::Online, "gmail"));
        assert_eq!(goa.calendars[0].1, "Ann");
        let dav = found.iter().find(|a| a.uid == "dav").unwrap();
        assert_eq!((dav.origin, dav.mark), (Origin::Contacts, "fastmail"));
    }

    #[test]
    fn accounts_of_one_name_keep_their_order() {
        let data = "[Data Source]\nDisplayName=ann@gmail.com\n\n[Collection]\nBackendName=google\n";
        let registry = reg(&[("b", data), ("a", data), ("c", data)]);
        let cals = vec![cal("1", "c", "Ann"), cal("2", "a", "Ann"), cal("3", "b", "Ann")];
        let found = others(&cals, &registry, &HashSet::new(), &HashMap::new());
        let order: Vec<&str> = found.iter().map(|a| a.uid.as_str()).collect();
        assert_eq!(order, ["a", "b", "c"]);
    }

    #[test]
    fn online_accounts_webdav_and_nextcloud_are_told_apart_by_goa() {
        // The same source for both: GOA's provider type decides.
        let data = "[Data Source]\nDisplayName=admin@cloud.example.org\n\n[Collection]\n\
                    BackendName=webdav\nCalendarUrl=\n\n[GNOME Online Accounts]\nAccountId=account_7\n\
                    CalendarUrl=http://admin@cloud.example.org:80/remote.php/dav/\n";
        let goa = |p: &str| HashMap::from([("account_7".to_string(), p.to_string())]);
        assert_eq!(mark(data, &goa("webdav")), "dav");
        assert_eq!(mark(data, &goa("owncloud")), "nextcloud");
        let icloud = data.replace("cloud.example.org:80/remote.php/dav/", "caldav.icloud.com/");
        assert_eq!(mark(&icloud, &goa("webdav")), "icloud");
        assert_eq!(mark(&icloud, &HashMap::new()), "icloud");
    }

    #[test]
    fn a_mail_account_is_suggested_until_its_calendars_are_added() {
        let mut icloud = crate::config::blank_account();
        icloud.enabled = true;
        icloud.name = "Personal".into();
        icloud.email = "ann@icloud.com".into();
        icloud.username = "ann".into();
        icloud.imap_host = "imap.mail.me.com".into();
        let mut other = icloud.clone();
        other.email = "ann@example.org".into();
        other.imap_host = "mail.example.org".into();
        let found = suggestions(&[icloud.clone(), other], &HashSet::new());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].service, Service::ICloud);
        assert_eq!(found[0].title, "Personal (ann@icloud.com)");
        assert_eq!(found[0].user, "ann@icloud.com");
        let signed: HashSet<String> = ["ann@icloud.com".to_string()].into();
        assert!(suggestions(&[icloud], &signed).is_empty());
    }
}
