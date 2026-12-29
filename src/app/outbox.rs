//! The Outbox: queued and scheduled mail, shown as a folder of its own.

use relm4::prelude::*;

use crate::i18n::{i18n, i18n_f};
use crate::ui::compose::{ComposePrefill, Original};
use crate::ui::message_list::{MessageListInput, SearchScope};
use crate::ui::sidebar::SidebarInput;
use crate::worker::{FlushWhat, MailRequest};

use super::model::AppModel;
use super::msg::AppMsg;
use super::prefill::{first_recipient, stage_attachments, unsent_prefill};

impl AppModel {
    /// Push the merged queue to the Outbox view and the sidebar's badge. Oldest
    /// first, which is the order the workers send in.
    pub(super) fn push_outbox(&self) {
        let items = self.outbox_items();
        self.sidebars_emit(SidebarInput::SetOutboxCount(items.len() as u32));
        if self.showing_outbox {
            self.message_list.emit(MessageListInput::SetMessages {
                messages: items.iter().map(|i| i.as_message()).collect(),
            });
        }
    }

    /// Every account's queue merged, oldest first — the order they will send in.
    fn outbox_items(&self) -> Vec<crate::models::OutboxItem> {
        let mut items: Vec<crate::models::OutboxItem> =
            self.outbox_by_account.values().flatten().cloned().collect();
        items.sort_by_key(|i| (i.queued_at, i.id));
        items
    }

    /// The queued message behind a list row, if the Outbox is what's shown.
    pub(super) fn outbox_item(
        &self,
        account_id: u32,
        id: u32,
    ) -> Option<crate::models::OutboxItem> {
        if !self.showing_outbox {
            return None;
        }
        self.outbox_by_account
            .get(&account_id)?
            .iter()
            .find(|i| i.id == id)
            .cloned()
    }

    /// Delete on an Outbox row.
    pub(super) fn drop_outbox_row(&mut self, account_id: u32, id: u32) {
        self.send_to(account_id, MailRequest::DeleteOutbox { id });
    }

    /// Render a queued message in the reader. Its bytes are stored with it, so
    /// this is a local render — the same one the worker would produce.
    pub(super) fn show_outbox_message(&mut self, item: &crate::models::OutboxItem) {
        let mut message = item.as_message();
        // Encrypted, only Edit opens it: it may take a passphrase.
        let sealed = crate::mail::protected::is_encrypted(&item.raw);
        message.body = if sealed {
            format!(
                "<p>{}</p>",
                gtk::glib::markup_escape_text(&i18n(
                    "This message is encrypted. Edit it to read it."
                ))
            )
        } else {
            crate::desktop::legacy::current_markup(crate::worker::extract_body(&item.raw))
        };
        message.date = crate::models::OutboxItem::waiting_label(item.queued_at);
        self.attachments = if sealed {
            Vec::new()
        } else {
            crate::worker::extract_attachments_of(&item.raw)
        };
        self.attachments_loading = false;
        self.sync_attachment_drawer();
        self.current = Some(message.clone());
        self.current_thread.clear();
        // An item still on its way out has no failure to report yet.
        let reason = Some(item.last_error.trim())
            .filter(|r| !r.is_empty() && item.status.is_empty())
            .map(|r| ((item.account_id, item.id), crate::worker::readable_error(r)));
        self.message_view
            .emit(crate::ui::message_view::MessageViewInput::SetOutboxReason(reason));
        self.show_message(Some(message), false);
    }

    /// Open a queued Outbox message in the composer.
    ///
    /// The queued copy stays put until the edited version is handed back to the
    /// worker: an editor that is closed again must not have destroyed the only
    /// copy of the message. Attachments are written to a private temp directory,
    /// because the composer attaches files by path and the originals are long
    /// gone (under Flatpak the portal's paths expire). An encrypted one is
    /// decrypted first, off the main thread, as gpg or gpgsm may ask for the
    /// passphrase.
    fn compose_from_outbox(&mut self, account_id: u32, id: u32, sender: &ComponentSender<Self>) {
        let Some(item) = self.queued_item(account_id, id) else {
            return;
        };
        if crate::mail::protected::is_encrypted(&item.raw) {
            // The copy to keep says who is in Bcc, which the message does not.
            let raw = item.sent_raw.unwrap_or(item.raw);
            let s = sender.input_sender().clone();
            std::thread::spawn(move || {
                let _ = s.send(AppMsg::OutboxDecrypted {
                    account_id,
                    id,
                    smime: crate::mail::smime::is_encrypted(&raw),
                    raw: crate::worker::decrypt_draft(&raw),
                });
            });
            return;
        }
        let editable = crate::worker::editable_from_raw(&item.raw, &item.rcpts);
        self.edit_queued(item, editable, sender);
    }

    fn queued_item(&self, account_id: u32, id: u32) -> Option<crate::models::OutboxItem> {
        self.outbox_by_account
            .get(&account_id)?
            .iter()
            .find(|i| i.id == id)
            .cloned()
    }

    /// The composer on a queued message taken apart (and decrypted, if it
    /// was encrypted).
    fn edit_queued(
        &mut self,
        item: crate::models::OutboxItem,
        editable: crate::worker::EditableMessage,
        sender: &ComponentSender<Self>,
    ) {
        let (account_id, id) = (item.account_id, item.id);

        let attachments = stage_attachments(
            &format!("hylki-outbox-{account_id}-{id}"),
            &editable.attachments,
        );

        let prefill = ComposePrefill {
            to: editable.to,
            cc: editable.cc,
            bcc: editable.bcc,
            subject: editable.subject,
            body_html: editable.body_html,
            attachments,
            // The edited message is built again from the composer's fields,
            // so the threading headers have to come along through them: left
            // empty, a reply edited here went out as a new conversation (#741).
            in_reply_to: editable.in_reply_to,
            references: editable.references,
            forwards: item.forwards.clone(),
            draft_origin: None,
            encrypt: editable.encrypt,
            smime_encrypt: editable.smime_encrypt,
            from_encrypted: false,
            from_smime: false,
            receipt: Some(editable.receipt),
            importance: editable.importance,
            outbox_origin: Some(id),
            reply_addressed_to: String::new(),
            from_address: first_recipient(&editable.from)
                .map(|(_, addr)| addr)
                .unwrap_or_default(),
            custom_from: editable.from,
            send_at: item.send_at,
            cloud_uploads: Vec::new(),
            inline_files: Vec::new(),
            block_remote_images: false,
            resumed: false,
            no_signature: false,
            template: false,
            original: Original::Unknown,
            written_plain: editable.plain,
            typed_html: String::new(),
            assistant: false,
        };
        // The Outbox stays the folder on screen: its list is still what's listed,
        // so its toolbar has to stay too. Leaving it would strand the user in a
        // reader offering Reply and Forward for a message that hasn't been sent.
        self.open_compose(account_id, prefill, sender);
    }

    /// Open a message the worker could not send, queue or save (#340). Its
    /// composer closed when Send was pressed, so without this the message is
    /// gone.
    pub(super) fn compose_unsent(
        &mut self,
        account_id: u32,
        m: crate::worker::OutgoingMessage,
        sender: &ComponentSender<Self>,
    ) {
        let own = self.email_of_config(account_id);
        self.open_compose(account_id, unsent_prefill(m, &own), sender);
    }

    /// The messages the router sends here (see `AppModel::route`).
    pub(super) fn on_outbox(&mut self, msg: AppMsg, sender: ComponentSender<Self>) {
        match msg {
            AppMsg::ShowOutbox => {
                self.close_sidebar_peek();
                self.mirror_selection(crate::ui::sidebar::Sel::Outbox);
                // Treated as a folder: same list, same reader, nothing swapped
                // out from under the user. `selected` stays None so no sync or
                // server request is ever aimed at it.
                self.showing_outbox = true;
                self.leave_gallery();
                self.showing_contacts = false;
                self.showing_calendar = false;
                self.unified = false;
                self.tag_view = None;
                self.smart_view = None;
                self.selected = None;
                self.current = None;
                self.current_thread.clear();
                self.attachments.clear();
                self.attachments_loading = false;
                self.sync_attachment_drawer();
                self.message_list.emit(MessageListInput::SetSelected(None));
                self.message_list.emit(MessageListInput::ResetPaging);
                self.apply_view_sort();
                self.message_list
                    .emit(MessageListInput::SetScope(SearchScope::ThisFolder));
                self.message_list
                    .emit(MessageListInput::SetColorize(self.accounts.len() > 1));
                self.set_search_account(None);
                self.show_message(None, false);
                self.push_outbox();
            }

            AppMsg::OutboxItems { account_id, items } => {
                self.outbox_by_account.insert(account_id, items);
                self.push_outbox();
            }

            AppMsg::EditCurrentOutbox => {
                if let Some(m) = self.current.clone() {
                    self.compose_from_outbox(m.account_id, m.id, &sender);
                }
            }

            AppMsg::OutboxDecrypted {
                account_id,
                id,
                smime,
                raw,
            } => {
                // Sent or deleted while gpg asked for the passphrase.
                let Some(item) = self.queued_item(account_id, id) else {
                    return;
                };
                match raw {
                    Ok(plain) => {
                        let mut e = crate::worker::editable_from_raw(&plain, &item.rcpts);
                        (e.encrypt, e.smime_encrypt) = (!smime, smime);
                        if item.bcc_of.is_some() {
                            // The others have theirs: this is only for the
                            // one it was made for.
                            e.to = item.recipients.clone();
                            (e.cc, e.bcc) = (String::new(), String::new());
                        }
                        self.edit_queued(item, e, &sender);
                    }
                    Err(e) => {
                        tracing::warn!("queued message {id} could not be decrypted: {e}");
                        self.notice_error(i18n_f(
                            "Could not decrypt the message: {e}",
                            &[("e", &e)],
                        ));
                    }
                }
            }

            AppMsg::SendCurrentOutbox => {
                if let Some(m) = self.current.clone() {
                    self.send_to(m.account_id, MailRequest::FlushOutbox { what: FlushWhat::One(m.id) });
                }
            }

            AppMsg::SendDueScheduled => {
                // Its one try would be spent on no network; the time is
                // still past when the network is back (#442).
                if !crate::desktop::power::reaches_internet() {
                    return;
                }
                let now = crate::datefmt::now();
                let due: Vec<(u32, u32)> = self
                    .outbox_by_account
                    .iter()
                    .flat_map(|(account_id, items)| {
                        items
                            .iter()
                            .filter(|i| i.send_at.is_some_and(|t| t <= now) && i.attempts <= 1)
                            .map(move |i| (*account_id, i.id))
                    })
                    .collect();
                for (account_id, id) in due {
                    self.send_to(account_id, MailRequest::FlushOutbox { what: FlushWhat::One(id) });
                }
            }

            AppMsg::RetryAllOutbox => {
                let accounts: Vec<u32> = self
                    .outbox_by_account
                    .iter()
                    .filter(|(_, items)| !items.is_empty())
                    .map(|(id, _)| *id)
                    .collect();
                for account_id in accounts {
                    self.send_to(account_id, MailRequest::FlushOutbox { what: FlushWhat::All });
                }
            }
            _ => unreachable!("not routed to on_outbox"),
        }
    }

    /// Send Later (#145): the app's clock. Every half minute, any queued
    /// message whose time has come is flushed by id, which sends it even
    /// though the ordinary flush leaves scheduled mail alone. One try per
    /// scheduling: a failure shows in the Outbox with Send Now to retry,
    /// rather than a loud attempt every tick.
    pub(super) fn start_outbox_clocks(&self, sender: &ComponentSender<Self>) {
        {
            let s = sender.clone();
            gtk::glib::timeout_add_seconds_local(30, move || {
                s.input(AppMsg::SendDueScheduled);
                // Snoozed mail (#527) keeps the same clock.
                s.input(AppMsg::WakeSnoozed);
                gtk::glib::ControlFlow::Continue
            });
        }
    }
}
