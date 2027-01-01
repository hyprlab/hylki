//! Moves between accounts while the accounts change (#930).

use std::collections::{BTreeMap, HashSet};

use crate::i18n::i18n;
use crate::worker::MailRequest;

use super::super::account_ids::{NewIds, REMOVED};
use super::super::model::AppModel;
use super::TransferTally;

impl TransferTally {
    fn follow_accounts(&mut self, ids: &NewIds) {
        self.dest_accounts = std::mem::take(&mut self.dest_accounts)
            .into_iter()
            .filter_map(|a| ids.of(a))
            .collect();
        self.dest_folders = std::mem::take(&mut self.dest_folders)
            .into_iter()
            .filter_map(|(a, path)| Some((ids.of(a)?, path)))
            .collect();
        self.landed.retain_mut(|l| {
            ids.follow(&mut l.src_account);
            ids.follow(&mut l.dest_account);
            ids.follow(&mut l.row.account_id);
            l.src_account != REMOVED && l.dest_account != REMOVED
        });
    }
}

impl AppModel {
    /// The moves under way go on between the same two accounts.
    pub(in crate::app) fn follow_transfers(&mut self, ids: &NewIds) {
        for t in self.transfers.values_mut() {
            ids.follow(&mut t.src_account);
            ids.follow(&mut t.dest_account);
            if let Some(row) = &mut t.row {
                ids.follow(&mut row.account_id);
            }
        }
        self.transfer_tally.follow_accounts(ids);
        self.filter_retries.follow_accounts(ids);
    }

    /// The workers were replaced: a move from or to an account that has none
    /// now, removed or switched off, would wait for ever. It stops, and its
    /// message is back on its folder's list. A removed account is not
    /// reported: removing it is what stopped the move.
    pub(in crate::app) fn stop_cut_off_transfers(&mut self) {
        let cut: HashSet<u64> = self
            .transfers
            .iter()
            .filter(|(_, t)| {
                [t.src_account, t.dest_account]
                    .iter()
                    .any(|a| !self.workers.contains_key(a))
            })
            .map(|(token, _)| *token)
            .collect();
        if cut.is_empty() {
            return;
        }
        tracing::info!("{} moves to other accounts stopped", cut.len());
        self.transfer_tally.queue.retain(|t| !cut.contains(t));
        self.transfer_tally.out.retain(|t| !cut.contains(t));
        let mut folders = BTreeMap::new();
        for token in cut {
            let Some(t) = self.transfers.remove(&token) else {
                continue;
            };
            let removed = t.src_account == REMOVED || t.dest_account == REMOVED;
            if removed || t.by_filter.is_some() {
                self.transfer_tally.done += 1;
            } else {
                self.transfer_tally.failed += 1;
                self.transfer_tally
                    .error
                    .get_or_insert_with(|| i18n("the connection to the server was restarted"));
            }
            if !t.copy {
                let key = (t.src_account, t.src_path, t.uid);
                self.pending_moves.borrow_mut().remove(&key);
                self.pending_into.borrow_mut().remove(&key);
                folders.insert((key.0, key.1), t.src_folder);
            }
        }
        for ((account_id, path), folder_id) in folders {
            self.send_to(account_id, MailRequest::SyncFolder { folder_id, path });
        }
        self.transfer_step();
    }
}
