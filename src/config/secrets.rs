//! Every secret Hylki keeps, in Hylki's own keychain file whose key is in
//! the system keyring (Secret Service), and the one thread all keyring calls
//! run on.

use super::accounts::AccountConfig;

/// Service name of Hylki's system-keyring items: the keychain's key, EDS
/// passwords, and secrets from before the keychain not yet moved into it.
pub(super) const KEYRING_SERVICE: &str = "co.hyprlab.Hylki";

// Every keyring call runs on one thread, in the order it was made. A Secret
// Service provider may wait on its user before it answers (a security key
// that wants a tap, #466), and nothing bounds that wait, so the main thread
// must never make the call itself: it queues it here with [`keyring_later`]
// or [`keyring_then`]. Other threads still call the functions below and wait
// for their turn. One thread keeps the order: a password saved and then read
// back, or read and then replaced, is never overtaken.

type KeyringJob = Box<dyn FnOnce() + Send>;

/// Jobs queued with [`keyring_later`] and not yet done.
static KEYRING_QUEUED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

thread_local! {
    static ON_KEYRING_THREAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn keyring_thread() -> Option<&'static std::sync::mpsc::Sender<KeyringJob>> {
    static THREAD: std::sync::OnceLock<Option<std::sync::mpsc::Sender<KeyringJob>>> =
        std::sync::OnceLock::new();
    THREAD
        .get_or_init(|| {
            let (tx, rx) = std::sync::mpsc::channel::<KeyringJob>();
            std::thread::Builder::new()
                .name("hylki-keyring".into())
                .spawn(move || {
                    ON_KEYRING_THREAD.with(|on| on.set(true));
                    for job in rx {
                        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(job)).is_err() {
                            tracing::error!("a keyring call panicked");
                        }
                    }
                })
                .map_err(|e| tracing::error!("could not start the keyring thread: {e}"))
                .ok()
                .map(|_| tx)
        })
        .as_ref()
}

/// Queue `job` for the keyring thread and return at once.
pub(crate) fn keyring_later(job: impl FnOnce() + Send + 'static) {
    use std::sync::atomic::Ordering;
    // Counted down even when the job panics.
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            KEYRING_QUEUED.fetch_sub(1, Ordering::SeqCst);
        }
    }
    KEYRING_QUEUED.fetch_add(1, Ordering::SeqCst);
    let job: KeyringJob = Box::new(move || {
        let _done = Done;
        job();
    });
    match keyring_thread() {
        Some(thread) => {
            if let Err(std::sync::mpsc::SendError(job)) = thread.send(job) {
                std::thread::spawn(job);
            }
        }
        None => {
            std::thread::spawn(job);
        }
    }
}

/// Wait, up to `limit`, for the jobs queued with [`keyring_later`] to be
/// done; whether they were. Called on the way out: a password saved just
/// before quitting would otherwise go with the process.
pub(crate) fn keyring_drain(limit: std::time::Duration) -> bool {
    let started = std::time::Instant::now();
    while KEYRING_QUEUED.load(std::sync::atomic::Ordering::SeqCst) > 0 {
        if started.elapsed() >= limit {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    true
}

/// Run `job` on the keyring thread and hand its answer to `done` on the main
/// loop. Called from the main thread.
pub(crate) fn keyring_then<T: Send + 'static>(
    job: impl FnOnce() -> T + Send + 'static,
    done: impl FnOnce(T) + 'static,
) {
    let (tx, rx) = futures::channel::oneshot::channel();
    keyring_later(move || {
        let _ = tx.send(job());
    });
    gtk::glib::spawn_future_local(async move {
        if let Ok(answer) = rx.await {
            done(answer);
        }
    });
}

/// Run `f` on the keyring thread and wait for it.
pub(super) fn on_keyring_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    if ON_KEYRING_THREAD.with(|on| on.get()) {
        return f();
    }
    if gtk::glib::MainContext::default().is_owner() {
        tracing::warn!(
            "keyring call on the main thread: the window waits until the keyring answers\n{}",
            std::backtrace::Backtrace::force_capture()
        );
    }
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let job: KeyringJob = Box::new(move || {
        let _ = tx.send(std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)));
    });
    match keyring_thread() {
        Some(thread) => {
            if let Err(std::sync::mpsc::SendError(job)) = thread.send(job) {
                job();
            }
        }
        None => job(),
    }
    match rx.recv() {
        Ok(Ok(answer)) => answer,
        Ok(Err(panic)) => std::panic::resume_unwind(panic),
        Err(_) => unreachable!("the keyring job always answers"),
    }
}

fn keyring_entry(key: &str) -> keyring::Result<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, key)
}

fn set_secret(key: &str, secret: &str) -> keyring::Result<()> {
    let (key, secret) = (key.to_owned(), secret.to_owned());
    on_keyring_thread(move || {
        with_keychain(|k| keychain_set(k, &key, &secret))?;
        // A copy left in the system keyring from before would still be listed.
        let _ = keyring_entry(&key).and_then(|e| e.delete_credential());
        Ok(())
    })
}

/// Delete a secret from the keychain and from the system keyring, where it
/// may still be if it was never read since the keychain came in.
fn delete_secret(key: &str) -> keyring::Result<()> {
    let key = key.to_owned();
    on_keyring_thread(move || {
        let kept = with_keychain(|k| keychain_delete(k, &key));
        let listed = match keyring_entry(&key).and_then(|e| e.delete_credential()) {
            Err(keyring::Error::NoEntry) => Ok(()),
            listed => listed,
        };
        kept.and(listed)
    })
}

// Hylki's secrets are kept in a keychain file of its own (oo7's file
// backend, the format of libsecret's), so keyring browsers and apps listing
// the Secret Service no longer see them one by one. The system keyring keeps
// only the key to that file. An app that sets out to read Hylki's secrets
// can still read the key, then the file: only a sandbox stops that.

/// Keyring key for the keychain's own key. No address can be this.
pub(super) const KEYCHAIN_KEY: &str = "keychain-key";

fn keychain_path() -> Option<std::path::PathBuf> {
    Some(super::data_base()?.join("hylki/keyrings/hylki.keyring"))
}

/// Whether the keychain at `path` holds any secret; read without its key.
fn keychain_holds_items(path: &std::path::Path) -> Result<bool, oo7::file::Error> {
    futures::executor::block_on(async {
        let keychain = oo7::file::LockedKeyring::load(path).await?;
        Ok(!keychain.items().await?.is_empty())
    })
}

fn keychain_get(
    k: &oo7::file::UnlockedKeyring,
    key: &str,
) -> Result<Option<String>, oo7::file::Error> {
    let item = futures::executor::block_on(k.lookup_item(&[("key", key)]))?;
    Ok(item.and_then(|item| item.secret().as_str().map(str::to_owned)))
}

fn keychain_set(
    k: &oo7::file::UnlockedKeyring,
    key: &str,
    secret: &str,
) -> Result<(), oo7::file::Error> {
    let attributes = [("key", key)];
    let item = k.create_item(key, &attributes, oo7::Secret::text(secret), true);
    futures::executor::block_on(item).map(drop)
}

fn keychain_delete(k: &oo7::file::UnlockedKeyring, key: &str) -> Result<(), oo7::file::Error> {
    futures::executor::block_on(k.delete(&[("key", key)]))
}

/// A keychain error, as the keyring errors every caller already handles.
fn platform(e: impl std::error::Error + Send + Sync + 'static) -> keyring::Error {
    keyring::Error::PlatformFailure(Box::new(e))
}

thread_local! {
    /// The keychain once opened, on the keyring thread, with the time its
    /// file was last seen changed.
    static KEYCHAIN: std::cell::RefCell<Option<(oo7::file::UnlockedKeyring, Option<std::time::SystemTime>)>> =
        const { std::cell::RefCell::new(None) };
}

fn modified(path: &std::path::Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Hold the keychain's lock until the returned file is dropped, so two
/// Hylkis sharing the keychain (the beta does) neither make two keys nor
/// write over what the other just wrote.
fn lock_keychain(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    if let Some(folder) = path.parent() {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)?;
    }
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(path.with_extension("keyring.lock"))?;
    lock.lock()?;
    Ok(lock)
}

/// Run `f` with the keychain, opening it first. One that could not be opened
/// (a keyring locked or still starting at login, #375) is tried again at the
/// next call. One whose file changed since (another Hylki sharing it), or
/// that `f` failed on (it may hold what never reached the file), is opened
/// again, so nothing is missed or written over.
fn with_keychain<T>(
    f: impl FnOnce(&oo7::file::UnlockedKeyring) -> Result<T, oo7::file::Error>,
) -> keyring::Result<T> {
    let path = keychain_path()
        .ok_or_else(|| platform(std::io::Error::other("no data directory for the keychain")))?;
    let _lock = lock_keychain(&path).map_err(platform)?;
    KEYCHAIN.with_borrow_mut(|cached| {
        if cached
            .as_ref()
            .is_some_and(|(_, seen)| *seen != modified(&path))
        {
            *cached = None;
        }
        if cached.is_none() {
            *cached = Some((open_keychain(&path)?, modified(&path)));
        }
        let (keychain, seen) = cached.as_mut().expect("opened above");
        let done = f(keychain).map_err(platform);
        match done {
            Ok(_) => *seen = modified(&path),
            Err(_) => *cached = None,
        }
        done
    })
}

/// Open the keychain with its key from the system keyring, kept there as
/// text: a provider may keep a text/plain item as a string, which raw bytes
/// would not survive. A key that is not found is made anew only for a
/// keychain that holds nothing, since a locked KeePassXC answers as if it
/// were gone: a keychain is never written with a key that did not lock it.
/// No system keyring at all is an error, as it was before the keychain.
fn open_keychain(path: &std::path::Path) -> keyring::Result<oo7::file::UnlockedKeyring> {
    let entry = keyring_entry(KEYCHAIN_KEY)?;
    let key = match entry.get_password() {
        Ok(key) => key,
        Err(keyring::Error::NoEntry) if keychain_holds_items(path).map_err(platform)? => {
            return Err(platform(std::io::Error::other(format!(
                "the keychain's key is not in the keyring; if it is lost, delete {} to start over",
                path.display()
            ))));
        }
        Err(keyring::Error::NoEntry) => {
            let key = crate::rng::token(64).map_err(platform)?;
            entry.set_password(&key)?;
            // A key the keyring gave back changed would lock the keychain
            // for good.
            if entry.get_password()? != key {
                let _ = entry.delete_credential();
                return Err(platform(std::io::Error::other(
                    "the keyring did not keep the keychain's key as given",
                )));
            }
            key
        }
        Err(e) => return Err(e),
    };
    let keychain = oo7::file::UnlockedKeyring::load(path, Some(oo7::Secret::text(key)));
    futures::executor::block_on(keychain).map_err(platform)
}

/// A secret of Hylki's, `Ok(None)` when there is none. One still in the
/// system keyring from before the keychain is moved into it: written to the
/// keychain first, deleted from the system keyring only once that worked.
/// A keychain that cannot be opened leaves that copy readable where it is,
/// and with no copy its error stands: a keychain not read is no "no
/// password" (#375).
fn read_own(key: &str) -> keyring::Result<Option<String>> {
    let kept = with_keychain(|k| keychain_get(k, key));
    if let Ok(Some(secret)) = kept {
        return Ok(Some(secret));
    }
    let entry = keyring_entry(key)?;
    let secret = match entry.get_password() {
        Ok(secret) => secret,
        Err(keyring::Error::NoEntry) => return kept.map(|_| None),
        Err(e) => return Err(e),
    };
    if let Err(e) = kept {
        tracing::warn!("keyring entry for {key} read where it is, the keychain failed: {e}");
        return Ok(Some(secret));
    }
    match with_keychain(|k| keychain_set(k, key, &secret)) {
        Ok(()) => match entry.delete_credential() {
            Ok(()) => tracing::info!("keyring entry for {key} moved into Hylki's keychain"),
            Err(e) => tracing::warn!("keyring entry for {key} copied, but not deleted: {e}"),
        },
        Err(e) => tracing::warn!("could not move the keyring entry for {key}: {e}"),
    }
    Ok(Some(secret))
}

/// Keyring key for an account's separate SMTP password.
pub(super) fn smtp_key(email: &str) -> String {
    format!("smtp:{email}")
}

/// Keyring key for an alias's own SMTP password (#34). The alias address is
/// lowercased so lookups can't miss on letter case.
pub(super) fn alias_smtp_key(email: &str, alias_addr: &str) -> String {
    format!("smtp-alias:{email}:{}", alias_addr.to_lowercase())
}

/// Keyring key for a natively-added OAuth account's refresh token.
pub(super) fn oauth_key(email: &str) -> String {
    format!("oauth:{email}")
}

/// Keyring key for the mail cache's encryption key (`cache::at_rest`). No
/// address can be this, so it never meets an account's password.
const CACHE_KEY: &str = "cache-key";

/// Run `f` on the keyring thread and wait up to `limit` for it. The cache
/// key is read before the window exists, so a keyring that never answers
/// must not leave the app invisible: past `limit` the read counts as
/// failed, and the user is asked what to do.
fn on_keyring_thread_within<T: Send + 'static>(
    limit: std::time::Duration,
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    keyring_later(move || {
        let _ = tx.send(f());
    });
    match rx.recv_timeout(limit) {
        Ok(answer) => answer,
        Err(_) => Err(format!(
            "the keyring did not answer within {} seconds",
            limit.as_secs()
        )),
    }
}

/// The mail cache's key, `Ok(None)` when there is none, `Err` when the
/// keyring is locked or did not answer within `limit`. Not looked for under
/// Vireo's or Veem's service: neither encrypted its cache.
pub(crate) fn read_cache_key(limit: std::time::Duration) -> Result<Option<String>, String> {
    on_keyring_thread_within(limit, || read_own(CACHE_KEY).map_err(|e| e.to_string()))
}

pub(crate) fn store_cache_key(key: &str, limit: std::time::Duration) -> Result<(), String> {
    let key = key.to_owned();
    on_keyring_thread_within(limit, move || {
        set_secret(CACHE_KEY, &key).map_err(|e| e.to_string())
    })
}

pub(crate) fn store_oauth_refresh(email: &str, token: &str) -> keyring::Result<()> {
    set_secret(&oauth_key(email), token)
}

pub(crate) fn load_oauth_refresh(email: &str) -> Option<String> {
    load_key(&oauth_key(email))
}

/// [`load_oauth_refresh`], with a keyring that could not be read as an
/// error: at login it can be locked or still starting, which is no reason to
/// ask for a new sign-in (#790, as #375 for passwords).
pub(crate) fn read_oauth_refresh(email: &str) -> Result<Option<String>, String> {
    read_key(&oauth_key(email))
}

pub(crate) fn store_password(email: &str, password: &str) -> keyring::Result<()> {
    set_secret(email, password)
}

/// Cloud attachments (#144): an account's app password, by `CloudAccount::key`.
/// The LDAP directories keep theirs through the same three functions, under
/// `ldap:<source uid>` (see `crate::contacts::directory`).
pub(crate) fn store_cloud_password(key: &str, password: &str) -> keyring::Result<()> {
    set_secret(key, password)
}

pub(crate) fn load_cloud_password(key: &str) -> Option<String> {
    load_key(key)
}

pub(crate) fn delete_cloud_password(key: &str) {
    let _ = delete_secret(key);
}

/// A keyring item in the shape Evolution Data Server keeps its own
/// passwords in, found by the source's UID, so EDS signs in to a source
/// Hylki set up without asking anyone, also while Hylki is not running
/// (#408).
fn eds_entry(uid: &str, label: &str) -> keyring::Result<keyring::Entry> {
    // Hylki's own attributes stay, as the keyring crate finds its items by
    // them; EDS finds the item by the source UID alone.
    let mut cred = keyring::secret_service::SsCredential::new_with_target(
        None,
        KEYRING_SERVICE,
        &format!("eds:{uid}"),
    )?;
    cred.attributes.extend([
        (
            "xdg:schema".to_string(),
            "org.gnome.Evolution.Data.Source".to_string(),
        ),
        ("e-source-uid".to_string(), uid.to_string()),
        (
            "eds-origin".to_string(),
            "evolution-data-server".to_string(),
        ),
    ]);
    cred.label = format!("Evolution Data Source \"{label}\"");
    Ok(keyring::Entry::new_with_credential(Box::new(cred)))
}

/// Store the password EDS signs in to the source `uid` with; `label` names
/// the source in the keyring's own app.
pub(crate) fn store_eds_password(uid: &str, label: &str, password: &str) -> keyring::Result<()> {
    let (uid, label, password) = (uid.to_owned(), label.to_owned(), password.to_owned());
    on_keyring_thread(move || eds_entry(&uid, &label)?.set_password(&password))
}

/// Whether the keyring holds EDS's password for the source `uid`.
pub(crate) fn has_eds_password(uid: &str) -> bool {
    let uid = uid.to_owned();
    on_keyring_thread(move || eds_entry(&uid, "").and_then(|e| e.get_password()).is_ok())
}

pub(crate) fn delete_eds_password(uid: &str) {
    let uid = uid.to_owned();
    let _ = on_keyring_thread(move || eds_entry(&uid, "")?.delete_credential());
}

pub(crate) fn load_password(email: &str) -> Option<String> {
    load_key(email)
}

pub(crate) fn store_smtp_password(email: &str, password: &str) -> keyring::Result<()> {
    set_secret(&smtp_key(email), password)
}

pub(crate) fn load_smtp_password(email: &str) -> Option<String> {
    load_key(&smtp_key(email))
}

pub(super) fn store_alias_smtp_password(
    email: &str,
    alias_addr: &str,
    password: &str,
) -> keyring::Result<()> {
    set_secret(&alias_smtp_key(email, alias_addr), password)
}

pub(crate) fn load_alias_smtp_password(email: &str, alias_addr: &str) -> Option<String> {
    load_key(&alias_smtp_key(email, alias_addr))
}

pub(crate) fn delete_alias_smtp_password(email: &str, alias_addr: &str) {
    delete_key(&alias_smtp_key(email, alias_addr));
}

/// Drop every keyring entry an account owns: its password(s), OAuth token, and
/// each alias's own SMTP password. Prefer this over bare [`delete_password`]
/// whenever the account's config is still at hand — the alias entries are keyed
/// by address, which only the config knows.
pub(crate) fn delete_account_secrets(account: &AccountConfig) {
    delete_password(&account.email);
    for alias in &account.aliases {
        delete_alias_smtp_password(&account.email, &alias.address());
    }
}

fn load_key(key: &str) -> Option<String> {
    read_key(key).unwrap_or_else(|e| {
        tracing::warn!("could not read keyring entry for {key}: {e}");
        None
    })
}

/// Read a keyring entry, telling one that is not there (`Ok(None)`) apart
/// from a keyring that did not answer (`Err`). At login the keyring can be
/// locked or still starting, and taking that for "no password" signed the
/// account in with an empty one until Hylki restarted (#375).
fn read_key(key: &str) -> Result<Option<String>, String> {
    let key = key.to_owned();
    on_keyring_thread(move || match read_own(&key) {
        Ok(None) => Ok(load_legacy_key(&key)),
        read => read.map_err(|e| e.to_string()),
    })
}

/// [`load_password`], with a keyring that could not be read as an error.
pub(crate) fn read_password(email: &str) -> Result<Option<String>, String> {
    read_key(email)
}

/// [`load_smtp_password`], with a keyring that could not be read as an error.
pub(crate) fn read_smtp_password(email: &str) -> Result<Option<String>, String> {
    read_key(&smtp_key(email))
}

/// Fall back to an entry stored under an earlier name's service (Vireo,
/// then Veem — see `legacy::PREDECESSORS`), copying it to Hylki's keychain
/// so accounts added there keep working. The old entry is left as it is:
/// the old app may still be installed and using it.
fn load_legacy_key(key: &str) -> Option<String> {
    for pred in crate::desktop::legacy::PREDECESSORS {
        let Ok(old) = keyring::Entry::new(pred.keyring_service, key) else {
            continue;
        };
        let Ok(password) = old.get_password() else {
            continue;
        };
        if password.is_empty() {
            continue;
        }
        match with_keychain(|k| keychain_set(k, key, &password)) {
            Ok(()) => tracing::info!("keyring entry for {key} carried over from {}", pred.name),
            Err(e) => tracing::warn!("could not carry the keyring entry for {key} over: {e}"),
        }
        return Some(password);
    }
    None
}

pub(crate) fn delete_password(email: &str) {
    delete_key(email);
    // Also drop the account's separate SMTP password and OAuth token, if any.
    delete_key(&smtp_key(email));
    delete_key(&oauth_key(email));
}

fn delete_key(key: &str) {
    match delete_secret(key) {
        Ok(()) | Err(keyring::Error::NoEntry) => {}
        Err(e) => tracing::warn!("could not delete keyring entry for {key}: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::executor::block_on;
    use oo7::file::UnlockedKeyring;
    use oo7::Secret;
    use std::path::{Path, PathBuf};

    /// A keychain path in a new folder of the test's own, only its owner's.
    fn scratch(name: &str) -> PathBuf {
        use std::os::unix::fs::DirBuilderExt;
        let token = crate::rng::token(16).unwrap();
        let dir = std::env::temp_dir().join(format!("hylki-keychain-{name}-{token}"));
        std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        dir.join("keyrings/hylki.keyring")
    }

    fn remove_scratch(path: &Path) {
        let _ = std::fs::remove_dir_all(path.parent().and_then(Path::parent).unwrap());
    }

    fn open(path: &Path, secret: Secret) -> Result<UnlockedKeyring, oo7::file::Error> {
        block_on(UnlockedKeyring::load(path, Some(secret)))
    }

    #[test]
    fn keychain_stores_replaces_and_deletes() {
        let path = scratch("store");
        let secret = Secret::random().unwrap();
        let k = open(&path, secret.clone()).unwrap();
        keychain_set(&k, "ada@example.org", "one").unwrap();
        keychain_set(&k, "ada@example.org", "two").unwrap();
        keychain_set(&k, "smtp:ada@example.org", "smtp").unwrap();
        assert_eq!(
            keychain_get(&k, "ada@example.org").unwrap().as_deref(),
            Some("two")
        );
        assert_eq!(block_on(k.n_items()), 2);

        let reopened = open(&path, secret).unwrap();
        assert_eq!(
            keychain_get(&reopened, "ada@example.org")
                .unwrap()
                .as_deref(),
            Some("two")
        );

        keychain_delete(&k, "ada@example.org").unwrap();
        assert_eq!(keychain_get(&k, "ada@example.org").unwrap(), None);
        assert_eq!(
            keychain_get(&k, "smtp:ada@example.org").unwrap().as_deref(),
            Some("smtp")
        );
        remove_scratch(&path);
    }

    /// The keychain is never written with a key that did not open it.
    #[test]
    fn wrong_key_leaves_keychain_untouched() {
        let path = scratch("wrong-key");
        let k = open(&path, Secret::random().unwrap()).unwrap();
        keychain_set(&k, "ada@example.org", "one").unwrap();
        drop(k);
        let before = std::fs::read(&path).unwrap();
        assert!(matches!(
            open(&path, Secret::random().unwrap()),
            Err(oo7::file::Error::IncorrectSecret)
        ));
        assert_eq!(std::fs::read(&path).unwrap(), before);
        remove_scratch(&path);
    }

    /// Without its key, only a keychain holding nothing may start over: a
    /// locked KeePassXC answers as if the key were gone.
    #[test]
    fn only_an_empty_keychain_can_start_over() {
        let path = scratch("holds");
        assert!(!keychain_holds_items(&path).unwrap());
        let k = open(&path, Secret::random().unwrap()).unwrap();
        keychain_set(&k, "ada@example.org", "one").unwrap();
        assert!(keychain_holds_items(&path).unwrap());
        keychain_delete(&k, "ada@example.org").unwrap();
        assert!(!keychain_holds_items(&path).unwrap());
        remove_scratch(&path);
    }

    #[test]
    fn keychain_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let path = scratch("private");
        let k = open(&path, Secret::random().unwrap()).unwrap();
        keychain_set(&k, "ada@example.org", "one").unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(path.parent().unwrap()), 0o700);
        remove_scratch(&path);
    }

    /// Against a real Secret Service, ignored by default. It moves and
    /// deletes Hylki's items, so it refuses to run without
    /// `HYLKI_LIVE_KEYRING=1`: set that on a throwaway session bus and
    /// keyring, with `XDG_DATA_HOME` in a scratch folder, never at login.
    #[test]
    #[ignore]
    fn live_secrets_move_into_the_keychain() {
        assert!(
            std::env::var_os("HYLKI_LIVE_KEYRING").is_some(),
            "needs a throwaway keyring"
        );
        let in_system = |key: &str| keyring_entry(key).unwrap().get_password();

        // Saved before the keychain existed: moved at its first read.
        keyring_entry("old@example.org")
            .unwrap()
            .set_password("old")
            .unwrap();
        assert_eq!(
            read_password("old@example.org").unwrap().as_deref(),
            Some("old")
        );
        assert!(matches!(
            in_system("old@example.org"),
            Err(keyring::Error::NoEntry)
        ));
        assert_eq!(
            read_password("old@example.org").unwrap().as_deref(),
            Some("old")
        );

        // Saved now: in the keychain only.
        store_password("new@example.org", "new").unwrap();
        assert!(matches!(
            in_system("new@example.org"),
            Err(keyring::Error::NoEntry)
        ));
        assert_eq!(load_password("new@example.org").as_deref(), Some("new"));

        // Written by another Hylki sharing the file (the beta does): seen,
        // and writing after it still works.
        let key = keyring_entry(KEYCHAIN_KEY).unwrap().get_secret().unwrap();
        let path = keychain_path().unwrap();
        let other = open(&path, Secret::blob(key)).unwrap();
        keychain_set(&other, "other@example.org", "other").unwrap();
        assert_eq!(
            read_password("other@example.org").unwrap().as_deref(),
            Some("other")
        );
        store_password("new@example.org", "newer").unwrap();
        assert_eq!(load_password("new@example.org").as_deref(), Some("newer"));

        // The system keyring keeps the keychain's key, as text: a provider
        // may keep a text/plain item as a string, which bytes would not
        // survive.
        let key = keyring_entry(KEYCHAIN_KEY).unwrap().get_password().unwrap();
        assert_eq!(key.len(), 64);

        // A write that fails leaves nothing unsaved behind to be read.
        use std::os::unix::fs::PermissionsExt;
        let folder = path.parent().unwrap();
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o500)).unwrap();
        assert!(store_password("new@example.org", "unsaved").is_err());
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(load_password("new@example.org").as_deref(), Some("newer"));

        // A keychain that cannot be opened still lets what the system
        // keyring holds be read, unmoved, and is no "no password".
        std::fs::write(&path, b"not a keychain").unwrap();
        keyring_entry("left@example.org")
            .unwrap()
            .set_password("left")
            .unwrap();
        assert_eq!(
            read_password("left@example.org").unwrap().as_deref(),
            Some("left")
        );
        assert!(in_system("left@example.org").is_ok());
        assert!(read_password("gone@example.org").is_err());
        keyring_entry("left@example.org")
            .unwrap()
            .delete_credential()
            .unwrap();
        std::fs::remove_file(&path).unwrap();

        delete_password("other@example.org");
        delete_password("old@example.org");
        delete_password("new@example.org");
        assert_eq!(read_password("old@example.org").unwrap(), None);
        assert_eq!(read_password("new@example.org").unwrap(), None);
    }
}
