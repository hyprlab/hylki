//! What the accounts calendars come from are called (#878), wherever
//! calendars are listed or picked: a name given to the account, else what
//! it signs in with, told apart from another account that signs in with
//! the same.

use std::collections::{HashMap, HashSet};

use super::eds::{collection, provider};
use super::AccountNames;
use crate::contacts::carddav::parse_url;
use crate::desktop::platform::{keyfile, keyfile_value};

/// An account whose calendars are in use, as its name is made from.
struct Account {
    uid: String,
    /// What it signs in with.
    identity: Option<String>,
    /// Its name in EDS.
    display: Option<String>,
    /// Set up in GNOME Online Accounts, which names it by itself.
    online: bool,
    /// Who serves it ("iCloud", "Google"), where that is known.
    provider: Option<String>,
    host: String,
    url: String,
}

impl Account {
    fn read(uid: &str, data: &str) -> Option<Account> {
        let kf = keyfile(data).filter(|kf| kf.has_group("Collection"))?;
        let on = |group: &str, key: &str| kf.boolean(group, key).ok() != Some(false);
        if !on("Data Source", "Enabled") || !on("Collection", "CalendarEnabled") {
            return None;
        }
        let filled = |group: &str, key: &str| {
            keyfile_value(data, group, key)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        let url = filled("Collection", "CalendarUrl")
            .or_else(|| filled("GNOME Online Accounts", "CalendarUrl"))
            .unwrap_or_default();
        let host = parse_url(&url)
            .map(|u| u.host)
            .ok()
            .or_else(|| filled("Authentication", "Host"))
            .unwrap_or_default()
            .to_lowercase();
        Some(Account {
            uid: uid.to_string(),
            identity: filled("Collection", "Identity").or_else(|| filled("Authentication", "User")),
            display: filled("Data Source", "DisplayName"),
            online: kf.has_group("GNOME Online Accounts"),
            provider: provider(data),
            host,
            url,
        })
    }

    fn signs_in_as(&self) -> Option<String> {
        self.identity.as_ref().map(|i| i.to_lowercase())
    }

    /// The name the user gave the account where it was set up: not the one
    /// made up for an account without, from its user name and server.
    fn given(&self) -> Option<&String> {
        let name = self.display.as_ref().filter(|_| !self.online)?;
        let made_up = match &self.identity {
            None => name.eq_ignore_ascii_case(&self.host),
            Some(user) => {
                name.eq_ignore_ascii_case(user)
                    || name.to_lowercase() == format!("{}@{}", user.to_lowercase(), self.host)
            }
        };
        (!made_up).then_some(name)
    }

    /// The user name with what sets it apart from the `others` that sign in
    /// with it too: the server, or its whole address where they share that.
    fn told_apart(&self, user: &str, others: &[&Account]) -> String {
        let differs = |of: fn(&Account) -> &str| {
            !of(self).is_empty() && others.iter().all(|o| of(o) != of(self))
        };
        if differs(|a| &a.host) {
            format!("{user} ({})", self.host)
        } else if differs(|a| &a.url) {
            format!("{user} ({})", self.url)
        } else {
            user.to_string()
        }
    }
}

/// The name of every account with calendars switched on, by its source's
/// UID. One whose calendars are all in `dropped`, as the second copies of
/// an account set up twice (#845), is no reason to tell another apart.
pub(crate) fn accounts(
    registry: &HashMap<String, String>,
    names: &AccountNames,
    dropped: &HashSet<(String, bool)>,
) -> HashMap<String, String> {
    let mut listed: HashSet<String> = HashSet::new();
    let mut left_out: HashSet<String> = HashSet::new();
    for (uid, data) in registry {
        let Some(kf) = keyfile(data) else {
            continue;
        };
        for (section, tasks) in [("Calendar", false), ("Task List", true)] {
            if !kf.has_group(section) {
                continue;
            }
            if let Some(c) = collection(data, registry) {
                if dropped.contains(&(uid.clone(), tasks)) {
                    left_out.insert(c.uid);
                } else {
                    listed.insert(c.uid);
                }
            }
        }
    }
    let all: Vec<Account> = registry
        .iter()
        .filter_map(|(uid, data)| Account::read(uid, data))
        .collect();
    let in_use = |a: &Account| listed.contains(&a.uid) || !left_out.contains(&a.uid);
    all.iter()
        .map(|a| {
            let user = a.signs_in_as();
            let others: Vec<&Account> = all
                .iter()
                .filter(|o| o.uid != a.uid && in_use(o))
                .filter(|o| user.is_some() && o.signs_in_as() == user)
                .collect();
            (a.uid.clone(), name(a, &others, names))
        })
        .collect()
}

/// The name given in Settings → Contacts, else where the account was set
/// up, else the nickname of the mail account with its address. An address
/// several accounts sign in with (`others`) can't say which mail account is
/// meant: the provider's name stands in for it, or the server's.
fn name(a: &Account, others: &[&Account], names: &AccountNames) -> String {
    if let Some(given) = names.given.get(&a.uid).or_else(|| a.given()) {
        return given.clone();
    }
    let Some(user) = &a.identity else {
        return a.display.clone().unwrap_or_else(|| a.uid.clone());
    };
    // One account set up in two places (#845) is one.
    let same = |o: &&Account| a.provider.is_some() && o.provider == a.provider;
    if others.iter().all(same) {
        let nickname = names.nicknames.get(&user.to_lowercase());
        return nickname.unwrap_or(user).clone();
    }
    match &a.provider {
        Some(p) => p.clone(),
        None => a.told_apart(user, others),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A CalDAV account as Settings → Calendars writes it.
    fn dav(name: &str, user: &str, host: &str, path: &str) -> String {
        format!(
            "[Data Source]\nDisplayName={name}\nEnabled=true\n\n\
             [Collection]\nBackendName=webdav\nIdentity={user}\nContactsEnabled=false\n\
             CalendarUrl=http://{host}:1080{path}\n\n[Authentication]\nHost={host}\nUser={user}\n"
        )
    }

    fn named(sources: &[(&str, String)], names: &AccountNames) -> HashMap<String, String> {
        let registry = sources.iter().map(|(u, d)| (u.to_string(), d.clone())).collect();
        accounts(&registry, names, &HashSet::new())
    }

    #[test]
    fn a_name_given_to_the_account_comes_first() {
        let sources = [
            ("a", dav("Work", "alice", "dav.example", "/a/")),
            ("b", dav("alice@dav.example", "alice", "dav.example", "/b/")),
        ];
        let mut names = AccountNames::default();
        names.nicknames.insert("alice".into(), "Mail".into());
        let found = named(&sources, &names);
        assert_eq!(found["a"], "Work");
        // The name made up for an account without one is not a name.
        assert_eq!(found["b"], "alice (http://dav.example:1080/b/)");
        names.given.insert("a".into(), "Office".into());
        assert_eq!(named(&sources, &names)["a"], "Office");
    }

    #[test]
    fn a_user_name_of_one_account_stands_alone() {
        let sources = [
            ("a", dav("alice@one.example", "alice", "one.example", "/")),
            ("b", dav("bob@one.example", "bob", "one.example", "/")),
        ];
        let found = named(&sources, &AccountNames::default());
        assert_eq!((found["a"].as_str(), found["b"].as_str()), ("alice", "bob"));
    }

    #[test]
    fn a_shared_user_name_is_told_apart_by_server_then_address() {
        let auto = |host: &str, path: &str| dav(&format!("alice@{host}"), "alice", host, path);
        let sources = [
            ("a", auto("localhost", "/users/one/")),
            ("b", auto("localhost", "/users/two/")),
            ("c", auto("cloud.example", "/")),
        ];
        let found = named(&sources, &AccountNames::default());
        assert_eq!(found["a"], "alice (http://localhost:1080/users/one/)");
        assert_eq!(found["b"], "alice (http://localhost:1080/users/two/)");
        assert_eq!(found["c"], "alice (cloud.example)");
    }

    #[test]
    fn a_copy_left_out_tells_nothing_apart() {
        let cal = |parent: &str| {
            format!("[Data Source]\nDisplayName=Calendar\nParent={parent}\n[Calendar]\nBackendName=caldav\n")
        };
        let registry: HashMap<String, String> = [
            ("a", dav("alice@h.example", "alice", "h.example", "/one/")),
            ("b", dav("alice@h.example", "alice", "h.example", "/two/")),
            ("a-cal", cal("a")),
            ("b-cal", cal("b")),
        ]
        .into_iter()
        .map(|(u, d)| (u.to_string(), d))
        .collect();
        let dropped = HashSet::from([("b-cal".to_string(), false)]);
        let found = accounts(&registry, &AccountNames::default(), &dropped);
        assert_eq!(found["a"], "alice");
    }
}
