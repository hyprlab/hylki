//! One account set up twice (#845): in GNOME Online Accounts and in
//! Evolution, say, or as a CalDAV account here as well. Evolution Data
//! Server lists each of its calendars and task lists once for every place,
//! so the calendar showed them twice. The copies are found here, and which
//! of them are left out follows what the user chose when asked.

use std::collections::{BTreeSet, HashMap, HashSet};

use gtk::glib;
use serde::{Deserialize, Serialize};

use super::prefs::CalendarPrefs;
use crate::desktop::platform::{keyfile, keyfile_value};

/// The user's answer for one account set up in several places.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Choice {
    /// Its EDS collections, by source UID.
    pub(crate) accounts: Vec<String>,
    /// The one whose calendars show; empty to show them all.
    #[serde(default)]
    pub(crate) keep: String,
}

/// Where an account was set up, best one to keep first: Online Accounts
/// signs in for the whole desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Place {
    Online,
    Contacts,
    Hylki,
    Evolution,
}

/// A calendar's, or a task list's, copies: (account, source UID).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Copies {
    tasks: bool,
    of: Vec<(String, String)>,
}

/// An account set up in more than one place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Twins {
    /// The address it signs in with.
    pub(crate) name: String,
    /// Its EDS collections, the best one to keep first.
    pub(crate) accounts: Vec<(String, Place)>,
    copies: Vec<Copies>,
}

/// What the user chose for an account set up twice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Answer<'a> {
    /// Nothing that fits the places it is set up in now.
    Unasked,
    All,
    Only(&'a str),
}

impl Twins {
    pub(crate) fn has(&self, account: &str) -> bool {
        self.accounts.iter().any(|(a, _)| a == account)
    }

    pub(crate) fn answer<'a>(&self, choices: &'a [Choice]) -> Answer<'a> {
        let made = choices
            .iter()
            .find(|c| self.accounts.iter().all(|(a, _)| c.accounts.contains(a)));
        match made {
            Some(c) if c.keep.is_empty() => Answer::All,
            Some(c) if self.has(&c.keep) => Answer::Only(&c.keep),
            _ => Answer::Unasked,
        }
    }

    /// Each set of copies with the one that stays when `keep` does: a
    /// calendar `keep` does not have stays from the first that has it.
    fn kept<'a>(&'a self, keep: &'a str) -> impl Iterator<Item = (&'a Copies, &'a str)> {
        self.copies.iter().filter_map(move |c| {
            let best = self
                .accounts
                .iter()
                .find_map(|(a, _)| c.of.iter().find(|(b, _)| a == b));
            let stays = c.of.iter().find(|(a, _)| a == keep).or(best)?;
            Some((c, stays.1.as_str()))
        })
    }
}

/// The calendars and task lists left out, (UID, whether a task list), going
/// by what the user chose.
pub(crate) fn dropped(twins: &[Twins], choices: &[Choice]) -> HashSet<(String, bool)> {
    let mut out = HashSet::new();
    for t in twins {
        let Answer::Only(keep) = t.answer(choices) else {
            continue;
        };
        for (copies, stays) in t.kept(keep) {
            let gone = copies.of.iter().filter(|(_, uid)| uid != stays);
            out.extend(gone.map(|(_, uid)| (uid.clone(), copies.tasks)));
        }
    }
    out
}

impl CalendarPrefs {
    /// Show the calendars of `t` from `keep` alone, or from everywhere it
    /// is set up. What pointed at a copy left out points at the one kept.
    pub(crate) fn choose(&mut self, t: &Twins, keep: Option<&str>) {
        self.duplicates
            .retain(|c| !c.accounts.iter().any(|a| t.has(a)));
        self.duplicates.push(Choice {
            accounts: t.accounts.iter().map(|(a, _)| a.clone()).collect(),
            keep: keep.unwrap_or_default().to_string(),
        });
        let Some(keep) = keep else {
            return;
        };
        for (copies, stays) in t.kept(keep) {
            let copy = |uid: &str| copies.of.iter().any(|(_, u)| u == uid);
            let alias = copies.of.iter().find_map(|(_, u)| self.aliases.get(u)).cloned();
            if let Some(alias) = alias {
                self.aliases.entry(stays.to_string()).or_insert(alias);
            }
            if copies.tasks {
                if copy(&self.task_list) {
                    self.task_list = stays.to_string();
                }
                continue;
            }
            if copy(&self.default_calendar) {
                self.default_calendar = stays.to_string();
            }
            for d in self.dropped.iter_mut().filter(|d| copy(&d.calendar)) {
                d.calendar = stays.to_string();
            }
        }
    }

    /// [`choose`](Self::choose) one, keeping in view every calendar that
    /// was: unchecking one copy of each by hand was the way around this,
    /// and the copy kept may be the one unchecked.
    pub(crate) fn choose_one(&mut self, t: &Twins, keep: &str) {
        self.choose(t, Some(keep));
        for (copies, stays) in t.kept(keep) {
            let hidden = if copies.tasks {
                &mut self.hidden_tasks
            } else {
                &mut self.hidden
            };
            if copies.of.iter().any(|(_, uid)| !hidden.contains(uid)) {
                hidden.retain(|h| h != stays);
            }
        }
    }

    /// Ask about `account` again: it was switched back on.
    pub(crate) fn forget_choice(&mut self, account: &str) {
        self.duplicates
            .retain(|c| !c.accounts.iter().any(|a| a == account));
    }
}

/// A source as its copies are told by.
struct Listed {
    account: String,
    uid: String,
    /// The names it signs in with, lowercase.
    users: Vec<String>,
}

/// The accounts of `registry`, sources by UID, set up in more than one
/// place with calendars switched on in each.
pub(crate) fn find(registry: &HashMap<String, String>) -> Vec<Twins> {
    let mut by_key: HashMap<(String, bool), Vec<Listed>> = HashMap::new();
    for (uid, data) in registry {
        let Some(kf) = keyfile(data) else {
            continue;
        };
        if kf.boolean("Data Source", "Enabled").ok() == Some(false) {
            continue;
        }
        let sections: Vec<bool> = [("Calendar", false), ("Task List", true)]
            .iter()
            .filter(|(s, _)| kf.has_group(s))
            .map(|(_, tasks)| *tasks)
            .collect();
        if sections.is_empty() {
            continue;
        }
        let (Some(key), Some(account)) = (server_key(data), super::eds::collection(data, registry))
        else {
            continue;
        };
        if !account.enabled {
            continue;
        }
        let users: Vec<String> = [
            account.identity,
            keyfile_value(data, "Authentication", "User"),
        ]
        .into_iter()
        .flatten()
        .map(|u| u.to_lowercase())
        .collect();
        for tasks in sections {
            by_key.entry((key.clone(), tasks)).or_default().push(Listed {
                account: account.uid.clone(),
                uid: uid.clone(),
                users: users.clone(),
            });
        }
    }
    // Sets of copies, then the accounts they tie together.
    let mut keys: Vec<_> = by_key.into_iter().collect();
    keys.sort_by(|a, b| a.0.cmp(&b.0));
    let mut found: Vec<(BTreeSet<String>, Vec<Copies>)> = Vec::new();
    for ((_, tasks), mut listed) in keys {
        listed.sort_by(|a, b| (&a.account, &a.uid).cmp(&(&b.account, &b.uid)));
        while !listed.is_empty() {
            let first = listed.remove(0);
            let (same, rest): (Vec<_>, Vec<_>) = listed
                .into_iter()
                .partition(|l| l.account != first.account && same_user(&l.users, &first.users));
            listed = rest;
            if same.is_empty() {
                continue;
            }
            let of: Vec<(String, String)> = std::iter::once(first)
                .chain(same)
                .map(|l| (l.account, l.uid))
                .collect();
            let mut accounts: BTreeSet<String> = of.iter().map(|(a, _)| a.clone()).collect();
            let mut copies = vec![Copies { tasks, of }];
            let (tied, apart): (Vec<_>, Vec<_>) =
                found.into_iter().partition(|(a, _)| !a.is_disjoint(&accounts));
            found = apart;
            for (a, c) in tied {
                accounts.extend(a);
                copies.extend(c);
            }
            found.push((accounts, copies));
        }
    }
    let mut out: Vec<Twins> = found
        .into_iter()
        .map(|(accounts, copies)| {
            let mut accounts: Vec<(String, Place)> = accounts
                .into_iter()
                .map(|a| {
                    let place = registry.get(&a).map_or(Place::Evolution, |d| place(d));
                    (a, place)
                })
                .collect();
            accounts.sort_by(|a, b| (a.1, &a.0).cmp(&(b.1, &b.0)));
            let name = accounts
                .iter()
                .filter_map(|(a, _)| registry.get(a))
                .find_map(|d| {
                    keyfile_value(d, "Collection", "Identity")
                        .or_else(|| keyfile_value(d, "Authentication", "User"))
                        .or_else(|| keyfile_value(d, "Data Source", "DisplayName"))
                })
                .unwrap_or_default();
            Twins {
                name,
                accounts,
                copies,
            }
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Where the collection `data` was set up. One of Hylki's own keeps
/// calendars and no address books (see `contacts::carddav`).
fn place(data: &str) -> Place {
    let Some(kf) = keyfile(data) else {
        return Place::Evolution;
    };
    if kf.has_group("GNOME Online Accounts") {
        Place::Online
    } else if keyfile_value(data, "Collection", "BackendName").as_deref() != Some("webdav") {
        Place::Evolution
    } else if kf.boolean("Collection", "ContactsEnabled").ok() == Some(false) {
        Place::Hylki
    } else {
        Place::Contacts
    }
}

/// Whether two sources sign in as the same person. Two people can both have
/// a calendar one of them shares, each with rights of their own, and that is
/// not one account set up twice. iCloud and Nextcloud take a user name for
/// the address it stands for.
fn same_user(a: &[String], b: &[String]) -> bool {
    a.iter().any(|a| {
        b.iter().any(|b| {
            let short = |name: &str, address: &str| {
                !name.contains('@') && address.split_once('@').is_some_and(|(l, _)| l == name)
            };
            a == b || short(a, b) || short(b, a)
        })
    })
}

/// What tells a server's calendar from every other: its place there. None
/// for one on this computer.
fn server_key(data: &str) -> Option<String> {
    for group in ["Microsoft365 Folder", "Exchange Web Services Folder"] {
        if let Some(id) = keyfile_value(data, group, "Id") {
            return Some(format!("{group}:{id}"));
        }
    }
    let Some(path) = keyfile_value(data, "WebDAV Backend", "ResourcePath") else {
        // Google Tasks: `gtasks::` and the list's ID.
        return keyfile_value(data, "Resource", "Identity");
    };
    let host = keyfile_value(data, "Authentication", "Host")?.to_lowercase();
    let path = glib::Uri::unescape_string(&path, None::<&str>).map_or(path, |p| p.to_string());
    let path = path.trim_end_matches('/');
    let of = |domain: &str| host == domain || host.ends_with(&format!(".{domain}"));
    if of("google.com") || of("googleusercontent.com") {
        // Google has had two CalDAV addresses; the calendar's ID, an
        // address, is in both.
        if let Some(id) = path.split('/').find(|s| s.contains('@')) {
            return Some(format!("google:{}", id.to_lowercase()));
        }
    }
    // Any of iCloud's servers answers for a calendar.
    let host = if of("icloud.com") { "icloud.com" } else { host.as_str() };
    Some(format!("{host}{path}"))
}

#[cfg(test)]
mod tests;
