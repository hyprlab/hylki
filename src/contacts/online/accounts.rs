//! The accounts whose address books Hylki keeps in step itself: those of
//! GNOME Online Accounts while there is no Evolution Data Server to do it,
//! and the CardDAV accounts set up in Hylki without one (`carddav.toml`).

use serde::{Deserialize, Serialize};
use url::Url;

use super::http::{Failure, SignIn};
use crate::i18n::i18n;
use crate::services::goa;

/// The protocol an account's address books are read over, and whose they
/// are, by the names Evolution's own accounts go by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Service {
    Google,
    Microsoft365,
    WebDav,
}

impl Service {
    pub(super) fn backend(self) -> &'static str {
        match self {
            Service::Google => "google",
            Service::Microsoft365 => "microsoft365",
            Service::WebDav => "webdav",
        }
    }
}

/// An account with address books.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Account {
    /// What Settings and the switches know it by.
    pub(super) uid: String,
    /// Its ID in GNOME Online Accounts; empty for one set up in Hylki.
    #[serde(default)]
    pub(super) goa_id: String,
    pub(super) service: Service,
    /// The name it goes by.
    pub(super) name: String,
    pub(super) user: String,
    /// The server to look for the address books at.
    #[serde(default)]
    pub(super) url: String,
    /// The server's certificate is taken as it is.
    #[serde(default)]
    pub(super) any_certificate: bool,
    pub(super) enabled: bool,
}

/// `carddav.toml`: the accounts set up in Hylki.
#[derive(Debug, Default, Serialize, Deserialize)]
struct File {
    /// The Evolution accounts taken over, so that one removed here is not
    /// taken over again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    imported: Vec<String>,
    #[serde(default, rename = "account")]
    accounts: Vec<OwnAccount>,
}

/// An account set up in Hylki. Its password is in the keyring.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct OwnAccount {
    pub(super) uid: String,
    pub(super) name: String,
    pub(super) url: String,
    pub(super) user: String,
    #[serde(default = "yes")]
    pub(super) enabled: bool,
}

fn yes() -> bool {
    true
}

impl OwnAccount {
    fn account(self) -> Account {
        Account {
            uid: self.uid,
            goa_id: String::new(),
            service: Service::WebDav,
            name: self.name,
            user: self.user,
            url: self.url,
            any_certificate: false,
            enabled: self.enabled,
        }
    }
}

fn read() -> Result<File, String> {
    let path = crate::config::config_file("carddav.toml").ok_or("no configuration folder")?;
    match std::fs::read_to_string(&path) {
        // Never taken for empty when it does not parse: the next save would
        // write the accounts away.
        Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(File::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn write(file: &File) -> Result<(), String> {
    let path = crate::config::config_file("carddav.toml").ok_or("no configuration folder")?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = toml::to_string_pretty(file).map_err(|e| e.to_string())?;
    crate::config::write_private_file(&path, &text).map_err(|e| e.to_string())
}

/// The accounts set up in Hylki.
pub(super) fn own() -> Vec<Account> {
    match read() {
        Ok(file) => file.accounts.into_iter().map(OwnAccount::account).collect(),
        Err(e) => {
            tracing::warn!("contacts: cannot read the CardDAV accounts: {e}");
            Vec::new()
        }
    }
}

pub(super) fn save_own(account: OwnAccount) -> Result<(), String> {
    let mut file = read()?;
    match file.accounts.iter_mut().find(|a| a.uid == account.uid) {
        Some(a) => *a = account,
        None => file.accounts.push(account),
    }
    write(&file)
}

pub(super) fn remove_own(uid: &str) -> Result<(), String> {
    let mut file = read()?;
    file.accounts.retain(|a| a.uid != uid);
    write(&file)
}

/// Take over the CardDAV accounts Evolution Data Server kept before it was
/// removed: its files stay behind, and so do its passwords. Each is taken
/// over once.
pub(super) fn import_from_eds() {
    let Some(dir) = crate::contacts::read::config_dir().map(|d| d.join("sources")) else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    let mut file = match read() {
        Ok(f) => f,
        Err(_) => return,
    };
    let had = file.imported.len();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "source") {
            continue;
        }
        let Some(uid) = path.file_stem().map(|s| s.to_string_lossy().to_string()) else {
            continue;
        };
        if file.imported.contains(&uid) || file.accounts.iter().any(|a| a.uid == uid) {
            continue;
        }
        let account = std::fs::read_to_string(&path)
            .ok()
            .and_then(|data| crate::contacts::carddav::from_key_file(&uid, &data));
        if let Some(a) = account.filter(|a| a.contacts) {
            file.imported.push(uid.clone());
            file.accounts.push(OwnAccount {
                uid,
                name: a.title(),
                url: a.url,
                user: a.user,
                enabled: a.enabled,
            });
        }
    }
    if file.imported.len() > had {
        match write(&file) {
            Ok(()) => tracing::info!(
                "took over {} CardDAV accounts from Evolution",
                file.imported.len() - had
            ),
            Err(e) => tracing::warn!("contacts: cannot keep the CardDAV accounts: {e}"),
        }
    }
}

/// The GNOME Online Accounts with address books. An error means they are
/// not known, not that there are none.
pub(super) fn online() -> Result<Vec<Account>, String> {
    let mut out: Vec<Account> = goa::books_accounts()?.iter().filter_map(from_goa).collect();
    out.sort_by(|a, b| a.uid.cmp(&b.uid));
    Ok(out)
}

/// The UID of an online account's collection.
fn goa_uid(goa_id: &str) -> String {
    format!("hylki-goa-{goa_id}")
}

fn from_goa(a: &goa::GoaBooksAccount) -> Option<Account> {
    let service = match a.provider_type.as_str() {
        "google" => Service::Google,
        "ms_graph" => Service::Microsoft365,
        _ => Service::WebDav,
    };
    // The address carries the user name, for the ones that sign in with a
    // password.
    let parsed = Url::parse(&a.uri).ok();
    let user = parsed
        .as_ref()
        .map(|u| crate::encoding::percent::decode(u.username(), false))
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| a.user.clone());
    let url = parsed
        .map(|mut u| {
            let _ = u.set_username("");
            let _ = u.set_password(None);
            u.to_string()
        })
        .unwrap_or_default();
    if url.is_empty() && service != Service::Microsoft365 && !a.disabled {
        return None;
    }
    Some(Account {
        uid: goa_uid(&a.id),
        goa_id: a.id.clone(),
        service,
        name: a.identity.clone(),
        user,
        url,
        any_certificate: a.any_certificate,
        enabled: !a.disabled,
    })
}

/// The keyring key of an own account's password.
fn keyring_key(uid: &str) -> String {
    format!("carddav:{uid}")
}

pub(super) fn store_password(uid: &str, password: &str) -> Result<(), String> {
    if password.is_empty() {
        return Err(i18n("Enter the password to sign in."));
    }
    crate::config::store_cloud_password(&keyring_key(uid), password).map_err(|e| e.to_string())
}

pub(super) fn delete_password(uid: &str) {
    crate::config::delete_cloud_password(&keyring_key(uid));
}

/// The password of an own account, or the one Evolution kept for one taken
/// over from it. An error is a keyring that did not answer.
pub(super) fn password(uid: &str) -> Result<Option<String>, String> {
    let kept = crate::config::read_cloud_password(&keyring_key(uid))?.filter(|p| !p.is_empty());
    Ok(kept.or_else(|| crate::config::load_eds_password(uid)))
}

/// What an account signs in with. Blocking: it asks GNOME Online Accounts
/// or the keyring.
pub(super) fn sign_in(account: &Account) -> Result<SignIn, Failure> {
    let password = if account.goa_id.is_empty() {
        password(&account.uid)
            .map_err(|_| Failure::Offline(i18n("The system keyring did not answer.")))?
            .ok_or_else(Failure::no_password)?
    } else if account.service == Service::WebDav {
        goa::account_password(&account.goa_id).ok_or_else(online_sign_in)?
    } else {
        return goa::oauth_token(&account.goa_id)
            .map(SignIn::Token)
            .ok_or_else(online_sign_in);
    };
    Ok(SignIn::Password {
        user: account.user.clone(),
        password,
    })
}

/// GNOME Online Accounts gave no sign-in: it is offline, or wants the user
/// to sign in again, which its own page says.
fn online_sign_in() -> Failure {
    Failure::SignIn(i18n(
        "GNOME Online Accounts could not sign in. Check the account in GNOME Settings.",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn goa_account(provider: &str, uri: &str) -> goa::GoaBooksAccount {
        goa::GoaBooksAccount {
            id: "account_1".into(),
            provider_type: provider.into(),
            identity: "ann@cloud.example.org".into(),
            user: "ann".into(),
            uri: uri.into(),
            any_certificate: false,
            disabled: false,
        }
    }

    #[test]
    fn an_online_account_says_where_its_books_are_and_who_signs_in() {
        let a = from_goa(&goa_account(
            "owncloud",
            "http://ann%40x.org@cloud.example.org:80/remote.php/dav/",
        ))
        .unwrap();
        assert_eq!(a.user, "ann@x.org");
        assert_eq!(a.url, "http://cloud.example.org/remote.php/dav/");
        assert_eq!(a.uid, "hylki-goa-account_1");
        let m = from_goa(&goa_account("ms_graph", "")).unwrap();
        assert_eq!((m.service, m.user.as_str()), (Service::Microsoft365, "ann"));
        // One with no server has no address books.
        assert!(from_goa(&goa_account("webdav", "")).is_none());
        let off = goa::GoaBooksAccount {
            disabled: true,
            ..goa_account("webdav", "")
        };
        assert!(!from_goa(&off).unwrap().enabled);
    }

    #[test]
    fn carddav_toml_format() {
        let file = File {
            imported: Vec::new(),
            accounts: vec![OwnAccount {
                uid: "hylki-1".into(),
                name: "Work".into(),
                url: "https://dav.example.org".into(),
                user: "ann".into(),
                enabled: true,
            }],
        };
        let text = toml::to_string_pretty(&file).unwrap();
        assert_eq!(
            text,
            "[[account]]\nuid = \"hylki-1\"\nname = \"Work\"\n\
             url = \"https://dav.example.org\"\nuser = \"ann\"\nenabled = true\n"
        );
        let back: File = toml::from_str(&text).unwrap();
        assert_eq!(back.accounts[0].name, "Work");
        assert!(toml::from_str::<File>("").unwrap().accounts.is_empty());
    }
}
