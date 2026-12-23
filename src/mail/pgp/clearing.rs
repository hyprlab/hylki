//! The one-time clearing of keys learned from mail. Before 2.3.0 a key was
//! taken on the word of an `Authentication-Results` header the sender may
//! have written, so none taken then can be relied on. The cache forgets which
//! address each belonged to as it is upgraded, and marks the keys themselves
//! for this to remove from the keyring of found keys. Keys that a lookup
//! found (WKD, a keyserver) stay: those never depended on a message.

use std::sync::{Condvar, Mutex, MutexGuard};

use super::keys::{delete_key, list_keys};
use super::Gpg;
use crate::cache::Cache;

/// Whether a clearing is running, which the keyring of found keys is not
/// opened during: a key about to go must not vouch for a signature.
static RUNNING: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

fn running() -> MutexGuard<'static, bool> {
    RUNNING.0.lock().unwrap_or_else(|e| e.into_inner())
}

/// Wait for a clearing that is under way.
pub(super) fn wait() {
    let mut on = running();
    while *on {
        on = RUNNING.1.wait(on).unwrap_or_else(|e| e.into_inner());
    }
}

/// Ends the clearing however its thread ends.
struct Ended;

impl Drop for Ended {
    fn drop(&mut self) {
        *running() = false;
        RUNNING.1.notify_all();
    }
}

/// Remove the keys the upgrade marked, on a thread of its own. Called with
/// the app's cache before the workers start.
pub(crate) fn start(cache: &Cache) {
    if !cache.found_keys_to_clear() || std::mem::replace(&mut *running(), true) {
        return;
    }
    let ended = Ended;
    std::thread::spawn(move || {
        let _ended = ended;
        match Cache::open() {
            Ok(cache) => {
                if let Err(e) = clear(&cache, &Gpg::system()) {
                    tracing::warn!(target: "hylki::pgp", "keys learned from mail not cleared, tried again at the next start: {e}");
                }
            }
            Err(e) => tracing::warn!("cache unavailable to clear learned keys: {e}"),
        }
    });
}

/// Remove every key from the keyring of found keys beside `main` that the
/// cache does not name, and note that it is done.
pub(super) fn clear(cache: &Cache, main: &Gpg) -> Result<(), String> {
    if let Some(home) = main.found_home().filter(|h| h.is_dir()) {
        let kept = cache.pgp_peer_keys().map_err(|e| e.to_string())?;
        if kept.is_empty() {
            // Nothing in it is wanted, so gpg need not be asked.
            std::fs::remove_dir_all(&home).map_err(|e| e.to_string())?;
        } else {
            drop_all_but(&Gpg { home: Some(home) }, &kept)?;
        }
    }
    cache.found_keys_cleared();
    Ok(())
}

fn drop_all_but(found: &Gpg, kept: &[String]) -> Result<(), String> {
    let wanted = |fpr: &str| kept.iter().any(|k| k.eq_ignore_ascii_case(fpr));
    let keys = list_keys(found, false);
    // A listing that failed is empty too, and must not pass for a keyring
    // with nothing left to remove.
    if !keys.iter().any(|k| wanted(&k.fingerprint)) {
        return Err("the keyring of found keys could not be read".into());
    }
    for key in keys.iter().filter(|k| !wanted(&k.fingerprint)) {
        delete_key(found, &key.fingerprint, false)?;
    }
    Ok(())
}
