//! Whether Evolution Data Server is here to keep the address books, or
//! Hylki does it itself (#882).
//!
//! It is here when the session bus can start its source registry, and the
//! registry does start: one that is disabled, or was only partly removed,
//! is still listed, and would leave the accounts to nobody.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use gtk::gio;

use super::eds_write::{can_start, left_out, runs};

/// The registry's bus name, before its version.
pub(super) const SOURCES: &str = "org.gnome.evolution.dataserver.Sources";

/// How long an answer about presence is kept: every read of the address
/// books asks.
const KEPT: Duration = Duration::from_secs(10);
/// How long after the first refusal another one is believed.
const REFUSED_FOR: Duration = Duration::from_secs(2);
/// The same for no answer at all, which a slow start gives too.
const SILENT_FOR: Duration = Duration::from_secs(30);

static KNOWN: Mutex<Option<(bool, Instant)>> = Mutex::new(None);

/// What came of asking the registry since it last answered.
#[derive(Debug, Clone, Copy, Default)]
struct Trouble {
    since: Option<Instant>,
    given_up: bool,
}

static TROUBLE: Mutex<Trouble> = Mutex::new(Trouble {
    since: None,
    given_up: false,
});

fn trouble() -> std::sync::MutexGuard<'static, Trouble> {
    TROUBLE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether Evolution Data Server keeps the address books. When the session
/// bus gives no answer it is taken to: it is then only not reached.
pub(crate) fn eds_present() -> bool {
    if left_out() {
        return false;
    }
    if let Some((present, at)) = KNOWN.lock().ok().and_then(|k| *k) {
        if at.elapsed() < KEPT {
            return present;
        }
    }
    let mut present = can_start(SOURCES) != Some(false);
    if present && trouble().given_up {
        // Someone may have started it since.
        present = runs(SOURCES) == Some(true);
        if present {
            answered();
        }
    }
    if let Ok(mut k) = KNOWN.lock() {
        *k = Some((present, Instant::now()));
    }
    present
}

/// Whether it is installed, be it that it does not start.
pub(crate) fn eds_installed() -> bool {
    !left_out() && can_start(SOURCES) != Some(false)
}

/// The registry answered.
pub(super) fn answered() {
    *trouble() = Trouble::default();
}

/// The registry was asked and gave `error`. One that runs is only slow, or
/// stuck, and keeps its books; one that does not, time after time, is
/// taken for missing.
pub(super) fn failed(error: &gtk::glib::Error) {
    if runs(SOURCES) != Some(false) {
        answered();
        return;
    }
    let refused = gio::DBusError::remote_error(error).is_some_and(|name| is_refusal(&name));
    let mut t = trouble();
    let since = *t.since.get_or_insert_with(Instant::now);
    if t.given_up || !hopeless(refused, since.elapsed()) {
        return;
    }
    t.given_up = true;
    drop(t);
    tracing::warn!("Evolution Data Server does not start; Hylki syncs the address books itself");
    if let Ok(mut k) = KNOWN.lock() {
        *k = None;
    }
}

/// Whether the bus says by this error that it cannot start a service.
fn is_refusal(name: &str) -> bool {
    matches!(
        name,
        "org.freedesktop.DBus.Error.ServiceUnknown" | "org.freedesktop.DBus.Error.NameHasNoOwner"
    ) || name.starts_with("org.freedesktop.DBus.Error.Spawn.")
        // A unit that is masked, missing or broken.
        || name.starts_with("org.freedesktop.systemd1.")
}

fn hopeless(refused: bool, lasted: Duration) -> bool {
    lasted >= if refused { REFUSED_FOR } else { SILENT_FOR }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_that_cannot_start_is_told_from_a_slow_one() {
        for name in [
            "org.freedesktop.DBus.Error.ServiceUnknown",
            "org.freedesktop.DBus.Error.Spawn.ChildExited",
            "org.freedesktop.systemd1.UnitMasked",
        ] {
            assert!(is_refusal(name), "{name}");
        }
        for name in [
            "org.freedesktop.DBus.Error.NoReply",
            "org.freedesktop.DBus.Error.TimedOut",
            "org.freedesktop.DBus.Error.AccessDenied",
        ] {
            assert!(!is_refusal(name), "{name}");
        }
    }

    #[test]
    fn one_failure_is_not_enough_to_give_up() {
        assert!(!hopeless(true, Duration::ZERO));
        assert!(hopeless(true, Duration::from_secs(4)));
        assert!(!hopeless(false, Duration::from_secs(4)));
        assert!(hopeless(false, Duration::from_secs(31)));
    }
}
