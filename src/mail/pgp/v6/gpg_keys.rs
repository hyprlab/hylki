//! Which keys gpg has, so a key in Sequoia's stores that gpg has too stays
//! gpg's (#759).
//!
//! `sq` makes v4 keys unless asked for v6 ones, and keeps them and other
//! people's certificates in its own stores only, where gpg never sees them.
//! Those are Sequoia's to use. A key in both places has always been gpg's
//! in Hylki, and stays so.
//!
//! Listing gpg's keyring is a gpg run, and the store is asked about with
//! every signed message opened, so the answer is kept until the keyring's
//! files change or Hylki changes the keyring itself.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::SystemTime;

use crate::mail::pgp::{run, Gpg};

/// The primary fingerprints in a gpg keyring, in upper-case hex.
#[derive(Debug, Default)]
pub(crate) struct GpgKeys {
    /// Every key gpg has.
    pub(super) public: HashSet<String>,
    /// The ones it has a secret half for, the primary's or a subkey's.
    pub(super) secret: HashSet<String>,
}

/// What a keyring's files looked like when it was listed.
type Stamp = Vec<(PathBuf, SystemTime, u64)>;

/// A keyring's listing, by home directory (`None` for the user's own).
type Listed = HashMap<Option<PathBuf>, (Stamp, Arc<GpgKeys>)>;
static LISTED: LazyLock<Mutex<Listed>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// The keys in `gpg`'s keyring.
pub(crate) fn of(gpg: &Gpg) -> Arc<GpgKeys> {
    let before = home(gpg).map(|h| stamp(&h));
    if let (Some(before), Ok(listed)) = (&before, LISTED.lock()) {
        if let Some((s, keys)) = listed.get(&gpg.home) {
            if s == before {
                return keys.clone();
            }
        }
    }
    let out = run(
        gpg,
        &[
            "--with-colons",
            "--with-fingerprint",
            "--fixed-list-mode",
            "--with-secret",
            "--list-keys",
        ],
        b"",
        None,
    );
    let keys = Arc::new(parse(&String::from_utf8_lossy(&out.stdout)));
    // Stamped again: a first run makes the keyring's files.
    if let (Some(after), Ok(mut listed)) = (home(gpg).map(|h| stamp(&h)), LISTED.lock()) {
        listed.insert(gpg.home.clone(), (after, keys.clone()));
    }
    keys
}

/// Drop what is known of `gpg`'s keyring, after Hylki changed it: two
/// changes within one tick of the file system's clock look like one.
pub(crate) fn forget(gpg: &Gpg) {
    if let Ok(mut listed) = LISTED.lock() {
        listed.remove(&gpg.home);
    }
}

/// The directory `gpg` keeps its keyring in.
fn home(gpg: &Gpg) -> Option<PathBuf> {
    if let Some(home) = &gpg.home {
        return Some(home.clone());
    }
    if let Some(home) = std::env::var_os("GNUPGHOME").filter(|h| !h.is_empty()) {
        return Some(PathBuf::from(home));
    }
    Some(dirs::home_dir()?.join(".gnupg"))
}

/// The time and size of every file a change of keys touches: the keybox
/// or keyboxd's database for public keys, the directory of secret ones.
fn stamp(home: &Path) -> Stamp {
    let mut paths = vec![
        home.join("pubring.kbx"),
        home.join("pubring.gpg"),
        home.join("private-keys-v1.d"),
    ];
    if let Ok(entries) = std::fs::read_dir(home.join("public-keys.d")) {
        paths.extend(
            entries
                .flatten()
                .map(|e| e.path())
                // Lock files come and go with every gpg run.
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("pubring.db") && !n.ends_with(".lock"))
                }),
        );
    }
    paths.sort();
    paths
        .into_iter()
        .filter_map(|p| {
            let meta = std::fs::metadata(&p).ok()?;
            Some((p, meta.modified().ok()?, meta.len()))
        })
        .collect()
}

/// Read `--with-colons --with-secret` output: a `pub` record opens a key,
/// the `fpr` after it names it, and field 15 of a `pub` or `sub` record is
/// set when gpg has that key's secret half (`+`, or a card's serial number).
fn parse(text: &str) -> GpgKeys {
    let mut keys = GpgKeys::default();
    let mut current: Option<String> = None;
    let mut expect_fpr = false;
    let mut has_secret = false;
    for line in text.lines() {
        let f: Vec<&str> = line.split(':').collect();
        let secret = || f.get(14).is_some_and(|s| !s.is_empty());
        match f.first().copied() {
            Some("pub") => {
                current = None;
                expect_fpr = true;
                has_secret = secret();
            }
            Some("fpr") if expect_fpr => {
                expect_fpr = false;
                let fpr = f.get(9).copied().unwrap_or("").to_ascii_uppercase();
                if fpr.is_empty() {
                    continue;
                }
                keys.public.insert(fpr.clone());
                if has_secret {
                    keys.secret.insert(fpr.clone());
                }
                current = Some(fpr);
            }
            Some("sub") => {
                expect_fpr = false;
                if let (Some(fpr), true) = (&current, secret()) {
                    keys.secret.insert(fpr.clone());
                }
            }
            _ => {}
        }
    }
    keys
}

#[test]
fn a_listing_names_the_keys_and_the_secret_ones() {
    let keys = parse(
        "tru::1:1788221519:0:3:1:5\n\
         pub:u:4096:1:AAAAAAAAAAAAAAAA:1788221519:::u:::scSC:::+:::23::0:\n\
         fpr:::::::::AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA:\n\
         uid:u::::1788221519::X::Me <me@hylki.invalid>::::::::::0:\n\
         pub:-:255:22:BBBBBBBBBBBBBBBB:1749985887:::-:::scESC:::::ed25519:::0:\n\
         fpr:::::::::bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb:\n\
         sub:-:255:18:CCCCCCCCCCCCCCCC:1749985887::::::e:::::cv25519::\n\
         fpr:::::::::CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC:\n\
         pub:u:255:22:DDDDDDDDDDDDDDDD:1749985887:::u:::scESC:::::ed25519:::0:\n\
         fpr:::::::::DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD:\n\
         sub:u:255:18:EEEEEEEEEEEEEEEE:1749985887::::::e:::D2760001240103040006123456780000:::cv25519::\n\
         fpr:::::::::EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE:\n",
    );
    let a = "A".repeat(40);
    let b = "B".repeat(40);
    let d = "D".repeat(40);
    assert_eq!(keys.public.len(), 3, "{keys:?}");
    assert!(keys.public.contains(&a) && keys.public.contains(&b) && keys.public.contains(&d));
    // A subkey's fingerprint is not a key's; a secret subkey on a card
    // makes the key the user's all the same.
    assert_eq!(keys.secret.len(), 2, "{keys:?}");
    assert!(keys.secret.contains(&a) && keys.secret.contains(&d));
}
