//! A cancelled passphrase prompt answers for the rest of what the user opened
//! (#792). Each message of a conversation is its own `gpg --decrypt`, and the
//! agent remembers a passphrase typed but never a cancel: cancelling the first
//! of a long encrypted thread brought the prompt back once per message.
//!
//! After a cancel, gpg is run with `--pinentry-mode error` until the user
//! opens something again: what the agent can decrypt without asking (a
//! passphrase cached meanwhile, a key without one) still decrypts, and the
//! rest says the prompt was cancelled instead of asking again.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::mail::passphrase::Outcome;

/// Counts the user's opens: a cancel holds only within the open it came in.
static OPENS: AtomicU64 = AtomicU64::new(0);

/// Per GnuPG home, the open a prompt was cancelled in and when the hold was
/// last relied on.
type Holds = HashMap<Option<PathBuf>, (u64, Instant)>;
static HELD: Mutex<Option<Holds>> = Mutex::new(None);

/// A safety net for an open that never says so: a hold nothing has leaned on
/// for this long lets the prompt come back.
const IDLE: Duration = Duration::from_secs(10);

// GnuPG's error codes (`GPG_ERR_…`), whatever the source in the high bits.
const BAD_PASSPHRASE: u32 = 11;
const NO_SECKEY: u32 = 17;
const TIMEOUT: u32 = 62;
/// Also what `--pinentry-mode error` gives when it would have asked.
const NO_PIN_ENTRY: u32 = 85;
const BAD_PIN: u32 = 87;
const CANCELED: u32 = 99;
const FULLY_CANCELED: u32 = 198;

/// The user opened something: a passphrase prompt may be asked for again.
pub(crate) fn new_open() {
    OPENS.fetch_add(1, Ordering::Relaxed);
}

/// Whether a prompt cancelled in this open still holds for the GnuPG in
/// `home` (`None` = the user's own). gpgsm asks through the same agent, so
/// S/MIME mail (#847) shares the hold.
pub(in crate::mail) fn held(home: &Option<PathBuf>) -> bool {
    let open = OPENS.load(Ordering::Relaxed);
    let mut guard = HELD.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    match map.get_mut(home) {
        Some((at_open, last)) if *at_open == open && last.elapsed() < IDLE => {
            *last = Instant::now();
            true
        }
        Some(_) => {
            map.remove(home);
            false
        }
        None => false,
    }
}

/// The user cancelled the prompt for a key of the GnuPG in `home`.
pub(in crate::mail) fn cancelled(home: &Option<PathBuf>) {
    let open = OPENS.load(Ordering::Relaxed);
    let mut guard = HELD.lock().unwrap_or_else(|e| e.into_inner());
    guard
        .get_or_insert_with(HashMap::new)
        .insert(home.clone(), (open, Instant::now()));
}

/// How a gpg run that needed a secret key ended, from its status lines: the
/// error codes on `ERROR pkdecrypt_failed` and `FAILURE sign`. gpg prints
/// NO_SECKEY whatever kept it from using a key, so that says nothing.
pub(super) fn outcome(status: &[String]) -> Outcome {
    let mut outcome = Outcome::Failed;
    for line in status {
        let mut words = line.split_whitespace();
        let found = match (words.next(), words.next(), words.next()) {
            (Some("DECRYPTION_OKAY" | "SIG_CREATED"), ..) => Outcome::Done,
            (Some("ERROR"), Some("set_pinentry_mode"), _) => Outcome::NotTaken,
            (Some("ERROR"), Some("pkdecrypt_failed"), Some(code))
            | (Some("FAILURE"), Some("sign" | "sign-encrypt"), Some(code)) => {
                match code.parse::<u32>().map(|c| c & 0xffff) {
                    Ok(CANCELED | FULLY_CANCELED | TIMEOUT) => Outcome::Cancelled,
                    Ok(NO_PIN_ENTRY) => Outcome::NoPinentry,
                    Ok(BAD_PASSPHRASE | BAD_PIN) => Outcome::WrongPassphrase,
                    Ok(NO_SECKEY) => Outcome::Failed,
                    _ => Outcome::Stuck,
                }
            }
            _ => continue,
        };
        outcome = outcome.max(found);
    }
    outcome
}

/// The key a run could not decrypt with for want of a passphrase: gpg names
/// it on the NO_SECKEY line before the error. `None` for a hidden recipient,
/// whose key id is all zeros.
pub(super) fn wanted(status: &[String]) -> Option<&str> {
    let mut named = None;
    for line in status {
        if let Some(id) = line.strip_prefix("NO_SECKEY ") {
            named = Some(id.trim());
        } else if line.starts_with("ERROR pkdecrypt_failed ")
            && outcome(std::slice::from_ref(line)) == Outcome::NoPinentry
        {
            return named.filter(|id| id.chars().any(|c| c != '0'));
        }
    }
    None
}
