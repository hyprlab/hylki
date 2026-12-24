//! Whose mail keys are learned from.

use super::super::autocrypt::{header_value, PreferEncrypt};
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
