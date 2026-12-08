//! Where keys gpg cannot hold are kept, and which of them the user checked.
//!
//! The store is an OpenPGP certificate directory (draft-nwjw-openpgp-cert-d),
//! the format `sq` and `gpg-sq` keep certificates in. The user's is theirs
//! too: `$PGP_CERT_D`, else `~/.local/share/pgp.cert.d`, or beside a gpg
//! home that is not the default one (`$GNUPGHOME/pubring.cert.d`), where
//! `gpg-sq` keeps its own. Hylki's keyring of found keys and a test's
//! throwaway keyring have theirs beside them in the same way.
//!
//! A certificate directory has no notion of a key being checked, and gpg's
//! is a local signature that gpg cannot make on these keys, so Hylki keeps
//! the user ids the user checked per key in a file of its own.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex};

use openpgp_cert_d::{CertD, MergeResult, Tag};
use sequoia_openpgp as openpgp;

use openpgp::cert::prelude::*;
use openpgp::parse::Parse;
use openpgp::policy::StandardPolicy;
use openpgp::serialize::SerializeInto;
use openpgp::types::RevocationStatus;
use openpgp::KeyHandle;

use super::{gpg_cannot_hold, hex, keystore};
use crate::mail::pgp::keys::{KeyInfo, KeyValidity};
use crate::mail::pgp::Gpg;

/// The certificates last read from each store, by directory, kept until the
/// store's tag (a summary of its files' times) changes: the reader asks for
/// a signer's key with every signed message it opens.
type Cached = HashMap<PathBuf, (Tag, Arc<Vec<Cert>>)>;
static CACHE: LazyLock<Mutex<Cached>> = LazyLock::new(|| Mutex::new(HashMap::new()));

pub(crate) struct Store {
    dir: PathBuf,
    certd: CertD,
    /// The user ids the user checked, per key.
    checked_file: PathBuf,
    /// The keyring the store goes with, whose Sequoia key store says which
    /// keys are the user's own.
    gpg: Gpg,
}

/// One key the user checked: the user ids it carried then. One added later
/// is not checked until the user checks the key again, as with gpg.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct CheckedKey {
    fingerprint: String,
    #[serde(default)]
    user_ids: Vec<String>,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct Checked {
    #[serde(default, rename = "key")]
    keys: Vec<CheckedKey>,
}

impl Store {
    /// The store that goes with a gpg keyring: beside an alternative home
    /// (a test's, Hylki's own of found keys, `HYLKI_GNUPGHOME`), else the
    /// user's shared one. `None` without a home directory.
    pub(crate) fn of(gpg: &Gpg) -> Option<Store> {
        let (dir, checked_file) = match &gpg.home {
            Some(home) => (
                home.join("pubring.cert.d"),
                home.join("hylki-checked-keys.toml"),
            ),
            None => (
                shared_dir()?,
                crate::config::data_base()?.join("hylki/checked-keys.toml"),
            ),
        };
        Some(Store {
            certd: CertD::with_base_dir(&dir).ok()?,
            dir,
            checked_file,
            gpg: gpg.clone(),
        })
    }

    /// Every certificate in the store that gpg cannot hold. The others are
    /// gpg's business, even when `sq` put a copy here.
    pub(crate) fn certs(&self) -> Arc<Vec<Cert>> {
        if !self.dir.is_dir() {
            return Arc::default();
        }
        let tag = self.certd.tag();
        if let Ok(cache) = CACHE.lock() {
            if let Some((t, certs)) = cache.get(&self.dir) {
                if *t == tag {
                    return certs.clone();
                }
            }
        }
        let certs: Arc<Vec<Cert>> = Arc::new(
            self.certd
                .iter()
                .filter_map(Result::ok)
                .filter_map(|(_, _, data)| Cert::from_bytes(&data).ok())
                .filter(gpg_cannot_hold)
                .collect(),
        );
        if let Ok(mut cache) = CACHE.lock() {
            cache.insert(self.dir.clone(), (tag, certs.clone()));
        }
        certs
    }

    /// The certificate with a key that `id` names: a fingerprint of the
    /// primary key or a subkey, or a key id, as signatures name the subkey
    /// that made them.
    pub(crate) fn find(&self, id: &str) -> Option<Cert> {
        let handle: KeyHandle = id.trim().trim_start_matches("0x").parse().ok()?;
        self.certs()
            .iter()
            .find(|c| c.keys().any(|k| k.key().key_handle().aliases(&handle)))
            .cloned()
    }

    /// Whether the store holds the key with this primary fingerprint.
    pub(crate) fn holds(&self, fpr: &str) -> bool {
        self.certs()
            .iter()
            .any(|c| hex(&c.fingerprint()).eq_ignore_ascii_case(fpr.trim()))
    }

    /// Add a certificate, or merge it into the copy already there, public
    /// half only. Its fingerprint, and whether the store changed.
    pub(crate) fn insert(&self, cert: Cert) -> Result<(String, bool), String> {
        let cert = cert.strip_secret_key_material();
        let fpr = hex(&cert.fingerprint());
        let data = cert.to_vec().map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("{}: {e}", self.dir.display()))?;
        let mut changed = true;
        self.certd
            .insert(&fpr, data, false, |new, old| {
                let Some(old) = old else {
                    return Ok(MergeResult::Data(new));
                };
                let old = Cert::from_bytes(old).map_err(boxed)?;
                let new = Cert::from_bytes(&new).map_err(boxed)?;
                let merged = old.clone().merge_public(new).map_err(boxed)?;
                if merged == old {
                    changed = false;
                    return Ok(MergeResult::Keep);
                }
                Ok(MergeResult::Data(merged.to_vec().map_err(boxed)?))
            })
            .map_err(|e| e.to_string())?;
        Ok((fpr, changed))
    }

    /// Take a key out of the store, and the record of its check with it.
    pub(crate) fn remove(&self, fpr: &str) -> Result<(), String> {
        let path = self
            .certd
            .get_path_by_fingerprint(fpr.trim())
            .map_err(|e| e.to_string())?;
        std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut checked = self.checked();
        checked
            .keys
            .retain(|k| !k.fingerprint.eq_ignore_ascii_case(fpr));
        self.save_checked(&checked);
        Ok(())
    }

    /// Record that the user checked a key: every user id it carries now.
    pub(crate) fn check(&self, fpr: &str) -> Result<(), String> {
        let cert = self
            .find(fpr)
            .filter(|c| hex(&c.fingerprint()).eq_ignore_ascii_case(fpr))
            .ok_or_else(|| crate::i18n::i18n("That key is not in your keyring."))?;
        let user_ids = valid_user_ids(&cert);
        let mut checked = self.checked();
        checked
            .keys
            .retain(|k| !k.fingerprint.eq_ignore_ascii_case(fpr));
        checked.keys.push(CheckedKey {
            fingerprint: hex(&cert.fingerprint()),
            user_ids,
        });
        self.save_checked(&checked);
        Ok(())
    }

    /// The keys in the store, as the rest of Hylki lists keys: the user's
    /// own among them, which Sequoia's key store has the secret half of.
    pub(crate) fn keys(&self) -> Vec<KeyInfo> {
        let checked = self.checked();
        let held = keystore::held(&self.gpg);
        self.certs()
            .iter()
            .map(|c| key_info(c, &checked, keystore::holds_secret(&held, c)))
            .collect()
    }

    /// One key, by any fingerprint or key id it has.
    pub(crate) fn key(&self, id: &str) -> Option<KeyInfo> {
        let cert = self.find(id)?;
        let own = keystore::holds_secret(&keystore::held(&self.gpg), &cert);
        Some(key_info(&cert, &self.checked(), own))
    }

    fn checked(&self) -> Checked {
        crate::config::read_toml(Some(self.checked_file.clone())).unwrap_or_default()
    }

    fn save_checked(&self, checked: &Checked) {
        crate::config::save_private_toml(
            Some(self.checked_file.clone()),
            checked,
            "checked OpenPGP keys",
            true,
        );
    }
}

/// A Sequoia error as the store's merge callback returns one.
fn boxed<E: Into<Box<dyn std::error::Error + Send + Sync>>>(e: E) -> openpgp_cert_d::Error {
    openpgp_cert_d::Error::Other(e.into())
}

/// The user's shared certificate store, where `sq` and `gpg-sq` look.
fn shared_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("PGP_CERT_D").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    let home = dirs::home_dir()?;
    if let Some(gnupg) = std::env::var_os("GNUPGHOME").filter(|d| !d.is_empty()) {
        let gnupg = PathBuf::from(gnupg);
        if gnupg != home.join(".gnupg") {
            return Some(gnupg.join("pubring.cert.d"));
        }
    }
    // The sandbox moves XDG_DATA_HOME into the app's own directory; the
    // manifest lets the host's store through.
    if crate::desktop::platform::is_flatpak() {
        return Some(home.join(".local/share/pgp.cert.d"));
    }
    Some(dirs::data_dir()?.join("pgp.cert.d"))
}

/// A user id as text.
fn uid_text(uid: &openpgp::packet::UserID) -> String {
    String::from_utf8_lossy(uid.value()).into_owned()
}

/// The user ids a key carries that are neither revoked nor invalid, the
/// primary first.
pub(crate) fn valid_user_ids(cert: &Cert) -> Vec<String> {
    let policy = StandardPolicy::new();
    let Ok(vc) = cert.with_policy(&policy, None) else {
        return Vec::new();
    };
    let primary = vc.primary_userid().ok().map(|u| uid_text(u.userid()));
    let mut uids: Vec<String> = vc
        .userids()
        .filter(|u| !matches!(u.revocation_status(), RevocationStatus::Revoked(_)))
        .map(|u| uid_text(u.userid()))
        .collect();
    if let Some(p) = primary {
        if let Some(i) = uids.iter().position(|u| *u == p) {
            let p = uids.remove(i);
            uids.insert(0, p);
        }
    }
    uids
}

fn unix(t: std::time::SystemTime) -> i64 {
    t.duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// A certificate as a [`KeyInfo`]: valid as far as the standard policy
/// goes, trusted for the user ids the user checked, or for all of them when
/// it is the user's `own`.
fn key_info(cert: &Cert, checked: &Checked, own: bool) -> KeyInfo {
    let policy = StandardPolicy::new();
    let uids = valid_user_ids(cert);
    let vouched: Vec<String> = if own {
        uids.clone()
    } else {
        checked
            .keys
            .iter()
            .find(|k| {
                k.fingerprint
                    .eq_ignore_ascii_case(&hex(&cert.fingerprint()))
            })
            .map(|k| {
                uids.iter()
                    .filter(|u| k.user_ids.contains(u))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    };
    let unchecked: Vec<String> = uids
        .iter()
        .filter(|u| !vouched.contains(u))
        .cloned()
        .collect();
    let created = unix(cert.primary_key().key().creation_time());
    let (validity, expires, can_encrypt, can_sign) = match cert.with_policy(&policy, None) {
        Ok(vc) => {
            let revoked = matches!(vc.revocation_status(), RevocationStatus::Revoked(_));
            let expired = vc.alive().is_err();
            let expires = vc.primary_key().key_expiration_time().map(unix);
            let usable = || vc.keys().alive().revoked(false);
            let can_encrypt = usable().for_transport_encryption().next().is_some();
            let can_sign = usable().for_signing().next().is_some();
            let validity = if revoked {
                KeyValidity::Revoked
            } else if expired {
                KeyValidity::Expired
            } else if own {
                KeyValidity::Ultimate
            } else if !vouched.is_empty() {
                KeyValidity::Full
            } else {
                KeyValidity::Unknown
            };
            (validity, expires, can_encrypt, can_sign)
        }
        // Not valid under the policy at all (a self-signature over SHA-1,
        // say): listed, so it can be removed, and never used.
        Err(_) => (KeyValidity::Revoked, None, false, false),
    };
    KeyInfo::from_store(
        hex(&cert.fingerprint()),
        cert.keyid().to_hex().to_ascii_uppercase(),
        uids,
        vouched,
        unchecked,
        (can_encrypt, can_sign),
        own,
        created,
        expires,
        validity,
    )
}
