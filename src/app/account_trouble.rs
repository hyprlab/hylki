//! Accounts whose mail is not coming in (#915): which ones wear the
//! sidebar's warning, since when, and the error it shows.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use relm4::prelude::*;

use crate::ui::notifications::NotifyInput;
use crate::worker::{FlushWhat, MailRequest, ServerTrip};

use super::account_ids::NewIds;
use super::model::AppModel;

/// Failures closer together than this are one: a single Refresh asks an
/// account for several things, and each fails on its own.
const APART: Duration = Duration::from_secs(30);

struct Trouble {
    since: Instant,
    error: String,
    /// The sign-in was refused, which no later failure to connect explains
    /// better.
    sign_in: bool,
    /// Whether the sidebar shows it yet.
    shown: bool,
}

/// The accounts in trouble, by id. An account leaves when its server
/// answers.
#[derive(Default)]
pub(super) struct Troubles(HashMap<u32, Trouble>);

impl Troubles {
    /// Take in how a trip to the server went. A refused sign-in shows at
    /// once; a failure that may pass shows when the next try fails too.
    /// Returns whether what the sidebar shows changed.
    fn note(&mut self, account_id: u32, trip: ServerTrip, now: Instant) -> bool {
        let before = self.shown(account_id).map(str::to_string);
        match trip {
            ServerTrip::Reached => {
                self.0.remove(&account_id);
            }
            ServerTrip::SignInRefused(error) => self.show(account_id, error, true, now),
            ServerTrip::Failed(error) => {
                let t = self.0.entry(account_id).or_insert_with(|| Trouble {
                    since: now,
                    error: String::new(),
                    sign_in: false,
                    shown: false,
                });
                t.shown |= now.saturating_duration_since(t.since) >= APART;
                if !t.sign_in {
                    t.error = error;
                }
            }
        }
        self.shown(account_id) != before.as_deref()
    }

    fn show(&mut self, account_id: u32, error: String, sign_in: bool, now: Instant) {
        self.0.insert(
            account_id,
            Trouble {
                since: now,
                error,
                sign_in,
                shown: true,
            },
        );
    }

    /// The error the account's warning shows; `None` while it has none.
    pub(super) fn shown(&self, account_id: u32) -> Option<&str> {
        self.0
            .get(&account_id)
            .filter(|t| t.shown)
            .map(|t| t.error.as_str())
    }

    /// The network was away: what failed then is no first failure now.
    pub(super) fn forget_unshown(&mut self) {
        self.0.retain(|_, t| t.shown);
    }

    pub(super) fn follow(&mut self, ids: &NewIds) {
        ids.rekey(&mut self.0, |id| id);
    }

    /// An account switched off is not in trouble.
    pub(super) fn keep(&mut self, running: impl Fn(u32) -> bool) {
        self.0.retain(|id, _| running(*id));
    }
}

impl AppModel {
    /// How an account's trip to its server went.
    pub(super) fn on_server_trip(&mut self, account_id: u32, trip: ServerTrip) {
        let trip = match trip {
            ServerTrip::Reached => {
                self.notifications
                    .emit(NotifyInput::ClearConnectivity(Some(account_id)));
                ServerTrip::Reached
            }
            // The Refresh button says that the network is down (#442).
            _ if !crate::desktop::power::reaches_internet() => return,
            ServerTrip::Failed(e) => ServerTrip::Failed(crate::worker::readable_error(&e)),
            ServerTrip::SignInRefused(e) => {
                ServerTrip::SignInRefused(crate::worker::readable_error(&e))
            }
        };
        if self.troubles.note(account_id, trip, Instant::now()) {
            self.rebuild_sidebar();
        }
    }

    /// An account's worker that is not started again.
    pub(super) fn on_account_stopped(&mut self, account_id: u32, error: String) {
        self.troubles.show(account_id, error, false, Instant::now());
        self.rebuild_sidebar();
    }

    /// Retry, on an account with a warning: ask its server for the Inbox.
    pub(super) fn retry_account(&mut self, account_id: u32, sender: &ComponentSender<Self>) {
        if !self.workers.contains_key(&account_id) {
            let Some(account) = self.worker_account(account_id) else {
                return;
            };
            self.worker_stops.remove(&account_id);
            let worker = self.spawn_worker(account_id, Some(account), sender);
            self.workers.insert(account_id, worker);
            self.send_to(account_id, MailRequest::LoadOutbox);
        }
        let inbox = self.inbox_of(account_id).map(|f| (f.id, f.path.clone()));
        self.send_to(
            account_id,
            match inbox {
                Some((folder_id, path)) => MailRequest::LoadMessages { folder_id, path },
                // Never connected yet: its folders come first.
                None => MailRequest::Reconnect,
            },
        );
        // Mail that could not go out meanwhile.
        if self
            .outbox_by_account
            .get(&account_id)
            .is_some_and(|items| !items.is_empty())
        {
            self.send_to(
                account_id,
                MailRequest::FlushOutbox {
                    what: FlushWhat::Waiting,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failed(e: &str) -> ServerTrip {
        ServerTrip::Failed(e.into())
    }

    #[test]
    fn a_failure_shows_when_the_next_try_fails_too() {
        let mut t = Troubles::default();
        let start = Instant::now();
        assert!(!t.note(1, failed("timed out"), start));
        // The same Refresh, asking for something else.
        assert!(!t.note(1, failed("timed out"), start + Duration::from_secs(2)));
        assert_eq!(t.shown(1), None);
        assert!(t.note(1, failed("timed out"), start + Duration::from_secs(300)));
        assert_eq!(t.shown(1), Some("timed out"));
        // Said again, it is no news; said otherwise, it is.
        assert!(!t.note(1, failed("timed out"), start + Duration::from_secs(600)));
        assert!(t.note(1, failed("refused"), start + Duration::from_secs(900)));
        assert!(t.note(1, ServerTrip::Reached, start + Duration::from_secs(901)));
        assert_eq!(t.shown(1), None);
    }

    #[test]
    fn a_hiccup_between_two_syncs_shows_nothing() {
        let mut t = Troubles::default();
        let start = Instant::now();
        assert!(!t.note(1, failed("reset"), start));
        assert!(!t.note(1, ServerTrip::Reached, start + Duration::from_secs(300)));
        assert!(!t.note(1, failed("reset"), start + Duration::from_secs(600)));
        assert_eq!(t.shown(1), None);
    }

    #[test]
    fn a_refused_sign_in_shows_at_once_and_keeps_its_reason() {
        let mut t = Troubles::default();
        let now = Instant::now();
        assert!(t.note(1, ServerTrip::SignInRefused("wrong password".into()), now));
        assert!(!t.note(1, failed("timed out"), now + Duration::from_secs(300)));
        assert_eq!(t.shown(1), Some("wrong password"));
    }

    #[test]
    fn one_account_says_nothing_about_another() {
        let mut t = Troubles::default();
        let now = Instant::now();
        t.note(1, ServerTrip::SignInRefused("no".into()), now);
        assert!(!t.note(2, ServerTrip::Reached, now));
        assert_eq!(t.shown(1), Some("no"));
        // Account 1 moved to second place.
        t.follow(&NewIds::from_pairs([(1, 2)]));
        assert_eq!((t.shown(1), t.shown(2)), (None, Some("no")));
        t.keep(|id| id != 2);
        assert_eq!(t.shown(2), None);
    }

    #[test]
    fn a_failure_from_before_the_network_went_is_not_counted() {
        let mut t = Troubles::default();
        let start = Instant::now();
        t.note(1, failed("reset"), start);
        t.forget_unshown();
        assert!(!t.note(1, failed("reset"), start + Duration::from_secs(900)));
    }
}
