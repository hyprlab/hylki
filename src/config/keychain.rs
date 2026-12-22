//! Hylki's own keychain: an encrypted file (oo7's file backend, the format of
//! libsecret's) with a copy of every secret, under a key kept in the system
//! keyring (#829).
//!
//! For now it is only a copy. The system keyring still holds every secret and
//! is what counts: a Hylki from before the keychain shares both with this one
//! (the beta runs beside a stable install, and people go back a version), and
//! reads and writes the system keyring alone. Once every version in use can
//! read the file, the copies in the system keyring can go, which is the point
//! of it: apps listing the keyring then see one key and no passwords.
//!
//! So nothing here may fail or hold up a read or a save. Changes are noted
//! with [`keep`] and written by a job of their own.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use futures::executor::block_on;
use oo7::file::{Error, UnlockedKeyring};
use oo7::Secret;

use super::secrets::{get_from, keyring_entry, keyring_later, set_in};

/// Keyring key for the keychain's own key. No address can be this.
pub(super) const KEYCHAIN_KEY: &str = "keychain-key";

/// Secrets to write into the keychain, `None` for one to delete. A value
/// noted later replaces one not yet written, so an older one never lands
/// after it.
type Changes = BTreeMap<String, Option<String>>;

static PENDING: Mutex<Changes> = Mutex::new(Changes::new());

fn pending() -> std::sync::MutexGuard<'static, Changes> {
    PENDING.lock().unwrap_or_else(|e| e.into_inner())
}

thread_local! {
    /// The keychain, on the keyring thread.
    static KEYCHAIN: std::cell::RefCell<Option<Keychain>> = std::cell::RefCell::new(
        super::data_base().map(|dir| Keychain::new(dir.join("hylki/keyrings/hylki.keyring"))),
    );
}

/// Have the keychain hold `secret` for `key`, or nothing for `None`. Called
/// on the keyring thread right after the system keyring gave, took or deleted
/// `key`, and only then: a secret it gave or took shows it is not locked.
pub(super) fn keep(key: &str, secret: Option<&str>) {
    pending().insert(key.to_owned(), secret.map(str::to_owned));
    keyring_later(|| {
        let changes = std::mem::take(&mut *pending());
        if changes.is_empty() {
            return;
        }
        let done = KEYCHAIN.with_borrow_mut(|k| match k {
            Some(k) => k.apply(&SystemKey, changes),
            None => Ok(()),
        });
        if let Err(e) = done {
            tracing::warn!("Hylki's keychain was not updated, the system keyring was: {e}");
        }
    });
}

/// The keychain's secret for `key`, for one the system keyring does not have:
/// a later Hylki sharing the keychain may have moved it there. A keychain that
/// cannot be read counts as not having it.
pub(super) fn copy_of(key: &str) -> Option<String> {
    if let Some(noted) = pending().get(key) {
        return noted.clone();
    }
    let copy = KEYCHAIN.with_borrow_mut(|k| k.as_mut().map(|k| k.get(&SystemKey, key)));
    copy?.unwrap_or_else(|e| {
        tracing::warn!("could not look for {key} in Hylki's keychain: {e}");
        None
    })
}

type Problem = Box<dyn std::error::Error>;

/// Where the keychain's key is kept.
trait KeyStore {
    /// The key, `None` when there is none (or the keyring hides it: a locked
    /// KeePassXC answers as if its items were gone).
    fn read(&self) -> Result<Option<String>, Problem>;
    fn store(&self, key: &str) -> Result<(), Problem>;
}

struct SystemKey;

impl KeyStore for SystemKey {
    fn read(&self) -> Result<Option<String>, Problem> {
        match get_from(&keyring_entry(KEYCHAIN_KEY)?) {
            Ok(key) => Ok(Some(key)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn store(&self, key: &str) -> Result<(), Problem> {
        Ok(set_in(&keyring_entry(KEYCHAIN_KEY)?, key)?)
    }
}

/// Which file is at a path: writing the keychain puts a new one there.
type Stamp = Option<(std::time::SystemTime, u64)>;

fn stamp(path: &Path) -> Stamp {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.ino()))
}

struct Keychain {
    path: PathBuf,
    /// The file once opened, and which one it was. Opening derives a key,
    /// which takes a while.
    open: Option<(UnlockedKeyring, Stamp)>,
}

impl Keychain {
    fn new(path: PathBuf) -> Self {
        Keychain { path, open: None }
    }

    /// The secret for `key`. Never makes a keychain or changes one.
    fn get(&mut self, keys: &dyn KeyStore, key: &str) -> Result<Option<String>, Problem> {
        if !self.path.try_exists()? {
            return Ok(None);
        }
        let _lock = lock(&self.path)?;
        self.forget_if_replaced();
        if self.open.is_none() {
            self.open = Some((open(&self.path, keys)?, stamp(&self.path)));
        }
        let (file, _) = self.open.as_ref().expect("opened above");
        Ok(lookup(file, key)?)
    }

    /// Write `changes`, leaving alone what is already as asked. Only a secret
    /// to keep makes the keychain or starts it over: a delete does not show
    /// that the keyring is unlocked, and there is nothing to make it for.
    fn apply(&mut self, keys: &dyn KeyStore, changes: Changes) -> Result<(), Problem> {
        let keeps = changes.values().any(Option::is_some);
        if !keeps && !self.path.try_exists()? {
            return Ok(());
        }
        let _lock = lock(&self.path)?;
        self.forget_if_replaced();
        if self.open.is_none() {
            let file = if keeps {
                open_or_start_over(&self.path, keys)?
            } else {
                open(&self.path, keys)?
            };
            self.open = Some((file, stamp(&self.path)));
        }
        let (file, seen) = self.open.as_mut().expect("opened above");
        let written = write(file, changes);
        *seen = stamp(&self.path);
        if written.is_err() {
            // It may hold in memory what never reached the file.
            self.open = None;
        }
        Ok(written?)
    }

    /// Another Hylki sharing the keychain may have written it since.
    fn forget_if_replaced(&mut self) {
        if matches!(&self.open, Some((_, seen)) if *seen != stamp(&self.path)) {
            self.open = None;
        }
    }
}

fn lookup(file: &UnlockedKeyring, key: &str) -> Result<Option<String>, Error> {
    let item = block_on(file.lookup_item(&[("key", key)]))?;
    Ok(item.and_then(|item| item.secret().as_str().map(str::to_owned)))
}

fn write(file: &UnlockedKeyring, changes: Changes) -> Result<(), Error> {
    for (key, wanted) in changes {
        if lookup(file, &key)? == wanted {
            continue;
        }
        let attributes = [("key", key.as_str())];
        match wanted {
            Some(secret) => {
                block_on(file.create_item(&key, &attributes, Secret::text(secret), true))?;
            }
            None => block_on(file.delete(&attributes))?,
        }
    }
    Ok(())
}

fn load(path: &Path, key: String) -> Result<UnlockedKeyring, Error> {
    block_on(UnlockedKeyring::load(path, Some(Secret::text(key))))
}

/// Open the keychain as it is, or not at all.
fn open(path: &Path, keys: &dyn KeyStore) -> Result<UnlockedKeyring, Problem> {
    let key = keys
        .read()?
        .ok_or("its key is not in the system keyring, or the keyring is locked")?;
    Ok(load(path, key)?)
}

/// Open the keychain to keep a secret in it. One whose key is lost (the login keyring
/// was reset) or that is damaged is put aside for a new one: it is a copy, and
/// the secrets come back into it as they are read. It is put aside and not
/// deleted because a later Hylki may have kept in it what is nowhere else.
fn open_or_start_over(path: &Path, keys: &dyn KeyStore) -> Result<UnlockedKeyring, Problem> {
    let key = match keys.read()? {
        Some(key) => key,
        None => {
            if path.try_exists()? {
                put_aside(path, "its key is not in the system keyring")?;
            }
            let key = crate::rng::token(64)?;
            keys.store(&key)?;
            // A keyring that changed the key would lock the keychain for good.
            if keys.read()?.as_deref() != Some(&key) {
                return Err("the system keyring did not keep the keychain's key as given".into());
            }
            key
        }
    };
    match load(path, key.clone()) {
        Err(e) if is_unreadable(&e) && path.try_exists()? => {
            put_aside(path, &e.to_string())?;
            Ok(load(path, key)?)
        }
        opened => Ok(opened?),
    }
}

/// Whether the file itself is the trouble, and not reaching it. Another
/// format version is neither: a later Hylki wrote that, and can read it.
fn is_unreadable(e: &Error) -> bool {
    matches!(
        e,
        Error::IncorrectSecret
            | Error::PartiallyCorruptedKeyring { .. }
            | Error::FileHeaderMismatch(_)
            | Error::NoData
            | Error::GVariantDeserialization(_)
            | Error::SaltSizeMismatch(..)
            | Error::WeakKey(_)
    )
}

fn put_aside(path: &Path, why: &str) -> std::io::Result<()> {
    let now = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
    let aside = path.with_extension(format!("keyring.unreadable-{}", now.as_millis()));
    std::fs::rename(path, &aside)?;
    tracing::warn!(
        "Hylki's keychain could not be opened ({why}); kept as {}, starting a new one",
        aside.display()
    );
    Ok(())
}

/// How long to wait for another Hylki to be done with the keychain. One that
/// hangs, or whose keyring asks its user first, must not hold up the
/// passwords that are read after this on the same thread.
const LOCK_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// Hold the keychain's lock until the returned file is dropped, so two
/// Hylkis sharing it neither make two keys nor write over each other.
fn lock(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    if let Some(folder) = path.parent() {
        super::private_dir(folder)?;
    }
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(path.with_extension("keyring.lock"))?;
    let started = std::time::Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(lock),
            Err(std::fs::TryLockError::WouldBlock) if started.elapsed() < LOCK_WAIT => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Err(e) => return Err(e.into()),
        }
    }
}

#[cfg(test)]
mod tests;
