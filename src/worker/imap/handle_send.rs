//! The handlers for sending: Send Later, sending now (with the Sent copy
//! and the draft it replaces), the Outbox, and saving drafts.

use super::{ensured, After, Emit, ImapSession, ImapWorker};
use crate::cache::Cache;
use crate::config::AccountConfig;
use crate::i18n::{i18n, i18n_f};
use crate::worker::bcc_copies::{has_gone, queued_in_copies};
use crate::worker::compose::build::{build_draft, draft_message_id, restore_msgid_case};
use crate::worker::drafts::{draft_not_saved, saving_text};
use crate::worker::imap::folders::refresh_folders;
use crate::worker::imap::retry::load_messages_retry;
use crate::worker::imap::send::{
    append_draft, delete_draft, file_sent_copy, flush_outbox, index_sent_copy, mark_answered,
};
use crate::worker::local::sent::keep_sent_here;
use crate::worker::outbox::{drop_superseded_outbox, schedule_send, send_failed};
use crate::worker::smtp::{send_smtp, smtp_refused};
use crate::worker::{reply_copy_path, FlushWhat, OutgoingMessage, WorkerEvent};

/// Remove the draft a sent message was written in, if it is this account's,
/// and list Drafts again.
async fn drop_sent_draft(
    account_id: u32,
    account: &AccountConfig,
    cache: Option<&Cache>,
    session: &mut Option<ImapSession>,
    use_envelope: &mut bool,
    message: &OutgoingMessage,
    emit: &impl Fn(WorkerEvent),
) {
    let Some(o) = message
        .draft_origin
        .as_ref()
        .filter(|o| o.account_id == account_id)
    else {
        return;
    };
    // Listing the copy in Sent can leave the session `None` when it fails.
    // The draft then stays in Drafts, where unwrapping used to panic the
    // worker after the message had gone.
    let deleted = match session.as_mut() {
        Some(sess) => delete_draft(sess, &o.path, o.uid).await.is_ok(),
        None => false,
    };
    if let (true, Some(c)) = (deleted, cache) {
        c.delete_message(account_id, &o.path, o.uid);
    }
    if let Ok(messages) = load_messages_retry(
        account_id,
        session,
        account,
        o.folder_id,
        &o.path,
        use_envelope,
        cache,
    )
    .await
    {
        if let Some(c) = cache {
            c.upsert_messages(account_id, &o.path, &messages);
        }
        emit(WorkerEvent::Messages {
            folder_id: o.folder_id,
            messages,
        });
    }
}

impl<E: Emit> ImapWorker<E> {
    /// Send Later (#145): into the Outbox until its time.
    pub(super) async fn on_send_later(
        &mut self,
        mut message: Box<OutgoingMessage>,
        sent_path: Option<String>,
        ticket: u64,
    ) -> After {
        let account_id = self.account_id;
        let account = &self.account;
        let cache = &self.cache;
        let session = &mut self.session;
        let emit = &self.emit;
        let use_envelope = &mut self.use_envelope;
        let at = message.send_at.unwrap_or_default();
        restore_msgid_case(cache.as_ref(), &mut message);
        schedule_send(
            cache.as_ref(),
            account_id,
            account,
            &message,
            sent_path.as_deref(),
            at,
            emit,
        );
        emit(WorkerEvent::SendDone {
            ticket,
            sent: false,
        });
        // The draft it was opened from is superseded by the queued copy.
        if let Some(o) = message.draft_origin.clone() {
            if o.account_id == account_id {
                if let Some(sess) = session.as_mut() {
                    let _ = delete_draft(sess, &o.path, o.uid).await;
                }
                if let Some(c) = cache.as_ref() {
                    c.delete_message(account_id, &o.path, o.uid);
                }
                if let Ok(messages) = load_messages_retry(
                    account_id,
                    session,
                    account,
                    o.folder_id,
                    &o.path,
                    use_envelope,
                    cache.as_ref(),
                )
                .await
                {
                    emit(WorkerEvent::Messages {
                        folder_id: o.folder_id,
                        messages,
                    });
                }
            }
        }
        After::Done
    }

    /// Send now: SMTP, then the Sent copy, the answered mark and the draft it replaces.
    pub(super) async fn on_send(
        &mut self,
        mut message: Box<OutgoingMessage>,
        sent_path: Option<String>,
        ticket: u64,
    ) -> After {
        let account_id = self.account_id;
        let account = &self.account;
        let cache = &self.cache;
        let session = &mut self.session;
        let emit = &self.emit;
        let use_envelope = &mut self.use_envelope;
        emit(WorkerEvent::Status(i18n("Sending…")));
        restore_msgid_case(cache.as_ref(), &mut message);
        if let Some(id) = queued_in_copies(
            cache.as_ref(),
            account_id,
            account,
            &message,
            sent_path.as_deref(),
        ) {
            flush_outbox(
                cache.as_ref(),
                account_id,
                account,
                FlushWhat::One(id),
                session,
                use_envelope,
                emit,
                true,
            )
            .await;
            let sent = has_gone(cache.as_ref(), account_id, id);
            if sent {
                drop_sent_draft(
                    account_id,
                    account,
                    cache.as_ref(),
                    session,
                    use_envelope,
                    &message,
                    emit,
                )
                .await;
            }
            emit(WorkerEvent::SendDone { ticket, sent });
            return After::Done;
        }
        match send_smtp(account, &message).await {
            Ok(raw) => {
                // Gone: out of the Outbox it was journaled in (#678) at once, not
                // after the copies and the draft, which a quit or a crash can cut short.
                drop_superseded_outbox(cache.as_ref(), account_id, &message, emit);
                emit(WorkerEvent::Status(String::new()));
                mark_answered(
                    session,
                    cache.as_ref(),
                    account_id,
                    &message.in_reply_to,
                    &message.forwards,
                    emit,
                )
                .await;
                // Save a copy to the Sent folder, or beside the
                // original for a reply (#468); sending still counts
                // as success even if this part fails.
                let reply = reply_copy_path(
                    account,
                    account_id,
                    cache.as_ref(),
                    &message.in_reply_to,
                    message.from_alias.as_deref(),
                );
                let log = |event: &str| {
                    crate::desktop::send_log::note(&account.email, &message.subject, "", event)
                };
                let sess = ensured(session);
                // Whether a copy of the message exists somewhere other than
                // the draft it was written in, which is deleted next.
                let kept = match file_sent_copy(sess, reply.as_deref(), sent_path.as_deref(), &raw)
                    .await
                {
                    Ok(Some(path)) => {
                        log(&format!("copy saved to {path}"));
                        index_sent_copy(
                            account_id,
                            session,
                            account,
                            &path,
                            use_envelope,
                            cache.as_ref(),
                            emit,
                        )
                        .await;
                        true
                    }
                    Ok(None) => {
                        let from = message.from_alias.as_deref();
                        keep_sent_here(account, from, &raw, &message.subject, emit);
                        true
                    }
                    Err(e) => {
                        // The message went, so it is not the Outbox's: keep
                        // the copy for the next connection to file (#678).
                        let e = e.to_string();
                        let held = cache.as_ref().is_some_and(|c| {
                            c.queue_sent_copy(
                                account_id,
                                &raw,
                                reply.as_deref(),
                                sent_path.as_deref(),
                                &e,
                            )
                            .is_some()
                        });
                        log(&if held {
                            format!("copy refused by the server: {e}; kept to save later")
                        } else {
                            format!("copy refused by the server: {e}; draft left in Drafts")
                        });
                        emit(WorkerEvent::error(if held {
                            i18n_f(
                                "Message sent, but saving it to Sent failed: {e}. A copy is kept and saved there at the next connection.",
                                &[("e", &e)],
                            )
                        } else {
                            i18n_f("Message sent, but saving to Sent failed: {e}", &[("e", &e)])
                        }));
                        held
                    }
                };
                // If sending an edited draft (from this account), remove the
                // now-obsolete draft and refresh the Drafts folder. With no
                // copy kept anywhere, the draft is the only one left.
                if kept {
                    drop_sent_draft(
                        account_id,
                        account,
                        cache.as_ref(),
                        session,
                        use_envelope,
                        &message,
                        emit,
                    )
                    .await;
                }
                // This version replaces the queued one it was edited from.
                emit(WorkerEvent::Sent);
                emit(WorkerEvent::SendDone { ticket, sent: true });
            }
            Err(e) => {
                emit(WorkerEvent::Status(String::new()));
                send_failed(
                    cache.as_ref(),
                    account_id,
                    account,
                    &message,
                    sent_path.as_deref(),
                    &e.to_string(),
                    smtp_refused(&e),
                    emit,
                );
                emit(WorkerEvent::SendDone {
                    ticket,
                    sent: false,
                });
            }
        }
        After::Done
    }

    /// Try the Outbox now, one message or all of them.
    pub(super) async fn on_flush_outbox(&mut self, what: FlushWhat) -> After {
        let account_id = self.account_id;
        let account = &self.account;
        let cache = &self.cache;
        let session = &mut self.session;
        let emit = &self.emit;
        let use_envelope = &mut self.use_envelope;
        flush_outbox(
            cache.as_ref(),
            account_id,
            account,
            what,
            session,
            use_envelope,
            emit,
            true,
        )
        .await;
        After::Done
    }

    /// Save a draft or a template, replacing the version it was edited from.
    pub(super) async fn on_save_draft(
        &mut self,
        message: Box<OutgoingMessage>,
        folder_id: u32,
        path: String,
        autosave: Option<u32>,
        template: bool,
    ) -> After {
        let account_id = self.account_id;
        let account = &self.account;
        let cache = &self.cache;
        let session = &mut self.session;
        let emit = &self.emit;
        let use_envelope = &mut self.use_envelope;
        let mut lost = false;
        if autosave.is_none() {
            emit(WorkerEvent::Status(saving_text(template)));
        }
        // A draft is never signed; one of a message to be encrypted is
        // encrypted to the user alone (see `build_draft`), so the server
        // never holds its text (#133).
        let mut message = OutgoingMessage {
            sign: false,
            ..*message
        };
        restore_msgid_case(cache.as_ref(), &mut message);
        match build_draft(account, &message) {
            Ok(email) => {
                let message_id = draft_message_id(&email);
                let raw = email.formatted();
                let append_res = {
                    let sess = ensured(session);
                    let r = append_draft(sess, &path, &raw, template).await;
                    // Replace the previous version of this draft (same account).
                    if r.is_ok() {
                        if let Some(o) = &message.draft_origin {
                            if o.account_id == account_id {
                                let _ = delete_draft(sess, &o.path, o.uid).await;
                            }
                        }
                    }
                    r
                };
                match append_res {
                    Ok(()) => {
                        if let Some(o) = &message.draft_origin {
                            if o.account_id == account_id {
                                if let Some(c) = cache.as_ref() {
                                    c.delete_message(account_id, &o.path, o.uid);
                                }
                            }
                        }
                        // Reload Drafts so the saved draft appears.
                        if let Ok(messages) = load_messages_retry(
                            account_id,
                            session,
                            account,
                            folder_id,
                            &path,
                            use_envelope,
                            cache.as_ref(),
                        )
                        .await
                        {
                            if let Some(c) = cache.as_ref() {
                                c.upsert_messages(account_id, &path, &messages);
                            }
                            emit(WorkerEvent::Messages {
                                folder_id,
                                messages,
                            });
                        }
                        // Surface a newly-created Drafts folder in the sidebar.
                        if let Some(sess) = session.as_mut() {
                            refresh_folders(account_id, account, sess, cache.as_ref(), emit).await;
                        }
                        // Saved as a draft instead of sent: the queued
                        // copy it was edited from is now superseded.
                        // A template is a copy, and supersedes nothing.
                        if !template {
                            drop_superseded_outbox(cache.as_ref(), account_id, &message, emit);
                        }
                        emit(WorkerEvent::Status(String::new()));
                        emit(WorkerEvent::DraftSaved {
                            autosave,
                            message_id: Some(message_id),
                            template,
                        });
                    }
                    Err(e) => {
                        emit(WorkerEvent::Status(String::new()));
                        draft_not_saved(autosave, template, e.to_string(), message.clone(), emit);
                        lost = true;
                    }
                }
            }
            Err(e) => {
                emit(WorkerEvent::Status(String::new()));
                draft_not_saved(autosave, template, e.to_string(), message, emit);
            }
        }
        After::lost_if(lost)
    }
}
