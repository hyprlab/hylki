//! The files of several messages in one FETCH, each handed on as it comes.

use std::time::Instant;

use async_imap::types::Fetch;
use futures::TryStreamExt;

use super::{After, Emit, ImapWorker};
use crate::worker::imap::bodies::raw_of;
use crate::worker::imap::retry::with_one_retry;
use crate::worker::imap::wire::{fetch_uids, select_for_read, uid_set};
use crate::worker::previews::{no_previews, previewed};

impl<E: Emit> ImapWorker<E> {
    pub(super) async fn on_load_previews(&mut self, path: String, mut uids: Vec<u32>) -> After {
        let (account_id, cache, emit) = (self.account_id, self.cache.as_ref(), &self.emit);
        let fetched = with_one_retry(&mut self.session, &self.account, async |session| {
            select_for_read(session, &path).await?;
            let mut coming = fetch_uids(session, uid_set(&uids), "(BODY.PEEK[])").await?;
            // A message can come in several items, not all of which say
            // which one it is.
            let mut last = None;
            while let Some(item) = coming.try_next().await? {
                let item: Fetch = item;
                last = item.uid.or(last);
                let (Some(uid), Some(raw)) = (last, raw_of(&item)) else { continue };
                // Asked for again after the connection was lost, it is not
                // answered twice.
                if let Some(at) = uids.iter().position(|u| *u == uid) {
                    uids.remove(at);
                    previewed(cache, account_id, &path, uid, Ok(raw), emit);
                }
            }
            Ok(())
        })
        .await;
        if let Err(e) = &fetched {
            tracing::debug!("[account {account_id}] files of {path} for the gallery: {e}");
        }
        no_previews(&path, &uids, emit);
        self.previewed_at = Some(Instant::now());
        After::Done
    }
}
