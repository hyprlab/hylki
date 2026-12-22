//! The keybox signed mail is checked with (#847): Hylki's own, beside the
//! user's. gpgsm stores the certificate of every signature it looks at, also
//! of one that does not match, and in the user's keybox a stranger's
//! certificate could then be the one found for a correspondent's address.
//!
//! It trusts the certificate authorities the user listed in `trustlist.txt`
//! and those the system trusts for email. gpgsm trusts none by itself, so
//! without them hardly any signature would check out.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};

use super::Gpgsm;

/// Where distributions keep the authorities trusted for email, for a system
/// without p11-kit's `trust`. Debian and Ubuntu have one list for every use.
const BUNDLES: [&str; 3] = [
    "/etc/pki/ca-trust/extracted/pem/email-ca-bundle.pem",
    "/etc/ca-certificates/extracted/email-ca-bundle.pem",
    "/etc/ssl/certs/ca-certificates.crt",
];

/// The keyboxes brought up to date by this process, for [`stop`].
static USED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// The keybox to check signatures with, for the user whose GnuPG is `user`:
/// made if it is new, and brought up to date when what it is made from has
/// changed. `None` without gpgsm or a data directory.
pub(crate) fn checking(user: &Gpgsm) -> Option<Gpgsm> {
    if !super::available() {
        return None;
    }
    checking_with(user, system_authorities())
}

pub(super) fn checking_with(user: &Gpgsm, authorities: &[u8]) -> Option<Gpgsm> {
    let home = match &user.home {
        Some(h) => h.join("hylki-smime"),
        None => crate::config::data_base()?.join("hylki/smime"),
    };
    let mut used = USED.lock().unwrap_or_else(|e| e.into_inner());
    let private = crate::mail::pgp::private_home(&home).then(|| Gpgsm {
        home: Some(home.clone()),
    })?;
    update(&private, &home, user, authorities);
    if !used.contains(&home) {
        used.push(home);
    }
    Some(private)
}

/// Stop the agent and dirmngr that gpgsm started for these keyboxes. They
/// serve nobody else, and would otherwise outlive the app. A keybox being
/// filled right now is left, rather than keeping the user waiting to quit.
pub(crate) fn stop() {
    let Ok(mut used) = USED.try_lock() else {
        return;
    };
    for home in used.drain(..) {
        gpgconf(&home, &["--kill", "all"]);
    }
}

fn gpgconf(home: &Path, args: &[&str]) {
    let _ = Command::new("gpgconf")
        .env("GNUPGHOME", home)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Fill the keybox from the system's authorities and the user's own GnuPG,
/// unless nothing there has changed since the last time.
fn update(private: &Gpgsm, home: &Path, user: &Gpgsm, authorities: &[u8]) {
    let theirs = user_home(user);
    let from = |name: &str| theirs.as_ref().map(|h| h.join(name));
    let sources = [
        from("trustlist.txt"),
        from("pubring.kbx"),
        from("public-keys.d/pubring.db"),
        from("dirmngr.conf"),
        Some(PathBuf::from("/etc/gnupg/trustlist.txt")),
    ];
    let mut stamp = format!("2 {}\n", sha1_hex(authorities));
    for path in sources.iter().flatten() {
        let seen = std::fs::metadata(path)
            .ok()
            .map(|m| (m.len(), m.modified().ok()));
        stamp.push_str(&format!("{seen:?}\n"));
    }
    let stamp_file = home.join("hylki-stamp");
    if std::fs::read_to_string(&stamp_file).is_ok_and(|s| s == stamp) {
        return;
    }
    let read = |p: PathBuf| std::fs::read_to_string(p).unwrap_or_default();
    let list = trust_list(
        &from("trustlist.txt").map(read).unwrap_or_default(),
        &read(PathBuf::from("/etc/gnupg/trustlist.txt")),
        &pem_fingerprints(authorities),
    );
    let mut written = std::fs::write(home.join("trustlist.txt"), list)
        // The agent offers to trust an unknown authority by default: a
        // dialog asking that would come up for any mail anyone signed.
        .and_then(|()| std::fs::write(home.join("gpg-agent.conf"), "no-allow-mark-trusted\n"));
    // A proxy the user needs to reach the revocation lists is set there.
    if let Some(conf) = from("dirmngr.conf").filter(|p| p.is_file()) {
        written = written.and_then(|()| std::fs::copy(conf, home.join("dirmngr.conf")).map(drop));
    }
    if let Err(e) = written {
        tracing::warn!(target: "hylki::smime", "cannot set up {}: {e}", home.display());
        return;
    }
    if !authorities.is_empty() {
        super::run(private, &["--import"], authorities);
    }
    // The user's keybox may hold an authority's intermediate certificate
    // that a sender left out of the signature.
    if theirs.as_ref().is_some_and(|h| h.is_dir()) {
        // Armored, as gpgsm puts only the first certificate in a binary export.
        let own = super::run(user, &["--armor", "--export"], b"").stdout;
        if !own.is_empty() {
            super::run(private, &["--import"], &own);
        }
    }
    // The agent read the old list, if it is running.
    gpgconf(home, &["--kill", "gpg-agent"]);
    super::standing::forget();
    if let Err(e) = std::fs::write(&stamp_file, stamp) {
        tracing::warn!(target: "hylki::smime", "cannot write {}: {e}", stamp_file.display());
    }
}

/// The user's GnuPG directory, as gpgsm finds it.
fn user_home(user: &Gpgsm) -> Option<PathBuf> {
    user.home
        .clone()
        .or_else(|| std::env::var_os("GNUPGHOME").map(PathBuf::from))
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".gnupg")))
}

/// The `trustlist.txt` to use: the user's own lines, those of the system's
/// GnuPG where the user's file asks for them or there is none, and the
/// authorities trusted for email. One the user or the administrator already
/// has a line for is left to it: `!` before a fingerprint says it is not
/// trusted.
fn trust_list(users: &str, gnupgs: &str, authorities: &[String]) -> String {
    let lines = |text: &str| -> Vec<String> {
        text.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#') && *l != "include-default")
            .map(str::to_string)
            .collect()
    };
    let mut out = lines(users);
    if out.is_empty() || users.lines().any(|l| l.trim() == "include-default") {
        out.extend(lines(gnupgs));
    }
    let named: HashSet<String> = lines(users)
        .iter()
        .chain(&lines(gnupgs))
        .filter_map(|l| l.split_whitespace().next())
        .map(|f| {
            f.trim_start_matches('!')
                .replace(':', "")
                .to_ascii_uppercase()
        })
        .collect();
    out.extend(
        authorities
            .iter()
            .filter(|f| !named.contains(*f))
            // "relax" as GnuPG's own list has it: some public roots miss an
            // extension that gpgsm otherwise insists on.
            .map(|f| format!("{f} S relax")),
    );
    out.push(String::new());
    out.join("\n")
}

/// The SHA-1 fingerprint of each certificate in a PEM bundle, which is how
/// `trustlist.txt` names them.
fn pem_fingerprints(pem: &[u8]) -> Vec<String> {
    const END: &str = "-----END CERTIFICATE-----";
    String::from_utf8_lossy(pem)
        .split("-----BEGIN CERTIFICATE-----")
        .skip(1)
        .filter_map(|block| block.split(END).next())
        .filter_map(|b64| {
            let clean: String = b64.split_whitespace().collect();
            crate::encoding::base64_decode(&clean)
        })
        .map(|der| sha1_hex(&der))
        .collect()
}

fn sha1_hex(bytes: &[u8]) -> String {
    use sha1::{Digest, Sha1};
    Sha1::digest(bytes)
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect()
}

/// The certificate authorities this system trusts for email, as PEM. Asked
/// of p11-kit first: it knows what the administrator added or blocked, and
/// inside a Flatpak it answers for the host.
fn system_authorities() -> &'static [u8] {
    static FOUND: OnceLock<Vec<u8>> = OnceLock::new();
    FOUND.get_or_init(|| {
        if let Some(pem) = p11_kit_authorities() {
            return pem;
        }
        BUNDLES
            .iter()
            .find_map(|p| std::fs::read(p).ok().filter(|b| !b.is_empty()))
            .unwrap_or_else(|| {
                tracing::warn!(target: "hylki::smime", "no certificate authorities found on this system");
                Vec::new()
            })
    })
}

fn p11_kit_authorities() -> Option<Vec<u8>> {
    // `trust` writes only to a file, and not over one that is there: into a
    // directory of our own, since what it holds is trusted.
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("hylki-ca-{}-{nanos}", std::process::id()));
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&dir).ok()?;
    let file = dir.join("email.pem");
    let done = Command::new("trust")
        .args([
            "extract",
            "--filter=ca-anchors",
            "--purpose=email",
            "--format=pem-bundle",
        ])
        .arg(&file)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let pem = std::fs::read(&file).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    (done.is_ok_and(|s| s.success()) && !pem.is_empty()).then_some(pem)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_the_user_wrote_about_an_authority_wins() {
        let a = "A".repeat(40);
        let b = "B".repeat(40);
        let c = "C".repeat(40);
        let colons = format!("!{}", vec!["AA"; 20].join(":"));
        let list = trust_list(
            &format!("# mine\n{colons} S\n"),
            &format!("{b} S\n"),
            &[a.clone(), b.clone(), c.clone()],
        );
        // Marked as not trusted by the user, whatever the system says.
        assert!(!list.contains(&format!("{a} S relax")), "{list}");
        assert!(list.contains(&colons), "{list}");
        // GnuPG's own list is not asked for, but still has the say on what
        // it names.
        assert!(!list.contains(&b), "{list}");
        assert!(list.contains(&format!("{c} S relax")), "{list}");

        let list = trust_list("include-default\n", &format!("{b} S\n"), &[]);
        assert!(list.contains(&b), "{list}");
        assert!(!list.contains("include-default"), "{list}");
        let list = trust_list("", &format!("{b} S\n"), &[]);
        assert!(list.contains(&b), "{list}");
    }

    #[test]
    fn a_bundle_gives_one_fingerprint_per_certificate() {
        let pem = "# A name\n-----BEGIN CERTIFICATE-----\nYWJj\n-----END CERTIFICATE-----\n\
                   -----BEGIN CERTIFICATE-----\nYWJj\n-----END CERTIFICATE-----\n";
        assert_eq!(
            pem_fingerprints(pem.as_bytes()),
            vec!["A9993E364706816ABA3E25717850C26C9CD0D89D"; 2]
        );
    }
}
