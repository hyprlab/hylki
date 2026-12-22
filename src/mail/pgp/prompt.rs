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

/// Counts the user's opens: a cancel holds only within the open it came in.
static OPENS: AtomicU64 = AtomicU64::new(0);

/// Per GnuPG home, the open a prompt was cancelled in and when the hold was
/// last relied on.
type Holds = HashMap<Option<PathBuf>, (u64, Instant)>;
static HELD: Mutex<Option<Holds>> = Mutex::new(None);

/// A safety net for an open that never says so: a hold nothing has leaned on
/// for this long lets the prompt come back.
const IDLE: Duration = Duration::from_secs(10);

/// gpg's error code for a pinentry the user cancelled (`GPG_ERR_CANCELED`)
/// and for one `--pinentry-mode error` refused to start
/// (`GPG_ERR_NO_PIN_ENTRY`), whatever the source in the high bits.
const CANCELED: u32 = 99;
const NO_PIN_ENTRY: u32 = 85;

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

/// Whether gpg's status lines say the passphrase was not given: cancelled
/// at the prompt, or, when `held` ran gpg with `--pinentry-mode error`, not
/// asked for. Without a hold, no pinentry at all is another matter.
pub(super) fn not_given(status: &[String], held: bool) -> bool {
    status.iter().any(|l| {
        let mut it = l.split_whitespace();
        it.next() == Some("ERROR")
            && it.next() == Some("pkdecrypt_failed")
            && it
                .next()
                .and_then(|c| c.parse::<u32>().ok())
                .is_some_and(|c| c & 0xffff == CANCELED || held && c & 0xffff == NO_PIN_ENTRY)
    })
}
