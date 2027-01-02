//! What happens to the work under way when the accounts get new ids.
//!
//! An account's id is its place in the config (index + 1), so removing one
//! gives every account after it the id of the one before. Moves between
//! accounts, imports, sends and undo steps name their accounts by id and
//! outlast the workers: left alone, they carried on with whoever held the
//! id next, and put another account's mail in Trash (#930).

use std::collections::HashMap;
use std::hash::Hash;

use relm4::ComponentController;

use crate::config::AccountConfig;
use crate::ui::compose::ComposeInput;
use crate::ui::notifications::NotifyInput;
use crate::worker::OutgoingMessage;

use super::model::AppModel;
use super::msg::AppMsg;
use super::outgoing::Origin;
use super::undo::UndoEntry;

/// The id of an account that was removed: no account has it, so a request
/// for it goes nowhere.
pub(super) const REMOVED: u32 = 0;

/// Each account's id from before the accounts changed, with its id now.
/// One that was removed is not in it.
#[derive(Debug, PartialEq)]
pub(super) struct NewIds(HashMap<u32, u32>);

impl NewIds {
    /// From the addresses the ids belonged to, in order, and the accounts
    /// now. `None` when every id still belongs to the same account.
    fn between(before: &[String], now: &[AccountConfig]) -> Option<NewIds> {
        let place = |email: &String| now.iter().position(|c| c.email == *email);
        let moved = before
            .iter()
            .enumerate()
            .any(|(i, email)| place(email) != Some(i));
        moved.then(|| {
            NewIds(
                before
                    .iter()
                    .enumerate()
                    .filter_map(|(i, email)| Some((i as u32 + 1, place(email)? as u32 + 1)))
                    .collect(),
            )
        })
    }

    #[cfg(test)]
    pub(super) fn from_pairs(pairs: impl IntoIterator<Item = (u32, u32)>) -> NewIds {
        NewIds(pairs.into_iter().collect())
    }

    /// The id the account has now; `None` if it was removed.
    pub(super) fn of(&self, id: u32) -> Option<u32> {
        self.0.get(&id).copied()
    }

    /// Bring `id` up to date, to [`REMOVED`] for an account that is gone.
    pub(super) fn follow(&self, id: &mut u32) {
        *id = self.of(*id).unwrap_or(REMOVED);
    }

    /// Bring the keys of `map` up to date, `id` being the account's part of
    /// one. A removed account's entries go.
    pub(super) fn rekey<K: Eq + Hash, V>(
        &self,
        map: &mut HashMap<K, V>,
        id: impl Fn(&mut K) -> &mut u32,
    ) {
        *map = std::mem::take(map)
            .into_iter()
            .filter_map(|(mut key, v)| {
                let id = id(&mut key);
                *id = self.of(*id)?;
                Some((key, v))
            })
            .collect();
    }

    /// The same for what is open on screen, where an account whose address
    /// was edited is still the one the user has in front of them: as many
    /// accounts as before means that none was removed.
    fn on_screen(&self, before: usize, now: usize) -> HashMap<u32, u32> {
        let mut ids = self.0.clone();
        if before == now {
            for id in 1..=before as u32 {
                ids.entry(id).or_insert(id);
            }
        }
        ids
    }

    fn follow_message(&self, m: &mut OutgoingMessage) {
        self.follow(&mut m.from_account_id);
        if let Some(o) = &mut m.draft_origin {
            self.follow(&mut o.account_id);
        }
    }
}

impl AppModel {
    /// The accounts changed: whatever goes on past the workers follows its
    /// accounts to their new ids. Before the folders and the workers are
    /// replaced; what can no longer go on is stopped after, by
    /// [`Self::stop_cut_off_transfers`] and [`Self::stop_cut_off_import`].
    pub(super) fn follow_account_ids(&mut self) {
        let ids = NewIds::between(&self.id_owners, &self.config);
        let Some(ids) = ids else {
            return;
        };
        tracing::info!("accounts changed: ids {:?}", ids.0);
        self.follow_transfers(&ids);
        if let Some(import) = self.mail_import.as_mut() {
            import.follow_accounts(&ids);
        }
        self.follow_pending(&ids);
        self.follow_sends(&ids);
        for stack in [&mut self.undo_stack, &mut self.redo_stack] {
            *stack = std::mem::take(stack)
                .into_iter()
                .filter_map(|entry| follow_undo(entry, &ids))
                .collect();
        }
        self.refresh_undo_menu();
        for (_, message) in &mut self.discarded {
            ids.follow_message(message);
        }
        self.forget_by_account_id();
        self.troubles.follow(&ids);
        // The cards name their account by the old id.
        self.notifications
            .emit(NotifyInput::ClearConnectivity(None));
        self.follow_on_screen(ids.on_screen(self.id_owners.len(), self.config.len()));
        // Their buttons name the message by the old id.
        for id in 1..=self.accounts.iter().map(|a| a.id).max().unwrap_or(0) {
            crate::desktop::notify::withdraw_mail(id);
        }
        self.id_changes.push((self.worker_generation, ids));
    }

    /// What a worker of an earlier `generation` still says about an account,
    /// under the id the account has now.
    pub(super) fn follow_late(&self, generation: u64, msg: &mut AppMsg) {
        let since = self.id_changes.iter().filter(|(g, _)| *g >= generation);
        for (_, ids) in since {
            match msg {
                AppMsg::Unsent {
                    account_id,
                    message,
                } => {
                    ids.follow(account_id);
                    ids.follow_message(message);
                }
                AppMsg::MailImported { account_id, .. } => ids.follow(account_id),
                _ => {}
            }
        }
    }

    /// The changes on screen ahead of the server.
    fn follow_pending(&mut self, ids: &NewIds) {
        ids.rekey(&mut self.pending_moves.borrow_mut(), |k| &mut k.0);
        ids.rekey(&mut self.pending_into.borrow_mut(), |k| &mut k.0);
        ids.rekey(&mut self.pending_seen, |k| &mut k.0);
        ids.rekey(&mut self.pending_tags, |k| &mut k.0);
        for marked in self.pending_answers.values_mut() {
            marked.retain_mut(|m| {
                ids.follow(&mut m.0);
                m.0 != REMOVED
            });
        }
    }

    /// The messages on their way out. One whose account is gone is not sent:
    /// see `hand_to_worker` and the merge's own look at its account.
    fn follow_sends(&mut self, ids: &NewIds) {
        for o in self.outgoing.borrow_mut().iter_mut() {
            ids.follow(&mut o.account_id);
            ids.follow_message(&mut o.message);
            if let Origin::Split((account_id, _)) = &mut o.origin {
                ids.follow(account_id);
            }
        }
        for f in self.auto_forward_tickets.values_mut() {
            f.follow_accounts(ids);
        }
        for run in self.merges.borrow_mut().iter_mut() {
            ids.follow(&mut run.account_id);
        }
        for f in &mut self.auto_forwards {
            ids.follow(&mut f.message.account_id);
        }
        self.auto_forwards
            .retain(|f| f.message.account_id != REMOVED);
    }

    /// The windows and questions open now. A message being written goes on,
    /// from its own account; a message window of an account with another id
    /// closes, as the reader empties, and a question over the main window is
    /// answered with Cancel.
    fn follow_on_screen(&mut self, ids: HashMap<u32, u32>) {
        for c in self
            .open_composers()
            .map(|(_, c)| c)
            .chain(self.draining_composers.iter().map(|(_, c)| c))
        {
            c.emit(ComposeInput::AccountsMoved(ids.clone()));
        }
        if let Some(r) = &mut self.reader_compose {
            for m in [&mut r.answering, &mut r.list_draft] {
                *m = m.and_then(|(account_id, id)| Some((*ids.get(&account_id)?, id)));
            }
        }
        // A draft or a template asked for, which would open now.
        self.pending_draft = None;
        self.pending_draft_token = None;
        self.pending_template_pick = None;
        self.pending_template_insert = None;

        let stale: Vec<_> = self
            .popouts
            .iter()
            .filter(|((id, _), p)| !p.is_from_file() && ids.get(id) != Some(id))
            .map(|(_, p)| p.place.clone())
            .collect();
        for place in stale {
            place.close();
        }
        self.empty_ask = None;
        self.old_mail.forget_asks();
        crate::ui::dialog::cancel_questions(&self.window);
    }

    /// What is only remembered by account id, and read or asked for again:
    /// the next account with the id would be shown another one's mail, and
    /// acting on it would reach its own.
    fn forget_by_account_id(&mut self) {
        self.thread_cache.clear();
        self.thread_cache_order.clear();
        self.current_thread.clear();
        self.listed_thread.clear();
        self.list_selection.clear();
        self.list_slots.clear();
        self.list_heard.clear();
        self.carried_threads.clear();
        self.carried_bodies.clear();
        self.sender_cache.clear();
        self.tag_view_cache.clear();
        self.smart_view_cache.clear();
        self.unified_starred_rows.clear();
        self.provisionals.clear();
        self.stand_ins.clear();
        self.sent_files.clear();
        self.related_ids.clear();
        self.remote_override.clear();
        self.read_history.clear();
        self.filter_moved.clear();
        self.indexed_folders.clear();
        self.dropped_unread.clear();
        self.snoozed_held.clear();
        self.sent_index_requested.clear();
        self.keyword_sync_at.clear();
        self.flag_sync_at.clear();
        self.outbox_by_account.clear();
        self.server_identities.clear();
        self.worker_stops.clear();
    }
}

/// An undo entry under its accounts' new ids. One that touches a removed
/// account goes: half of a move between two accounts must not be undone.
fn follow_undo(mut entry: UndoEntry, ids: &NewIds) -> Option<UndoEntry> {
    // A discarded message can still be opened, to go from another account.
    if matches!(entry.step, super::undo::UndoStep::Reopen { .. }) {
        ids.follow(&mut entry.account_id);
        return Some(entry);
    }
    entry.account_id = ids.of(entry.account_id)?;
    for (account_id, _) in &mut entry.also {
        *account_id = ids.of(*account_id)?;
    }
    let threads = entry.threads.iter_mut().flat_map(|(_, t)| t);
    for m in entry.rows.iter_mut().chain(threads) {
        m.account_id = ids.of(m.account_id)?;
    }
    Some(entry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::test_support::msg;
    use crate::app::undo::UndoStep;

    fn accounts(emails: &[&str]) -> Vec<AccountConfig> {
        emails
            .iter()
            .map(|e| AccountConfig {
                email: e.to_string(),
                ..crate::config::local_account()
            })
            .collect()
    }

    fn ids(before: &[&str], now: &[&str]) -> Option<NewIds> {
        let before: Vec<String> = before.iter().map(|e| e.to_string()).collect();
        NewIds::between(&before, &accounts(now))
    }

    #[test]
    fn removing_an_account_moves_the_ones_after_it() {
        let ids = ids(&["x", "a", "b"], &["a", "b"]).unwrap();
        assert_eq!([1, 2, 3].map(|i| ids.of(i)), [None, Some(1), Some(2)]);
    }

    #[test]
    fn an_account_added_or_edited_moves_none() {
        assert_eq!(ids(&["a", "b"], &["a", "b"]), None);
        assert_eq!(ids(&["a", "b"], &["a", "b", "c"]), None);
        assert_eq!(ids(&[], &["a"]), None, "the first launch");
    }

    #[test]
    fn removing_the_last_account_is_a_change_too() {
        let ids = ids(&["a", "b"], &["a"]).unwrap();
        assert_eq!([1, 2].map(|i| ids.of(i)), [Some(1), None]);
    }

    #[test]
    fn an_edited_address_is_the_same_account_on_screen() {
        let edited = ids(&["a", "b"], &["a", "new b"]).unwrap();
        assert_eq!(edited.of(2), None, "its server may be another one");
        assert_eq!(edited.on_screen(2, 2), HashMap::from([(1, 1), (2, 2)]));
        let removed = ids(&["x", "a"], &["a"]).unwrap();
        assert_eq!(removed.on_screen(2, 1), HashMap::from([(2, 1)]));
    }

    #[test]
    fn keys_follow_without_meeting_each_other() {
        let ids = ids(&["x", "a", "b"], &["a", "b"]).unwrap();
        let mut map = HashMap::from([((1, 7), "x"), ((2, 7), "a"), ((3, 7), "b")]);
        ids.rekey(&mut map, |k| &mut k.0);
        assert_eq!(map, HashMap::from([((1, 7), "a"), ((2, 7), "b")]));
    }

    #[test]
    fn an_undo_follows_its_accounts_or_goes() {
        let entry = |account_id, other| UndoEntry {
            account_id,
            what: String::new(),
            step: UndoStep::CreateFolder {
                path: "Work".into(),
            },
            at: std::time::Instant::now(),
            rows: vec![msg(account_id, 1, 1)],
            threads: Vec::new(),
            rows_return: true,
            also: vec![(
                other,
                UndoStep::DeleteFolder {
                    path: "Work".into(),
                },
            )],
        };
        let ids = ids(&["x", "a", "b"], &["a", "b"]).unwrap();
        let e = follow_undo(entry(2, 3), &ids).unwrap();
        assert_eq!((e.account_id, e.also[0].0, e.rows[0].account_id), (1, 2, 1));
        assert!(follow_undo(entry(1, 2), &ids).is_none());
        assert!(follow_undo(entry(2, 1), &ids).is_none());
    }
}
