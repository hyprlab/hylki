//! The files of mail that is only looked at in the gallery. Nobody opened it, so
//! what goes wrong is for the log.

use crate::cache::Cache;
use crate::worker::render::attachments::attachments_of;
use crate::worker::WorkerEvent;

/// Answer for one message with what came of fetching it, and keep its files.
pub(super) fn previewed(
    cache: Option<&Cache>,
    account_id: u32,
    path: &str,
    uid: u32,
    raw: Result<Vec<u8>, String>,
    emit: &impl Fn(WorkerEvent),
) {
    let items = match raw {
        Ok(raw) => {
            let (items, cacheable) = attachments_of(&raw);
            if let Some(c) = cache.filter(|_| cacheable) {
                c.save_attachments(account_id, path, uid, &items);
                c.mark_attachments_checked(account_id, path, uid);
            }
            items
        }
        Err(e) => {
            tracing::debug!("[account {account_id}] no files of message {uid} in {path}: {e}");
            Vec::new()
        }
    };
    emit(WorkerEvent::Previewed { path: path.to_string(), uid, items });
}

/// Answer for the messages whose files are on this computer. The others are
/// left in `uids`.
pub(super) fn serve_previews(cache: &Cache, account_id: u32, path: &str, uids: &mut Vec<u32>, emit: &impl Fn(WorkerEvent)) {
    uids.retain(|uid| {
        let items = cache.load_attachments(account_id, path, *uid);
        let missing = items.is_empty();
        if !missing {
            emit(WorkerEvent::Previewed { path: path.to_string(), uid: *uid, items });
        }
        missing
    });
}

/// None of these can be had.
pub(super) fn no_previews(path: &str, uids: &[u32], emit: &impl Fn(WorkerEvent)) {
    for uid in uids {
        emit(WorkerEvent::Previewed { path: path.to_string(), uid: *uid, items: Vec::new() });
    }
}
