//! A card's verification code banner: the one-time sign-in code the
//! message delivers, and a button that copies it.
//!
//! The button posts the page's existing `copy` verb, so the bridge writes
//! the code to the clipboard with nothing new on the Rust side; the page
//! changes the button's label to say it worked.

use super::html::attr_escape;
use super::MessageView;
use crate::encoding::escape_html;
use crate::i18n::i18n;
use crate::models::Message;

/// How old a message may be for its code to be offered. A sign-in code is
/// good for minutes; a day leaves room for a slow server without dressing
/// up last month's mail.
const FRESH_SECS: i64 = 24 * 60 * 60;

/// A card's verification code banner, or nothing for a card without a
/// code. Unlike the other banners it is never patched in after the paint:
/// a body that comes in later renders the card again.
pub(super) fn code_row_html(key: (u32, u32), inner: &str) -> String {
    if inner.is_empty() {
        return String::new();
    }
    format!(
        "<div class=\"hylki-otp\" data-key=\"{}:{}\">{inner}</div>",
        key.0, key.1
    )
}

impl MessageView {
    /// What a card's verification code banner holds: nothing unless the
    /// message is recent and delivers a code, and codes are wanted from
    /// its sender.
    pub(super) fn code_inner_html(&self, m: &Message) -> String {
        if m.body.trim().is_empty() || !fresh(m.timestamp) {
            return String::new();
        }
        let Some(code) =
            crate::mail::verification_code::for_message(&m.from_addr, &m.subject, &m.body, true)
        else {
            return String::new();
        };
        format!(
            "<span class=\"hylki-unsub-text\">{} <b class=\"hylki-otp-code\">{}</b></span>\
             <button type=\"button\" class=\"hylki-unsub-btn\" data-key=\"{}:{}\" \
             data-otp=\"{}\" data-done=\"{}\" title=\"{}\">{}</button>",
            escape_html(&i18n("Verification code:")),
            escape_html(&code),
            m.account_id,
            m.id,
            attr_escape(&code),
            attr_escape(&i18n("Copied")),
            attr_escape(&i18n("Puts the code on the clipboard")),
            escape_html(&i18n("Copy Code")),
        )
    }
}

/// Whether a message sent at `timestamp` (Unix seconds, 0 when unknown) is
/// recent enough for its code to be worth offering.
fn fresh(timestamp: i64) -> bool {
    if timestamp <= 0 {
        return true;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    now - timestamp < FRESH_SECS
}
