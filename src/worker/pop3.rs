//! The POP3 backend: the server has a single inbox, downloaded in full and
//! kept in the cache. Flags and the other folders (Trash, Archive, Junk and any
//! the user makes) live only on this machine; moving mail between them is local,
//! and the server is touched only to download and, on a permanent delete, to
//! remove a message.

use tokio::sync::mpsc;

use crate::cache::Cache;
use crate::config::AccountConfig;
use crate::i18n::{i18n, i18n_f};
use crate::models::{Folder, Message};
use crate::worker::auth::{resolve_keyring_passwords, sign_in_password};
use crate::worker::bcc_copies::{has_gone, queued_in_copies};
use crate::worker::compose::build::restore_msgid_case;
use crate::worker::ids::hash_uid;
use crate::worker::imap::send::flush_outbox;
use crate::worker::index_queue::index_pause;
use crate::worker::local::sent::keep_sent_here;
use crate::worker::offline::Offline;
use crate::worker::outbox::{
    delete_queued, drop_superseded_outbox, emit_outbox, note_answered, send_failed,
};
use crate::worker::pop3::client::Pop3;
use crate::worker::render::attachments::attachments_of;
use crate::worker::render::{body_cacheable, files_found};
use crate::worker::server_trip::{refused_for_now, trip_failed, SignInRefused};
use crate::worker::smtp::{send_smtp, smtp_refused};
use crate::worker::strip::strip_refused;
use crate::worker::{
    answered_copies, render_raw, summary_from_raw, FlushWhat, MailRequest, OutgoingMessage,
    ServerTrip, WorkerEvent,
};

pub(super) mod client;
mod folders;
mod offline;

use folders::seed_folders;

/// Cap on how many messages a POP3 sync downloads in full (POP3 has no partial
/// fetch; mailboxes are usually small). Older messages aren't indexed.
const POP3_LIMIT: usize = 200;

/// The inbox's path: the one folder POP3 itself has. Everything else a POP3
/// account shows is kept on this computer (see [`folders`]).
pub(crate) const INBOX: &str = "INBOX";

/// The inbox's folder id. Numbering puts the inbox first (its kind leads the
/// order), so it is always 1.
const INBOX_ID: u32 = 1;

/// Run a POP3 account until the UI drops its sender.
pub(super) async fn run_pop3(
    account_id: u32,
    account: AccountConfig,
    mut rx: mpsc::UnboundedReceiver<MailRequest>,
    emit: impl Fn(WorkerEvent),
) {
    let cache = Cache::open_for(account_id, &account.email)
        .map_err(|e| tracing::warn!("cache unavailable: {e}"))
        .ok();

    emit(WorkerEvent::account(account_id, &account));
    emit(WorkerEvent::Hierarchy(
        crate::models::FolderHierarchy::maildir(),
    ));
    let folders = seed_folders(account_id, cache.as_ref(), &account.hidden_folders);
    let mut worker = Pop3Worker {
        account_id,
        account,
        cache,
        emit,
        offline: Offline::default(),
        folders,
        last_auto_empty: None,
    };
    // The account's folders on screen before the keyring, which may not answer
    // (#573).
    worker.publish_folders();
    resolve_keyring_passwords(&mut worker.account, &worker.emit).await;
    loop {
        // Between requests, the account's offline period (#536). A request
        // cuts a step short: what came down so far is already kept.
        let keeping = Offline::wanted(&worker.account) && crate::desktop::power::fetches_ahead();
        let wait = worker.offline.wait();
        let req = tokio::select! {
            biased;
            req = rx.recv() => req,
            _ = index_pause(wait), if keeping => {
                tokio::select! {
                    biased;
                    req = rx.recv() => req,
                    () = worker.keep_offline_batch() => continue,
                }
            }
        };
        let Some(req) = req else { break };
        worker.handle(req).await;
    }
}

/// A POP3 account's worker: there is no session to keep, every request
/// that needs the server opens its own connection.
struct Pop3Worker<E> {
    account_id: u32,
    account: AccountConfig,
    cache: Option<Cache>,
    emit: E,
    /// The download of the account's offline period (#536).
    offline: Offline,
    /// The folders as last published: the inbox, the standard local ones and
    /// any the user made, with their counts.
    folders: Vec<Folder>,
    /// When Junk and Trash were last looked at for mail past its age (#140).
    last_auto_empty: Option<std::time::Instant>,
}

impl<E: Fn(WorkerEvent)> Pop3Worker<E> {
    /// The answer to each kind of request; most have nothing to do on POP3.
    async fn handle(&mut self, req: MailRequest) {
        let account_id = self.account_id;
        let account = &self.account;
        let cache = &self.cache;
        let emit = &self.emit;
        match req {
            // POP3 has no search, and every message is downloaded whole, so
            // the index of the bodies on disk already holds its words.
            MailRequest::FindText { gen, .. } => emit(WorkerEvent::TextFound {
                gen,
                hits: Vec::new(),
                done: true,
            }),
            MailRequest::AskServer(ask) => ask.refuse(
                account_id,
                "POP3 servers cannot search: search already finds all that was downloaded",
            ),
            MailRequest::Locate { message_id } => {
                // A copy anywhere in this account's local folders, found by
                // Message-ID, before any server is asked.
                let hit = cache
                    .as_ref()
                    .map(|c| c.locate_by_message_id(&message_id))
                    .unwrap_or_default()
                    .into_iter()
                    .find(|(a, _, _)| *a == account_id)
                    .map(|(_, path, uid)| (path, uid));
                emit(WorkerEvent::Located { message_id, hit });
            }
            // POP3 downloads every message in full, so an attachment is either
            // already in the cache or does not exist: there is nothing a scan
            // could add.
            MailRequest::ScanAttachments { folder_path } => {
                emit(WorkerEvent::AttachmentsScanned {
                    folder_path,
                    added: 0,
                    remaining: 0,
                });
            }
            // POP3 has no server-side keywords: nothing to find.
            MailRequest::FindKeywords => emit(WorkerEvent::KeywordsFound(Vec::new())),
            // POP3 has no way to say how much room is left.
            MailRequest::Quota => emit(WorkerEvent::Quota(None)),
            // How many messages a local folder holds, for the Empty Trash /
            // Empty Junk question (#676).
            MailRequest::CountFolder { path } => {
                let count = cache
                    .as_ref()
                    .map(|c| c.count_messages(account_id, &path) as u32);
                emit(WorkerEvent::FolderCounted { path, count });
            }
            // The folders and the stars are this computer's (#842).
            MailRequest::FindOld { path, before, gen } => {
                let uids = cache
                    .as_ref()
                    .and_then(|c| c.older_than(account_id, &path, before));
                emit(WorkerEvent::OldFound { gen, uids });
            }
            MailRequest::RefreshKeywords { .. } => {
                emit(WorkerEvent::KeywordsSynced { paths: Vec::new() })
            }
            // Every sync lists the whole inbox, flags and all.
            MailRequest::RefreshFlags { .. } => {
                emit(WorkerEvent::FlagsSynced { paths: Vec::new() })
            }
            // POP3 keeps everything in the inbox, so a conversation never spans
            // folders and the reader already has all of it.
            MailRequest::LoadRelated { message_id, .. } => {
                emit(WorkerEvent::Related {
                    message_id,
                    messages: Vec::new(),
                });
            }
            // Same reason: everything is in the inbox, so the list's own count
            // is already the whole conversation (#222).
            MailRequest::LoadThreadSummaries { .. } => {
                emit(WorkerEvent::ThreadSummaries {
                    summaries: Vec::new(),
                });
            }
            MailRequest::LoadMessages { folder_id, path }
            | MailRequest::SyncFolder { folder_id, path } => {
                self.on_load_messages(folder_id, path).await;
                // However it went, as on IMAP (#198).
                (self.emit)(WorkerEvent::FolderSynced { folder_id });
            }

            MailRequest::LoadBody {
                message_id,
                path,
                uid,
            } => self.load_body(message_id, path, uid).await,

            // POP3 has no set fetch — RETR is one message at a time — so a batch
            // is the same work in a loop, saving only the per-message request hop.
            MailRequest::LoadBodies { items, path } => {
                for (message_id, uid) in items {
                    self.load_body(message_id, path.clone(), uid).await;
                }
            }

            MailRequest::LoadSource {
                message_id,
                path: _,
                uid,
            } => match pop3_fetch_raw(account, uid).await {
                Ok(raw) => emit(WorkerEvent::Source {
                    message_id,
                    text: Some(String::from_utf8_lossy(&raw).into_owned()),
                }),
                Err(e) => {
                    emit(WorkerEvent::net_error(i18n_f(
                        "Could not load source: {e}",
                        &[("e", &(e).to_string())],
                    )));
                    emit(WorkerEvent::Source {
                        message_id,
                        text: None,
                    });
                }
            },

            MailRequest::LoadAttachments {
                message_id,
                path,
                uid,
                download,
            } => {
                self.on_load_attachments(message_id, path, uid, download)
                    .await
            }

            MailRequest::SetSeen { path, uid, seen } => {
                if let Some(c) = cache.as_ref() {
                    c.set_unread(account_id, &path, uid, !seen);
                }
                emit(WorkerEvent::SeenSettled { path, uid });
            }
            MailRequest::SetFlagged { path, uid, flagged } => {
                if let Some(c) = cache.as_ref() {
                    c.set_starred(account_id, &path, uid, flagged);
                }
            }
            // No flags on the server: the cache is all there is to change.
            MailRequest::SetFlags {
                path,
                uids,
                flag,
                on,
            } => {
                if let Some(c) = cache.as_ref() {
                    c.set_flag_many(account_id, &path, &uids, flag, on);
                }
                emit(WorkerEvent::FlagsSettled {
                    path,
                    uids,
                    flag,
                    ok: true,
                });
            }
            // POP3 has no flags at all: every tag is Hylki's own.
            MailRequest::SetKeyword {
                path,
                uid,
                message_id,
                keyword,
                add,
            } => {
                if let Some(c) = cache.as_ref() {
                    if message_id.is_empty() {
                        c.set_keyword(account_id, &path, uid, &keyword, add);
                    } else {
                        c.set_local_tag(account_id, &message_id, &keyword, add);
                    }
                }
            }
            MailRequest::SetKeywordMany {
                path,
                uids,
                message_ids,
                keyword,
                add,
            } => {
                if let Some(c) = cache.as_ref() {
                    c.in_one_transaction(|c| {
                        for (uid, mid) in uids.iter().zip(&message_ids) {
                            if mid.is_empty() {
                                c.set_keyword(account_id, &path, *uid, &keyword, add);
                            } else {
                                c.set_local_tag(account_id, mid, &keyword, add);
                            }
                        }
                    });
                }
                emit(WorkerEvent::TagsSettled {
                    path,
                    uids,
                    keyword,
                    ok: true,
                });
            }
            MailRequest::MarkAllRead { folder_id, path } => {
                if let Some(c) = cache.as_ref() {
                    c.mark_folder_read(account_id, &path);
                }
                let total = cache
                    .as_ref()
                    .map(|c| c.count_messages(account_id, &path) as u32);
                emit(WorkerEvent::FolderUnread {
                    folder_id,
                    unread: 0,
                    total,
                });
            }

            // Moving, archiving and spam are local: the folders are kept on
            // this computer, so the server is not touched. Mail filed this way
            // stays on the server, and a later sync leaves it where the user
            // put it by its UID (see `pop3_sync`).
            MailRequest::MoveMessage { path, uid, dest }
            | MailRequest::MarkSpam { path, uid, dest }
            | MailRequest::MarkHam { path, uid, dest } => {
                if let Some(c) = cache.as_ref() {
                    c.relocate_message(account_id, &path, uid, &dest, uid);
                }
            }
            MailRequest::MoveMessages { path, uids, dest }
            | MailRequest::MarkHamMany { path, uids, dest } => {
                if let Some(c) = cache.as_ref() {
                    for uid in &uids {
                        c.relocate_message(account_id, &path, *uid, &dest, *uid);
                    }
                }
                emit(WorkerEvent::BulkSettled {
                    path,
                    uids,
                    ok: true,
                });
            }

            // Erasing for good, from the server and the cache: Shift+Delete,
            // Delete in Trash, and Empty Trash / Empty Junk.
            MailRequest::PurgeMessages { path, uids } => self.on_purge(path, uids).await,
            MailRequest::EmptyFolder { folder_id, path } => {
                self.on_empty_folder(folder_id, path).await
            }

            // Undo a move: the messages go back to `dest`, leaving where the
            // move had put them (`path`).
            MailRequest::UndoMove {
                path,
                dest,
                dest_folder_id,
                message_ids,
                marks,
            } => {
                self.move_back(&path, &dest, dest_folder_id, &message_ids, &marks);
                (self.emit)(WorkerEvent::BulkComplete);
            }

            // Nothing is snoozed on POP3, which has no folder to keep it in
            // (#527); a stray request is spent, not retried.
            MailRequest::Unsnooze { message_ids, .. } => emit(WorkerEvent::Unsnoozed {
                message_ids,
                done: true,
            }),

            // The folders are local, so they are made, renamed and removed in
            // the cache, the listing following each change.
            MailRequest::CreateFolder { path } => self.on_create_folder(path),
            MailRequest::RenameFolder { old_path, new_path } => {
                self.on_rename_folder(old_path, new_path)
            }
            MailRequest::DeleteFolder { path, trash } => self.on_delete_folder(path, trash).await,
            MailRequest::SetHiddenFolders { paths } => {
                self.account.hidden_folders = paths;
                self.publish_folders();
            }
            // POP3 keeps no drafts: the composer offers it no such folder.
            MailRequest::SaveDraft { .. } => {
                emit(WorkerEvent::error(i18n("POP3 accounts do not keep drafts")));
            }

            MailRequest::Send {
                message, ticket, ..
            } => self.on_send(message, ticket).await,

            MailRequest::LoadOutbox => emit_outbox(cache.as_ref(), account_id, emit),

            MailRequest::DeleteOutbox { id } => delete_queued(cache.as_ref(), account_id, id, emit),

            MailRequest::FlushOutbox { what } => self.on_flush_outbox(what).await,

            // Recompute every folder's chip from the cache, once Junk and
            // Trash are rid of what is past its age.
            MailRequest::RefreshUnread => {
                self.auto_empty().await;
                self.publish_folders();
            }

            MailRequest::Reconnect => self.publish_folders(),

            // Only On This Computer imports mail (#552).
            MailRequest::ImportMail { .. } => {}
            MailRequest::Settle { path, uids } => emit(WorkerEvent::MovesSettled { path, uids }),

            MailRequest::ExportRaw { token, uid, .. } => {
                let raw = pop3_fetch_raw(account, uid).await;
                emit(WorkerEvent::RawExported { token, raw });
            }

            // POP3 has nowhere to put mail: it is never offered as a destination.
            MailRequest::ImportRaw { token, .. } => emit(WorkerEvent::RawImported {
                token,
                result: Err(i18n(
                    "A POP3 account cannot receive mail from another account",
                )),
            }),
            MailRequest::DeleteAttachment {
                message_id,
                name,
                size,
                ..
            } => strip_refused(
                emit,
                i18n(
                    "POP3 cannot change a message on the server, so the attachment was not removed",
                ),
                message_id,
                name,
                size,
            ),
        }
    }

    /// A folder's list. The inbox is the cache at once, then the whole mailbox
    /// from the server; every other folder is local, so it is all in the
    /// cache already.
    async fn on_load_messages(&mut self, folder_id: u32, path: String) {
        let account_id = self.account_id;
        let account = &self.account;
        let cache = &self.cache;
        let emit = &self.emit;
        if path != INBOX {
            let messages = cache
                .as_ref()
                .map(|c| c.load_messages(account_id, &path, folder_id))
                .unwrap_or_default();
            let unread = messages.iter().filter(|m| m.unread).count() as u32;
            let total = Some(messages.len() as u32);
            emit(WorkerEvent::Messages {
                folder_id,
                messages,
            });
            emit(WorkerEvent::FolderUnread {
                folder_id,
                unread,
                total,
            });
            emit(WorkerEvent::BackfillDone { folder_id });
            return;
        }
        // Serve cache first for instant display.
        if let Some(c) = cache.as_ref() {
            let cached = c.load_messages(account_id, INBOX, folder_id);
            if !cached.is_empty() {
                emit(WorkerEvent::Messages {
                    folder_id,
                    messages: cached,
                });
            }
        }
        emit(WorkerEvent::Status(i18n("Syncing…")));
        match pop3_sync(account_id, account, folder_id, cache.as_ref()).await {
            Ok(messages) => {
                emit(WorkerEvent::Server(ServerTrip::Reached));
                let unread = messages.iter().filter(|m| m.unread).count() as u32;
                // What the account holds here: POP3 indexes no more than
                // POP3_LIMIT, and the total says what the list can show.
                let total = Some(messages.len() as u32);
                emit(WorkerEvent::Messages {
                    folder_id,
                    messages,
                });
                emit(WorkerEvent::FolderUnread {
                    folder_id,
                    unread,
                    total,
                });
                // POP3 syncs the whole mailbox in one pass; no backfill
                // follows, so the index is complete (see the Graph path).
                emit(WorkerEvent::BackfillDone { folder_id });
            }
            Err(e) => {
                trip_failed(
                    emit,
                    e.is::<SignInRefused>(),
                    i18n_f("Could not fetch mail: {e}", &[("e", &(e).to_string())]),
                );
                emit(WorkerEvent::BackfillDone { folder_id });
            }
        }
        emit(WorkerEvent::Status(String::new()));
    }

    /// One message's body, from the cache under its folder's path, or
    /// downloaded in full (its UID is the server's, wherever it is filed),
    /// rendered and cached.
    async fn load_body(&mut self, message_id: u32, path: String, uid: u32) {
        let account_id = self.account_id;
        let account = &self.account;
        let cache = &self.cache;
        let emit = &self.emit;
        if let Some(body) = cache
            .as_ref()
            .and_then(|c| c.load_body(account_id, &path, uid))
        {
            emit(WorkerEvent::Body {
                message_id,
                path: path.clone(),
                body,
            });
            if let Some(check) = cache
                .as_ref()
                .and_then(|c| c.load_sender_check(account_id, &path, uid))
            {
                emit(WorkerEvent::SenderChecked {
                    path,
                    message_id,
                    check,
                });
            }
            return;
        }
        match pop3_fetch_raw(account, uid).await {
            Ok(raw) => {
                let (body, check, has) = render_raw(&raw, Some(&account.email));
                let files = files_found(
                    cache.as_ref(),
                    (account_id, &path, uid),
                    message_id,
                    &check,
                    has,
                );
                if let Some(c) = cache.as_ref() {
                    if body_cacheable(&check) {
                        c.save_body(account_id, &path, uid, &body);
                    }
                    c.save_sender_check(account_id, &path, uid, &check);
                }
                emit(WorkerEvent::Body {
                    message_id,
                    path: path.clone(),
                    body,
                });
                emit(WorkerEvent::SenderChecked {
                    path,
                    message_id,
                    check,
                });
                if let Some(files) = files {
                    emit(files);
                }
            }
            Err(e) => emit(WorkerEvent::net_error(i18n_f(
                "Could not load message: {e}",
                &[("e", &(e).to_string())],
            ))),
        }
    }

    /// A message's attachments, from the cache or, when the user asked, the
    /// server.
    async fn on_load_attachments(
        &mut self,
        message_id: u32,
        path: String,
        uid: u32,
        download: bool,
    ) {
        let account_id = self.account_id;
        let account = &self.account;
        let cache = &self.cache;
        let emit = &self.emit;
        if let Some(c) = cache.as_ref() {
            let items = c.load_attachments(account_id, &path, uid);
            if !items.is_empty() {
                emit(WorkerEvent::Attachments {
                    path,
                    message_id,
                    items,
                });
                return;
            }
        }
        if !download {
            emit(WorkerEvent::AttachmentsPending { path, message_id });
            return;
        }
        match pop3_fetch_raw(account, uid).await {
            Ok(raw) => {
                let (items, cacheable) = attachments_of(&raw);
                if let Some(c) = cache.as_ref().filter(|_| cacheable) {
                    c.save_attachments(account_id, &path, uid, &items);
                }
                emit(WorkerEvent::Attachments {
                    path,
                    message_id,
                    items,
                });
            }
            Err(e) => {
                emit(WorkerEvent::net_error(i18n_f(
                    "Could not load attachments: {e}",
                    &[("e", &(e).to_string())],
                )));
                emit(WorkerEvent::AttachmentsFailed { path, message_id });
            }
        }
    }

    /// Send through SMTP; POP3 has no Sent folder, and an answered mark
    /// is kept in the cache only.
    async fn on_send(&mut self, mut message: Box<OutgoingMessage>, ticket: u64) {
        let account_id = self.account_id;
        let account = &self.account;
        let cache = &self.cache;
        let emit = &self.emit;
        restore_msgid_case(cache.as_ref(), &mut message);
        if let Some(id) = queued_in_copies(cache.as_ref(), account_id, account, &message, None) {
            self.on_flush_outbox(FlushWhat::One(id)).await;
            let sent = has_gone(self.cache.as_ref(), account_id, id);
            (self.emit)(WorkerEvent::SendDone { ticket, sent });
            return;
        }
        match send_smtp(account, &message).await {
            Ok(raw) => {
                // Gone: out of the Outbox it was journaled in (#678) at once, not
                // after the copies and the draft, which a quit or a crash can cut short.
                drop_superseded_outbox(cache.as_ref(), account_id, &message, emit);
                // POP3 has no folder for it on the server (#678).
                keep_sent_here(
                    account,
                    message.from_alias.as_deref(),
                    &raw,
                    &message.subject,
                    emit,
                );
                // Kept in the cache only: POP3 has no flags.
                for (path, uid, forwarded) in answered_copies(
                    cache.as_ref(),
                    account_id,
                    &message.in_reply_to,
                    &message.forwards,
                ) {
                    note_answered(cache.as_ref(), account_id, path, uid, forwarded, emit);
                }
                emit(WorkerEvent::Sent);
                emit(WorkerEvent::SendDone { ticket, sent: true });
            }
            Err(e) => {
                // POP3 has no Sent folder to copy to, but the message is held
                // exactly as it is for IMAP accounts.
                send_failed(
                    cache.as_ref(),
                    account_id,
                    account,
                    &message,
                    None,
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
    }

    /// Try the Outbox now, one message or all of them.
    async fn on_flush_outbox(&mut self, what: FlushWhat) {
        let account_id = self.account_id;
        let account = &self.account;
        let cache = &self.cache;
        let emit = &self.emit;
        let mut no_session = None;
        flush_outbox(
            cache.as_ref(),
            account_id,
            account,
            what,
            &mut no_session,
            &mut true,
            emit,
            true,
        )
        .await;
    }
}

/// Connect, download summaries/bodies for new messages, return the inbox list
/// (newest first), merging server UIDs with the local cache (for read state).
async fn pop3_sync(
    account_id: u32,
    account: &AccountConfig,
    inbox_id: u32,
    cache: Option<&Cache>,
) -> Result<Vec<Message>, Box<dyn std::error::Error>> {
    let mut pop = Pop3::connect(account).await?;
    let password = sign_in_password(account, false).await?;
    if let Err(e) = pop.login(&account.username, &password).await {
        // Answered with -ERR, and not a connection that broke.
        return Err(if e.starts_with("-ERR") && !refused_for_now(&e) {
            SignInRefused(e).into()
        } else {
            e.into()
        });
    }
    let mut entries = pop.uidl().await?;
    // Newest first; bound how many we index. Older mail an offline period
    // (#536) downloaded stays while the server has it.
    entries.sort_by_key(|e| std::cmp::Reverse(e.0));
    let older = if Offline::wanted(account) {
        entries.split_off(entries.len().min(POP3_LIMIT))
    } else {
        Vec::new()
    };
    entries.truncate(POP3_LIMIT);

    let cached: std::collections::HashMap<u32, Message> = cache
        .map(|c| c.load_messages(account_id, INBOX, inbox_id))
        .unwrap_or_default()
        .into_iter()
        .map(|m| (m.uid, m))
        .collect();
    // Messages the user filed into a local folder: still on the server, but
    // listed by UIDL in the inbox, so they must not be taken for new mail and
    // downloaded again into the inbox. They are found by their UID, which is
    // the same wherever they are stored.
    let filed: std::collections::HashSet<u32> = cache
        .map(|c| c.uids_outside(account_id, INBOX))
        .unwrap_or_default();

    let mut messages = Vec::with_capacity(entries.len());
    for (num, uid_str) in &entries {
        let uid = hash_uid(uid_str);
        if let Some(existing) = cached.get(&uid) {
            messages.push(existing.clone()); // keep read/star state; already downloaded
            continue;
        }
        if filed.contains(&uid) {
            continue; // the user put it in a local folder: leave it there
        }
        // New message: download in full, cache its body + attachments.
        let raw = pop.retr(*num).await?;
        let mut msg = summary_from_raw(account_id, inbox_id, uid, &raw);
        // Encrypted and OpenPGP mail (#133) is neither rendered nor cached here: it is
        // decrypted or verified, in the reader only, when opened.
        if let Some(c) = cache.filter(|_| !crate::mail::protected::waits_for_open(&raw)) {
            let (body, check, has) = render_raw(&raw, Some(&account.email));
            if check.pgp.is_some() {
                msg.has_attachment = has;
            }
            c.save_body(account_id, INBOX, uid, &body);
            c.save_sender_check(account_id, INBOX, uid, &check);
            let (items, _) = attachments_of(&raw);
            if !items.is_empty() {
                c.save_attachments(account_id, INBOX, uid, &items);
            }
        }
        messages.push(msg);
    }
    pop.quit().await;
    messages.extend(
        older
            .iter()
            .filter_map(|(_, uid_str)| cached.get(&hash_uid(uid_str)).cloned()),
    );

    messages.sort_by_key(|m| std::cmp::Reverse(m.timestamp));
    if let Some(c) = cache {
        c.save_messages(account_id, INBOX, &messages);
    }
    Ok(messages)
}

/// Fetch one message's raw bytes by its hashed UID (reconnects + maps UID→num).
async fn pop3_fetch_raw(account: &AccountConfig, uid: u32) -> Result<Vec<u8>, String> {
    let mut pop = Pop3::connect(account).await?;
    pop.login(&account.username, &sign_in_password(account, false).await?)
        .await?;
    let num = pop
        .uidl()
        .await?
        .into_iter()
        .find(|(_, u)| hash_uid(u) == uid)
        .map(|(n, _)| n)
        .ok_or_else(|| "message no longer on server".to_string())?;
    let raw = pop.retr(num).await?;
    pop.quit().await;
    Ok(raw)
}

/// Delete messages from the POP3 server in one session: DELE each one the
/// server still lists, then QUIT, which commits them all or, failing, none
/// (RFC 1939). A message the server no longer lists counts as deleted.
async fn pop3_delete_all(account: &AccountConfig, uids: &[u32]) -> Result<(), String> {
    let mut pop = Pop3::connect(account).await?;
    pop.login(&account.username, &sign_in_password(account, false).await?)
        .await?;
    let wanted: std::collections::HashSet<u32> = uids.iter().copied().collect();
    let nums: Vec<u32> = pop
        .uidl()
        .await?
        .into_iter()
        .filter(|(_, u)| wanted.contains(&hash_uid(u)))
        .map(|(n, _)| n)
        .collect();
    for num in nums {
        pop.command(&format!("DELE {num}")).await?;
    }
    pop.command("QUIT").await
}
