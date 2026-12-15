//! Telling the user why their secret keys cannot be used when the sandbox
//! keeps gpg from starting an agent (#792).
//!
//! With no gpg-agent on the host, gpg in the Flatpak starts one itself, and
//! that needs to write a lock file into `~/.gnupg`. Our manifest grants it
//! read-write, but FlatPark repackages the app with it read-only, and an
//! override can do the same. gpg then reports only "No secret key", which
//! reads as a missing key rather than a permission, so the condition is
//! checked directly and the way out named.

use std::path::{Path, PathBuf};

use super::Gpg;
use crate::i18n::i18n;

/// Why gpg cannot reach a secret key, and the command that lets it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AgentBlocked {
    pub(crate) message: String,
    pub(crate) command: String,
}

impl AgentBlocked {
    /// The message and the command as one text, for a place with room for
    /// one line of error only.
    pub(crate) fn one_line(&self) -> String {
        format!("{} {}", self.message, self.command)
    }
}

/// `Some` when this gpg runs in the Flatpak sandbox with its home read-only
/// and no agent to talk to: every use of a secret key fails there.
pub(crate) fn agent_blocked(gpg: &Gpg) -> Option<AgentBlocked> {
    if !crate::desktop::platform::is_flatpak() {
        return None;
    }
    if !read_only_home(gpg) || super::agent_answers(gpg.home.clone()) {
        return None;
    }
    Some(blocked(Blocks::Agent, repackaged_by_flatpark(), app_id()))
}

/// `Some` when this gpg runs in the Flatpak sandbox with its home read-only,
/// for an import that failed: gpg cannot write the keyring there, agent or
/// no agent, and says only how many keys it read.
pub(crate) fn import_blocked(gpg: &Gpg) -> Option<AgentBlocked> {
    read_only_home(gpg).then(|| blocked(Blocks::Import, repackaged_by_flatpark(), app_id()))
}

fn read_only_home(gpg: &Gpg) -> bool {
    if !crate::desktop::platform::is_flatpak() {
        return false;
    }
    let home = match &gpg.home {
        Some(h) => h.clone(),
        None => match crate::desktop::platform::home() {
            Some(h) => h.join(".gnupg"),
            None => return false,
        },
    };
    home.is_dir() && !writable(&home)
}

fn app_id() -> String {
    std::env::var("FLATPAK_ID").unwrap_or_else(|_| crate::APP_ID.to_string())
}

/// What the read-only home stops.
#[derive(Clone, Copy)]
enum Blocks {
    Agent,
    Import,
}

fn blocked(what: Blocks, flatpark: bool, app_id: String) -> AgentBlocked {
    let message = match (what, flatpark) {
        (Blocks::Agent, true) => i18n(
            "This copy of Hylki is FlatPark’s repackage, which makes ~/.gnupg read-only, so GnuPG cannot start its agent and your secret keys cannot be used. To allow it, run this in a terminal and restart Hylki:",
        ),
        (Blocks::Agent, false) => i18n(
            "~/.gnupg is read-only in Hylki’s sandbox, so GnuPG cannot start its agent and your secret keys cannot be used. To allow it, run this in a terminal and restart Hylki:",
        ),
        (Blocks::Import, true) => i18n(
            "This copy of Hylki is FlatPark’s repackage, which makes ~/.gnupg read-only, so GnuPG cannot save the key. To allow it, run this in a terminal and restart Hylki:",
        ),
        (Blocks::Import, false) => i18n(
            "~/.gnupg is read-only in Hylki’s sandbox, so GnuPG cannot save the key. To allow it, run this in a terminal and restart Hylki:",
        ),
    };
    AgentBlocked {
        message,
        command: format!("flatpak override --user --filesystem=~/.gnupg {app_id}"),
    }
}

/// Whether the process may write into `dir`. A read-only bind mount fails
/// with EROFS whatever the permission bits say.
fn writable(dir: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(path) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
        return true;
    };
    // SAFETY: `path` is a valid NUL-terminated string for the whole call.
    unsafe { libc::access(path.as_ptr(), libc::W_OK) == 0 }
}

/// Whether this Flatpak was built by FlatPark rather than from our
/// manifest. flatpak-builder leaves the manifest it built from in
/// `/app/manifest.json`, and FlatPark's names its own sources.
fn repackaged_by_flatpark() -> bool {
    std::fs::read_to_string(PathBuf::from("/app/manifest.json"))
        .is_ok_and(|m| names_flatpark(&m))
}

fn names_flatpark(manifest: &str) -> bool {
    manifest.to_ascii_lowercase().contains("flatpark")
}

#[test]
fn flatpark_build_is_named_and_the_command_fits_the_app() {
    for what in [Blocks::Agent, Blocks::Import] {
        let b = blocked(what, true, "co.hyprlab.Hylki.Beta".into());
        assert!(b.message.contains("FlatPark"));
        assert_eq!(
            b.command,
            "flatpak override --user --filesystem=~/.gnupg co.hyprlab.Hylki.Beta"
        );
        assert!(!blocked(what, false, "co.hyprlab.Hylki".into()).message.contains("FlatPark"));
    }
    assert!(names_flatpark(r#"{"url": "https://github.com/flatpark/prebuilt/releases/x.tar.xz"}"#));
    assert!(!names_flatpark(r#"{"id": "co.hyprlab.Hylki"}"#));
}

#[test]
fn a_read_only_dir_is_not_writable() {
    let dir = std::env::temp_dir().join(format!("hylki-ro-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(writable(&dir));
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    // root writes anywhere, so only check the refusal as an ordinary user.
    if unsafe { libc::geteuid() } != 0 {
        assert!(!writable(&dir));
    }
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::remove_dir(&dir).unwrap();
}

/// An import into a keyring gpg cannot write ends with its tally, which
/// was all the user saw (#792); the reason has to come through instead.
#[test]
fn a_failed_import_says_why_not_how_many() {
    use std::os::unix::fs::PermissionsExt;
    if !super::available() || unsafe { libc::geteuid() } == 0 {
        return;
    }
    let root = std::env::temp_dir().join(format!("hylki-gpg-ro-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let home = |name: &str| {
        let h = root.join(name);
        std::fs::create_dir_all(&h).unwrap();
        std::fs::set_permissions(&h, std::fs::Permissions::from_mode(0o700)).unwrap();
        Gpg::at(h)
    };
    let theirs = home("theirs");
    let fpr = super::generate_key(&theirs, "Ro", "ro@hylki.invalid", "never", "").expect("key");
    let key = super::export_public(&theirs, &fpr).expect("exported");
    let mine = home("mine");
    super::list_keys(&mine, false);
    let dir = root.join("mine");
    for entry in std::fs::read_dir(&dir).unwrap().flatten() {
        let _ = std::fs::set_permissions(entry.path(), std::fs::Permissions::from_mode(0o400));
    }
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    let r = super::import_keys(&mine, &key);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let _ = std::fs::remove_dir_all(&root);
    let e = r.expect_err("nowhere to write");
    assert!(e.contains("no writable keyring"), "{e}");
}

#[test]
fn import_counts_are_told_from_reasons() {
    assert!(super::is_tally("secret keys read: 1"));
    assert!(super::is_tally("Total number processed: 0"));
    assert!(!super::is_tally("no writable keyring found: Not found"));
    assert!(!super::is_tally("import from '[stdin]' failed: No public key"));
    let said = |v: &[&str]| v.iter().map(|l| l.to_string()).collect::<Vec<_>>();
    let reason = super::keys::import_failure(&said(&[
        "keybox '/tmp/x/pubring.kbx' created",
        "no valid OpenPGP data found.",
        "Total number processed: 0",
    ]));
    assert_eq!(reason.as_deref(), Some("no valid OpenPGP data found."));
}
