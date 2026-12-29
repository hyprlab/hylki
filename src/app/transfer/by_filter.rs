//! Moves to another account that a filter asked for.

use crate::models::Message;
use crate::worker::MailRequest;

use super::super::filter_transfer::Look;
use super::super::model::AppModel;
use super::super::msg::AppMsg;
use super::Transfer;

/// What a filter's move carries beside the message.
#[derive(Clone, Default)]
pub(super) struct ByFilter {
    /// The keywords of the message's tags, which the copy gets too.
    pub(super) tags: Vec<String>,
    /// Stored even where the folder has a message with its Message-ID.
    pub(super) store_anyway: bool,
}

impl AppModel {
    /// Move the messages filters file into other accounts, each with the
    /// path of its folder, the receiving account and the folder there. An
    /// original whose account has lost its Trash stays where it is.
    pub(in crate::app) fn transfer_by_filter(
        &mut self,
        items: Vec<(String, Message, u32, String)>,
    ) {
        let mut dests = std::collections::BTreeSet::new();
        for (src_path, m, dest_account, dest_path) in items {
            dests.insert((dest_account, dest_path.clone()));
            let tags = m
                .keywords
                .iter()
                .filter(|k| self.tags.iter().any(|t| t.keyword.eq_ignore_ascii_case(k)))
                .cloned()
                .collect();
            self.queue_move(Transfer {
                src_account: m.account_id,
                src_folder: m.folder_id,
                src_path,
                uid: m.uid,
                dest_account,
                dest_path,
                seen: !m.unread,
                flagged: m.starred,
                row: Some(m),
                copy: false,
                never_erase: true,
                by_filter: Some(ByFilter {
                    tags,
                    store_anyway: false,
                }),
            });
        }
        for (dest_account, dest) in dests {
            self.start_moves(dest_account, dest);
        }
    }

    /// A filter's move did not get through: the message comes back, and is
    /// tried again later.
    pub(super) fn filter_move_failed(&mut self, t: Transfer) {
        let key = (t.src_account, t.src_path.clone(), t.uid);
        let wait = self.filter_retries.failed(key);
        let sender = self.self_sender.clone();
        let (account_id, path) = (t.src_account, t.src_path.clone());
        gtk::glib::timeout_add_local_once(wait, move || {
            sender.emit(AppMsg::RetryFilterMoves { account_id, path });
        });
        self.put_back(t);
    }

    /// A message could not be read out of its folder. For a filter's move
    /// that is not reported: the list was the cache's, and the message has
    /// mostly been moved or deleted elsewhere since. The next sync settles it.
    pub(super) fn transfer_unread(&mut self, token: u64, error: String) {
        if self
            .transfers
            .get(&token)
            .is_none_or(|t| t.by_filter.is_none())
        {
            self.transfer_failed(token, error);
            return;
        }
        tracing::info!("a filter could not read a message to move it: {error}");
        self.transfer_tally.out.remove(&token);
        if let Some(t) = self.transfers.remove(&token) {
            self.filter_move_failed(t);
        }
        self.transfer_tally.done += 1;
        self.transfer_step();
    }

    /// The folder said it has a filter's message already. Taken at its word
    /// only for the same message: some senders put one Message-ID on
    /// everything they send, and the original would go to Trash with no
    /// copy anywhere. True when the message is on its way again.
    pub(super) fn stored_all_the_same(&mut self, token: u64) -> bool {
        let Some(t) = self.transfers.get(&token) else {
            return false;
        };
        let (Some(row), Some(cache), Some(f)) = (&t.row, &self.cache, &t.by_filter) else {
            return false;
        };
        if f.store_anyway {
            return false;
        }
        // What this session put there may not be in the cache yet.
        let ours = self
            .filter_retries
            .stored_in(t.dest_account, &t.dest_path, row);
        let cached: Vec<Look> = cache
            .locate_by_message_id(&row.message_id)
            .into_iter()
            .filter(|(a, p, _)| *a == t.dest_account && *p == t.dest_path)
            .filter_map(|(a, p, uid)| cache.message_at(a, &p, uid))
            .map(|m| Look::of(&m))
            .collect();
        if Look::of(row).is_held(&ours, &cached) {
            return false;
        }
        let (account, req) = (
            t.src_account,
            MailRequest::ExportRaw {
                token,
                path: t.src_path.clone(),
                uid: t.uid,
                for_reader: false,
            },
        );
        if let Some(f) = self
            .transfers
            .get_mut(&token)
            .and_then(|t| t.by_filter.as_mut())
        {
            f.store_anyway = true;
        }
        self.send_to(account, req);
        true
    }
}
