//! Save as File (#398): one message whole as a `.eml`, or a conversation
//! as one mbox file, which On This Computer imports again.

use relm4::ComponentSender;

use crate::i18n::{i18n, i18n_f, ni18n_f};
use crate::mail::message_file::{eml_file_name, mbox_file_name, mbox_of};
use crate::models::Message;
use crate::worker::MailRequest;

use super::model::AppModel;
use super::msg::AppMsg;

/// How long a save may wait on its servers before its toast shows, so a
/// quick one opens its dialog without a toast flashing by.
const SAVE_TOAST_DELAY: std::time::Duration = std::time::Duration::from_millis(500);

/// A save waiting on its messages' bytes from their servers.
pub(super) struct PendingSave {
    name: String,
    /// Several messages, written as one mbox file.
    mbox: bool,
    /// Each message's time and, once here, its bytes, in the file's order.
    parts: Vec<(u64, i64, Option<Vec<u8>>)>,
    /// Says the save is under way while the bytes come, which for a long
    /// conversation takes a while before the dialog opens.
    toast: adw::Toast,
}

impl PendingSave {
    fn progress_title(&self) -> String {
        let total = self.parts.len() as u32;
        if !self.mbox {
            return i18n("Fetching the message to save…");
        }
        let done = self.parts.iter().filter(|p| p.2.is_some()).count() as u32;
        if done == 0 {
            return ni18n_f(
                "Fetching {n} message to save…",
                "Fetching {n} messages to save…",
                total,
                &[("n", &total.to_string())],
            );
        }
        ni18n_f(
            "Fetched {n} of {total} message…",
            "Fetched {n} of {total} messages…",
            total,
            &[("n", &done.to_string()), ("total", &total.to_string())],
        )
    }
}

impl AppModel {
    /// Save as File on `m`, or on `conversation` when the row stands for
    /// one: every message of it, the reader's whole conversation when it is
    /// the one open, which takes in the replies from Sent.
    pub(super) fn save_as_file(
        &mut self,
        m: &Message,
        conversation: Vec<Message>,
        sender: &ComponentSender<Self>,
    ) {
        let mut messages = if conversation.len() > 1 && self.thread_star_target(m) {
            self.current_thread.clone()
        } else {
            conversation
        };
        if messages.len() <= 1 {
            self.save_message(m, sender);
            return;
        }
        messages.sort_by_key(|c| c.timestamp);
        self.save_messages(&m.subject, messages, sender);
    }

    /// Save as File from the command palette: the conversation open in the
    /// reader, unless a card of it is picked, then that card's message.
    pub(super) fn save_open_as_file(&mut self, sender: &ComponentSender<Self>) {
        let Some(m) = self.reply_target_owned() else {
            return;
        };
        if self.acts_on_conversation(false) && self.thread_star_target(&m) {
            let mut messages = self.current_thread.clone();
            messages.sort_by_key(|c| c.timestamp);
            self.save_messages(&m.subject, messages, sender);
        } else {
            self.save_message(&m, sender);
        }
    }

    /// One message as a `.eml`, asked of its server first.
    fn save_message(&mut self, m: &Message, sender: &ComponentSender<Self>) {
        // A message open from a file is saved from the bytes it was read
        // from, over its own window.
        if let Some(raw) = self.file_raw(m) {
            let parent = self
                .popouts
                .get(&(m.account_id, m.id))
                .map(|p| gtk::prelude::Cast::upcast(p.place.window().clone()));
            self.save_message_file(eml_file_name(&m.subject), raw.clone(), parent);
            return;
        }
        self.ask_for_save(
            eml_file_name(&m.subject),
            false,
            std::slice::from_ref(m),
            sender,
        );
    }

    fn save_messages(
        &mut self,
        subject: &str,
        messages: Vec<Message>,
        sender: &ComponentSender<Self>,
    ) {
        self.ask_for_save(mbox_file_name(subject), true, &messages, sender);
    }

    /// Ask each message's server for its bytes; the save dialog opens once
    /// they are all here. A message no server holds (one in the Outbox) is
    /// left out.
    fn ask_for_save(
        &mut self,
        name: String,
        mbox: bool,
        messages: &[Message],
        sender: &ComponentSender<Self>,
    ) {
        let mut parts = Vec::new();
        let mut asks = Vec::new();
        for m in messages {
            if self.outbox_item(m.account_id, m.id).is_some() {
                continue;
            }
            let Some(path) = self.resolve_folder_path(m) else {
                continue;
            };
            let token = self.next_transfer;
            self.next_transfer += 1;
            parts.push((token, m.timestamp, None));
            asks.push((m.account_id, token, path, m.uid));
        }
        let Some(&(first, _, _)) = parts.first() else {
            return;
        };
        for (_, token, _, _) in &asks {
            self.save_tokens.insert(*token, first);
        }
        let toast = adw::Toast::builder()
            .priority(adw::ToastPriority::High)
            .timeout(0)
            .button_label(i18n("Cancel"))
            .build();
        let s = sender.clone();
        toast.connect_button_clicked(move |_| s.input(AppMsg::StopSave(first)));
        let save = PendingSave {
            name,
            mbox,
            parts,
            toast,
        };
        save.toast.set_title(&save.progress_title());
        self.pending_saves.insert(first, save);
        let s = sender.clone();
        gtk::glib::timeout_add_local_once(SAVE_TOAST_DELAY, move || {
            s.input(AppMsg::SaveSlow(first))
        });
        for (account_id, token, path, uid) in asks {
            self.send_to(
                account_id,
                MailRequest::ExportRaw {
                    token,
                    path,
                    uid,
                    for_reader: true,
                },
            );
        }
    }

    /// A save still waiting after [`SAVE_TOAST_DELAY`] shows its toast.
    pub(super) fn save_slow(&self, save: u64) {
        if let Some(pending) = self.pending_saves.get(&save) {
            self.show_toast(&pending.toast);
        }
    }

    /// Cancel on a save's toast: the bytes still on their way are dropped
    /// as they come (their tokens find no save) and no dialog opens.
    pub(super) fn stop_save(&mut self, save: u64) {
        if let Some(pending) = self.pending_saves.remove(&save) {
            pending.toast.dismiss();
        }
    }

    /// One message's bytes for a save, `true` when `token` was one. The
    /// dialog opens with the last of them; one that failed ends the save.
    pub(super) fn take_saved_raw(&mut self, token: u64, raw: &Result<Vec<u8>, String>) -> bool {
        let Some(save) = self.save_tokens.remove(&token) else {
            return false;
        };
        let raw = match raw {
            Ok(raw) => raw,
            Err(e) => {
                self.save_tokens.retain(|_, s| *s != save);
                if let Some(pending) = self.pending_saves.remove(&save) {
                    pending.toast.dismiss();
                }
                self.notice_error(i18n_f("Could not save the message: {e}", &[("e", e)]));
                return true;
            }
        };
        let Some(pending) = self.pending_saves.get_mut(&save) else {
            return true;
        };
        if let Some(part) = pending.parts.iter_mut().find(|p| p.0 == token) {
            part.2 = Some(raw.clone());
        }
        if pending.parts.iter().any(|p| p.2.is_none()) {
            pending.toast.set_title(&pending.progress_title());
            return true;
        }
        let Some(PendingSave {
            name,
            mbox,
            parts,
            toast,
        }) = self.pending_saves.remove(&save)
        else {
            return true;
        };
        toast.dismiss();
        let mut messages: Vec<(i64, Vec<u8>)> = parts
            .into_iter()
            .filter_map(|(_, time, raw)| raw.map(|raw| (time, raw)))
            .collect();
        let bytes = if mbox {
            mbox_of(&messages)
        } else {
            messages.remove(0).1
        };
        self.save_message_file(name, bytes, None);
        true
    }
}
