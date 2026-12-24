//! Keys learned from mail that arrives: the sender's `Autocrypt:` header,
//! and gossip about the other recipients inside a decrypted message.
//!
//! Anyone can type a From and an `Authentication-Results: …; dmarc=pass`
//! above it, and a key taken from such a message would be encrypted to
//! without asking. So a key is taken only from mail that passed, on the word
//! of a server known to check the mail of the account it came to (the rule
//! the sender badge follows, see [`crate::mail::verify::Tally`]). Until that
//! server is known the key is held here, and it is never taken from a file.

use std::cell::RefCell;
use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, RwLock};

use super::autocrypt::{self, AutocryptHeader, PeerState};
use super::discovery::{import_one, keydata_digest};
use super::Gpg;
use crate::cache::Cache;
use crate::mail::verify::Tally;
use crate::models::{SenderCheck, SenderTrust};

/// The most messages held for one account, and the most key data in them.
/// The oldest go first; their keys come again with the senders' next mail.
const MAX_HELD: usize = 200;
const MAX_HELD_BYTES: usize = 4 * 1024 * 1024;

/// The accounts Autocrypt is on for, as the reader needs them: their own
/// addresses, which are never anyone's peer. Empty while no account has it
/// on, and then nothing is read.
static AUTOCRYPT_ACCOUNTS: RwLock<Vec<String>> = RwLock::new(Vec::new());

/// What each account's mail has shown so far.
static LEDGER: LazyLock<Mutex<Ledger>> = LazyLock::new(Default::default);

/// Note which accounts have Autocrypt on, each time the accounts are read
/// or saved. Every address of every account counts as the user's own.
pub(crate) fn note_accounts(accounts: &[crate::config::AccountConfig]) {
    let on = accounts.iter().any(|a| a.enabled && a.autocrypt);
    let own: Vec<String> = if on {
        accounts
            .iter()
            .flat_map(|a| {
                std::iter::once(a.email.to_ascii_lowercase())
                    .chain(a.aliases.iter().map(|al| al.address().to_ascii_lowercase()))
            })
            .collect()
    } else {
        // Mail read while it is off is not counted, so it starts over.
        *LEDGER.lock().unwrap_or_else(|e| e.into_inner()) = Ledger::default();
        Vec::new()
    };
    if let Ok(mut held) = AUTOCRYPT_ACCOUNTS.write() {
        *held = own;
    }
}

/// Learn from a message as it is read: `check` is the verdict its headers
/// give, `inner` the decrypted entity if there was one, and `mailbox` the
/// address of the account it came to, `None` for a file. Runs on whatever
/// thread rendered the message, with a cache connection of that thread's own.
pub(crate) fn observe(
    raw: &[u8],
    inner: Option<&[u8]>,
    check: &SenderCheck,
    mailbox: Option<&str>,
) {
    let Some(mailbox) = mailbox else {
        return;
    };
    let own = match AUTOCRYPT_ACCOUNTS.read() {
        Ok(own) if !own.is_empty() => own.clone(),
        _ => return,
    };
    thread_local! {
        static CACHE: RefCell<Option<Cache>> = const { RefCell::new(None) };
    }
    CACHE.with_borrow_mut(|cache| {
        if cache.is_none() {
            *cache = Cache::open().ok();
        }
        let Some(cache) = cache else {
            return;
        };
        let lesson = (check.trust == SenderTrust::Pass)
            .then(|| Lesson::read(raw, inner, crate::datefmt::now()))
            .flatten();
        let learned = LEDGER
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .receive(cache, mailbox, check, lesson);
        if learned.is_empty() {
            return;
        }
        let Some(gpg) = Gpg::discovered() else {
            return;
        };
        for lesson in &learned {
            lesson.take(cache, &gpg, &own);
        }
    });
}

/// What one message has to say for Autocrypt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Lesson {
    from: String,
    date: i64,
    header: Option<AutocryptHeader>,
    gossip: Vec<AutocryptHeader>,
}

impl Lesson {
    pub(super) fn read(raw: &[u8], inner: Option<&[u8]>, now: i64) -> Option<Lesson> {
        let msg = autocrypt::incoming(raw, now)?;
        Some(Lesson {
            gossip: inner
                .map(|i| autocrypt::gossip(i, &msg.recipients))
                .unwrap_or_default(),
            from: msg.from,
            date: msg.date,
            header: msg.header,
        })
    }

    /// The bytes of key data in it: none for a message without a key.
    fn key_bytes(&self) -> usize {
        self.header
            .iter()
            .chain(&self.gossip)
            .map(|h| h.keydata.len())
            .sum()
    }

    /// Put its keys into `gpg`, and what it says of its sender and of the
    /// other recipients into `cache`.
    pub(super) fn take(&self, cache: &Cache, gpg: &Gpg, own: &[String]) {
        if own.contains(&self.from) {
            return;
        }
        let mut peer = cache
            .pgp_peer(&self.from)
            .unwrap_or_else(|| PeerState::new(&self.from));
        if !peer.accepts(self.date) {
            return;
        }
        match &self.header {
            Some(h) => {
                let digest = keydata_digest(&h.keydata);
                let fpr = if digest == peer.autocrypt_digest && !peer.autocrypt_key.is_empty() {
                    Ok(peer.autocrypt_key.clone())
                } else {
                    import_one(gpg, &h.keydata, &self.from)
                };
                match fpr {
                    Ok(fpr) => peer.take_autocrypt(self.date, &fpr, &digest, h.prefer_encrypt),
                    Err(e) => {
                        tracing::info!(target: "hylki::pgp", "Autocrypt key of {} not taken: {e}", self.from);
                        peer.seen(self.date);
                    }
                }
            }
            None => peer.seen(self.date),
        }
        cache.save_pgp_peer(&peer);

        for g in &self.gossip {
            if own.contains(&g.addr) || g.addr == self.from {
                continue;
            }
            let mut about = cache
                .pgp_peer(&g.addr)
                .unwrap_or_else(|| PeerState::new(&g.addr));
            if !about.accepts_gossip(self.date) {
                continue;
            }
            let digest = keydata_digest(&g.keydata);
            let fpr = if digest == about.gossip_digest && !about.gossip_key.is_empty() {
                Ok(about.gossip_key.clone())
            } else {
                import_one(gpg, &g.keydata, &g.addr)
            };
            match fpr {
                Ok(fpr) => {
                    about.take_gossip(self.date, &fpr, &digest);
                    cache.save_pgp_peer(&about);
                }
                Err(e) => {
                    tracing::info!(target: "hylki::pgp", "gossip about {} not taken: {e}", g.addr)
                }
            }
        }
    }
}

/// Which servers check each account's mail, and what waits to be learned
/// until that is known. Accounts go by address: their numbers pass from one
/// to another when an account is removed.
#[derive(Debug, Default)]
pub(super) struct Ledger {
    accounts: HashMap<String, Account>,
}

#[derive(Debug, Default)]
struct Account {
    tally: Tally,
    /// Lessons, oldest first, each with the server that passed it.
    held: Vec<(String, Lesson)>,
}

impl Ledger {
    /// Count a message that came to `mailbox`, and answer what may be learned
    /// now: from this one, and from any held until its server was known. An
    /// account met for the first time starts from the checks in `cache`.
    pub(super) fn receive(
        &mut self,
        cache: &Cache,
        mailbox: &str,
        check: &SenderCheck,
        lesson: Option<Lesson>,
    ) -> Vec<Lesson> {
        let account = match self.accounts.entry(mailbox.trim().to_lowercase()) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => {
                let sites = match cache.checked_sites(mailbox) {
                    Ok(sites) => sites,
                    Err(err) => {
                        // Counting from nothing could believe a forger, whose
                        // mail would weigh more than it should.
                        tracing::warn!("cache checked_sites failed: {err}");
                        return Vec::new();
                    }
                };
                let mut account = Account::default();
                for (authority, site) in &sites {
                    account.tally.note(site, authority.as_deref());
                }
                e.insert(account)
            }
        };
        account
            .tally
            .note(&check.from_domain, check.authority.as_deref());
        if let (SenderTrust::Pass, Some(by), Some(lesson)) = (check.trust, &check.authority, lesson)
        {
            account.held.push((by.clone(), lesson));
        }
        account.release()
    }
}

impl Account {
    fn release(&mut self) -> Vec<Lesson> {
        let (now, mut later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.held)
            .into_iter()
            .partition(|(by, _)| self.tally.trusts(by));
        // Without a key there is nothing worth holding.
        later.retain(|(_, l)| l.key_bytes() > 0);
        let mut bytes: usize = later.iter().map(|(_, l)| l.key_bytes()).sum();
        let mut drop = 0;
        while later.len() - drop > MAX_HELD || bytes > MAX_HELD_BYTES {
            bytes -= later[drop].1.key_bytes();
            drop += 1;
        }
        self.held = later.split_off(drop);
        now.into_iter().map(|(_, l)| l).collect()
    }
}

#[cfg(test)]
#[path = "learn_tests.rs"]
mod tests;
