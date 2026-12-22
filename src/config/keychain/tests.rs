//! The keychain against a stand-in for the system keyring, and one test
//! against a real one.

use super::*;
use std::cell::{Cell, RefCell};

/// A keychain in a new folder of the test's own, removed with it.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let dir = format!("hylki-keychain-{}", crate::rng::nonce(16).unwrap());
        Scratch(std::env::temp_dir().join(dir))
    }

    fn path(&self) -> PathBuf {
        self.0.join("hylki/keyrings/hylki.keyring")
    }

    /// A Hylki of its own on this keychain.
    fn keychain(&self) -> Keychain {
        Keychain::new(self.path())
    }

    /// The keychains put aside.
    fn aside(&self) -> usize {
        std::fs::read_dir(self.path().parent().unwrap())
            .unwrap()
            .filter(|f| {
                let name = f.as_ref().unwrap().file_name();
                name.to_string_lossy().contains(".unreadable-")
            })
            .count()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Default)]
struct FakeKeyring {
    key: RefCell<Option<String>>,
    /// Answers with an error.
    down: Cell<bool>,
    /// Keeps something else than it was given.
    mangles: bool,
}

impl KeyStore for FakeKeyring {
    fn read(&self) -> Result<Option<String>, Problem> {
        if self.down.get() {
            return Err("down".into());
        }
        Ok(self.key.borrow().clone())
    }

    fn store(&self, key: &str) -> Result<(), Problem> {
        let key = if self.mangles { "other" } else { key };
        *self.key.borrow_mut() = Some(key.to_owned());
        Ok(())
    }
}

fn changes(list: &[(&str, Option<&str>)]) -> Changes {
    list.iter()
        .map(|(key, secret)| (key.to_string(), secret.map(str::to_owned)))
        .collect()
}

const ADA: &str = "ada@example.org";

#[test]
fn keeps_replaces_and_deletes() {
    let (dir, keys) = (Scratch::new(), FakeKeyring::default());
    let mut k = dir.keychain();
    k.apply(&keys, changes(&[(ADA, Some("one")), ("smtp:a", Some("s"))]))
        .unwrap();
    k.apply(&keys, changes(&[(ADA, Some("two"))])).unwrap();
    // Read back by another Hylki, so from the file.
    let mut other = dir.keychain();
    assert_eq!(other.get(&keys, ADA).unwrap().as_deref(), Some("two"));
    k.apply(&keys, changes(&[(ADA, None)])).unwrap();
    assert_eq!(other.get(&keys, ADA).unwrap(), None);
    assert_eq!(other.get(&keys, "smtp:a").unwrap().as_deref(), Some("s"));
}

#[test]
fn an_unchanged_secret_is_not_written_again() {
    let (dir, keys) = (Scratch::new(), FakeKeyring::default());
    let mut k = dir.keychain();
    k.apply(&keys, changes(&[(ADA, Some("one"))])).unwrap();
    let before = stamp(&dir.path());
    k.apply(&keys, changes(&[(ADA, Some("one")), ("gone", None)]))
        .unwrap();
    assert_eq!(stamp(&dir.path()), before);
}

/// The beta runs beside a stable install, on the same file.
#[test]
fn two_hylkis_do_not_write_over_each_other() {
    let (dir, keys) = (Scratch::new(), FakeKeyring::default());
    let (mut a, mut b) = (dir.keychain(), dir.keychain());
    a.apply(&keys, changes(&[("a", Some("1"))])).unwrap();
    b.apply(&keys, changes(&[("b", Some("2"))])).unwrap();
    a.apply(&keys, changes(&[("c", Some("3"))])).unwrap();
    for (key, secret) in [("a", "1"), ("b", "2"), ("c", "3")] {
        assert_eq!(b.get(&keys, key).unwrap().as_deref(), Some(secret));
    }
    assert_eq!(dir.aside(), 0);
}

/// A Hylki that hangs with the keychain in use does not hang the others.
#[test]
fn a_held_lock_is_not_waited_for_without_end() {
    let (dir, keys) = (Scratch::new(), FakeKeyring::default());
    let one = changes(&[(ADA, Some("one"))]);
    let held = lock(&dir.path()).unwrap();
    assert!(dir.keychain().apply(&keys, one.clone()).is_err());
    drop(held);
    dir.keychain().apply(&keys, one).unwrap();
}

/// Neither a read nor a delete makes a keychain, or a key for one.
#[test]
fn only_a_secret_makes_the_keychain() {
    let (dir, keys) = (Scratch::new(), FakeKeyring::default());
    let mut k = dir.keychain();
    assert_eq!(k.get(&keys, ADA).unwrap(), None);
    k.apply(&keys, changes(&[(ADA, None)])).unwrap();
    assert!(!dir.0.exists());
    assert!(keys.key.borrow().is_none());
}

/// A login keyring that was reset took the key with it.
#[test]
fn a_lost_key_starts_a_new_keychain_and_keeps_the_old_file() {
    let (dir, keys) = (Scratch::new(), FakeKeyring::default());
    let mut k = dir.keychain();
    k.apply(&keys, changes(&[(ADA, Some("one"))])).unwrap();
    *keys.key.borrow_mut() = None;
    let mut k = dir.keychain();
    // Reading or deleting leaves it be: the keyring may only be locked.
    assert!(k.get(&keys, ADA).is_err());
    assert!(k.apply(&keys, changes(&[(ADA, None)])).is_err());
    assert_eq!(dir.aside(), 0);
    k.apply(&keys, changes(&[(ADA, Some("typed again"))]))
        .unwrap();
    assert_eq!(k.get(&keys, ADA).unwrap().as_deref(), Some("typed again"));
    assert_eq!(dir.aside(), 1);
}

#[test]
fn a_wrong_key_or_a_damaged_file_starts_a_new_keychain() {
    let (dir, keys) = (Scratch::new(), FakeKeyring::default());
    let one = changes(&[(ADA, Some("one"))]);
    dir.keychain().apply(&keys, one.clone()).unwrap();
    *keys.key.borrow_mut() = Some(crate::rng::token(64).unwrap());
    dir.keychain().apply(&keys, one.clone()).unwrap();
    assert_eq!(dir.aside(), 1);
    for (n, damage) in [&b"not a keychain"[..], &b""[..]].into_iter().enumerate() {
        std::fs::write(dir.path(), damage).unwrap();
        // Not in the same millisecond as the last one put aside.
        std::thread::sleep(std::time::Duration::from_millis(2));
        dir.keychain().apply(&keys, one.clone()).unwrap();
        assert_eq!(dir.aside(), n + 2);
    }
    let read = dir.keychain().get(&keys, ADA).unwrap();
    assert_eq!(read.as_deref(), Some("one"));
}

/// Neither says anything about the file, which stays as it was.
#[test]
fn a_keyring_that_fails_or_a_newer_format_leaves_the_file() {
    let (dir, keys) = (Scratch::new(), FakeKeyring::default());
    let one = changes(&[(ADA, Some("one"))]);
    dir.keychain().apply(&keys, one.clone()).unwrap();
    let before = std::fs::read(dir.path()).unwrap();
    keys.down.set(true);
    assert!(dir.keychain().apply(&keys, one.clone()).is_err());
    assert_eq!(std::fs::read(dir.path()).unwrap(), before);
    keys.down.set(false);

    // The major version follows the 16 bytes of the header.
    let mut newer = before.clone();
    newer[16] = 9;
    std::fs::write(dir.path(), &newer).unwrap();
    assert!(dir.keychain().apply(&keys, one).is_err());
    assert_eq!(std::fs::read(dir.path()).unwrap(), newer);
    assert_eq!(dir.aside(), 0);
}

/// Such a keychain could not be opened again.
#[test]
fn a_keyring_that_changes_the_key_gets_no_keychain() {
    let dir = Scratch::new();
    let keys = FakeKeyring {
        mangles: true,
        ..Default::default()
    };
    let one = changes(&[(ADA, Some("one"))]);
    assert!(dir.keychain().apply(&keys, one).is_err());
    assert!(!dir.path().exists());
}

#[test]
fn the_file_is_its_owners_alone() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, keys) = (Scratch::new(), FakeKeyring::default());
    dir.keychain()
        .apply(&keys, changes(&[(ADA, Some("a-secret-in-the-clear"))]))
        .unwrap();
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&dir.path()), 0o600);
    assert_eq!(mode(dir.path().parent().unwrap()), 0o700);
    let file = std::fs::read(dir.path()).unwrap();
    for plain in [&b"a-secret-in-the-clear"[..], ADA.as_bytes()] {
        assert!(!file.windows(plain.len()).any(|w| w == plain));
    }
}

/// Against a real Secret Service. It writes and deletes Hylki's items, so it
/// refuses to run without `HYLKI_LIVE_KEYRING=1`: set that on a throwaway
/// session bus and keyring, with `XDG_DATA_HOME` in a scratch folder.
#[test]
#[ignore = "needs a throwaway Secret Service"]
fn live_the_system_keyring_counts_and_the_keychain_follows() {
    use crate::config::*;
    assert!(
        std::env::var_os("HYLKI_LIVE_KEYRING").is_some(),
        "needs a throwaway keyring"
    );
    let system = |key: &str| keyring_entry(key).unwrap();
    let settle = || assert!(keyring_drain(std::time::Duration::from_secs(10)));
    // As another Hylki would read it, from the file.
    let path = || {
        crate::config::data_base()
            .unwrap()
            .join("hylki/keyrings/hylki.keyring")
    };
    let file = |key: &str| Keychain::new(path()).get(&SystemKey, key).unwrap();

    // Saved by a Hylki from before the keychain: copied when read, and still
    // where that Hylki looks for it.
    system(ADA).set_password("old").unwrap();
    assert_eq!(read_password(ADA).unwrap().as_deref(), Some("old"));
    settle();
    assert_eq!(file(ADA).as_deref(), Some("old"));
    assert_eq!(system(ADA).get_password().unwrap(), "old");

    // Saved now: in both.
    store_password(ADA, "new").unwrap();
    settle();
    assert_eq!(system(ADA).get_password().unwrap(), "new");
    assert_eq!(file(ADA).as_deref(), Some("new"));

    // Changed by the older Hylki since: its password is the one used.
    system(ADA).set_password("changed there").unwrap();
    assert_eq!(
        read_password(ADA).unwrap().as_deref(),
        Some("changed there")
    );
    settle();
    assert_eq!(file(ADA).as_deref(), Some("changed there"));

    // Moved out of the system keyring by a later Hylki.
    system(ADA).delete_credential().unwrap();
    assert_eq!(
        read_password(ADA).unwrap().as_deref(),
        Some("changed there")
    );

    // A read right behind a save does not bring the older value back.
    store_password(ADA, "a").unwrap();
    assert_eq!(read_password(ADA).unwrap().as_deref(), Some("a"));
    store_password(ADA, "b").unwrap();
    settle();
    assert_eq!(file(ADA).as_deref(), Some("b"));

    // The key is lost: saving works as ever, and mends the keychain.
    system(KEYCHAIN_KEY).delete_credential().unwrap();
    std::fs::write(path(), b"damaged").unwrap();
    store_password(ADA, "c").unwrap();
    assert_eq!(read_password(ADA).unwrap().as_deref(), Some("c"));
    settle();
    assert_eq!(file(ADA).as_deref(), Some("c"));

    // Deleted: gone from both, also for a read before the file is written.
    delete_password(ADA);
    assert_eq!(read_password(ADA).unwrap(), None);
    settle();
    assert_eq!(file(ADA), None);
    assert!(system(ADA).get_password().is_err());

    // The cache's key goes the same way.
    let wait = std::time::Duration::from_secs(10);
    store_cache_key("cafe", wait).unwrap();
    assert_eq!(read_cache_key(wait).unwrap().as_deref(), Some("cafe"));
    settle();
    assert_eq!(file("cache-key").as_deref(), Some("cafe"));
}
