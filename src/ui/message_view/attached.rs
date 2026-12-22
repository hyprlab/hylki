//! Messages attached to a message, shown beneath it (#778). The carrier's
//! card lists them as files either way; here each is also drawn in full, in
//! a box of its own with its own header and a sandboxed frame like any
//! message's. A message attached to an attached one stays a file of that
//! one, opened in a window of its own.

use super::document::circle_html;
use super::frame::frame_document;
use super::html::attr_escape;
use super::remote::has_remote_resources;
use super::snippets::{addr_html, att_chips_html, inline_icon_svg, recipients_html};
use super::types::{CardAttachment, MessageViewInput};
use super::MessageView;
use crate::encoding::escape_html;
use crate::i18n::i18n;
use crate::models::{Attachment, Message};
use relm4::prelude::*;

type Key = (u32, u32);

/// The attached messages of one page that open by themselves; the ones past
/// these limits show their header, and open at a click. Every open frame
/// holds a rendered document, and a mailing list digest has no upper bound.
const OPEN_MAX: usize = 30;
const OPEN_BYTES: usize = 4 * 1024 * 1024;

/// The files of a message that are messages, each with its place among all
/// the message's files.
type Sources = Vec<(usize, Attachment)>;

/// One attached message, read.
pub(crate) struct AttachedMessage {
    /// Its place among the carrier's files.
    index: usize,
    message: Message,
    files: Vec<CardAttachment>,
    /// It refers to remote content, which the blocked-content banner counts.
    remote: bool,
}

/// By its place alone: relm4 logs every input, and this holds whole bodies.
impl std::fmt::Debug for AttachedMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AttachedMessage")
            .field("index", &self.index)
            .finish_non_exhaustive()
    }
}

/// A carrier's attached messages read off the main loop.
#[derive(Debug)]
pub(crate) struct AttachedRead {
    key: Key,
    sources: Sources,
    messages: Vec<AttachedMessage>,
}

/// What the reader holds for one carrier.
struct Carried {
    sources: Sources,
    /// `None` while they are being read.
    messages: Option<Vec<AttachedMessage>>,
    /// Tells this set from every other, so a page knows whether it shows it.
    stamp: u64,
}

/// The attached messages of the conversation on screen.
pub(super) struct Attached {
    /// Preference: they are shown at all.
    shown: bool,
    carried: std::collections::HashMap<Key, Carried>,
    /// Opened or closed by hand, by carrier and place.
    folds: std::collections::HashMap<(Key, usize), bool>,
    /// The set each card of the newest page was drawn with.
    page: std::collections::HashMap<Key, u64>,
    next_stamp: u64,
}

impl Default for Attached {
    fn default() -> Self {
        Self {
            shown: true,
            carried: Default::default(),
            folds: Default::default(),
            page: Default::default(),
            next_stamp: 1,
        }
    }
}

impl Attached {
    /// The messages to draw beneath `key`'s body.
    fn of(&self, key: Key) -> &[AttachedMessage] {
        if !self.shown {
            return &[];
        }
        self.carried
            .get(&key)
            .and_then(|c| c.messages.as_deref())
            .unwrap_or(&[])
    }

    /// The stamp of what [`Attached::of`] gives; 0 for nothing.
    fn stamp(&self, key: Key) -> u64 {
        if self.of(key).is_empty() {
            return 0;
        }
        self.carried.get(&key).map_or(0, |c| c.stamp)
    }
}

/// Read the messages among `sources`. Encrypted ones are left out: reading
/// one may ask for a passphrase, which only opening it should.
fn read(account_id: u32, sources: &Sources) -> Vec<AttachedMessage> {
    sources
        .iter()
        .filter(|(_, a)| crate::mail::message_file::starts_with_headers(&a.data))
        .filter(|(_, a)| !crate::mail::protected::is_encrypted(&a.data))
        .map(|(index, a)| {
            let mut message = crate::worker::summary_from_raw(account_id, 0, 0, &a.data);
            message.body = crate::worker::render_attached(&a.data);
            AttachedMessage {
                index: *index,
                remote: has_remote_resources(&message.body),
                files: crate::worker::attachments_of(&a.data)
                    .0
                    .iter()
                    .map(CardAttachment::of)
                    .collect(),
                message,
            }
        })
        .collect()
}

/// How many of the messages, by body size in page order, open by themselves.
/// The first always does.
fn open_count(sizes: impl Iterator<Item = usize>) -> usize {
    let mut total = 0usize;
    sizes
        .take(OPEN_MAX)
        .enumerate()
        .take_while(|(n, size)| {
            total = total.saturating_add(*size);
            *n == 0 || total <= OPEN_BYTES
        })
        .count()
}

/// How the frames of a page are drawn, as `message_frame` takes it.
struct Look<'a> {
    restrict: bool,
    dark: bool,
    style: &'a crate::config::ReaderStyle,
    accent: &'a str,
    reader: bool,
    zoom: u32,
}

/// One attached message's box. `asleep` holds its document back until its
/// box and its carrier's card are both open, as a folded card's is.
fn box_html(key: Key, a: &AttachedMessage, look: &Look<'_>, closed: bool, asleep: bool) -> String {
    let m = &a.message;
    let doc = frame_document(
        &m.body,
        look.restrict,
        look.dark,
        look.style,
        look.accent,
        look.reader,
        look.zoom,
    );
    // Every field is the attached message's own, so the sender's to choose,
    // and this is the trusted wrapper: escaped like a card's header.
    format!(
        "<article class=\"hylki-emb{closed}\" data-key=\"{aid}:{id}\" data-idx=\"{idx}\">\
         <header class=\"hylki-emb-hdr\" title=\"{tip}\">\
         <div class=\"hylki-hdr-line\">{ava}<span class=\"hylki-from\">{from}</span>{addr}\
         <span class=\"hylki-hdr-meta\"><span class=\"hylki-date\">{date}</span></span>\
         <button type=\"button\" class=\"hylki-emb-open\" title=\"{open}\">{win}</button></div>\
         <div class=\"hylki-emb-subject\">{subject}</div>{rcpt}</header>\
         <div class=\"hylki-emb-body\"><div class=\"hylki-pan\">\
         <iframe class=\"hylki-frame\" style=\"height:0px\" tabindex=\"-1\" \
         sandbox=\"allow-same-origin allow-popups\" {attr}=\"{doc}\"></iframe></div>\
         <div class=\"hylki-atts\">{files}</div></div></article>",
        closed = if closed { " closed" } else { "" },
        aid = key.0,
        id = key.1,
        idx = a.index,
        tip = attr_escape(&i18n("Double-click to open in a new window")),
        ava = circle_html(&m.from_name, &m.from_addr, &m.from_addr, look.dark),
        from = escape_html(&m.from_name),
        // A sender with no name already shows the address in its place.
        addr = if m.from_addr.is_empty() || m.from_addr == m.from_name {
            String::new()
        } else {
            addr_html(&m.from_addr)
        },
        date = if m.timestamp == 0 {
            String::new()
        } else {
            escape_html(&m.datetime_full())
        },
        open = attr_escape(&i18n("Open")),
        win = inline_icon_svg("adw-external-link-symbolic"),
        subject = escape_html(&m.subject),
        rcpt = recipients_html(m, true),
        attr = if closed || asleep {
            "data-hylki-srcdoc"
        } else {
            "srcdoc"
        },
        doc = attr_escape(&doc),
        files = att_chips_html(key, Some(a.index), &a.files),
    )
}

/// The container beneath a card's files, always emitted so messages read
/// after the paint can be patched into it.
pub(super) fn attached_row_html(key: Key, inner: &str) -> String {
    format!(
        "<div class=\"hylki-embs\" data-key=\"{}:{}\">{inner}</div>",
        key.0, key.1
    )
}

impl MessageView {
    /// Read the attached messages the app has handed over since, off the
    /// main loop, and forget those whose carrier is gone.
    pub(super) fn read_attached(&mut self, sender: &ComponentSender<Self>) {
        let mut wanted: Vec<(Key, Sources)> = Vec::new();
        let mut kept = std::collections::HashMap::new();
        if self.attached.shown {
            for (key, atts) in &self.card_atts {
                let sources: Sources = atts
                    .iter()
                    .enumerate()
                    .filter_map(|(i, a)| Some((i, a.message.clone()?)))
                    .collect();
                if sources.is_empty() {
                    continue;
                }
                let carried = match self.attached.carried.remove(key) {
                    Some(c) if c.sources == sources => c,
                    _ => {
                        wanted.push((*key, sources.clone()));
                        self.attached.next_stamp += 1;
                        Carried {
                            sources,
                            messages: None,
                            stamp: self.attached.next_stamp,
                        }
                    }
                };
                kept.insert(*key, carried);
            }
        }
        self.attached.carried = kept;
        self.attached_changed();
        if wanted.is_empty() {
            return;
        }
        let s = sender.input_sender().clone();
        gtk::glib::spawn_future_local(async move {
            let done = gtk::gio::spawn_blocking(move || {
                wanted
                    .into_iter()
                    .map(|(key, sources)| AttachedRead {
                        key,
                        messages: read(key.0, &sources),
                        sources,
                    })
                    .collect::<Vec<_>>()
            })
            .await;
            match done {
                Ok(done) => s.emit(MessageViewInput::AttachedRead(done)),
                Err(_) => tracing::warn!("attached messages could not be read"),
            }
        });
    }

    pub(super) fn on_attached_read(&mut self, done: Vec<AttachedRead>) {
        for r in done {
            // Another conversation, or other files, since.
            if let Some(c) = self.attached.carried.get_mut(&r.key) {
                if c.sources == r.sources {
                    c.messages = Some(r.messages);
                }
            }
        }
        self.attached_changed();
    }

    fn attached_changed(&mut self) {
        self.blocked = self.has_remote() && !self.remote_allowed;
        self.patch_attached();
    }

    /// Settings → Conversations → Show attached messages in full.
    pub(super) fn on_set_attached_shown(&mut self, on: bool, sender: &ComponentSender<Self>) {
        if self.attached.shown != on {
            self.attached.shown = on;
            self.read_attached(sender);
        }
    }

    /// Settings → Reading → Always display in plain text changed: they are
    /// rendered as it says.
    pub(super) fn reread_attached(&mut self, sender: &ComponentSender<Self>) {
        self.attached.carried.clear();
        self.read_attached(sender);
    }

    pub(super) fn on_attached_folded(&mut self, key: Key, index: usize, closed: bool) {
        self.attached.folds.insert((key, index), closed);
    }

    /// Whether anything on screen refers to remote content.
    pub(super) fn has_remote(&self) -> bool {
        self.thread.iter().any(|m| {
            has_remote_resources(&m.body)
                || self
                    .attached
                    .of((m.account_id, m.id))
                    .iter()
                    .any(|a| a.remote)
        })
    }

    /// Each card's attached messages, rendered, for the document builder.
    pub(super) fn attached_html(&self, dark: bool) -> std::collections::HashMap<Key, String> {
        let accent = self.accent_hex();
        let keys: Vec<Key> = self.thread.iter().map(|m| (m.account_id, m.id)).collect();
        let mut left = open_count(
            keys.iter()
                .flat_map(|k| self.attached.of(*k))
                .map(|a| a.message.body.len()),
        );
        let folded = self.folded_cards();
        let mut out = std::collections::HashMap::new();
        for key in keys {
            let look = Look {
                restrict: !self.remote_allowed,
                dark,
                style: if self.sender_style.contains(&key) {
                    &crate::config::ReaderStyle::NONE
                } else {
                    &self.reader_style
                },
                accent: &accent,
                reader: self.reader_mode,
                zoom: self.zoom,
            };
            let mut html = String::new();
            for a in self.attached.of(key) {
                let past = left == 0;
                left = left.saturating_sub(1);
                let closed = *self.attached.folds.get(&(key, a.index)).unwrap_or(&past);
                html.push_str(&box_html(key, a, &look, closed, folded.contains(&key)));
            }
            if !html.is_empty() {
                out.insert(key, html);
            }
        }
        out
    }

    /// The page just built holds every attached message read so far.
    pub(super) fn note_attached_drawn(&mut self) {
        self.attached.page = self
            .thread
            .iter()
            .map(|m| (m.account_id, m.id))
            .map(|k| (k, self.attached.stamp(k)))
            .collect();
    }

    /// Put the attached messages into the cards that do not show them yet.
    /// A page still loading takes them in when it is ready.
    pub(super) fn patch_attached(&mut self) {
        if !self.webview_ready || self.current.is_none() || self.ready_uri != self.latest_uri {
            return;
        }
        let stale: Vec<Key> = self
            .thread
            .iter()
            .map(|m| (m.account_id, m.id))
            .filter(|k| self.attached.page.get(k).copied().unwrap_or(0) != self.attached.stamp(*k))
            .collect();
        if stale.is_empty() {
            return;
        }
        let html = self.attached_html(self.effective_dark());
        let mut js = String::new();
        for key in stale {
            js.push_str(&format!(
                "hylkiAttached('{}:{}',{});",
                key.0,
                key.1,
                serde_json::to_string(html.get(&key).map_or("", String::as_str))
                    .unwrap_or_else(|_| "''".into()),
            ));
            let stamp = self.attached.stamp(key);
            self.attached.page.insert(key, stamp);
        }
        self.run_js_or_warn(&js, "attached messages patch");
    }

    /// The messages printed after `key`'s own.
    pub(super) fn attached_to_print(&self, key: Key) -> impl Iterator<Item = &Message> {
        self.attached.of(key).iter().map(|a| &a.message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attachment(name: &str, raw: &str) -> Attachment {
        Attachment {
            name: name.into(),
            data: raw.as_bytes().into(),
        }
    }

    fn look(style: &crate::config::ReaderStyle) -> Look<'_> {
        Look {
            restrict: true,
            dark: false,
            style,
            accent: "#3584e4",
            reader: false,
            zoom: 100,
        }
    }

    const NOTE: &str = "From: Ann <ann@example.org>\r\nTo: bob@example.org\r\n\
        Subject: Lunch\r\nDate: Tue, 1 Dec 2026 12:00:00 +0000\r\n\
        Content-Type: multipart/mixed; boundary=b\r\n\r\n\
        --b\r\nContent-Type: text/plain\r\n\r\nAt noon?\r\n\
        --b\r\nContent-Type: application/pdf; name=\"menu.pdf\"\r\n\
        Content-Disposition: attachment; filename=\"menu.pdf\"\r\n\r\nPDF\r\n--b--\r\n";

    #[test]
    fn a_digest_is_read_message_by_message() {
        let raw = "From: list@example.org\r\nTo: bob@example.org\r\nSubject: Digest\r\n\
            MIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=o\r\n\r\n\
            --o\r\nContent-Type: text/plain\r\n\r\nToday's topics\r\n\
            --o\r\nContent-Type: multipart/digest; boundary=d\r\n\r\n\
            --d\r\n\r\nFrom: a@example.org\r\nSubject: One\r\n\r\nfirst text\r\n\
            --d\r\n\r\nFrom: b@example.org\r\nSubject: Two\r\n\r\nsecond text\r\n\
            --d--\r\n--o--\r\n";
        let sources: Sources = crate::worker::extract_attachments_of(raw.as_bytes())
            .iter()
            .map(CardAttachment::of)
            .enumerate()
            .filter_map(|(i, a)| Some((i, a.message?)))
            .collect();
        let got = read(1, &sources);
        let seen: Vec<_> = got.iter().map(|a| a.message.subject.as_str()).collect();
        assert_eq!(seen, ["One", "Two"]);
        assert!(got[0].message.body.contains("first text"));
        assert!(got[1].message.body.contains("second text"));
    }

    #[test]
    fn only_readable_messages_are_shown() {
        let encrypted = "From: a@example.org\r\nSubject: x\r\n\
            Content-Type: text/plain\r\n\r\n-----BEGIN PGP MESSAGE-----\r\n\r\nabc\r\n\
            -----END PGP MESSAGE-----\r\n";
        let sources = vec![
            (0, attachment("note.eml", NOTE)),
            (1, attachment("junk.eml", "not a message")),
            (4, attachment("secret.eml", encrypted)),
        ];
        let got = read(1, &sources);
        assert_eq!(got.iter().map(|a| a.index).collect::<Vec<_>>(), [0]);
        assert_eq!(got[0].files.len(), 1);
    }

    /// A file that is not a message is never read as one.
    #[test]
    fn a_card_keeps_the_bytes_of_messages_only() {
        assert!(CardAttachment::of(&attachment("note.EML", NOTE))
            .message
            .is_some());
        assert!(CardAttachment::of(&attachment("menu.pdf", NOTE))
            .message
            .is_none());
    }

    #[test]
    fn a_box_names_its_files_by_both_places() {
        let a = &read(1, &vec![(2, attachment("note.eml", NOTE))])[0];
        let style = crate::config::ReaderStyle::NONE;
        let html = box_html((7, 9), a, &look(&style), false, false);
        assert!(html.contains("data-key=\"7:9\" data-idx=\"2\""), "{html}");
        assert!(html.contains("data-idx=\"2.0\""), "{html}");
        assert!(html.contains(" srcdoc=\""), "{html}");
        // The frame names no card: its height is not the carrier's.
        assert!(
            html.contains("<iframe class=\"hylki-frame\" style="),
            "{html}"
        );
        assert!(html.contains("sandbox=\"allow-same-origin allow-popups\""));
        assert!(!html.contains("allow-scripts"));
    }

    /// Closed, or in a folded card, its document is held back.
    #[test]
    fn a_closed_box_loads_nothing() {
        let a = &read(1, &vec![(0, attachment("note.eml", NOTE))])[0];
        let style = crate::config::ReaderStyle::NONE;
        for (closed, asleep) in [(true, false), (false, true)] {
            let html = box_html((1, 1), a, &look(&style), closed, asleep);
            assert!(!html.contains(" srcdoc=\""), "{html}");
            assert!(html.contains(" data-hylki-srcdoc=\""), "{html}");
        }
    }

    /// The header is in the trusted wrapper, and the attached sender's.
    #[test]
    fn a_hostile_header_stays_text() {
        let raw = "From: \"<img src=x onerror=alert(1)>\" <a@example.org>\r\n\
            To: \"<script>x</script>\" <b@example.org>\r\n\
            Subject: </article><script>alert(1)</script>\r\n\r\nhi\r\n";
        let a = &read(1, &vec![(0, attachment("x.eml", raw))])[0];
        let style = crate::config::ReaderStyle::NONE;
        let html = box_html((1, 1), a, &look(&style), false, false);
        assert!(!html.contains("<script"), "{html}");
        assert!(!html.contains("<img src=x"), "{html}");
        assert_eq!(html.matches("</article>").count(), 1);
    }

    #[test]
    fn a_long_digest_opens_only_in_part() {
        assert_eq!(open_count([10, 10].into_iter()), 2);
        assert_eq!(open_count(std::iter::repeat_n(10, 100)), OPEN_MAX);
        assert_eq!(open_count([OPEN_BYTES * 2, 10].into_iter()), 1);
        assert_eq!(open_count([10, OPEN_BYTES, 10].into_iter()), 1);
        assert_eq!(open_count(std::iter::empty()), 0);
    }
}
