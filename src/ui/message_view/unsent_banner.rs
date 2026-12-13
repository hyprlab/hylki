//! An Outbox card's banner: why the message was not sent (#802). The
//! status bar says so when the send fails, but the message is read later,
//! from the Outbox, when that bar is gone.

use super::MessageView;
use crate::encoding::escape_html;
use crate::i18n::i18n;
use crate::models::{Message, OUTBOX_FOLDER_ID};

/// The banner, or nothing for a card with no reason to give. Like the
/// template's it is never patched in after the paint: a new failure is
/// shown when the message is opened again.
pub(super) fn unsent_row_html(reason: &str) -> String {
    if reason.is_empty() {
        return String::new();
    }
    format!(
        "<div class=\"hylki-unsub hylki-unsent\"><span class=\"hylki-unsub-text\">\
         <b>{}</b> {}</span></div>",
        escape_html(&i18n("Not sent:")),
        escape_html(reason),
    )
}

impl MessageView {
    /// Why `m` was not sent, when it is the Outbox message the app gave a
    /// reason for. An Outbox row's id is its queue number, which a real
    /// message in the same account can share, hence the folder check.
    pub(super) fn unsent_reason(&self, m: &Message) -> Option<&str> {
        let (key, reason) = self.outbox_reason.as_ref()?;
        (m.folder_id == OUTBOX_FOLDER_ID && *key == (m.account_id, m.id)).then_some(reason.as_str())
    }
}
