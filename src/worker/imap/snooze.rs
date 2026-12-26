//! Finding moved mail again by Message-ID, for an undone move and for
//! snoozed mail coming back (#527).

use std::collections::HashSet;

use async_imap::types::Fetch;
use futures::TryStreamExt;

use super::{ensured, After, Emit, ImapWorker};
use crate::worker::imap::mutate::{move_messages, store_flags};
use crate::worker::imap::retry::load_messages_retry;
use crate::worker::imap::summary::{bare_msgid, bracketed, message_ids_of};
use crate::worker::imap::wire::{
    fetch_uids, logged_fetch, quoted, search_uids, sel, store_uids, uid_set,
};
use crate::worker::imap::ImapSession;
use crate::worker::{SeenMarks, WorkerEvent};

/// The UIDs `message_ids` have in `path`, where a move put them: their UIDs
/// changed in transit, their Message-IDs did not. Leaves `path` selected.
pub(super) async fn find_by_message_ids(
    sess: &mut ImapSession,
    path: &str,
    message_ids: &[String],
) -> Result<Vec<u32>, async_imap::error::Error> {
    let exists = sel(sess, path).await?.exists;
    let mut uids = search_message_ids(sess, message_ids).await?;
    let wanted = wanted_ids(message_ids);
    // Some servers (iCloud among them) can't be trusted with HEADER
    // searches: the index lags behind a just-landed move, and our stored
    // ids are lowercased while the server's match may be case-sensitive.
    // FETCH has neither problem: before declaring the messages gone, read
    // the newest headers (a move lands at the top of the UID space) and
    // match Message-IDs locally. The same goes for some of them missing.
    if uids.len() < wanted.len() && exists > 0 {
        let lo = exists.saturating_sub(199).max(1);
        let fetches = logged_fetch(sess, &format!("{lo}:{exists}"), MESSAGE_ID_ITEMS).await?;
        uids.extend(named_by(&fetches, &wanted));
        uids.sort_unstable();
        uids.dedup();
    }
    Ok(uids)
}

/// The UIDs in the selected folder of the messages with one of
/// `message_ids`. HEADER matches any part of the value, and the sender chose the id: a
/// short one is found inside other messages' too. What the search finds is
/// therefore only a candidate, taken when its own header names a wanted id.
pub(super) async fn search_message_ids(
    sess: &mut ImapSession,
    message_ids: &[String],
) -> Result<Vec<u32>, async_imap::error::Error> {
    let wanted = wanted_ids(message_ids);
    let ids: Vec<&str> = message_ids
        .iter()
        .map(|id| bracketed(id))
        .filter(|id| searchable(id))
        .collect();
    let mut found: HashSet<u32> = HashSet::new();
    for chunk in ids.chunks(MESSAGE_IDS_PER_SEARCH) {
        found.extend(search_uids(sess, message_id_query(chunk)).await?);
    }
    let mut found: Vec<u32> = found.into_iter().collect();
    found.sort_unstable();
    let mut uids = Vec::new();
    for chunk in found.chunks(HEADERS_PER_FETCH) {
        let fetches: Vec<Fetch> = fetch_uids(sess, uid_set(chunk), MESSAGE_ID_ITEMS)
            .await?
            .try_collect()
            .await?;
        uids.extend(named_by(&fetches, &wanted));
    }
    uids.sort_unstable();
    uids.dedup();
    Ok(uids)
}

/// Message-IDs as [`search_message_ids`] compares them.
fn wanted_ids(message_ids: &[String]) -> HashSet<String> {
    message_ids
        .iter()
        .map(|id| bare_msgid(id))
        .filter(|id| !id.is_empty())
        .collect()
}

/// Whether a search can ask for `id`: a quoted string holds no control
/// characters, and other than ASCII needs a charset not every server has.
/// One such id must not fail the search for the others beside it.
fn searchable(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b == b' ' || b.is_ascii_graphic())
}

/// The UIDs of the messages whose Message-ID is one of `wanted`.
fn named_by<'a>(
    fetches: &'a [Fetch],
    wanted: &'a HashSet<String>,
) -> impl Iterator<Item = u32> + 'a {
    fetches.iter().filter_map(|f| {
        f.uid
            .filter(|_| message_ids_of(f).iter().any(|id| wanted.contains(id)))
    })
}

/// Mark the messages of `message_ids` in `path` that `marks` covers.
pub(super) async fn set_marks(
    sess: &mut ImapSession,
    path: &str,
    message_ids: &[String],
    marks: &SeenMarks,
) -> Result<(), async_imap::error::Error> {
    let marked: Vec<String> = message_ids
        .iter()
        .filter(|id| marks.covers(id))
        .cloned()
        .collect();
    if marked.is_empty() {
        return Ok(());
    }
    let uids = find_by_message_ids(sess, path, &marked).await?;
    store_flags(sess, path, &uids, "\\Seen", marks.seen).await
}

/// How many Message-IDs one search asks for. A search per id cost a round
/// trip each: undoing a 425-message delete on Gmail spent nine minutes on
/// them while the account's other requests waited (#296). The OR chain
/// nests one level per id, so it stays short enough for any server.
const MESSAGE_IDS_PER_SEARCH: usize = 50;

/// How many of the messages found are asked for their header at once.
const HEADERS_PER_FETCH: usize = 500;

const MESSAGE_ID_ITEMS: &str = "(UID BODY.PEEK[HEADER.FIELDS (MESSAGE-ID)])";

/// `HEADER Message-ID "a"`, or `OR OR HEADER Message-ID "a" HEADER
/// Message-ID "b" HEADER Message-ID "c"` for several: IMAP's OR takes two
/// keys.
fn message_id_query(ids: &[&str]) -> String {
    let mut q = "OR ".repeat(ids.len().saturating_sub(1));
    q.push_str(
        &ids.iter()
            .map(|id| format!("HEADER Message-ID {}", quoted(id)))
            .collect::<Vec<_>>()
            .join(" "),
    );
    q
}

impl<E: Emit> ImapWorker<E> {
    /// Snoozed mail's time has come (#527): unread again, back where it
    /// was, and that folder listed so the app sees it arrive.
    pub(super) async fn on_unsnooze(
        &mut self,
        path: String,
        dest: String,
        dest_folder_id: u32,
        message_ids: Vec<String>,
    ) -> After {
        let account_id = self.account_id;
        let account = &self.account;
        let cache = &self.cache;
        let session = &mut self.session;
        let emit = &self.emit;
        let use_envelope = &mut self.use_envelope;
        let moved: Result<Vec<u32>, async_imap::error::Error> = async {
            let sess = ensured(session);
            let uids = find_by_message_ids(sess, &path, &message_ids).await?;
            if uids.is_empty() {
                return Ok(uids);
            }
            // Back as new mail is: unread, so it is seen to have come back.
            let _: Vec<Fetch> = store_uids(sess, uid_set(&uids), "-FLAGS (\\Seen)")
                .await?
                .try_collect()
                .await?;
            move_messages(sess, &path, &uids, &dest).await?;
            Ok(uids)
        }
        .await;
        let uids = match moved {
            Ok(uids) => uids,
            Err(e) => {
                tracing::warn!("snooze: could not bring {message_ids:?} back from {path:?}: {e}");
                emit(WorkerEvent::Unsnoozed {
                    message_ids,
                    done: false,
                });
                return After::lost_if(true);
            }
        };
        if uids.is_empty() {
            tracing::info!("snooze: {message_ids:?} no longer in {path:?}");
        } else {
            if let Some(c) = cache.as_ref() {
                for uid in &uids {
                    c.delete_message(account_id, &path, *uid);
                }
            }
            if let Ok(messages) = load_messages_retry(
                account_id,
                session,
                account,
                dest_folder_id,
                &dest,
                use_envelope,
                cache.as_ref(),
            )
            .await
            {
                if let Some(c) = cache.as_ref() {
                    c.upsert_messages(account_id, &dest, &messages);
                }
                emit(WorkerEvent::Messages {
                    folder_id: dest_folder_id,
                    messages,
                });
            }
        }
        emit(WorkerEvent::Unsnoozed {
            message_ids,
            done: true,
        });
        After::Done
    }
}

#[cfg(test)]
mod tests {
    use super::{bare_msgid, message_id_query, searchable, wanted_ids};

    #[test]
    fn message_id_search_pairs_its_keys() {
        assert_eq!(
            message_id_query(&["a@x"]),
            r#"HEADER Message-ID "a@x""#
        );
        assert_eq!(
            message_id_query(&["a@x", "b@x", "c@x"]),
            r#"OR OR HEADER Message-ID "a@x" HEADER Message-ID "b@x" HEADER Message-ID "c@x""#
        );
    }

    #[test]
    fn a_quote_in_an_id_stays_inside_the_string() {
        assert_eq!(
            message_id_query(&[r#"a"b\c@x"#]),
            r#"HEADER Message-ID "a\"b\\c@x""#
        );
        assert!(searchable(r#"a"b\c@x"#));
        assert!(searchable(r#""a b"@x"#));
        assert!(!searchable(""));
        assert!(!searchable("a@x\r\na1 noop"));
        assert!(!searchable("a@x\0"));
        assert!(!searchable("é@x"));
    }

    #[test]
    fn ids_compare_by_what_their_brackets_hold() {
        for spelling in [
            "a@x",
            "<A@X>",
            " <a@x> (made by hand)",
            "(note) <a@x>",
            "<a@\r\n x>",
            // As the cache can hold them, trimmed at the ends only.
            "a@x> (made by hand)",
            "a@x>\r\nmessage-id: <b@x",
        ] {
            assert_eq!(bare_msgid(spelling), "a@x", "{spelling:?}");
        }
        assert_eq!(bare_msgid("<>"), "");
        assert!(wanted_ids(&["".into(), "<>".into()]).is_empty());
    }
}
