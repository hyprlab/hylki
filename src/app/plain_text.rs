//! Plain text in the reader (#747). A card's Show Plain Text puts the
//! message's plain-text version in place of its HTML, and Show Formatted
//! Text the HTML in place of a plain-text version Always display in plain text chose.
//! The reader holds only the body it shows, so the message is asked of its
//! server again, as Save as File asks.

use relm4::prelude::*;

use crate::i18n::i18n;
use crate::models::Message;
use crate::ui::message_view::{MessageViewInput, PlainTextEntry};
use crate::ui::message_window::MessageWindowInput;
use crate::worker::MailRequest;

use super::model::AppModel;
use super::AppMsg;

/// A card's other version waiting on its message's bytes.
pub(super) struct PendingPlain {
    message: Message,
    to_plain: bool,
    reader: relm4::Sender<MessageViewInput>,
}

impl AppModel {
    /// A card's Show Plain Text or Show Formatted Text.
    pub(super) fn show_plain_text(&mut self, m: Message, entry: PlainTextEntry) {
        let key = (m.account_id, m.id);
        let PlainTextEntry {
            swapped,
            to_plain,
            encrypted,
            reader,
        } = entry;
        // Back to the version the message opened with.
        if swapped {
            reader.emit(MessageViewInput::ShowPlainText { key, body: None });
            return;
        }
        // Decrypted mail is decrypted only for the reader, and asking the
        // server would bring back what needs decrypting again: its plain
        // text is made from the body on screen.
        let raw = if encrypted {
            None
        } else if let Some(raw) = self.file_raw(&m) {
            Some(raw.clone())
        } else {
            self.outbox_item(m.account_id, m.id).map(|i| i.raw)
        };
        let path = self.resolve_folder_path(&m);
        if encrypted || raw.is_some() || path.is_none() {
            self.show_other_version(&m, to_plain, &reader, raw.as_deref());
            return;
        }
        let token = self.next_transfer;
        self.next_transfer += 1;
        let (account_id, uid) = (m.account_id, m.uid);
        self.plain_tokens.insert(
            token,
            PendingPlain {
                message: m,
                to_plain,
                reader,
            },
        );
        self.send_to(
            account_id,
            MailRequest::ExportRaw {
                token,
                path: path.unwrap_or_default(),
                uid,
                for_reader: true,
            },
        );
    }

    /// A message's bytes for a card's other version, `true` when `token`
    /// was one.
    pub(super) fn take_plain_raw(&mut self, token: u64, raw: &Result<Vec<u8>, String>) -> bool {
        let Some(PendingPlain {
            message,
            to_plain,
            reader,
        }) = self.plain_tokens.remove(&token)
        else {
            return false;
        };
        if let Err(e) = raw {
            tracing::warn!(
                "message {} could not be fetched for its other version: {e}",
                message.uid
            );
        }
        let raw = raw.as_ref().ok().map(Vec::as_slice);
        self.show_other_version(&message, to_plain, &reader, raw);
        true
    }

    /// Put `m`'s other version in its card, made from `raw` when there is
    /// one. The formatted version needs the message itself; without it the
    /// card stays as it is.
    fn show_other_version(
        &self,
        m: &Message,
        to_plain: bool,
        reader: &relm4::Sender<MessageViewInput>,
        raw: Option<&[u8]>,
    ) {
        let body = if to_plain {
            plain_body(m, raw)
        } else if let Some(raw) = raw {
            crate::worker::extract_body(raw)
        } else {
            self.notice_error(i18n("Could not load the formatted message."));
            return;
        };
        reader.emit(MessageViewInput::ShowPlainText {
            key: (m.account_id, m.id),
            body: Some(body),
        });
    }

    /// Settings → Reading → Always display in plain text. The cached bodies it would
    /// now render otherwise are dropped off the main loop; then whatever is
    /// open is loaded again.
    pub(super) fn set_prefer_plain(&mut self, on: bool, sender: &ComponentSender<Self>) {
        if !pref!(self.prefer_plain = on) {
            return;
        }
        crate::worker::set_prefer_plain(on);
        self.body_cache.clear();
        let s = sender.clone();
        gtk::glib::spawn_future_local(async move {
            let dropped = gtk::gio::spawn_blocking(move || {
                crate::cache::Cache::open().map(|c| c.drop_bodies_for_prefer_plain(on))
            })
            .await;
            match dropped {
                Ok(Ok(n)) => tracing::info!("prefer plain text {on}: dropped {n} cached bodies"),
                Ok(Err(e)) => tracing::warn!("prefer plain text: cache unavailable: {e}"),
                Err(_) => {}
            }
            s.input(AppMsg::PlainBodiesDropped);
        });
    }

    /// The cache holds no body of the old kind: the cards forget their
    /// swapped versions, and every open message is loaded again.
    pub(super) fn reload_for_prefer_plain(&mut self) {
        self.body_cache.clear();
        self.message_view.emit(MessageViewInput::ForgetPlainText);
        self.popouts_emit(|| MessageWindowInput::ForgetPlainText);
        let mut open: Vec<(u32, u32, String, u32)> = self
            .current_thread
            .iter()
            .chain(self.current.iter())
            .filter_map(|m| Some((m.account_id, m.id, self.resolve_folder_path(m)?, m.uid)))
            .collect();
        for p in self.popouts.values() {
            for &((account_id, folder_id, uid), (_, id)) in &p.members {
                if let Some(path) = self.folder_path(account_id, folder_id) {
                    open.push((account_id, id, path, uid));
                }
            }
        }
        open.sort();
        open.dedup();
        for (account_id, message_id, path, uid) in open {
            self.send_to(
                account_id,
                MailRequest::LoadBody {
                    message_id,
                    path,
                    uid,
                },
            );
        }
    }
}

/// The sender's own plain-text version; failing that (none was sent, or
/// the server could not be asked) the text of the HTML the reader holds.
fn plain_body(m: &Message, raw: Option<&[u8]>) -> String {
    raw.and_then(crate::worker::extract_plain)
        .unwrap_or_else(|| {
            // HTML runs spaces together, and the tags taken out leave theirs.
            let text = crate::cache::body_text(&m.body)
                .lines()
                .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
                .collect::<Vec<_>>()
                .join("\n");
            crate::worker::plain_document(&text)
        })
}

#[cfg(test)]
mod tests {
    use super::plain_body;

    /// HTML sent alone shows its own text, as plain mail shows.
    #[test]
    fn html_alone_shows_its_text() {
        let mut m = crate::models::test_util::msg(1, 1, 1);
        m.body = "<html><body><p>Hello <b>there</b></p><p>Bye</p></body></html>".into();
        let raw = b"Content-Type: text/html\r\n\r\n<p>Hello <b>there</b></p>\r\n";
        for body in [plain_body(&m, Some(raw)), plain_body(&m, None)] {
            assert!(
                body.contains("<div class=\"hylki-plain\">Hello there"),
                "{body}"
            );
            assert!(!body.contains("<b>"), "{body}");
        }
    }
}
