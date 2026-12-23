//! OpenPGP (#133), first slice: decrypt and verify what arrives, through the
//! user's own GnuPG — `gpg` on the path, the keyring in `~/.gnupg`, the agent
//! (and its pinentry) for passphrases, or a window of Hylki's where that has
//! none that works. Hylki never sees a secret key and never
//! writes anything decrypted to disk: the worker renders a decrypted message
//! straight to the reader and leaves the cache alone.
//!
//! What is recognised: PGP/MIME (RFC 3156) `multipart/encrypted` and
//! `multipart/signed`, and the older inline forms — an armoured
//! `-----BEGIN PGP MESSAGE-----` or a clear-signed block in the text body.
//! Signing and encrypting outgoing mail, and key management, came in later
//! slices.
//!
//! This file runs gpg; recognising and unwrapping incoming mail is in
//! `inbound`, reading gpg's status lines in `status`, the keyring in `keys`,
//! signing and encrypting in `outbound`.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use super::passphrase::{Locked, Mode, Purpose, SecretKey};

mod agent;
pub(crate) mod autocrypt;
mod blocked;
pub(crate) mod clearing;
mod details;
pub(crate) mod discovery;
mod inbound;
mod keys;
pub(crate) mod learn;
mod outbound;
mod prompt;
#[cfg(test)]
mod prompt_tests;
mod status;
#[cfg(test)]
mod tests;
mod v6;

pub(crate) use agent::stop as stop_own_agent;
pub(in crate::mail) use agent::takes_passphrase;
pub(crate) use blocked::{agent_blocked, import_blocked, AgentBlocked};
pub(crate) use details::{key_details, KeyDetails, KeyPart, PartState};
#[cfg(test)]
pub(crate) use inbound::Shape;
pub(crate) use inbound::{detect, is_encrypted, legacy_display_part, unwrap_message, Unwrapped};
pub(in crate::mail) use inbound::{
    from_address, key_carries, looks_like_mime, protected_subject, signed_bytes, text_entity,
};
pub(crate) use keys::{
    delete_key, export_public, fetch_key, generate_key, import_keys, key_by_fingerprint,
    fingerprint_markup, key_display, list_keys, public_key_for, same_fingerprint,
    secret_key_by_fingerprint, secret_key_for, still_unchecked, trust_key, ImportSummary, KeyInfo,
    KeyValidity,
};
pub(crate) use outbound::{encrypt, sign_detached, Recipient};
pub(crate) use prompt::new_open;
pub(in crate::mail) use prompt::{cancelled, held};

/// A GnuPG to talk to: the system one by default, or one with its own home
/// directory (tests build a throwaway keyring).
#[derive(Debug, Clone, Default)]
pub(crate) struct Gpg {
    /// `GNUPGHOME` for the child process; `None` = the user's own.
    home: Option<PathBuf>,
}

impl Gpg {
    /// The user's GnuPG (honouring `HYLKI_GNUPGHOME`, for trying an
    /// alternative keyring without touching the real one).
    pub(crate) fn system() -> Gpg {
        Gpg {
            home: std::env::var_os("HYLKI_GNUPGHOME").map(PathBuf::from),
        }
    }

    /// A throwaway keyring in `home`, made 0700 when it is new, for tests.
    #[cfg(test)]
    pub(crate) fn at(home: PathBuf) -> Gpg {
        Gpg::private_home(home).expect("a test keyring")
    }

    /// Hylki's own keyring for keys it found itself: from Autocrypt
    /// headers, gossip and WKD. They are kept out of the user's keyring
    /// because nobody chose them, and a key there is one gpg would pick
    /// for that address everywhere else too. `None` without a data
    /// directory.
    pub(crate) fn discovered() -> Option<Gpg> {
        Gpg::system().found_keyring()
    }

    /// The keyring of found keys that goes with this one: beside an
    /// alternative home (`HYLKI_GNUPGHOME`, a test's), so a trial keyring
    /// keeps its discoveries to itself, else in Hylki's data directory.
    fn found_home(&self) -> Option<PathBuf> {
        match &self.home {
            Some(h) => Some(h.join("hylki-discovered")),
            None => Some(crate::config::data_base()?.join("hylki/discovered-keys")),
        }
    }

    /// [`Gpg::found_home`]'s keyring, made if it is not there yet.
    pub(crate) fn found_keyring(&self) -> Option<Gpg> {
        clearing::wait();
        Gpg::private_home(self.found_home()?)
    }

    /// [`Gpg::found_home`]'s keyring, if anything was ever found.
    pub(crate) fn found_keyring_if_any(&self) -> Option<Gpg> {
        clearing::wait();
        let home = self.found_home().filter(|h| h.is_dir())?;
        Some(Gpg { home: Some(home) })
    }

    /// A keyring in `home`, made first when it is new.
    fn private_home(home: PathBuf) -> Option<Gpg> {
        private_home(&home).then_some(Gpg { home: Some(home) })
    }

    fn command(&self) -> Command {
        let mut c = Command::new("gpg");
        // `--batch` keeps gpg off the terminal; the agent still asks for a
        // passphrase through pinentry, which is exactly the prompt we want.
        c.args([
            "--batch",
            "--no-tty",
            "--status-fd",
            "2",
            "--exit-on-status-write-error",
        ]);
        if let Some(h) = &self.home {
            c.env("GNUPGHOME", h);
        }
        sandbox_free_env(&mut c);
        c.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        c
    }
}

/// Make a GnuPG home of Hylki's own, 0700, when it is new. gpg refuses a
/// home others can read, and making the directory here rather than letting
/// gpg do it keeps a new gpg from setting it up for keyboxd, a daemon per
/// keyring that would outlive every lookup.
pub(in crate::mail) fn private_home(home: &std::path::Path) -> bool {
    if home.is_dir() {
        return true;
    }
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    if let Err(e) = builder.create(home) {
        tracing::warn!(target: "hylki::pgp", "cannot make {}: {e}", home.display());
        return false;
    }
    true
}

/// Keep out of a GnuPG tool's environment the variables that name a place
/// inside the Flatpak sandbox (#759). gpg passes them on to the host's
/// gpg-agent for pinentry, which then cannot reach the session bus at
/// `/run/flatpak/bus`, drops its dialog for a terminal it does not have,
/// and fails with "Inappropriate ioctl for device". Without them the agent
/// uses the ones it was started with.
///
/// Only while an agent is listening, though (#792). With none, as on a
/// Fedora login where nothing has run gpg yet, gpg starts one inside the
/// sandbox, and that agent's pinentry needs the sandbox's bus to reach
/// the desktop's password prompt.
pub(crate) fn sandbox_free_env(c: &mut Command) {
    let mut agent_checked = None;
    for name in SANDBOX_PATHS {
        if std::env::var_os(name).is_some_and(|v| names_sandbox(&v.to_string_lossy()))
            && *agent_checked.get_or_insert_with(|| agent_listening(c))
        {
            c.env_remove(name);
        }
    }
}

/// Whether a gpg-agent answers on the socket the command's gpg would use.
fn agent_listening(c: &Command) -> bool {
    let home = c
        .get_envs()
        .find(|(k, _)| *k == "GNUPGHOME")
        .and_then(|(_, v)| v.map(PathBuf::from));
    agent_answers(home)
}

/// Whether a gpg-agent answers for a `GNUPGHOME` (`None` = the default).
fn agent_answers(home: Option<PathBuf>) -> bool {
    agent_socket(home).is_some_and(|s| std::os::unix::net::UnixStream::connect(s).is_ok())
}

/// The agent socket for a `GNUPGHOME` (`None` = the default), asked of
/// gpgconf once per home: a home other than the default has its socket
/// under a hashed name.
fn agent_socket(home: Option<PathBuf>) -> Option<PathBuf> {
    use std::collections::HashMap;
    use std::sync::Mutex;
    static SOCKETS: Mutex<Option<HashMap<Option<PathBuf>, Option<PathBuf>>>> = Mutex::new(None);
    let mut sockets = SOCKETS.lock().unwrap_or_else(|e| e.into_inner());
    sockets
        .get_or_insert_with(HashMap::new)
        .entry(home.clone())
        .or_insert_with(|| {
            let mut c = Command::new("gpgconf");
            if let Some(h) = &home {
                c.env("GNUPGHOME", h);
            }
            let out = c
                .args(["--list-dirs", "agent-socket"])
                .stderr(Stdio::null())
                .output()
                .ok()?;
            let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
            (out.status.success() && !path.is_empty()).then(|| PathBuf::from(path))
        })
        .clone()
}

/// The variables gpg hands the agent for pinentry that hold a path.
const SANDBOX_PATHS: [&str; 2] = ["DBUS_SESSION_BUS_ADDRESS", "XAUTHORITY"];

/// Whether a value points inside the sandbox, where the host cannot follow.
fn names_sandbox(value: &str) -> bool {
    value.contains("/run/flatpak/")
}

/// Whether a `gpg` answers at all. Checked once per process.
pub(crate) fn available() -> bool {
    static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        Command::new("gpg")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    })
}

/// What one gpg run produced.
#[derive(Debug, Default)]
struct Run {
    stdout: Vec<u8>,
    /// The `[GNUPG:] …` machine lines, prefix stripped.
    status_lines: Vec<String>,
    /// The last human line gpg printed, for a failure nobody parsed.
    detail: Option<String>,
    /// Every human line, `gpg: ` stripped, for a caller that knows which
    /// one names the cause.
    said: Vec<String>,
}

/// Run gpg with `input` on stdin and, for a detached verification, the
/// signature in a temporary file (gpg takes the signature as a path and the
/// data on stdin; the other way round is not offered).
fn run(gpg: &Gpg, args: &[&str], input: &[u8], detached_sig: Option<&[u8]>) -> Run {
    run_as(gpg, Mode::Agent, args, input, detached_sig)
}

/// Run gpg for something that needs a secret key of the user's, whose
/// passphrase is asked for if it has one. `key` finds the key to name when
/// Hylki does the asking. Returned with why the key stayed locked, if it did.
fn run_with_key(
    gpg: &Gpg,
    purpose: Purpose,
    args: &[&str],
    input: &[u8],
    key: impl Fn(&Run) -> Option<SecretKey>,
) -> (Run, Option<Locked>) {
    let unlocked = super::passphrase::unlock(
        &gpg.home,
        purpose,
        |mode| run_as(gpg, mode, args, input, None),
        |out| prompt::outcome(&out.status_lines),
        key,
    );
    (unlocked.run, unlocked.locked)
}

/// [`run`], with the passphrase from where `mode` says.
fn run_as(
    gpg: &Gpg,
    mode: Mode,
    args: &[&str],
    input: &[u8],
    detached_sig: Option<&[u8]>,
) -> Run {
    let mut cmd = gpg.command();
    // Kept open until gpg has it.
    let _passphrase = match mode.apply(&mut cmd) {
        Ok(pipe) => pipe,
        Err(e) => {
            return Run {
                detail: Some(format!("gpg: {e}")),
                ..Default::default()
            }
        }
    };
    cmd.args(args);
    let sig_path = detached_sig.map(|sig| {
        let path = std::env::temp_dir().join(format!(
            "vireo-sig-{}-{}.asc",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::write(&path, sig);
        path
    });
    if let Some(p) = &sig_path {
        cmd.arg(p);
        cmd.arg("-");
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            if let Some(p) = &sig_path {
                let _ = std::fs::remove_file(p);
            }
            return Run {
                detail: Some(format!("gpg: {e}")),
                ..Default::default()
            };
        }
    };
    // Feed stdin from a thread: gpg may start writing before it has read
    // everything, and a pipe full both ways is a deadlock.
    let stdin = child.stdin.take();
    let input = input.to_vec();
    let feeder = std::thread::spawn(move || {
        if let Some(mut s) = stdin {
            let _ = s.write_all(&input);
        }
    });
    let output = child.wait_with_output();
    let _ = feeder.join();
    if let Some(p) = &sig_path {
        let _ = std::fs::remove_file(p);
    }
    let Ok(output) = output else {
        return Run {
            detail: Some("gpg: no output".into()),
            ..Default::default()
        };
    };
    let stderr = String::from_utf8_lossy(&output.stderr);
    // A lock left by a gpg or keyboxd that is no longer serving it makes
    // every call wait about ten seconds and then fail (#316); say so at a
    // level the exported log keeps.
    if let Some(line) = stderr.lines().find(|l| l.contains("waiting for lock")) {
        tracing::warn!(
            target: "hylki::pgp",
            "gpg {} waited on a keyring lock: {}",
            args.last().copied().unwrap_or(""),
            line.trim_start_matches("gpg: ").trim()
        );
    }
    let mut status_lines = Vec::new();
    let mut detail = None;
    let mut said = Vec::new();
    for line in stderr.lines() {
        if let Some(s) = line.strip_prefix("[GNUPG:] ") {
            status_lines.push(s.to_string());
        } else if !line.trim().is_empty() {
            let l = line.trim_start_matches("gpg: ").trim().to_string();
            tracing::debug!(target: "hylki::pgp", "gpg: {l}");
            // An import ends with its tally, so a failed one reported
            // "secret keys read: 1" instead of why it failed (#792).
            if !is_tally(&l) {
                detail = Some(l.clone());
            }
            said.push(l);
        }
    }
    for s in &status_lines {
        tracing::debug!(target: "hylki::pgp", "[GNUPG:] {s}");
    }
    Run {
        stdout: output.stdout,
        status_lines,
        detail,
        said,
    }
}

/// A line of the counts gpg prints after an import, as in
/// "secret keys read: 1": words, a colon, a number.
fn is_tally(line: &str) -> bool {
    line.rsplit_once(": ").is_some_and(|(label, n)| {
        !n.is_empty()
            && n.bytes().all(|b| b.is_ascii_digit())
            && label.chars().all(|c| c.is_alphabetic() || c == ' ' || c == '-')
    })
}

/// The key ids an encrypted message names (all zeros for a hidden
/// recipient), without decrypting it. For tests.
#[cfg(test)]
pub(crate) fn encrypted_to(gpg: &Gpg, armored: &[u8]) -> Vec<String> {
    run(gpg, &["--list-only", "--decrypt"], armored, None)
        .status_lines
        .iter()
        .filter_map(|l| l.strip_prefix("ENC_TO "))
        .map(|r| r.split(' ').next().unwrap_or("").to_string())
        .collect()
}

/// Stop the daemons a test keyring started, and remove it. For tests.
#[cfg(test)]
pub(crate) fn drop_test_keyring(home: &std::path::Path) {
    let _ = Command::new("gpgconf")
        .env("GNUPGHOME", home)
        .args(["--kill", "all"])
        .status();
    let _ = std::fs::remove_dir_all(home);
}

#[test]
fn only_sandbox_paths_are_dropped() {
    assert!(names_sandbox("unix:path=/run/flatpak/bus"));
    assert!(names_sandbox("/run/flatpak/Xauthority"));
    assert!(!names_sandbox("unix:path=/run/user/1000/bus"));
    assert!(!names_sandbox("/home/me/.Xauthority"));
}
