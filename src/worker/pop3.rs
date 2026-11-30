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
use crate::worker::compose::build::restore_msgid_case;
use crate::worker::folders::{classify_with_source, number_folders};
use crate::worker::ids::hash_uid;
use crate::worker::imap::send::flush_outbox;
use crate::worker::index_queue::index_pause;
use crate::worker::local::sent::keep_sent_here;
use crate::worker::offline::Offline;
use crate::worker::outbox::{
    delete_queued, drop_superseded_outbox, emit_outbox, note_answered, send_failed,
};
use crate::worker::pop3::client::Pop3;
use crate::worker::render::attachments::{attachments_of, extract_attachments};
use crate::worker::render::body_cacheable;
use crate::worker::smtp::{send_smtp, smtp_refused};
use crate::worker::strip::strip_refused;
use crate::worker::{
    answered_copies, render_raw, summary_from_raw, MailRequest, OutgoingMessage, WorkerEvent,
};

pub(super) mod client;
mod offline;

/// Cap on how many messages a POP3 sync downloads in full (POP3 has no partial
/// fetch; mailboxes are usually small). Older messages aren't indexed.
const POP3_LIMIT: usize = 200;

/// The inbox's path: the one folder POP3 itself has. Everything else a POP3
/// account shows is kept on this computer (see [`local_folder`]).
const INBOX: &str = "INBOX";

/// The inbox's folder id. Numbering puts the inbox first (its kind leads the
/// order), so it is always 1.
const INBOX_ID: u32 = 1;

/// The standard local folders a POP3 account offers besides its inbox, named
/// as a server would name them so [`classify_with_source`] gives each its
/// role.
const STANDARD_FOLDERS: [&str; 3] = ["Archive", "Junk", "Trash"];

/// A POP3 account's folder list: the inbox, the standard local folders and
/// any the user made, from the cache (seeded here on first run).
fn seed_folders(account_id: u32, cache: Option<&Cache>) -> Vec<Folder> {
    let mut folders = cache
        .map(|c| c.load_folders(account_id))
        .unwrap_or_default();
    if !folders.iter().any(|f| f.path == INBOX) {
        folders.push(local_folder(account_id, INBOX));
    }
    for path in STANDARD_FOLDERS {
        if !folders.iter().any(|f| f.path == path) {
            folders.push(local_folder(account_id, path));
        }
    }
    folders
}

/// A folder kept on this computer for a POP3 account, its role read off the
/// name the way a server's listing would be.
fn local_folder(account_id: u32, path: &str) -> Folder {
    Folder {
        id: 0,
        account_id,
        name: if path == INBOX {
            i18n("Inbox")
        } else {
            path.rsplit('/').next().unwrap_or(path).to_string()
        },
        path: path.to_string(),
        kind: classify_with_source(path, Some("/"), &[]).0,
        unread: 0,
        total: 0,
        childless: false,
    }
}

/// Run a POP3 account until the UI drops its sender.
pub(super) async fn run_pop3(
    account_id: u32,
    account: AccountConfig,
    mut rx: mpsc::UnboundedReceiver<MailRequest>,
    emit: impl Fn(WorkerEvent),
) {
    let cache = Cache::open()
        .map_err(|e| tracing::warn!("cache unavailable: {e}"))
        .ok();

    emit(WorkerEvent::account(account_id, &account));
    emit(WorkerEvent::Hierarchy(
        crate::models::FolderHierarchy::maildir(),
    ));
    let folders = seed_folders(account_id, cache.as_ref());
    let mut worker = Pop3Worker {
        account_id,
        account,
        cache,
        emit,
        offline: Offline::default(),
        folders,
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
                self.on_load_messages(folder_id, path).await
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
                emit(WorkerEvent::BulkComplete);
            }

            // Erasing for good: the message leaves the server when it is still
            // there (mail filed into a local folder is), and the cache with
            // it. This is what Empty Trash and Shift+Delete reach.
            MailRequest::PurgeMessages { path, uids } => {
                for uid in uids {
                    if let Err(e) = pop3_delete(account, uid).await {
                        tracing::debug!("pop3 purge {uid}: {e}");
                    }
                    if let Some(c) = cache.as_ref() {
                        c.delete_message(account_id, &path, uid);
                    }
                }
                emit(WorkerEvent::BulkComplete);
            }
            // Empty Trash / Empty Junk: every message in the folder, erased.
            MailRequest::EmptyFolder { folder_id, path } => {
                let uids = cache
                    .as_ref()
                    .map(|c| c.cached_uids(account_id, &path))
                    .unwrap_or_default();
                for &uid in &uids {
                    if let Err(e) = pop3_delete(account, uid).await {
                        tracing::debug!("pop3 empty {uid}: {e}");
                    }
                    if let Some(c) = cache.as_ref() {
                        c.delete_message(account_id, &path, uid);
                    }
                }
                emit(WorkerEvent::Messages {
                    folder_id,
                    messages: Vec::new(),
                });
                emit(WorkerEvent::FolderUnread {
                    folder_id,
                    unread: 0,
                    total: Some(0),
                });
            }

            // Undo a move: the messages go back to `dest`, leaving where the
            // move had put them (`path`).
            MailRequest::UndoMove {
                path,
                dest,
                dest_folder_id,
                message_ids,
            } => {
                self.move_back(&path, &dest, dest_folder_id, &message_ids);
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

            MailRequest::FlushOutbox { id } => self.on_flush_outbox(id).await,

            // Recompute every folder's chip from the cache.
            MailRequest::RefreshUnread => self.publish_folders(),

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

    /// Number the folders, recount them from the cache, and show them: at
    /// startup and after any change to the set.
    fn publish_folders(&mut self) {
        let account_id = self.account_id;
        let hidden = self.account.hidden_folders.clone();
        let mut folders = std::mem::take(&mut self.folders);
        for f in &mut folders {
            if let Some((total, unread)) = self
                .cache
                .as_ref()
                .map(|c| c.folder_counts(account_id, &f.path))
            {
                f.total = total;
                f.unread = unread;
            }
        }
        number_folders(&mut folders, |f| f, |f| f);
        folders.retain(|f| !crate::models::folder_is_hidden(&f.path, Some("/"), &hidden));
        if let Some(c) = self.cache.as_ref() {
            c.save_folders(account_id, &folders);
        }
        self.folders = folders.clone();
        (self.emit)(WorkerEvent::Folders(folders));
    }

    /// The folder at `path`, if listed.
    fn folder(&self, path: &str) -> Option<&Folder> {
        self.folders.iter().find(|f| f.path == path)
    }

    /// A listed folder's id.
    fn folder_id(&self, path: &str) -> u32 {
        self.folder(path).map_or(0, |f| f.id)
    }

    /// Put messages a move took to `path` back in `dest`, found by
    /// Message-ID, and show `dest` again. Answers the app's undo.
    fn move_back(&mut self, path: &str, dest: &str, dest_folder_id: u32, message_ids: &[String]) {
        let account_id = self.account_id;
        let Some(cache) = self.cache.as_ref() else {
            return;
        };
        let folder_id = self.folder_id(path);
        let uids: Vec<u32> = cache
            .load_messages(account_id, path, folder_id)
            .into_iter()
            .filter(|m| message_ids.contains(&m.message_id))
            .map(|m| m.uid)
            .collect();
        if uids.is_empty() {
            tracing::info!("undo: the messages are no longer where that move put them");
            return;
        }
        for &uid in &uids {
            cache.relocate_message(account_id, path, uid, dest, uid);
        }
        let messages = cache.load_messages(account_id, dest, dest_folder_id);
        let unread = messages.iter().filter(|m| m.unread).count() as u32;
        let total = Some(messages.len() as u32);
        (self.emit)(WorkerEvent::Messages {
            folder_id: dest_folder_id,
            messages,
        });
        (self.emit)(WorkerEvent::FolderUnread {
            folder_id: dest_folder_id,
            unread,
            total,
        });
    }

    /// Make a local folder. The app drew it before asking (#554); the listing
    /// then says how it really is.
    fn on_create_folder(&mut self, path: String) {
        if !self.folders.iter().any(|f| f.path == path) {
            self.folders.push(local_folder(self.account_id, &path));
        }
        self.publish_folders();
    }

    /// Rename a folder, its rows and any below it following to the new path.
    fn on_rename_folder(&mut self, old_path: String, new_path: String) {
        let account_id = self.account_id;
        let prefix = format!("{old_path}/");
        for f in &mut self.folders {
            if f.path == old_path {
                f.path = new_path.clone();
                f.name = new_path
                    .rsplit('/')
                    .next()
                    .unwrap_or(new_path.as_str())
                    .to_string();
            } else if let Some(rest) = f.path.strip_prefix(&prefix) {
                f.path = format!("{new_path}/{rest}");
            }
        }
        if let Some(c) = self.cache.as_ref() {
            c.rename_folder_rows(account_id, &old_path, &new_path);
        }
        self.publish_folders();
    }

    /// Delete a folder: its mail moves to `trash` when given, and otherwise is
    /// erased for good. Sub-folders go with it.
    async fn on_delete_folder(&mut self, path: String, trash: Option<String>) {
        let account_id = self.account_id;
        let prefix = format!("{path}/");
        let paths: Vec<String> = self
            .folders
            .iter()
            .filter(|f| f.path == path || f.path.starts_with(&prefix))
            .map(|f| f.path.clone())
            .collect();
        let target = trash.as_deref().filter(|t| *t != path);
        for p in &paths {
            let uids: Vec<u32> = self
                .cache
                .as_ref()
                .map(|c| c.cached_uids(account_id, p).into_iter().collect())
                .unwrap_or_default();
            match target {
                Some(dest) => {
                    if let Some(c) = self.cache.as_ref() {
                        for &uid in &uids {
                            c.relocate_message(account_id, p, uid, dest, uid);
                        }
                    }
                }
                None => {
                    for &uid in &uids {
                        if let Err(e) = pop3_delete(&self.account, uid).await {
                            tracing::debug!("pop3 delete-folder {uid}: {e}");
                        }
                        if let Some(c) = self.cache.as_ref() {
                            c.delete_message(account_id, p, uid);
                        }
                    }
                }
            }
        }
        self.folders
            .retain(|f| f.path != path && !f.path.starts_with(&prefix));
        self.publish_folders();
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
                emit(WorkerEvent::net_error(i18n_f(
                    "Could not fetch mail: {e}",
                    &[("e", &(e).to_string())],
                )));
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
                let (body, check, _) = render_raw(&raw);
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
                let items = extract_attachments(&raw);
                if let Some(c) = cache.as_ref() {
                    c.save_attachments(account_id, &path, uid, &items);
                }
                emit(WorkerEvent::Attachments {
                    path,
                    message_id,
                    items,
                });
            }
            Err(e) => emit(WorkerEvent::net_error(i18n_f(
                "Could not load attachments: {e}",
                &[("e", &(e).to_string())],
            ))),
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
    async fn on_flush_outbox(&mut self, id: Option<u32>) {
        let account_id = self.account_id;
        let account = &self.account;
        let cache = &self.cache;
        let emit = &self.emit;
        let mut no_session = None;
        flush_outbox(
            cache.as_ref(),
            account_id,
            account,
            id,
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
) -> Result<Vec<Message>, String> {
    let mut pop = Pop3::connect(account).await?;
    pop.login(&account.username, &sign_in_password(account, false).await?)
        .await?;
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
        let msg = summary_from_raw(account_id, inbox_id, uid, &raw);
        // OpenPGP mail (#133) is neither rendered nor cached here: it is
        // decrypted or verified, in the reader only, when opened.
        if let Some(c) = cache.filter(|_| crate::mail::pgp::detect(&raw).is_none()) {
            let (body, check, _) = render_raw(&raw);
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

/// Delete a message from the POP3 server (DELE, committed on QUIT).
async fn pop3_delete(account: &AccountConfig, uid: u32) -> Result<(), String> {
    let mut pop = Pop3::connect(account).await?;
    pop.login(&account.username, &sign_in_password(account, false).await?)
        .await?;
    let num = pop
        .uidl()
        .await?
        .into_iter()
        .find(|(_, u)| hash_uid(u) == uid)
        .map(|(n, _)| n);
    if let Some(num) = num {
        pop.command(&format!("DELE {num}")).await?;
    }
    pop.quit().await; // commits the deletion
    Ok(())
}

#[cfg(test)]
mod folder_tests {
    use super::*;
    use crate::models::FolderKind;

    fn kind_of<'a>(folders: &'a [Folder], path: &str) -> Option<FolderKind> {
        folders.iter().find(|f| f.path == path).map(|f| f.kind)
    }

    #[test]
    fn a_pop3_account_starts_with_inbox_archive_junk_and_trash() {
        // POP3 has no server folders, so the usual places to file mail are
        // kept here, with the roles a server's listing would give them.
        let folders = seed_folders(1, None);
        assert_eq!(kind_of(&folders, INBOX), Some(FolderKind::Inbox));
        assert_eq!(kind_of(&folders, "Archive"), Some(FolderKind::Archive));
        assert_eq!(kind_of(&folders, "Junk"), Some(FolderKind::Junk));
        assert_eq!(kind_of(&folders, "Trash"), Some(FolderKind::Trash));
    }

    #[test]
    fn a_custom_folder_survives_the_next_seed() {
        let cache = Cache::in_memory().unwrap();
        let mut folders = seed_folders(1, Some(&cache));
        folders.push(local_folder(1, "Projects"));
        cache.save_folders(1, &folders);

        let again = seed_folders(1, Some(&cache));
        assert!(again.iter().any(|f| f.path == "Projects"));
        // The standard folders are not added twice.
        assert_eq!(again.iter().filter(|f| f.path == INBOX).count(), 1);
        assert_eq!(again.iter().filter(|f| f.path == "Trash").count(), 1);
    }

    #[test]
    fn a_message_filed_out_of_the_inbox_is_known_outside_it() {
        // The sync must not download a message the user moved to a local
        // folder again: it is still on the server, but no longer in the inbox.
        let cache = Cache::in_memory().unwrap();
        cache.save_messages(1, INBOX, &[crate::models::test_util::msg(1, 1, 42)]);
        assert!(cache.uids_outside(1, INBOX).is_empty());

        cache.relocate_message(1, INBOX, 42, "Archive", 42);
        assert!(cache.uids_outside(1, INBOX).contains(&42));
        assert_eq!(cache.folder_counts(1, "Archive").0, 1);
        assert_eq!(cache.folder_counts(1, INBOX).0, 0);
    }
}
