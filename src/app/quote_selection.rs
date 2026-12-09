//! Quote Selection (#775): a reply or a forward that quotes only the text
//! selected in the reader.

use relm4::prelude::*;

use crate::i18n::i18n;
use crate::mail::attribution::attribution;
use crate::mail::quote::quoted_selection;
use crate::models::Message;
use crate::ui::compose::{ComposePrefill, Original};
use crate::ui::context_menu::MenuEntry;

use super::model::AppModel;
use super::msg::AppMsg;
use super::prefill::{forward_header, forward_prefill, reply_all_prefill, reply_prefill};

/// What the selection is quoted in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QuoteIn {
    Reply,
    ReplyAll,
    Forward,
}

/// The Quote Selection submenu of a message whose selected text is `html`.
/// `window` opens the composer in a window, for a pop-out, which has no pane.
pub(super) fn quote_selection_entry(
    m: &Message,
    html: &str,
    window: bool,
    sender: &ComponentSender<AppModel>,
) -> MenuEntry {
    let entry = |quote_in: QuoteIn, label: String, icon: &str| {
        let (s, message, html) = (sender.input_sender().clone(), m.clone(), html.to_string());
        MenuEntry::new(label, move || {
            let _ = s.send(AppMsg::QuoteSelection {
                quote_in,
                message: Box::new(message.clone()),
                html: html.clone(),
                window,
            });
        })
        .icon(icon)
    };
    MenuEntry::submenu(
        i18n("Quote Selection"),
        vec![vec![
            entry(QuoteIn::Reply, i18n("Reply"), "mail-reply-sender-symbolic"),
            entry(
                QuoteIn::ReplyAll,
                i18n("Reply All"),
                "mail-reply-all-symbolic",
            ),
            entry(QuoteIn::Forward, i18n("Forward"), "mail-forward-symbolic"),
        ]],
    )
    .icon("format-quote-symbolic")
}

/// The answer to `m` that quotes `html` from it. A forward takes none of the
/// message's files along: whoever passes on a paragraph has not asked to
/// send the rest.
fn selection_prefill(
    quote_in: QuoteIn,
    mut m: Message,
    html: &str,
    own: &[String],
    header: &str,
) -> ComposePrefill {
    // The body says how the original was written, and is not quoted.
    let original = Original::of(&std::mem::take(&mut m.body));
    let (prefill, above) = match quote_in {
        QuoteIn::Forward => (forward_prefill(&m), forward_header(&m)),
        QuoteIn::Reply | QuoteIn::ReplyAll => (
            if quote_in == QuoteIn::Reply {
                reply_prefill(&m, own, header)
            } else {
                reply_all_prefill(&m, own, header)
            },
            attribution(header, &m.from_name, &m.from_addr, m.timestamp, &m.date),
        ),
    };
    ComposePrefill {
        body_html: quoted_selection(&above, html),
        original,
        ..prefill
    }
}

impl AppModel {
    pub(super) fn on_quote_selection(
        &mut self,
        quote_in: QuoteIn,
        message: Message,
        html: &str,
        window: bool,
        sender: &ComponentSender<Self>,
    ) {
        let mut m = self.with_cached_body(message);
        if let Some(subject) = self.decrypted_subject(&m) {
            m.subject = subject;
        }
        let own = self.own_identities(m.account_id);
        let prefill = selection_prefill(quote_in, m.clone(), html, &own, &self.reply_header);
        let prefill = match quote_in {
            QuoteIn::Forward => self.quoting(&m, prefill),
            QuoteIn::Reply | QuoteIn::ReplyAll => self.reply_context(&m, prefill),
        };
        if window {
            self.open_compose(m.account_id, prefill, sender);
        } else {
            self.open_reply(m.account_id, prefill, (m.account_id, m.id), sender);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::test_support::msg;

    fn message() -> Message {
        let mut m = msg(1, 1, 10);
        m.from_addr = "ada@example.com".into();
        m.to = "me@example.com, bob@example.com".into();
        m.subject = "Plans".into();
        m.message_id = "plans@example.com".into();
        m.body = "<p>first</p><p>second</p>".into();
        m
    }

    /// Only the selection is quoted; the rest is the reply it would be.
    #[test]
    fn a_reply_quotes_the_selection_alone() {
        let own = ["me@example.com".to_string()];
        let p = selection_prefill(QuoteIn::ReplyAll, message(), "<p>second</p>", &own, "");
        assert!(p
            .body_html
            .contains("<blockquote><p>second</p></blockquote>"));
        assert!(!p.body_html.contains("first"));
        assert_eq!(p.to, "ada@example.com");
        assert_eq!(p.cc, "bob@example.com");
        assert_eq!(p.subject, "Re: Plans");
        assert_eq!(p.in_reply_to, "plans@example.com");
        assert_eq!(p.original, Original::Formatted);
        let p = selection_prefill(QuoteIn::Reply, message(), "<p>second</p>", &own, "");
        assert_eq!(p.cc, "");
    }

    #[test]
    fn a_forward_names_the_original_and_takes_no_files() {
        let mut m = message();
        m.has_attachment = true;
        let p = selection_prefill(QuoteIn::Forward, m, "<p>second</p>", &[], "");
        assert!(p.body_html.contains("Forwarded message"));
        assert!(!p.body_html.contains("first"));
        assert_eq!(p.subject, "Fwd: Plans");
        assert_eq!(p.forwards, "plans@example.com");
        assert!(p.in_reply_to.is_empty());
        assert!(p.attachments.is_empty());
    }
}
