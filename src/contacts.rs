//! The address books: those GNOME Contacts has too, kept by Evolution Data
//! Server (EDS), and those on a server that Hylki syncs itself where there
//! is no EDS ([`online`]).
//!
//! Reading is done straight from the books' SQLite files, EDS's own and
//! Hylki's alike. Writing to an EDS book goes through its D-Bus API, so EDS
//! tracks the changes and syncs them back to CardDAV servers.
//!
//! It is also the parent of the other places contacts come from: Hylki's own
//! address book, LDAP directories, CardDAV accounts, the Microsoft 365
//! directory, and the list of sources the settings show.

use std::collections::HashSet;
use std::sync::Arc;

use crate::i18n::ni18n_f;

mod add;
mod book;
mod categories;
mod csv_import;
mod demo;
mod details;
mod duck;
mod edit;
mod eds_write;
mod names;
pub(crate) mod online;
mod photos;
mod presence;
mod read;
mod registry;
mod sent_names;
mod vcard;

pub(crate) mod carddav;
pub(crate) mod contact_sources;
pub(crate) mod directory;
pub(crate) mod from_mail;
pub(crate) mod graph_directory;
pub(crate) mod import;
pub(crate) mod local;
pub(crate) mod thunderbird;

pub(crate) use add::*;
pub(crate) use demo::*;
pub(crate) use details::*;
pub(crate) use duck::{duck_original, shown_addr, shown_duck};
pub(crate) use edit::*;
pub(crate) use eds_write::*;
pub(crate) use names::*;
pub(crate) use photos::*;
pub(crate) use presence::{eds_installed, eds_present};
pub(crate) use read::*;
pub(crate) use registry::*;
pub(crate) use sent_names::{load_sent_names, note_sent_names, recipient_name};
pub(crate) use vcard::*;

#[cfg(test)]
mod group_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod vcard_tests;

/// A name + email pair from the address book.
#[derive(Debug, Clone)]
pub(crate) struct Contact {
    pub(crate) name: String,
    pub(crate) email: String,
}

/// A recipient autocomplete suggestion (from Contacts or mail history).
/// `Default` is a person from mail history seen no times.
#[derive(Debug, Clone, Default)]
pub(crate) struct Suggestion {
    pub(crate) name: String,
    pub(crate) email: String,
    /// True when this came from the address book.
    pub(crate) from_contacts: bool,
    /// Found in an LDAP or organisation directory: marked as such even when
    /// mail history knows the address too (#307).
    pub(crate) from_directory: bool,
    /// How often this address appears in mail history (0 for contacts-only).
    pub(crate) score: u32,
    /// How many messages the user sent to it: someone written to comes
    /// before someone the typing merely matches.
    pub(crate) sent: u32,
    /// One of the user's own account addresses: offered, since people do
    /// mail themselves, but ranked after everyone else so it does not sit
    /// on top of every list (it is on nearly every message received).
    pub(crate) own: bool,
    /// Set for a contact group: picking it puts in its members, and `email`
    /// is empty.
    pub(crate) group: Option<Arc<SuggestedGroup>>,
}

/// "3 people", and "in Bcc" for a group whose people go there.
pub(crate) fn group_reach(people: usize, hide_addresses: bool) -> String {
    let n = people as u32;
    let count = n.to_string();
    if hide_addresses {
        ni18n_f(
            "{n} person, in Bcc",
            "{n} people, in Bcc",
            n,
            &[("n", &count)],
        )
    } else {
        ni18n_f("{n} person", "{n} people", n, &[("n", &count)])
    }
}

/// What a group suggestion stands for.
#[derive(Debug, Clone)]
pub(crate) struct SuggestedGroup {
    pub(crate) members: Vec<Contact>,
    /// The members go in Bcc whichever field the group was picked in.
    pub(crate) hide_addresses: bool,
}

impl Suggestion {
    /// "Name <email>" for inserting into a recipient field (email alone if no name).
    pub(crate) fn display(&self) -> String {
        crate::worker::format_recipient(&self.name, &self.email)
    }

    /// Whether the suggestion matches a typed fragment (name or email).
    pub(crate) fn matches(&self, q: &str) -> bool {
        let q = q.to_lowercase();
        self.email.to_lowercase().contains(&q) || self.name.to_lowercase().contains(&q)
    }
}

/// Order the suggestions matching `typed` best first: those the user has
/// written to, then one whose address or a word of whose name starts with
/// it, then the most written to, then the most seen, then by name. The
/// user's own addresses come after everyone else's.
pub(crate) fn rank(matches: &mut [Suggestion], typed: &str) {
    let q = typed.to_lowercase();
    matches.sort_by_cached_key(|s| {
        let name = s.name.to_lowercase();
        let starts = s.email.to_lowercase().starts_with(&q)
            || name.starts_with(&q)
            || name
                .split(|c: char| !c.is_alphanumeric())
                .any(|word| !word.is_empty() && word.starts_with(&q));
        (
            s.own,
            s.sent == 0,
            !starts,
            std::cmp::Reverse(s.sent),
            std::cmp::Reverse(s.score),
            name,
        )
    });
}

/// The matches for `typed` a recipient field offers, best first: those the
/// address book and mail history hold (`known`, already matched), marked
/// where a directory has them too, then the directories' own (#307). A
/// directory matched on attributes the entry may not show (a surname under
/// a display name), so its answers are not matched again.
pub(crate) fn merge_found(
    mut known: Vec<Suggestion>,
    directory: &[Suggestion],
    typed: &str,
) -> Vec<Suggestion> {
    let in_directory: HashSet<String> = directory.iter().map(|s| s.email.to_lowercase()).collect();
    for s in &mut known {
        s.from_directory |= in_directory.contains(&s.email.to_lowercase());
    }
    let have: HashSet<String> = known.iter().map(|s| s.email.to_lowercase()).collect();
    let mut seen = HashSet::new();
    known.extend(
        directory
            .iter()
            .filter(|s| {
                !have.contains(&s.email.to_lowercase()) && seen.insert(s.email.to_lowercase())
            })
            .cloned(),
    );
    rank(&mut known, typed);
    known
}

/// Ask the directories for `typed`: the Microsoft 365 ones of `graph`, and
/// the LDAP ones too unless `ldap` is off, all at once, so the slowest
/// decides how long it takes rather than all of them in turn. Blocking:
/// call it off the main thread.
pub(crate) fn search_directories(
    typed: &str,
    graph: &[crate::config::AccountConfig],
    ldap: bool,
) -> (Vec<Suggestion>, Vec<directory::DirectoryFailure>) {
    std::thread::scope(|scope| {
        let org =
            (!graph.is_empty()).then(|| scope.spawn(|| graph_directory::search(typed, graph)));
        let (mut matches, failed) = if ldap {
            directory::search(typed)
        } else {
            Default::default()
        };
        if let Some(found) = org.and_then(|h| h.join().ok()) {
            matches.extend(found);
        }
        (matches, failed)
    })
}

/// Everyone `typed` finds, the way the composer's address completion finds
/// them: the address book, mail history and `own`, the user's addresses,
/// then, with `directories`, every directory, ranked as the completion ranks
/// them. Blocking: call it off the main thread.
pub(crate) fn lookup(
    typed: &str,
    own: &[(String, String)],
    directories: bool,
) -> (Vec<Suggestion>, Vec<directory::DirectoryFailure>) {
    let typed = typed.trim();
    let known: Vec<Suggestion> = suggestions(own)
        .into_iter()
        .filter(|s| s.matches(typed))
        .collect();
    let (directory, failed) = if directories && typed.chars().count() >= directory::MIN_QUERY {
        search_directories(typed, &graph_directory::accounts(), true)
    } else {
        Default::default()
    };
    (merge_found(known, &directory, typed), failed)
}

/// Combined, de-duplicated recipient suggestions from Contacts and mail history
/// (addresses sent to / received from). History frequency becomes each
/// suggestion's `score`, and the messages sent to it from one of `own` its
/// `sent`, so the people written to most rank ahead. The user's `own`
/// (name, email) addresses are in the list too, flagged and with no score,
/// so they come last.
pub(crate) fn suggestions(own: &[(String, String)]) -> Vec<Suggestion> {
    let own_keys: HashSet<String> = own.iter().map(|(_, e)| e.to_lowercase()).collect();
    let mut map: std::collections::HashMap<String, Suggestion> = std::collections::HashMap::new();

    // The registry is asked once for both reads: this runs as a composer opens.
    let (active, formats) = registry_books_and_formats();
    for c in read_contacts_in(&active, false).0 {
        let key = c.email.to_lowercase();
        if own_keys.contains(&key) {
            continue;
        }
        map.entry(key).or_insert(Suggestion {
            name: c.name,
            email: c.email,
            from_contacts: true,
            ..Default::default()
        });
    }

    if let Ok(cache) = crate::cache::Cache::open() {
        for seen in cache.address_history(&own_keys) {
            if own_keys.contains(&seen.email) {
                continue;
            }
            map.entry(seen.email.clone())
                .and_modify(|s| {
                    s.score = s.score.max(seen.seen);
                    s.sent = s.sent.max(seen.sent);
                })
                .or_insert(Suggestion {
                    name: seen.name,
                    email: seen.email,
                    score: seen.seen,
                    sent: seen.sent,
                    ..Default::default()
                });
        }
    }

    for (name, email) in own {
        let key = email.to_lowercase();
        if key.is_empty() || !key.contains('@') {
            continue;
        }
        map.entry(key).or_insert(Suggestion {
            name: if name.trim().is_empty() {
                email.clone()
            } else {
                name.clone()
            },
            email: email.clone(),
            own: true,
            ..Default::default()
        });
    }

    let mut out: Vec<Suggestion> = map.into_values().collect();
    out.extend(group_suggestions(read_groups_in(&active, &formats)));
    // Default order: most written to, then most seen, then name (the field
    // filter re-ranks live).
    out.sort_by(|a, b| {
        b.sent
            .cmp(&a.sent)
            .then(b.score.cmp(&a.score))
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

/// The groups that have someone to send to, as suggestions; the same group
/// in two books is offered once.
fn group_suggestions(groups: Vec<ContactDetails>) -> Vec<Suggestion> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for g in groups {
        let members: Vec<Contact> = g
            .reachable()
            .map(|m| Contact {
                name: m.name.clone(),
                email: m.email.clone(),
            })
            .collect();
        let mut key: Vec<String> = members.iter().map(|m| m.email.to_lowercase()).collect();
        key.sort();
        key.push(g.name.to_lowercase());
        if members.is_empty() || !seen.insert(key) {
            continue;
        }
        out.push(Suggestion {
            name: g.name,
            email: String::new(),
            from_contacts: true,
            group: Some(Arc::new(SuggestedGroup {
                members,
                hide_addresses: g.hide_addresses,
            })),
            ..Default::default()
        });
    }
    out
}
