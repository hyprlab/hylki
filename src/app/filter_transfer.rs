//! Filters that file mail into another account: whether the destination can
//! be reached now, and what becomes of a move that did not get through.
//! Moving the message itself is `transfer.rs`.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use crate::config::FilterRule;
use crate::models::{FolderKind, Message};
use crate::worker::MailRequest;

use super::account_ids::NewIds;
use super::filters::{rules_matching, until_stop};
use super::model::AppModel;

/// The wait before a filter's failed move is tried again, doubled at each
/// failure up to [`LONGEST_WAIT`].
const FIRST_WAIT: Duration = Duration::from_secs(5 * 60);
const LONGEST_WAIT: Duration = Duration::from_secs(60 * 60);

/// A message by its place: account, folder path and UID.
type Place = (u32, String, u32);

/// Whether a rule's destination can take a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reach {
    Ready,
    /// Not now: its account is not up yet, or a move just failed. The
    /// message waits, and no later rule decides in its place.
    Later,
    /// The folder is gone, or its account takes no mail.
    Gone,
}

/// Where a filter files a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Destination {
    /// The address of the receiving account; empty for the message's own.
    pub(super) account: String,
    pub(super) path: String,
}

/// Mail a filter took out of a folder on this sync.
pub(super) struct Filed {
    pub(super) message: Message,
    /// The account and folder it went to.
    pub(super) account_id: u32,
    pub(super) path: String,
}

struct Retry {
    at: Instant,
    failures: u32,
}

/// The filters' moves to other accounts this session, as far as the next
/// ones have to know about them.
#[derive(Default)]
pub(super) struct FilterRetries {
    /// The messages whose move failed, until one gets through.
    failed: HashMap<Place, Retry>,
    /// The receiving accounts whose trouble has been reported.
    told: HashSet<u32>,
    /// The messages filters moved, with the account each left.
    left: HashSet<(u32, String)>,
    /// What they put where: receiving account, folder and Message-ID.
    stored: HashMap<(u32, String, String), Vec<Look>>,
}

/// What tells two messages with one Message-ID apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Look {
    subject: String,
    timestamp: i64,
}

impl Look {
    pub(super) fn of(m: &Message) -> Self {
        Look {
            subject: m.subject.clone(),
            timestamp: m.timestamp,
        }
    }

    /// The dates are a sender's in one account and a server's in another,
    /// so they may be a little apart.
    fn same_message(&self, other: &Look) -> bool {
        self.subject == other.subject && (self.timestamp - other.timestamp).abs() <= 300
    }

    /// Whether a folder that has this message's Message-ID has the message:
    /// `ours` is what this session stored there under it, `cached` what the
    /// cache lists. The cache may list mail deleted elsewhere since, so
    /// where another message has the id too, it does not count: better
    /// twice than not at all.
    pub(super) fn is_held(&self, ours: &[Look], cached: &[Look]) -> bool {
        ours.iter().any(|l| self.same_message(l))
            || (ours.is_empty() && cached.iter().all(|l| self.same_message(l)))
    }
}

impl FilterRetries {
    /// A move failed: how long to wait before the next try.
    pub(super) fn failed(&mut self, place: Place) -> Duration {
        let retry = self.failed.entry(place).or_insert(Retry {
            at: Instant::now(),
            failures: 0,
        });
        let wait = FIRST_WAIT
            .saturating_mul(1 << retry.failures.min(8))
            .min(LONGEST_WAIT);
        retry.failures += 1;
        retry.at = Instant::now() + wait;
        wait
    }

    /// The accounts have new ids. What is known of a removed one goes.
    pub(super) fn follow_accounts(&mut self, ids: &NewIds) {
        ids.rekey(&mut self.failed, |place| &mut place.0);
        ids.rekey(&mut self.stored, |key| &mut key.0);
        self.told = self.told.iter().filter_map(|a| ids.of(*a)).collect();
        self.left = std::mem::take(&mut self.left)
            .into_iter()
            .filter_map(|(a, identity)| Some((ids.of(a)?, identity)))
            .collect();
    }

    /// Whether the trouble of `dest_account` is still to be reported: a
    /// server that is away would otherwise be reported once per message and
    /// once more per try.
    pub(super) fn to_report(&mut self, dest_account: u32) -> bool {
        self.told.insert(dest_account)
    }

    pub(super) fn landed(&mut self, place: Place, dest_account: u32) {
        self.failed.remove(&place);
        self.told.remove(&dest_account);
    }

    /// `m` is now in `path` on `dest_account`.
    pub(super) fn note_stored(&mut self, dest_account: u32, path: &str, m: &Message) {
        self.stored
            .entry((dest_account, path.to_string(), identity(m)))
            .or_default()
            .push(Look::of(m));
    }

    /// What this session stored there under `m`'s Message-ID.
    pub(super) fn stored_in(&self, dest_account: u32, path: &str, m: &Message) -> Vec<Look> {
        self.stored
            .get(&(dest_account, path.to_string(), identity(m)))
            .cloned()
            .unwrap_or_default()
    }

    /// Whether the message has failed to move, and so was announced when it
    /// was first filed.
    pub(super) fn has_failed(&self, account_id: u32, path: &str, uid: u32) -> bool {
        !self.failed.is_empty()
            && self
                .failed
                .contains_key(&(account_id, path.to_string(), uid))
    }

    fn waits(&self, account_id: u32, path: &str, uid: u32) -> bool {
        self.failed
            .get(&(account_id, path.to_string(), uid))
            .is_some_and(|r| r.at > Instant::now())
    }
}

/// What tells a message apart in every account it is moved to: its dates
/// may differ from one to the next.
fn identity(m: &Message) -> String {
    if m.message_id.is_empty() {
        format!("{}\n{}", m.from_addr, m.subject)
    } else {
        m.message_id.to_ascii_lowercase()
    }
}

impl AppModel {
    /// Whether `rule`, which files into another account, can take `m` out
    /// of `src` now.
    pub(super) fn reach_elsewhere(&self, rule: &FilterRule, m: &Message, src: &str) -> Reach {
        let Some(dest) = self.account_id_of(&rule.dest_account) else {
            return Reach::Gone;
        };
        // The original goes to its account's Trash: with none it would be
        // erased, with nobody there to see it.
        let has_trash = self
            .folder_path_for(m.account_id, FolderKind::Trash)
            .is_some_and(|trash| trash != src);
        // Two accounts whose filters file into each other's Inbox would
        // pass a message back and forth for ever, a copy in Trash each time.
        if !self.can_receive(dest) || !has_trash || self.comes_back(rule, m, src, dest) {
            return Reach::Gone;
        }
        let folders = self.folders.get(&dest).filter(|f| !f.is_empty());
        match folders {
            None => Reach::Later,
            Some(f) if !f.iter().any(|f| f.path == rule.dest_path) => Reach::Gone,
            Some(_)
                if !self.workers.contains_key(&dest)
                    || self.filter_retries.waits(m.account_id, src, m.uid) =>
            {
                Reach::Later
            }
            Some(_) => Reach::Ready,
        }
    }

    /// Whether `m`, filed by `rule` out of `src`, would come straight back:
    /// a filter moved it out of there this session, or the receiving
    /// account has one that files it into `src`.
    fn comes_back(&self, rule: &FilterRule, m: &Message, src: &str, dest: u32) -> bool {
        if self.filter_retries.left.contains(&(dest, identity(m))) {
            return true;
        }
        // Filters run on their own over an Inbox alone.
        if self.inbox_of(dest).is_none_or(|f| f.path != rule.dest_path) {
            return false;
        }
        let Some(from) = self.email_of(m.account_id) else {
            return false;
        };
        let rules: Vec<&FilterRule> = self
            .filters
            .iter()
            .filter(|r| !r.manual_only && r.account_email.eq_ignore_ascii_case(&rule.dest_account))
            .collect();
        let mut matching: Vec<&FilterRule> = rules_matching(&rules, m, &[], None)
            .into_iter()
            .map(|i| rules[i])
            .collect();
        until_stop(&mut matching);
        matching.iter().any(|r| r.files_into(&from, src))
    }

    pub(super) fn account_id_of(&self, email: &str) -> Option<u32> {
        self.accounts
            .iter()
            .find(|a| a.email.eq_ignore_ascii_case(email))
            .map(|a| a.id)
    }

    /// Send off what a pass filed into other accounts: each message with the
    /// path of its folder, the receiving account and the folder there.
    pub(super) fn file_elsewhere(&mut self, items: Vec<(String, Message, u32, String)>) {
        if items.is_empty() {
            return;
        }
        for (_, m, ..) in &items {
            self.filter_retries.left.insert((m.account_id, identity(m)));
        }
        self.transfer_by_filter(items);
    }

    /// Read a folder again, for the filters to try the moves that failed.
    pub(super) fn retry_filter_moves(&self, account_id: u32, path: String) {
        if let Some(folder_id) = self.folder_by_path(account_id, &path).map(|f| f.id) {
            self.send_to(account_id, MailRequest::SyncFolder { folder_id, path });
        }
    }

    /// An account listed its folders for the first time: the mail that
    /// waited for them in other accounts' Inboxes can go now.
    pub(super) fn filters_can_reach(&self, dest_account: u32) {
        let Some(email) = self.email_of(dest_account) else {
            return;
        };
        let sources: HashSet<u32> = self
            .filters
            .iter()
            .filter(|r| r.dest_account.eq_ignore_ascii_case(&email))
            .filter_map(|r| self.account_id_of(&r.account_email))
            .collect();
        for account_id in sources {
            if let Some(path) = self.inbox_of(account_id).map(|f| f.path.clone()) {
                self.retry_filter_moves(account_id, path);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::test_support::msg;

    #[test]
    fn a_reused_message_id_is_not_the_same_message() {
        let look = |subject: &str, timestamp| Look {
            subject: subject.into(),
            timestamp,
        };
        let m = look("Alert", 10_000);
        assert!(m.same_message(&look("Alert", 10_004)));
        assert!(!m.same_message(&look("Alert", 90_000)), "a day later");
        assert!(!m.same_message(&look("Another", 10_000)));
    }

    #[test]
    fn a_folder_is_taken_at_its_word_unless_another_message_has_the_id() {
        let look = |subject: &str| Look {
            subject: subject.into(),
            timestamp: 10_000,
        };
        let (a, b) = (look("A"), look("B"));
        let one = std::slice::from_ref;
        assert!(a.is_held(&[], &[]), "not in the cache yet");
        assert!(a.is_held(&[], one(&a)));
        assert!(a.is_held(&[b.clone(), a.clone()], &[]));
        assert!(!a.is_held(&[], one(&b)));
        assert!(!a.is_held(one(&b), one(&a)), "the cache's A may be gone");
        assert!(!a.is_held(&[], &[a.clone(), b.clone()]));
    }

    #[test]
    fn what_was_stored_is_found_by_its_message_id() {
        let mut r = FilterRetries::default();
        let mut m = msg(1, 1, 1);
        m.message_id = "a@x".into();
        r.note_stored(2, "Filed", &m);
        assert_eq!(r.stored_in(2, "Filed", &m), [Look::of(&m)]);
        assert!(r.stored_in(2, "Other", &m).is_empty());
        m.message_id = "b@x".into();
        assert!(r.stored_in(2, "Filed", &m).is_empty());
    }

    fn place(uid: u32) -> Place {
        (1, "INBOX".to_string(), uid)
    }

    #[test]
    fn a_failed_move_waits_longer_each_time() {
        let mut r = FilterRetries::default();
        assert_eq!(r.failed(place(1)), FIRST_WAIT);
        assert!(r.waits(1, "INBOX", 1) && !r.waits(1, "INBOX", 2));
        assert_eq!(r.failed(place(1)), FIRST_WAIT * 2);
        for _ in 0..40 {
            r.failed(place(1));
        }
        assert_eq!(r.failed(place(1)), LONGEST_WAIT);
        assert_eq!(r.failed(place(2)), FIRST_WAIT, "another message");
    }

    #[test]
    fn an_account_that_is_away_is_reported_once_until_a_move_gets_through() {
        let mut r = FilterRetries::default();
        r.failed(place(1));
        assert!(r.to_report(2) && !r.to_report(2) && r.to_report(3));
        assert!(r.has_failed(1, "INBOX", 1));
        r.landed(place(1), 2);
        assert!(!r.has_failed(1, "INBOX", 1));
        assert!(r.to_report(2));
        assert_eq!(r.failed(place(1)), FIRST_WAIT);
    }

    #[test]
    fn failed_moves_follow_their_accounts() {
        let mut r = FilterRetries::default();
        let m = msg(3, 1, 1);
        r.failed((2, "INBOX".into(), 1));
        r.to_report(3);
        r.note_stored(3, "Filed", &m);
        r.left.insert((1, "gone".into()));
        r.follow_accounts(&NewIds::from_pairs([(2, 1), (3, 2)]));
        assert!(r.has_failed(1, "INBOX", 1) && !r.has_failed(2, "INBOX", 1));
        assert!(!r.to_report(2));
        assert_eq!(r.stored_in(2, "Filed", &m).len(), 1);
        assert!(r.stored_in(3, "Filed", &m).is_empty() && r.left.is_empty());
    }
}
