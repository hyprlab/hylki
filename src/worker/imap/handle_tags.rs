//! A tag put on, or taken off, many messages of a folder at once: one chunk
//! of a sweep (`app/sweep.rs`), stored in one command where a message at a
//! time held the account's other requests behind thousands.

use super::{ensured, After, Emit, ImapWorker};
use crate::i18n::{i18n, i18n_f};
use crate::worker::imap::gmail::{gmail_labels_wanted, store_gmail_labels_set, tag_labels};
use crate::worker::imap::mutate::store_keyword_many;
use crate::worker::imap::wire::uid_set;
use crate::worker::WorkerEvent;

impl<E: Emit> ImapWorker<E> {
    /// [`on_set_keyword`](Self::on_set_keyword) for a chunk: one STORE, one
    /// cache transaction, one answer. `message_ids` go with `uids`, place
    /// for place, for a mailbox that keeps no keywords of its own.
    pub(super) async fn on_set_keyword_many(
        &mut self,
        path: String,
        uids: Vec<u32>,
        message_ids: Vec<String>,
        keyword: String,
        add: bool,
    ) -> After {
        let account_id = self.account_id;
        let sess = ensured(&mut self.session);
        let stored = store_keyword_many(sess, &path, &uids, &keyword, add).await;
        // On Gmail a tag is a label too (#374).
        if stored.is_ok() && gmail_labels_wanted(account_id) {
            let labels = tag_labels(&keyword, add);
            match store_gmail_labels_set(sess, uid_set(&uids), &labels, add).await {
                Ok(()) => {
                    if let Some(c) = self.cache.as_ref() {
                        c.in_one_transaction(|c| {
                            for uid in &uids {
                                c.set_gmail_label(account_id, &path, *uid, &labels, add);
                            }
                        });
                    }
                    if add {
                        self.folder_refresh_due = true;
                    }
                }
                Err(e) => {
                    tracing::warn!("[account {account_id}] could not set Gmail labels: {e}")
                }
            }
        }
        let ok = match stored {
            Ok(true) => {
                if let Some(c) = self.cache.as_ref() {
                    c.in_one_transaction(|c| {
                        for uid in &uids {
                            c.set_keyword(account_id, &path, *uid, &keyword, add);
                        }
                    });
                }
                true
            }
            Ok(false) => {
                // The mailbox takes no custom keywords: the tags stay in
                // Hylki, as for one message.
                if let Some(c) = self.cache.as_ref() {
                    c.in_one_transaction(|c| {
                        for (uid, mid) in uids.iter().zip(&message_ids) {
                            if mid.is_empty() {
                                c.set_keyword(account_id, &path, *uid, &keyword, add);
                            } else {
                                c.set_local_tag(account_id, mid, &keyword, add);
                            }
                        }
                    });
                }
                if !self.local_tags_noticed {
                    self.local_tags_noticed = true;
                    (self.emit)(WorkerEvent::Notice(i18n(
                        "This server does not store tags, so they are kept on this computer only.",
                    )));
                }
                true
            }
            Err(e) => {
                (self.emit)(WorkerEvent::error(i18n_f(
                    "Could not tag messages: {e}",
                    &[("e", &e.to_string())],
                )));
                false
            }
        };
        (self.emit)(WorkerEvent::TagsSettled {
            path,
            uids,
            keyword,
            ok,
        });
        After::lost_if(!ok)
    }
}
