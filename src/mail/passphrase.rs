//! Asking for a key's passphrase when gpg-agent has no way to (#847).
//!
//! gpg-agent asks through its pinentry, and where that works it is left to.
//! Without a gpg-agent on the computer, though, the one started inside the
//! Flatpak has only a pinentry that needs GNOME Shell: on another desktop it
//! fails, each version with an error of its own. So a key that could not be
//! used is tried once more with `--pinentry-mode error`, which says plainly
//! whether a passphrase is all that is missing. If it is, Hylki asks in a
//! window of its own and hands the answer to the agent (`loopback`), which
//! remembers it as if its pinentry had asked.

use std::io::{PipeReader, Write};
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Mutex, OnceLock};

use super::pgp;
use crate::i18n::i18n;

/// The longest passphrase handed over: gpg-agent takes 255 bytes, and what
/// a pipe holds without a reader is limited too.
const LONGEST: usize = 1024;

/// How gpg or gpgsm gets a passphrase the agent does not remember.
#[derive(Clone, Copy)]
pub(super) enum Mode<'a> {
    /// From the agent's own pinentry.
    Agent,
    /// Not at all: a key that needs one fails.
    Quiet,
    /// This one.
    Given(&'a str),
}

impl Mode<'_> {
    /// Add the mode to a command, ahead of what it is to do. The pipe
    /// returned holds the passphrase and has to live until the command has
    /// started.
    pub(super) fn apply(self, c: &mut Command) -> std::io::Result<Option<PipeReader>> {
        match self {
            Mode::Agent => Ok(None),
            Mode::Quiet => {
                c.args(["--pinentry-mode", "error"]);
                Ok(None)
            }
            Mode::Given(passphrase) => {
                use std::os::fd::AsRawFd;
                use std::os::unix::process::CommandExt;
                if passphrase.len() > LONGEST {
                    return Err(std::io::ErrorKind::InvalidInput.into());
                }
                let (reader, mut writer) = std::io::pipe()?;
                writer.write_all(format!("{passphrase}\n").as_bytes())?;
                let fd = reader.as_raw_fd();
                // SAFETY: fcntl is async-signal-safe, and `fd` is open in the
                // child, which has a copy of every descriptor until it execs.
                // Cleared there and not here, no other child gets the pipe.
                unsafe {
                    c.pre_exec(move || match libc::fcntl(fd, libc::F_SETFD, 0) {
                        -1 => Err(std::io::Error::last_os_error()),
                        _ => Ok(()),
                    });
                }
                c.args(["--pinentry-mode", "loopback", "--passphrase-fd"]);
                c.arg(fd.to_string());
                Ok(Some(reader))
            }
        }
    }
}

/// How a run that needed a secret key ended. Of several reasons in one run
/// (a key per recipient) the last in this order counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Outcome {
    /// It failed, and not for want of a passphrase.
    Failed,
    /// The key is there and something kept it from being used, which may be
    /// a pinentry that does not work.
    Stuck,
    WrongPassphrase,
    /// A passphrase is needed and could not be asked for.
    NoPinentry,
    /// The user cancelled the prompt or let it time out.
    Cancelled,
    /// The agent takes no passphrase from the program that uses the key
    /// (`no-allow-loopback-pinentry`).
    NotTaken,
    Done,
}

/// What the passphrase is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    Decrypt,
    Sign,
}

/// The key a passphrase belongs to, as the window names it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SecretKey {
    /// "Ann Example <ann@example.org>".
    pub(crate) name: String,
    /// Who issued it, for a certificate.
    pub(crate) issuer: Option<String>,
    pub(crate) fingerprint: String,
    /// On a smart card, which locks itself after a few wrong PINs: one kept
    /// from before the PIN was changed would use up a try.
    pub(crate) on_card: bool,
}

/// What the window asks.
#[derive(Debug, Clone)]
pub(crate) struct Request {
    pub(crate) purpose: Purpose,
    /// `None` when the message does not say which key it needs.
    pub(crate) key: Option<SecretKey>,
    /// The passphrase typed before did not fit.
    pub(crate) wrong: bool,
}

impl Request {
    /// The fingerprint the passphrase can be kept under, if it can be.
    pub(crate) fn keep_as(&self) -> Option<&str> {
        self.key
            .as_ref()
            .filter(|k| !k.on_card && !k.fingerprint.is_empty())
            .map(|k| k.fingerprint.as_str())
    }
}

/// What the user typed.
pub(crate) struct Answer {
    pub(crate) passphrase: String,
    pub(crate) remember: bool,
}

/// Where passphrases come from: the app's window and the keyring, or a
/// test's own.
pub(crate) trait Desk: Send + Sync {
    /// Whether `ask` can wait for the user here. The app's window runs on the
    /// main thread, so that one can never wait for it.
    fn can_ask(&self) -> bool;
    /// Ask the user and wait. `None` when they cancelled.
    fn ask(&self, request: &Request) -> Option<Answer>;
    fn remembered(&self, fingerprint: &str) -> Option<String>;
    fn remember(&self, fingerprint: &str, passphrase: &str);
    fn forget(&self, fingerprint: &str);
}

static DESK: OnceLock<Box<dyn Desk>> = OnceLock::new();

/// Have passphrases asked for by `desk`. Until then nobody is asked.
pub(crate) fn install(desk: impl Desk + 'static) {
    let _ = DESK.set(Box::new(desk));
}

#[cfg(test)]
thread_local! {
    pub(super) static TEST_DESK: std::cell::RefCell<Option<std::sync::Arc<dyn Desk>>> =
        const { std::cell::RefCell::new(None) };
}

fn with_desk<T>(f: impl FnOnce(&dyn Desk) -> T) -> Option<T> {
    #[cfg(test)]
    if let Some(desk) = TEST_DESK.with(|d| d.borrow().clone()) {
        return Some(f(desk.as_ref()));
    }
    DESK.get().map(|desk| f(desk.as_ref()))
}

/// Why a key stayed locked, where that is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Locked {
    /// The user cancelled.
    NotGiven,
    /// Neither the agent nor Hylki could ask.
    CannotAsk,
}

/// A run that needed a secret key, as it ended.
pub(super) struct Unlocked<R> {
    pub(super) run: R,
    pub(super) locked: Option<Locked>,
}

/// Run `attempt`, which needs a secret key of the GnuPG in `home`, and see to
/// it that its passphrase is asked for. `outcome` reads how a run ended, and
/// `key` which key it wanted a passphrase for.
///
/// A prompt cancelled while decrypting is not raised again for the rest of
/// what the user opened (see `pgp::prompt`); each send asks for itself.
pub(super) fn unlock<R>(
    home: &Option<PathBuf>,
    purpose: Purpose,
    attempt: impl Fn(Mode) -> R,
    outcome: impl Fn(&R) -> Outcome,
    key: impl Fn(&R) -> Option<SecretKey>,
) -> Unlocked<R> {
    let held = || purpose == Purpose::Decrypt && pgp::held(home);
    let not_given = |run: R| {
        if purpose == Purpose::Decrypt {
            pgp::cancelled(home);
        }
        Unlocked {
            run,
            locked: Some(Locked::NotGiven),
        }
    };
    let ended = |run: R| Unlocked { run, locked: None };
    if held() {
        let run = attempt(Mode::Quiet);
        return match outcome(&run) {
            Outcome::Cancelled | Outcome::NoPinentry => not_given(run),
            _ => ended(run),
        };
    }
    let first = attempt(Mode::Agent);
    match outcome(&first) {
        Outcome::Cancelled => return not_given(first),
        Outcome::Stuck | Outcome::NoPinentry => {}
        _ => return ended(first),
    }
    // Quitting signs what is still to be written to the Outbox. Waiting for
    // the window from there would never end, nor would waiting for a thread
    // that has it open.
    if !with_desk(|d| d.can_ask()).unwrap_or(true) {
        let quiet = attempt(Mode::Quiet);
        let locked = (outcome(&quiet) != Outcome::Done).then_some(Locked::NotGiven);
        return Unlocked { run: quiet, locked };
    }
    // One window at a time. Whoever waited for it finds the passphrase with
    // the agent, or the prompt cancelled.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let quiet = attempt(Mode::Quiet);
    match outcome(&quiet) {
        Outcome::Done => return ended(quiet),
        Outcome::NoPinentry => {}
        // Not the passphrase: the first run has the better reason.
        _ => return ended(first),
    }
    if held() {
        return not_given(quiet);
    }
    let cannot_ask = |run: R| Unlocked {
        run,
        locked: Some(Locked::CannotAsk),
    };
    // Not found out by asking the user for one it then turns away.
    if !pgp::takes_passphrase(home) {
        return cannot_ask(quiet);
    }
    tracing::info!("gpg-agent has no working passphrase prompt; asking in a window of our own");
    let mut request = Request {
        purpose,
        key: key(&quiet),
        wrong: false,
    };
    let kept = request
        .keep_as()
        .and_then(|fpr| with_desk(|d| d.remembered(fpr))?);
    if let Some(kept) = kept {
        let run = attempt(Mode::Given(&kept));
        match outcome(&run) {
            Outcome::WrongPassphrase => {
                if let Some(fpr) = request.keep_as() {
                    with_desk(|d| d.forget(fpr));
                }
            }
            Outcome::NotTaken => return cannot_ask(run),
            _ => return ended(run),
        }
    }
    loop {
        let Some(answer) = with_desk(|d| d.ask(&request)) else {
            return cannot_ask(quiet);
        };
        let Some(answer) = answer else {
            return not_given(quiet);
        };
        let run = attempt(Mode::Given(&answer.passphrase));
        match outcome(&run) {
            Outcome::WrongPassphrase => request.wrong = true,
            Outcome::NotTaken => return cannot_ask(run),
            Outcome::Done => {
                if let Some(fpr) = request.keep_as().filter(|_| answer.remember) {
                    with_desk(|d| d.remember(fpr, &answer.passphrase));
                }
                return ended(run);
            }
            _ => return ended(run),
        }
    }
}

/// Whether a message was not signed because the user cancelled the prompt,
/// from what `not_signed` said.
pub(crate) fn declined(error: &str) -> bool {
    error == Locked::NotGiven.not_signed()
}

/// Why nothing asked for the passphrase, for the reader and a failed send.
/// Hylki's window can always ask while the app runs, so what is left is an
/// agent told not to take the answer.
pub(super) fn cannot_ask() -> String {
    i18n("gpg-agent could not ask for the passphrase, and no-allow-loopback-pinentry in gpg-agent.conf keeps it from being asked for here.")
}

impl Locked {
    /// What the sender reads when the message was not signed for it.
    pub(super) fn not_signed(self) -> String {
        match self {
            Locked::NotGiven => {
                i18n("The passphrase prompt was canceled, so the message was not signed.")
            }
            Locked::CannotAsk => cannot_ask(),
        }
    }
}
