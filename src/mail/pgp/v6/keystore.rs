//! The user's own keys gpg cannot hold (#759), in Sequoia's key store: the
//! soft keys `sq key import` and `sq key generate` keep, in
//! `$XDG_DATA_HOME/sequoia/keystore/softkeys` (`$SEQUOIA_HOME/data/...`).
//!
//! The store's own backend reads them, unlocks them and signs or decrypts
//! with them; Hylki keeps no copy and locks a key again as soon as it is
//! done with it. A key's password is asked for through gpg-agent and its
//! pinentry, the same prompt the user's gpg keys get, and the agent caches
//! it the way it caches theirs.
//!
//! Which keys the store holds is read again only when its directory
//! changes: the reader asks with every signed message it opens.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::SystemTime;

use futures::executor::block_on;
use sequoia_keystore_backend::{self as backend, Backend as _, Protection};
use sequoia_keystore_softkeys as softkeys;
use sequoia_openpgp as openpgp;

use openpgp::cert::prelude::*;
use openpgp::crypto::{mpi, SessionKey};
use openpgp::packet::key::{PublicParts, UnspecifiedRole};
use openpgp::packet::Key;
use openpgp::policy::StandardPolicy;
use openpgp::types::HashAlgorithm;
use openpgp::Fingerprint;

use crate::i18n::{i18n, i18n_f};
use crate::mail::pgp::Gpg;

type Handle = Box<dyn backend::KeyHandle + Send + Sync + 'static>;

/// The key fingerprints with secret material in each store, by directory,
/// with the directory's modification time they were read at.
type Held = HashMap<PathBuf, (SystemTime, Arc<HashSet<Fingerprint>>)>;
static HELD: LazyLock<Mutex<Held>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// The soft-key directory that goes with a gpg keyring: beside an
/// alternative home (a test's, `HYLKI_GNUPGHOME`), else the user's own.
pub(crate) fn dir(gpg: &Gpg) -> Option<PathBuf> {
    match &gpg.home {
        Some(home) => Some(home.join("sequoia-keystore")),
        None => Some(sequoia_data()?.join("keystore").join("softkeys")),
    }
}

/// Sequoia's data directory, as `sequoia-directories` finds it.
fn sequoia_data() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("SEQUOIA_HOME").filter(|h| !h.is_empty()) {
        return Some(PathBuf::from(home).join("data"));
    }
    // The sandbox moves XDG_DATA_HOME into the app's own directory; the
    // manifest lets the host's key store through.
    if crate::desktop::platform::is_flatpak() {
        return Some(dirs::home_dir()?.join(".local/share/sequoia"));
    }
    Some(dirs::data_dir()?.join("sequoia"))
}

fn open(dir: &Path) -> Result<Box<softkeys::Backend>, String> {
    block_on(softkeys::Backend::init(Some(dir))).map_err(|e| e.to_string())
}

/// Every key (primary or subkey) the store has the secret half of.
pub(crate) fn held(gpg: &Gpg) -> Arc<HashSet<Fingerprint>> {
    let Some(dir) = dir(gpg) else {
        return Arc::default();
    };
    let Some(stamp) = std::fs::metadata(&dir).and_then(|m| m.modified()).ok() else {
        return Arc::default();
    };
    if let Ok(cache) = HELD.lock() {
        if let Some((t, keys)) = cache.get(&dir) {
            if *t == stamp {
                return keys.clone();
            }
        }
    }
    let keys: HashSet<Fingerprint> = match open(&dir) {
        Ok(store) => block_on(async {
            let mut keys = HashSet::new();
            for device in store.list().await {
                for key in device.list().await {
                    keys.insert(key.fingerprint());
                }
            }
            keys
        }),
        Err(e) => {
            tracing::warn!(target: "hylki::pgp", "Sequoia key store {}: {e}", dir.display());
            HashSet::new()
        }
    };
    let keys = Arc::new(keys);
    if let Ok(mut cache) = HELD.lock() {
        cache.insert(dir, (stamp, keys.clone()));
    }
    keys
}

/// Whether the store has the secret half of any of `cert`'s keys.
pub(crate) fn holds_secret(held: &HashSet<Fingerprint>, cert: &Cert) -> bool {
    cert.keys().any(|k| held.contains(&k.key().fingerprint()))
}

/// Put the secret halves of `cert` in the store. Whether anything was new.
pub(crate) fn import(gpg: &Gpg, cert: Cert) -> Result<bool, String> {
    if !cert.is_tsk() {
        return Ok(false);
    }
    let dir = dir(gpg).ok_or_else(|| i18n("There is no home directory."))?;
    let store = open(&dir)?;
    let results = block_on(store.import(cert)).map_err(|e| e.to_string())?;
    Ok(results
        .iter()
        .any(|(status, _)| !matches!(status, backend::ImportStatus::Unchanged)))
}

/// Take the secret halves of `cert`'s keys out of the store.
pub(crate) fn delete(gpg: &Gpg, cert: &Cert) -> Result<(), String> {
    let Some(dir) = dir(gpg) else {
        return Ok(());
    };
    let store = open(&dir)?;
    for ka in cert.keys() {
        let id = ka.key().fingerprint().to_hex();
        if let Ok(mut key) = block_on(store.find_key(&id)) {
            block_on(key.delete_secret_key_material()).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// One of the store's keys, unlocked: it signs or decrypts as the store's
/// backend does it, and is locked again when dropped.
pub(crate) struct StoreKey {
    key: Handle,
    public: Key<PublicParts, UnspecifiedRole>,
}

impl Drop for StoreKey {
    fn drop(&mut self) {
        let _ = block_on(self.key.lock());
    }
}

impl openpgp::crypto::Signer for StoreKey {
    fn public(&self) -> &Key<PublicParts, UnspecifiedRole> {
        &self.public
    }

    fn sign(&mut self, hash_algo: HashAlgorithm, digest: &[u8]) -> openpgp::Result<mpi::Signature> {
        block_on(self.key.sign(hash_algo, digest)).map(|(_, sig)| sig)
    }
}

impl openpgp::crypto::Decryptor for StoreKey {
    fn public(&self) -> &Key<PublicParts, UnspecifiedRole> {
        &self.public
    }

    fn decrypt(
        &mut self,
        ciphertext: &mpi::Ciphertext,
        plaintext_len: Option<usize>,
    ) -> openpgp::Result<SessionKey> {
        block_on(self.key.decrypt_ciphertext(ciphertext, plaintext_len))
    }
}

/// `cert`'s signing key from the store, unlocked.
pub(crate) fn signer(gpg: &Gpg, cert: &Cert) -> Result<StoreKey, String> {
    let policy = StandardPolicy::new();
    let vc = cert.with_policy(&policy, None).map_err(|e| e.to_string())?;
    let held = held(gpg);
    let ka = vc
        .keys()
        .alive()
        .revoked(false)
        .for_signing()
        .find(|k| held.contains(&k.key().fingerprint()))
        .ok_or_else(|| i18n("Sequoia’s key store has no signing key for this key."))?;
    let public = ka.key().clone().parts_into_public().role_into_unspecified();
    unlocked(gpg, cert, public)
}

/// The store's key for `public`, unlocked with its password when it has one.
pub(crate) fn unlocked(
    gpg: &Gpg,
    cert: &Cert,
    public: Key<PublicParts, UnspecifiedRole>,
) -> Result<StoreKey, String> {
    let dir = dir(gpg).ok_or_else(|| i18n("There is no home directory."))?;
    let store = open(&dir)?;
    let mut key: Handle =
        block_on(store.find_key(&public.fingerprint().to_hex())).map_err(|e| e.to_string())?;
    if !matches!(block_on(key.locked()), Protection::Unlocked) {
        unlock(gpg, cert, &public, &mut key)?;
    }
    Ok(StoreKey { key, public })
}

/// The name gpg-agent caches a key's password under. The agent takes 50
/// characters at most, so a v6 fingerprint is cut to its first 160 bits.
pub(super) fn cache_id(public: &Key<PublicParts, UnspecifiedRole>) -> String {
    let hex = public.fingerprint().to_hex();
    format!("hylki-sq:{}", &hex[..hex.len().min(40)])
}

/// Unlock `key` with the password gpg-agent has for it or asks the user
/// for, three tries at most.
fn unlock(
    gpg: &Gpg,
    cert: &Cert,
    public: &Key<PublicParts, UnspecifiedRole>,
    key: &mut Handle,
) -> Result<(), String> {
    let cache_id = cache_id(public);
    let uid = super::store::valid_user_ids(cert)
        .into_iter()
        .next()
        .unwrap_or_default();
    let description = i18n_f(
        "Enter the password of your OpenPGP key in Sequoia’s key store:\n{uid}\n{fingerprint}",
        &[
            ("uid", &uid),
            (
                "fingerprint",
                &crate::mail::pgp::key_display(&super::hex(&cert.fingerprint())),
            ),
        ],
    );
    let mut error = None;
    for _ in 0..3 {
        let password = agent::ask(gpg, &cache_id, &description, error.as_deref())?;
        match block_on(key.unlock(Some(&password))) {
            Ok(()) => return Ok(()),
            Err(e) => {
                if matches!(
                    e.downcast_ref::<backend::Error>(),
                    Some(backend::Error::AlreadyUnlocked(_))
                ) {
                    return Ok(());
                }
                agent::forget(gpg, &cache_id);
                error = Some(i18n("Wrong password. Try again."));
            }
        }
    }
    Err(i18n(
        "The key could not be unlocked: the password was wrong.",
    ))
}

/// Asking for a password through gpg-agent (`GET_PASSPHRASE`), which shows
/// pinentry and caches the answer under an id of Hylki's choosing.
mod agent {
    use std::io::Write;
    use std::process::{Command, Stdio};

    use sequoia_openpgp::crypto::Password;

    use crate::i18n::i18n;
    use crate::mail::pgp::Gpg;

    fn connect(gpg: &Gpg) -> Command {
        let mut c = Command::new("gpg-connect-agent");
        if let Some(h) = &gpg.home {
            c.env("GNUPGHOME", h);
        }
        crate::mail::pgp::sandbox_free_env(&mut c);
        c.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        c
    }

    /// The agent's lines for one command.
    fn send(gpg: &Gpg, command: &str) -> Result<Vec<String>, String> {
        let mut child = connect(gpg)
            .spawn()
            .map_err(|e| format!("gpg-connect-agent: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(format!("{command}\n/bye\n").as_bytes())
                .map_err(|e| e.to_string())?;
        }
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::to_string)
            .collect())
    }

    /// The password cached under `cache_id`, or the one the user types.
    pub(super) fn ask(
        gpg: &Gpg,
        cache_id: &str,
        description: &str,
        error: Option<&str>,
    ) -> Result<Password, String> {
        let command = format!(
            "GET_PASSPHRASE --data {cache_id} {} {} {}",
            error.map(escape).unwrap_or_else(|| "X".into()),
            escape(&i18n("Password:")),
            escape(description),
        );
        let lines = send(gpg, &command)?;
        let mut data = Vec::new();
        for line in &lines {
            if let Some(d) = line.strip_prefix("D ") {
                data.extend(unescape(d));
            } else if let Some(err) = line.strip_prefix("ERR ") {
                // 83886179 is GPG_ERR_CANCELED from pinentry.
                return Err(if err.starts_with("83886179") || err.contains("cancel") {
                    i18n("Cancelled.")
                } else {
                    err.split_once(' ').map_or(err, |(_, why)| why).to_string()
                });
            }
        }
        if !lines.iter().any(|l| l == "OK") {
            return Err(i18n("gpg-agent did not answer."));
        }
        let password = Password::from(data.as_slice());
        data.fill(0);
        Ok(password)
    }

    /// Drop a cached password, after it turned out wrong.
    pub(super) fn forget(gpg: &Gpg, cache_id: &str) {
        let _ = send(gpg, &format!("CLEAR_PASSPHRASE {cache_id}"));
    }

    /// An argument as the Assuan protocol takes one: `+` for a space,
    /// percent escapes for what else would break the line.
    pub(super) fn escape(text: &str) -> String {
        let mut out = Vec::with_capacity(text.len());
        for &b in text.as_bytes() {
            match b {
                b' ' => out.push(b'+'),
                b'+' | b'%' | b'"' | b'\'' | 0..0x20 => out.extend(format!("%{b:02X}").bytes()),
                b => out.push(b),
            }
        }
        // Only ASCII bytes were replaced, so the rest is still UTF-8.
        String::from_utf8(out).unwrap_or_default()
    }

    /// A `D` line's data, percent escapes undone.
    pub(super) fn unescape(data: &str) -> Vec<u8> {
        let bytes = data.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' && i + 2 < bytes.len() {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                if let Ok(b) = u8::from_str_radix(hex, 16) {
                    out.push(b);
                    i += 3;
                    continue;
                }
            }
            out.push(bytes[i]);
            i += 1;
        }
        out
    }

    #[test]
    fn assuan_text_survives_the_trip() {
        assert_eq!(escape("a b+c%\nd"), "a+b%2Bc%25%0Ad");
        assert_eq!(escape("Schlüssel"), "Schlüssel");
        assert_eq!(unescape("pass%25word%0A"), b"pass%word\n");
        assert_eq!(unescape("trailing%"), b"trailing%");
        assert_eq!(unescape("ü%41"), "üA".as_bytes());
    }
}
