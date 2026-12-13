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
    let home = match &gpg.home {
        Some(h) => h.clone(),
        None => crate::desktop::platform::home()?.join(".gnupg"),
    };
    if !home.is_dir() || writable(&home) || super::agent_answers(gpg.home.clone()) {
        return None;
    }
    Some(blocked(
        repackaged_by_flatpark(),
        std::env::var("FLATPAK_ID").unwrap_or_else(|_| crate::APP_ID.to_string()),
    ))
}

fn blocked(flatpark: bool, app_id: String) -> AgentBlocked {
    let message = if flatpark {
        i18n(
            "This copy of Hylki is FlatPark’s repackage, which makes ~/.gnupg read-only, so GnuPG cannot start its agent and your secret keys cannot be used. To allow it, run this in a terminal and restart Hylki:",
        )
    } else {
        i18n(
            "~/.gnupg is read-only in Hylki’s sandbox, so GnuPG cannot start its agent and your secret keys cannot be used. To allow it, run this in a terminal and restart Hylki:",
        )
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
    let b = blocked(true, "co.hyprlab.Hylki.Beta".into());
    assert!(b.message.contains("FlatPark"));
    assert_eq!(
        b.command,
        "flatpak override --user --filesystem=~/.gnupg co.hyprlab.Hylki.Beta"
    );
    assert!(!blocked(false, "co.hyprlab.Hylki".into()).message.contains("FlatPark"));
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
