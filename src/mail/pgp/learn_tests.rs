//! Whose mail keys are learned from, and the clearing of those learned
//! before that was asked.

use super::super::autocrypt::{header_value, PreferEncrypt};
use super::super::clearing::clear;
use super::super::keys::list_keys;
use super::super::{available, drop_test_keyring, export_public, generate_key, import_keys};
use super::*;

const ME: &str = "me@example.net";
/// The header of a forged message names a provider the account does not have.
const FORGED: &str = "mx.google.com";
const PROVIDER: &str = "mx.example.net";

fn check(from: &str, authority: Option<&str>) -> SenderCheck {
    SenderCheck {
        trust: match authority {
            Some(_) => SenderTrust::Pass,
            None => SenderTrust::Unverified,
        },
        authority: authority.map(str::to_string),
        from_domain: from.into(),
        ..Default::default()
    }
}

/// A message from `addr` with its key, which is `key` in place of a real one.
fn lesson(addr: &str, key: &[u8]) -> Option<Lesson> {
    let raw = format!(
        "From: {addr}\r\nTo: {ME}\r\nDate: Thu, 1 Oct 2026 10:00:00 +0000\r\nAutocrypt: {}\r\n\r\nhi\r\n",
        header_value(addr, Some(PreferEncrypt::Mutual), key)
    );
    let read = Lesson::read(raw.as_bytes(), None, i64::MAX);
    assert!(read.as_ref().is_some_and(|l| l.key_bytes() == key.len()));
    read
}

fn cache() -> Cache {
    let cache = Cache::in_memory().unwrap();
    cache
        .claim_accounts(&[(1, ME.into()), (2, "two@example.net".into())])
        .unwrap();
    cache
}

/// Counts mail with no key from each of `sites`.
fn hear(ledger: &mut Ledger, cache: &Cache, sites: &[&str], authority: Option<&str>) -> usize {
    sites
        .iter()
        .map(|s| ledger.receive(cache, ME, &check(s, authority), None).len())
        .sum()
}

/// The gap this closes: a provider that adds no results leaves the sender's
/// own `dmarc=pass` on top, and the key came with it.
#[test]
fn a_forged_pass_teaches_nothing() {
    let (mut ledger, cache) = (Ledger::default(), cache());
    hear(
        &mut ledger,
        &cache,
        &["a.example", "b.example", "c.example", "d.example"],
        None,
    );
    let forged = check("bank.example", Some(FORGED));
    for _ in 0..5 {
        let learned = ledger.receive(&cache, ME, &forged, lesson("ada@bank.example", b"evil"));
        assert!(learned.is_empty());
    }
    // Nor later, however much honest mail comes.
    assert_eq!(
        hear(&mut ledger, &cache, &["e.example", "f.example"], None),
        0
    );
}

/// Nothing is learned from a check that did not pass, whoever made it.
#[test]
fn only_a_pass_teaches() {
    let (mut ledger, cache) = (Ledger::default(), cache());
    hear(
        &mut ledger,
        &cache,
        &["a.example", "b.example", "c.example"],
        Some(PROVIDER),
    );
    for trust in [
        SenderTrust::Fail,
        SenderTrust::Suspicious,
        SenderTrust::Unverified,
    ] {
        let mut c = check("bank.example", Some(PROVIDER));
        c.trust = trust;
        let learned = ledger.receive(&cache, ME, &c, lesson("ada@bank.example", b"key"));
        assert!(learned.is_empty());
    }
}

/// A key that comes before the provider is known waits for it, and only in
/// the account it came to.
#[test]
fn a_key_is_held_until_its_server_is_known() {
    let (mut ledger, cache) = (Ledger::default(), cache());
    let ada = lesson("ada@bank.example", b"key");
    let passed = check("bank.example", Some(PROVIDER));
    assert!(ledger.receive(&cache, ME, &passed, ada.clone()).is_empty());
    let forged = check("shop.example", Some(FORGED));
    assert!(ledger
        .receive(&cache, ME, &forged, lesson("bob@shop.example", b"evil"))
        .is_empty());
    for site in ["a.example", "b.example", "c.example"] {
        let other = check(site, Some(PROVIDER));
        assert!(ledger
            .receive(&cache, "two@example.net", &other, None)
            .is_empty());
    }
    assert!(ledger
        .receive(&cache, ME, &check("a.example", Some(PROVIDER)), None)
        .is_empty());
    let learned = ledger.receive(
        &cache,
        " ME@example.net",
        &check("b.example", Some(PROVIDER)),
        None,
    );
    assert_eq!(learned, [ada.clone().unwrap()]);
    // Once, and from then on at once.
    assert!(ledger
        .receive(&cache, ME, &check("c.example", Some(PROVIDER)), None)
        .is_empty());
    assert_eq!(
        ledger.receive(&cache, ME, &passed, ada.clone()),
        [ada.unwrap()]
    );
}

/// After a restart the cached checks say who the provider is.
#[test]
fn an_account_starts_from_its_cached_checks() {
    let cache = cache();
    for (uid, site) in ["a.example", "b.example", "c.example"].iter().enumerate() {
        cache.save_sender_check(1, "INBOX", uid as u32, &check(site, Some(PROVIDER)));
    }
    let mut ledger = Ledger::default();
    let passed = check("bank.example", Some(PROVIDER));
    let ada = || lesson("ada@bank.example", b"key");
    assert_eq!(ledger.receive(&cache, ME, &passed, ada()).len(), 1);
    assert!(ledger
        .receive(&cache, "two@example.net", &passed, ada())
        .is_empty());
}

#[test]
fn what_is_held_is_bounded() {
    let (mut ledger, cache) = (Ledger::default(), cache());
    let forged = check("bank.example", Some(FORGED));
    for n in 0..MAX_HELD + 5 {
        let who = format!("a{n}@bank.example");
        ledger.receive(&cache, ME, &forged, lesson(&who, b"key"));
    }
    let held = &ledger.accounts[ME].held;
    assert_eq!(held.len(), MAX_HELD);
    assert_eq!(held[0].1.from, "a5@bank.example");

    // By size too, the oldest first.
    let account = ledger.accounts.get_mut(ME).unwrap();
    let mut big = lesson("big@bank.example", b"key").unwrap();
    big.header.as_mut().unwrap().keydata = vec![0; MAX_HELD_BYTES - 1];
    account.held.push((FORGED.into(), big));
    account.release();
    assert_eq!(account.held.len(), 1);
}

/// Everything an earlier build learned goes from the keyring of found keys,
/// what a lookup found stays, and the user's own keyring is not touched.
/// Skipped where gpg is missing.
#[test]
fn clearing_leaves_only_the_keys_still_named() {
    if !available() {
        eprintln!("gpg not installed; skipping");
        return;
    }
    let home = std::env::temp_dir().join(format!("hylki-clearing-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let main = Gpg::at(home.clone());
    let mine = generate_key(&main, "", ME, "never", "").expect("a key");
    let found = main.found_keyring().expect("found keyring");
    let made = |addr: &str| generate_key(&main, "", addr, "never", "").expect("a key");
    let (planted, looked_up) = (made("ada@bank.example"), made("bob@example.org"));
    for fpr in [&planted, &looked_up] {
        let key = export_public(&main, fpr).expect("exported");
        import_keys(&found, &key).expect("imported");
    }
    assert_eq!(list_keys(&found, false).len(), 2);

    let cache = Cache::in_memory().unwrap();
    let mut bob = PeerState::new("bob@example.org");
    bob.found_key = looked_up.clone();
    cache.save_pgp_peer(&bob);
    clear(&cache, &main).expect("cleared");
    let left: Vec<String> = list_keys(&found, false)
        .into_iter()
        .map(|k| k.fingerprint)
        .collect();
    assert_eq!(left, [looked_up]);

    // A keyring that does not show the key it should has not been read.
    bob.found_key = "0".repeat(40);
    cache.save_pgp_peer(&bob);
    assert!(clear(&cache, &main).is_err());
    assert_eq!(list_keys(&found, false).len(), 1);

    // With nothing to keep, all of it goes.
    bob.found_key.clear();
    cache.save_pgp_peer(&bob);
    clear(&cache, &main).expect("cleared");
    assert!(main.found_keyring_if_any().is_none());
    clear(&cache, &main).expect("nothing to clear");

    let kept = list_keys(&main, false);
    assert_eq!(kept.len(), 3);
    assert!(kept.iter().any(|k| k.fingerprint == mine));
    drop_test_keyring(&home);
}
