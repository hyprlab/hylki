//! Sending a message that goes out as several (#847): encrypted with S/MIME,
//! with a copy of its own for each Bcc recipient (see
//! `compose::smime_mime::Copies`).
//!
//! All of them are written to the Outbox when Send is pressed, and sent from
//! there. The copies wait for the message itself, and once it has gone they
//! are queued messages like any other: one the server will not take shows in
//! the Outbox under its recipient's name, and is tried again on its own.

use crate::cache::Cache;
use crate::config::AccountConfig;
use crate::i18n::i18n_f;
use crate::models::OutboxItem;
use crate::worker::outbox::{queue_outbox_message, waits_for_network};
use crate::worker::{offline_text, split_addresses, OutgoingMessage, WorkerEvent};

/// The Outbox id of `msg` if it goes out as several messages, for a flush
/// to send. It is there since Send was pressed; one that is not is
/// written now. `None` when it is an ordinary message, or there is no
/// Outbox, and then building it says so.
pub(super) fn queued_in_copies(
    cache: Option<&Cache>,
    account_id: u32,
    account: &AccountConfig,
    msg: &OutgoingMessage,
    sent_path: Option<&str>,
) -> Option<u32> {
    if !msg.smime_encrypt || msg.encrypt {
        return None;
    }
    let from = msg
        .from_alias
        .as_deref()
        .and_then(|a| crate::worker::parse_recipients(a).into_iter().next())
        .map_or_else(|| account.email.clone(), |(_, addr)| addr);
    let (_, hidden) = split_addresses(&msg.to, &msg.cc, &msg.bcc, &from);
    if hidden.is_empty() {
        return None;
    }
    if let Some(id) = msg
        .outbox_origin
        .filter(|id| super::send_journal::in_hand(*id))
    {
        super::send_journal::release(id);
        return Some(id);
    }
    queue_outbox_message(cache, account_id, account, msg, sent_path, "", None)
}

/// Whether the message queued as `id` has gone.
pub(super) fn has_gone(cache: Option<&Cache>, account_id: u32, id: u32) -> bool {
    cache.is_some_and(|c| !c.outbox_items(account_id).iter().any(|i| i.id == id))
}

/// What the user reads when a queued message would not go: that it is kept,
/// the first time.
pub(super) fn flush_failed(item: &OutboxItem, error: &str) -> WorkerEvent {
    let args = [("subject", item.subject.as_str()), ("e", error)];
    if item.attempts <= 1 {
        if error == offline_text() {
            return waits_for_network();
        }
        return WorkerEvent::send_error(i18n_f(
            "Could not send “{subject}”: {e}. It is in the Outbox.",
            &args,
        ));
    }
    WorkerEvent::error(i18n_f("Still could not send “{subject}”: {e}", &args))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Bcc recipient's copy goes after the message, and only then is it
    /// listed: until it has gone there is one message to edit or delete.
    #[test]
    fn copies_wait_for_the_message_they_go_with() {
        let cache = Cache::in_memory().expect("cache");
        let queue = |subject: &str| {
            let to = ["bob@x".to_string()];
            let id = cache
                .queue_outbox(1, "me@x", &to, "Bob", subject, "", b"m", None, "", None)
                .expect("queued");
            let copies = [
                ("ada@x".to_string(), b"a".to_vec()),
                ("cy@x".to_string(), b"c".to_vec()),
            ];
            cache.add_outbox_copies(id, b"mine", &copies).expect("kept");
            id
        };
        let gone = queue("Sent");
        let listed = cache.outbox_items(1);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].sent_raw.as_deref(), Some(&b"mine"[..]));
        assert!(!has_gone(Some(&cache), 1, gone));

        let copies = cache.outbox_sent(gone, 1);
        assert!(has_gone(Some(&cache), 1, gone));
        let shown: Vec<_> = copies
            .iter()
            .map(|c| (c.rcpts.join(","), c.raw.clone(), c.subject.as_str()))
            .collect();
        assert_eq!(
            shown,
            [
                ("ada@x".to_string(), b"a".to_vec(), "Sent"),
                ("cy@x".to_string(), b"c".to_vec(), "Sent")
            ]
        );
        assert!(copies.iter().all(|c| c.sent_raw.is_none()));
        // One that was not taken waits by itself.
        cache.outbox_sent(copies[0].id, 1);
        cache.record_outbox_failure(copies[1].id, "550 no such user");
        assert_eq!(cache.outbox_items(1).len(), 1);

        // Deleted, or edited, before it went: nobody gets a copy.
        let dropped = queue("Dropped");
        cache.delete_outbox(dropped);
        assert_eq!(cache.outbox_items(1).len(), 1);
    }
}
