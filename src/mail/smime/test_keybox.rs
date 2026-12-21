//! A throwaway gpgsm keybox for tests, here and in the composer's.

use std::io::Write;
use std::process::Command;

use super::Gpgsm;

thread_local! {
    static STANDS_IN: std::cell::RefCell<Option<Gpgsm>> = const { std::cell::RefCell::new(None) };
}

/// Until the test ends, `gpgsm` is the user's own for code on this thread.
pub(crate) fn stand_in(gpgsm: &Gpgsm) {
    STANDS_IN.with(|s| *s.borrow_mut() = Some(gpgsm.clone()));
}

pub(super) fn standing_in() -> Option<Gpgsm> {
    STANDS_IN.with(|s| s.borrow().clone())
}

/// Stops the keybox's gpg-agent and removes it, also when the test
/// fails: a live agent would outlast the test run.
pub(crate) struct DropKeybox(pub(crate) std::path::PathBuf);

impl Drop for DropKeybox {
    fn drop(&mut self) {
        let _ = Command::new("gpgconf")
            .env("GNUPGHOME", &self.0)
            .args(["--kill", "all"])
            .status();
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A throwaway keybox holding a self-signed certificate that gpgsm
/// trusts, its subject and address given by `name` as gpgsm's
/// parameter lines, or `None` without gpgsm.
pub(crate) fn keybox(home: &std::path::Path, name: &str, keyboxd: bool) -> Option<Gpgsm> {
    let gpgsm = Gpgsm::at(home.to_path_buf());
    if gpgsm.command().arg("--version").output().is_err() {
        return None;
    }
    let _ = std::fs::remove_dir_all(home);
    std::fs::create_dir_all(home).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(home, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    if keyboxd {
        std::fs::write(home.join("common.conf"), "use-keyboxd\n").unwrap();
    }
    let params = home.join("params");
    std::fs::write(
        &params,
        format!(
            "Key-Type: RSA\nKey-Length: 2048\nKey-Usage: sign, encrypt\nSerial: random\n{name}\n"
        ),
    )
    .unwrap();
    let cert = home.join("cert.der");
    // An empty passphrase, as an empty line, through loopback: no
    // pinentry in a test. A closed stdin instead leaves a key that
    // gpg-agent later calls corrupted.
    let mut gen = gpgsm
        .command()
        .args(["--pinentry-mode", "loopback", "--passphrase-fd", "0"])
        .arg("--generate-key")
        .arg("-o")
        .arg(&cert)
        .arg(&params)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    gen.stdin.take().unwrap().write_all(b"\n").unwrap();
    assert!(gen.wait().unwrap().success(), "certificate made");
    assert!(gpgsm
        .command()
        .arg("--import")
        .arg(&cert)
        .output()
        .unwrap()
        .status
        .success());
    let listing = gpgsm
        .command()
        .args(["--with-colons", "-K"])
        .output()
        .unwrap();
    let fpr = String::from_utf8_lossy(&listing.stdout)
        .lines()
        .find(|l| l.starts_with("fpr:"))
        .and_then(|l| l.split(':').nth(9).map(str::to_string))
        .expect("a secret key");
    std::fs::write(home.join("trustlist.txt"), format!("{fpr} S relax\n")).unwrap();
    Some(gpgsm)
}
