//! The handlers for requests that read: folder lists, bodies, sources,
//! attachments, raw exports, searches across folders, quota and keywords.

use async_imap::types::{Fetch, Flag};
use futures::TryStreamExt;

use super::{ensured, After, Emit, ImapWorker};
use crate::i18n::{i18n, i18n_f};
use crate::models::{Attachment, KeywordFinding, Message};
use crate::worker::chores::imap_old_query;
use crate::worker::imap::backfill::Backfill;
use crate::worker::imap::bodies::settle_missing_bodies;
use crate::worker::imap::connect::connect;
use crate::worker::imap::flag_sync::refresh_flags;
use crate::worker::imap::folders::{cached_folder_kind, imap_storage_quota, list_folders};
use crate::worker::imap::keywords::refresh_keywords;
use crate::worker::imap::prefetch::{
    folder_is_gallery, prefetch_since, prefetch_status, queue_attachment_prefetch,
    queue_body_prefetch,
};
use crate::worker::imap::retry::{
    load_body_retry, load_messages_retry, load_raw_retry, load_raws_retry, load_source_retry,
};
use crate::worker::imap::snooze::search_message_ids;
use crate::worker::imap::structure::structure_attachments;
use crate::worker::imap::sweep::{emit_body_hits, selected_chip_count, selected_total};
use crate::worker::imap::watch::{watch_active_folder, watchable};
use crate::worker::imap::wire::{exam, fetch_uids, search_uids, sel, uid_set};
use crate::worker::imap::{BODY_FETCH_BATCH, FIRST_PAGE, SCAN_CHUNK, SCAN_SPLIT_BUDGET};
use crate::worker::preempt::{interrupt_read_for_reader, take_attachment_load};
use crate::worker::render::attachments::attachments_of;
use crate::worker::render::{body_cacheable, render_with_attachments};
use crate::worker::server_trip::trip_failed;
use crate::worker::{is_system_keyword, MailRequest, ServerTrip, WorkerEvent};

impl<E: Emit> ImapWorker<E> {
    /// A folder's list (`LoadMessages`, or a quiet `SyncFolder` when
    /// `background`): the newest window, its queues and chips, and the
    /// events that close the folder's load.
    pub(super) async fn on_load_messages(
        &mut self,
        folder_id: u32,
        path: String,
        background: bool,
    ) -> After {
        if !background {
            (self.emit)(WorkerEvent::Status(i18n("Syncing…")));
        }
        // Fast first page (or a recent-window refresh over the cached
        // index); the background backfill indexes the rest of the folder.
        // Reads retry once across a reconnect, so an idle-dropped session
        // recovers transparently instead of surfacing an EOF.
        let result = interrupt_read_for_reader(
            load_messages_retry(
                self.account_id,
                &mut self.session,
                &self.account,
                folder_id,
                &path,
                &mut self.use_envelope,
                self.cache.as_ref(),
            ),
            &mut self.rx,
            &mut self.backlog,
        )
        .await;
        let Some(result) = result else {
            tracing::debug!("folder sync yielded to the reader: {path}");
            self.backlog.push_back(if background {
                MailRequest::SyncFolder { folder_id, path }
            } else {
                MailRequest::LoadMessages { folder_id, path }
            });
            return After::Skip;
        };
        match result {
            Ok(messages) => {
                (self.emit)(WorkerEvent::Server(ServerTrip::Reached));
                self.on_listed(folder_id, &path, messages, background).await;
            }
            Err(e) => {
                trip_failed(
                    &self.emit,
                    false,
                    i18n_f(
                        "Could not load {path}: {e}",
                        &[("path", &(path).to_string()), ("e", &(e).to_string())],
                    ),
                );
                // The load failed, so nothing more is on its way for
                // this folder: end its index (#218) rather than leave
                // the list spinning on a backfill that will not run.
                (self.emit)(WorkerEvent::BackfillDone { folder_id });
            }
        }
        // However it went, this folder has been to the server (#198).
        (self.emit)(WorkerEvent::FolderSynced { folder_id });
        (self.emit)(WorkerEvent::Status(prefetch_status(self.prefetch.len())));
        After::Done
    }

    /// A folder's list as loaded: the work it queues, the push watch on a
    /// folder the user opened, the body-rule hits, then the list itself,
    /// the end of its index when it is the whole folder, and its unread
    /// chip.
    async fn on_listed(
        &mut self,
        folder_id: u32,
        path: &str,
        messages: Vec<Message>,
        background: bool,
    ) {
        self.queue_folder_work(folder_id, path, &messages);
        if !background {
            self.adopt_open_folder(folder_id, path);
        }
        let account_id = self.account_id;
        let account = &self.account;
        let cache = &self.cache;
        let session = &mut self.session;
        let emit = &self.emit;
        emit_body_hits(
            session,
            account,
            account_id,
            folder_id,
            path,
            &messages,
            cache.as_ref(),
            emit,
        )
        .await;
        // A load that came back with less than a full first
        // page *is* the whole folder — an uncached folder asks
        // for the newest FIRST_PAGE of however many the server
        // holds, and a cached one is reconciled against the
        // server's complete UID set — so its index is already
        // complete and the background backfill has nothing to
        // add. Saying so now (#218) instead of waiting for that
        // job's turn matters because the job sits behind every
        // other folder in the mailbox, and behind the body
        // prefetch, unread sweep and attachment prefetch ahead
        // of it in the idle ladder: a small inbox could wait
        // hours for a "Loading more…" spinner that had nothing
        // left to load. Larger folders are unaffected — the
        // list stops showing the spinner once it holds a full
        // page anyway.
        let complete = messages.len() < FIRST_PAGE as usize;
        emit(WorkerEvent::Messages {
            folder_id,
            messages,
        });
        if complete {
            emit(WorkerEvent::BackfillDone { folder_id });
        }
        // Refresh the true unread count (catches new mail and
        // reads from other clients beyond the loaded window).
        if let Some(sess) = session.as_mut() {
            let kind = cached_folder_kind(cache.as_ref(), account_id, path);
            if let Some(unread) = selected_chip_count(sess, kind).await {
                let total = selected_total(sess).await;
                if let Some(c) = cache.as_ref() {
                    c.set_folder_unread(account_id, path, unread);
                    if let Some(n) = total {
                        c.set_folder_total(account_id, path, n);
                    }
                }
                emit(WorkerEvent::FolderUnread {
                    folder_id,
                    unread,
                    total,
                });
            }
        }
    }

    /// The cache and the background queues after a folder's list: the
    /// list upserted, the folder's full index queued once a session, and
    /// its recent bodies and attachments queued for download.
    fn queue_folder_work(&mut self, folder_id: u32, path: &str, messages: &[Message]) {
        let account_id = self.account_id;
        let cache = &self.cache;
        if let Some(c) = cache.as_ref() {
            // Upsert (not replace) so the background-indexed tail
            // isn't wiped by a fast first-page load.
            c.upsert_messages(account_id, path, messages);
        }
        // Ensure this folder gets fully indexed (if not already
        // queued this session).
        if self.backfill_seen.insert(path.to_string()) {
            self.backfill.push_back(Backfill {
                folder_id,
                gallery: folder_is_gallery(cache.as_ref(), account_id, path),
                path: path.to_string(),
                remaining: None,
                failures: 0,
            });
        }
        // Pre-download recent bodies so opening them is instant.
        let since = prefetch_since(&self.account);
        queue_body_prefetch(
            &mut self.body_prefetch,
            path,
            messages,
            since,
            &self.body_emitted,
        );
        // Queue background attachment pre-downloads for recent
        // messages that have them — older ones download on demand.
        queue_attachment_prefetch(
            &mut self.prefetch,
            path,
            messages,
            since,
            cache.as_ref(),
            account_id,
        );
    }

    /// A folder the user opened is the one IDLE sits on, and opening it is
    /// "use": keep it push-watched for the next lease hour, so changes
    /// still land instantly after the user moves on to another folder.
    fn adopt_open_folder(&mut self, folder_id: u32, path: &str) {
        self.idle_folder = Some((folder_id, path.to_string()));
        let kind = self.cache.as_ref().and_then(|c| {
            c.load_folders(self.account_id)
                .into_iter()
                .find(|f| f.path == path)
                .map(|f| f.kind)
        });
        if kind.is_some_and(watchable) {
            watch_active_folder(&mut self.watchers, &self.account, path, 0, &self.emit);
        }
    }

    /// One message's body, with its sender check and attachment flag.
    pub(super) async fn on_load_body(&mut self, message_id: u32, path: String, uid: u32) -> After {
        let account_id = self.account_id;
        let account = &self.account;
        let cache = &self.cache;
        let session = &mut self.session;
        let emit = &self.emit;
        match load_body_retry(session, account, &path, uid).await {
            Ok(None) => {
                // Moved or deleted elsewhere since the list was fetched. The
                // list's next sync drops the row; until then the reader says
                // why it is empty rather than spin.
                if let Some(c) = cache.as_ref() {
                    c.delete_message(account_id, &path, uid);
                }
                emit(WorkerEvent::Gone {
                    message_id,
                    path: path.clone(),
                    uid,
                });
                emit(WorkerEvent::Body {
                    message_id,
                    path,
                    body: i18n("This message was moved or deleted on the server."),
                });
            }
            Ok(Some(raw)) => self.deliver_body(&path, message_id, uid, &raw),
            Err(e) => {
                emit(WorkerEvent::net_error(i18n_f(
                    "Could not load message: {e}",
                    &[("e", &(e).to_string())],
                )));
            }
        }
        After::Done
    }

    /// The bodies of a conversation the cache could not answer, fetched in
    /// batches of [`BODY_FETCH_BATCH`].
    pub(super) async fn on_load_bodies(
        &mut self,
        path: String,
        pending_bodies: Vec<(u32, u32)>,
    ) -> After {
        for group in pending_bodies.chunks(BODY_FETCH_BATCH) {
            // A failed batch leaves no session behind (the retry only
            // hands one back on success), so the rest of the conversation
            // needs one before it can go on.
            if self.session.is_none() {
                self.session = connect(&self.account).await.ok();
            }
            if self.session.is_none() {
                break; // still offline; what's left loads on reopen
            }
            let uids: Vec<u32> = group.iter().map(|(_, uid)| *uid).collect();
            match load_raws_retry(&mut self.session, &self.account, &path, &uids).await {
                Ok(mut fetched) => {
                    // The UIDs the server answered without a body.
                    let mut missing: Vec<(u32, u32)> = Vec::new();
                    for (message_id, uid) in group {
                        let Some(raw) = fetched.remove(uid) else {
                            missing.push((*message_id, *uid));
                            continue;
                        };
                        self.deliver_body(&path, *message_id, *uid, &raw);
                    }
                    if !missing.is_empty() {
                        settle_missing_bodies(
                            &mut self.session,
                            self.account_id,
                            &path,
                            missing,
                            self.cache.as_ref(),
                            &self.emit,
                        )
                        .await;
                    }
                }
                Err(e) => {
                    (self.emit)(WorkerEvent::net_error(i18n_f(
                        "Could not load conversation: {e}",
                        &[("e", &(e).to_string())],
                    )));
                }
            }
        }
        After::Done
    }

    /// A message's raw source for the source view.
    pub(super) async fn on_load_source(&mut self, message_id: u32, path: String, uid: u32) -> After {
        let account = &self.account;
        let session = &mut self.session;
        let emit = &self.emit;
        match load_source_retry(session, account, &path, uid).await {
            Ok(text) => emit(WorkerEvent::Source {
                message_id,
                text: Some(text),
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
        }
        After::Done
    }

    /// A message's attachments, downloaded because the user asked.
    pub(super) async fn on_load_attachments(
        &mut self,
        message_id: u32,
        path: String,
        uid: u32,
    ) -> After {
        let account = &self.account;
        let session = &mut self.session;
        let emit = &self.emit;
        match load_raw_retry(session, account, &path, uid).await {
            Ok(raw) => {
                self.deliver_attachments(&path, message_id, uid, attachments_of(&raw));
            }
            Err(e) => {
                emit(WorkerEvent::net_error(i18n_f(
                    "Could not load attachments: {e}",
                    &[("e", &(e).to_string())],
                )));
                emit(WorkerEvent::AttachmentsFailed { path, message_id });
            }
        }
        After::Done
    }

    /// A message's raw bytes, for Save As or for the reader.
    pub(super) async fn on_export_raw(
        &mut self,
        token: u64,
        path: String,
        uid: u32,
        for_reader: bool,
    ) -> After {
        let fetch = load_raw_retry(&mut self.session, &self.account, &path, uid);
        let raw = if for_reader {
            fetch.await
        } else {
            // A draft fetched ahead can run to tens of megabytes; the
            // message clicked meanwhile does not wait for it (#680). It goes
            // again first thing after the reader, in its place in the queue.
            let Some(raw) = interrupt_read_for_reader(fetch, &mut self.rx, &mut self.backlog).await
            else {
                tracing::debug!("raw export of {uid} yielded to the reader: {path}");
                self.backlog.push_front(MailRequest::ExportRaw {
                    token,
                    path,
                    uid,
                    for_reader,
                });
                return After::Skip;
            };
            raw
        };
        (self.emit)(WorkerEvent::RawExported {
            token,
            raw: raw.map_err(|e| e.to_string()),
        });
        After::Done
    }

    /// Find a message by its Message-ID in any folder (a `mid:` link).
    pub(super) async fn on_locate(&mut self, message_id: String) -> After {
        let account_id = self.account_id;
        let account = &self.account;
        let session = &mut self.session;
        let emit = &self.emit;
        // A folder at a time: EXAMINE, then a HEADER search: the id comes
        // from a link, and looking for it changes nothing. Servers
        // whose header index lags (see UndoMove below) are the reason
        // the cache is asked first; this is the fallback for a message
        // Hylki has never listed.
        let sess = ensured(session);
        let wanted = std::slice::from_ref(&message_id);
        let mut hit: Option<(String, u32)> = None;
        match list_folders(
            account_id,
            sess,
            &account.folder_roles,
            &account.hidden_folders,
        )
        .await
        {
            Ok(folders) => {
                for f in folders {
                    if exam(sess, &f.path).await.is_err() {
                        continue;
                    }
                    let Ok(uids) = search_message_ids(sess, wanted).await else {
                        continue;
                    };
                    if let Some(uid) = uids.into_iter().max() {
                        hit = Some((f.path.clone(), uid));
                        break;
                    }
                }
            }
            Err(e) => {
                tracing::warn!("[account {account_id}] locate: listing folders failed: {e}")
            }
        }
        emit(WorkerEvent::Located {
            message_id: message_id.clone(),
            hit,
        });
        After::Done
    }

    /// Describe a batch of a folder's unscanned attachments for the gallery.
    pub(super) async fn on_scan_attachments(&mut self, folder_path: String) -> After {
        let account_id = self.account_id;
        let cache = &self.cache;
        let session = &mut self.session;
        let emit = &self.emit;
        // Ask the server what a batch of messages holds, without
        // downloading any of it. BODYSTRUCTURE is a few hundred bytes
        // per message, so a whole archive costs single-digit megabytes
        // — the difference between a gallery that reaches back two
        // decades and one that shows only what has been opened.
        let Some(c) = cache.as_ref() else {
            return After::Skip;
        };
        let uids = c.unscanned_attachment_uids(account_id, folder_path.as_str(), SCAN_CHUNK);
        if uids.is_empty() {
            emit(WorkerEvent::AttachmentsScanned {
                folder_path: folder_path.clone(),
                added: 0,
                remaining: 0,
            });
            return After::Skip;
        }
        let sess = ensured(session);
        if sel(sess, folder_path.as_str()).await.is_err() {
            return After::Skip;
        }

        // One bad response must not cost the whole batch. A batch that
        // will not parse is halved and retried, down to the single
        // message responsible: its neighbours are described normally
        // and only it is written off. Smaller responses also parse more
        // often, so the split usually resolves the failure outright.
        let mut added = 0u32;
        let mut pending: Vec<Vec<u32>> = vec![uids];
        let mut budget = SCAN_SPLIT_BUDGET;
        while let Some(batch) = pending.pop() {
            if budget == 0 {
                break; // the rest keeps its place in the queue
            }
            budget -= 1;
            let set = uid_set(&batch);
            // BODYSTRUCTURE on its own, not beside ENVELOPE: the
            // servers that make us fall back to raw headers (iCloud)
            // usually choke on the ENVELOPE half — an unescaped quote
            // in a Message-ID — so asking for the structure alone
            // often parses where the combined fetch did not.
            let fetched: Result<Vec<Fetch>, _> = match fetch_uids(sess, &set, "BODYSTRUCTURE").await
            {
                Ok(stream) => stream.try_collect().await,
                Err(e) => Err(e),
            };
            match fetched {
                Ok(fetches) => {
                    // Every UID asked about is answered, including the
                    // ones holding nothing: an empty list is still an
                    // answer, and recording it stops the message being
                    // asked about on every pass forever.
                    let mut seen: std::collections::HashSet<u32> = std::collections::HashSet::new();
                    for f in &fetches {
                        let Some(uid) = f.uid else { continue };
                        seen.insert(uid);
                        let metas = f
                            .bodystructure()
                            .map(structure_attachments)
                            .unwrap_or_default();
                        added += metas.len() as u32;
                        c.save_attachment_meta(account_id, folder_path.as_str(), uid, &metas);
                    }
                    for uid in batch.iter().filter(|u| !seen.contains(u)) {
                        c.save_attachment_meta(account_id, folder_path.as_str(), *uid, &[]);
                    }
                }
                // A dropped connection says nothing about these
                // messages. Leave them unscanned and let the next pass
                // have them, rather than recording an answer the server
                // never gave.
                Err(async_imap::error::Error::ConnectionLost) => {
                    pending.clear();
                    session.take();
                    break;
                }
                Err(e) if batch.len() > 1 => {
                    let mid = batch.len() / 2;
                    pending.push(batch[mid..].to_vec());
                    pending.push(batch[..mid].to_vec());
                    tracing::debug!(
                        "attachment scan of {folder_path}: splitting {} after {e}",
                        batch.len()
                    );
                }
                Err(e) => {
                    // One message whose structure our parser will not
                    // take. Record it as holding nothing rather than
                    // retrying it forever; opening it still fetches the
                    // message in full and lists what it really holds.
                    tracing::warn!("attachment scan of {folder_path} uid {}: {e}", batch[0]);
                    c.save_attachment_meta(account_id, folder_path.as_str(), batch[0], &[]);
                }
            }
        }

        emit(WorkerEvent::AttachmentsScanned {
            folder_path: folder_path.clone(),
            added,
            remaining: c.unscanned_attachment_count(account_id, folder_path.as_str()),
        });
        After::Done
    }

    /// The keywords in use across the account, for the tag finder.
    pub(super) async fn on_find_keywords(&mut self) -> After {
        let account_id = self.account_id;
        let account = &self.account;
        let session = &mut self.session;
        let emit = &self.emit;
        // Every folder, read-only: EXAMINE answers with the mailbox's
        // FLAGS line, which lists the keywords in use there, and a
        // KEYWORD search per candidate says how many messages carry
        // it (some servers list every keyword ever defined, so an
        // unused one is dropped here).
        let sess = ensured(session);
        let mut found: Vec<KeywordFinding> = Vec::new();
        match list_folders(
            account_id,
            sess,
            &account.folder_roles,
            &account.hidden_folders,
        )
        .await
        {
            Ok(folders) => {
                for f in &folders {
                    let Ok(mb) = exam(sess, &f.path).await else {
                        continue;
                    };
                    let candidates: Vec<String> = mb
                        .flags
                        .iter()
                        .filter_map(|fl| match fl {
                            Flag::Custom(k) if !is_system_keyword(k) => Some(k.to_string()),
                            _ => None,
                        })
                        .collect();
                    for kw in candidates {
                        let n = match search_uids(sess, format!("KEYWORD {kw}")).await {
                            Ok(set) => set.len(),
                            Err(_) => 0,
                        };
                        if n == 0 {
                            continue;
                        }
                        match found
                            .iter_mut()
                            .find(|x| x.keyword.eq_ignore_ascii_case(&kw))
                        {
                            Some(x) => {
                                x.count += n;
                                if !x.folders.contains(&f.name) {
                                    x.folders.push(f.name.clone());
                                }
                            }
                            None => found.push(KeywordFinding {
                                keyword: kw,
                                name: None,
                                color: None,
                                count: n,
                                folders: vec![f.name.clone()],
                            }),
                        }
                    }
                }
            }
            Err(e) => {
                tracing::warn!("[account {account_id}] find tags: listing folders failed: {e}")
            }
        }
        emit(WorkerEvent::KeywordsFound(found));
        After::Done
    }

    /// The mailbox size and its limit, where the server offers QUOTA.
    pub(super) async fn on_quota(&mut self) -> After {
        let account_id = self.account_id;
        let session = &mut self.session;
        let emit = &self.emit;
        // RFC 2087/9208: the quota root the inbox belongs to is the
        // account's own, and its STORAGE resource is the mailbox size.
        let sess = ensured(session);
        let offered = sess
            .capabilities()
            .await
            .is_ok_and(|caps| caps.has_str("QUOTA"));
        let quota = if offered {
            match sess.get_quota_root("INBOX").await {
                Ok((_, quotas)) => imap_storage_quota(&quotas),
                Err(e) => {
                    tracing::warn!("[account {account_id}] quota: GETQUOTAROOT failed: {e}");
                    None
                }
            }
        } else {
            None
        };
        tracing::debug!(target: "hylki::imap", "quota: {quota:?} (server {} QUOTA)", if offered { "offers" } else { "lacks" });
        emit(WorkerEvent::Quota(quota));
        After::Done
    }

    /// How many messages a folder holds (#676). EXAMINE, not STATUS, which
    /// lags behind on some servers (see the sweep); read-only, so the
    /// folder's flags are left alone.
    pub(super) async fn on_count_folder(&mut self, path: String) -> After {
        let sess = ensured(&mut self.session);
        let count = match exam(sess, &path).await {
            Ok(mb) => Some(mb.exists),
            Err(e) => {
                tracing::debug!("count: cannot examine {path}: {e}");
                None
            }
        };
        (self.emit)(WorkerEvent::FolderCounted { path, count });
        After::Done
    }

    /// A folder's old mail (#842), searched for on the server, so mail the
    /// index does not hold yet counts too.
    pub(super) async fn on_find_old(&mut self, path: String, before: i64, gen: u32) -> After {
        let sess = ensured(&mut self.session);
        let mut uids = None;
        if let Some(query) = imap_old_query(before) {
            let found = match exam(sess, &path).await {
                Ok(_) => search_uids(sess, query).await,
                Err(e) => Err(e),
            };
            match found {
                Ok(set) => uids = Some(set.into_iter().collect()),
                Err(e) => tracing::warn!("old mail: could not search {path}: {e}"),
            }
        }
        (self.emit)(WorkerEvent::OldFound { gen, uids });
        After::Done
    }

    /// Bring the cached keywords of every folder in step with the server (#166).
    pub(super) async fn on_refresh_keywords(&mut self, keywords: Vec<String>) -> After {
        let account_id = self.account_id;
        let cache = &self.cache;
        let session = &mut self.session;
        let emit = &self.emit;
        let sess = ensured(session);
        let paths = refresh_keywords(account_id, sess, cache.as_ref(), &keywords).await;
        emit(WorkerEvent::KeywordsSynced { paths });
        After::Done
    }

    /// Bring the cached stars and read state of `paths` in step with the
    /// server (#532).
    pub(super) async fn on_refresh_flags(&mut self, paths: Vec<String>) -> After {
        let account_id = self.account_id;
        let cache = &self.cache;
        let session = &mut self.session;
        let emit = &self.emit;
        let sess = ensured(session);
        let paths = refresh_flags(account_id, sess, cache.as_ref(), &paths).await;
        emit(WorkerEvent::FlagsSynced { paths });
        After::Done
    }

    /// A fetched message to the cache (unless it is OpenPGP mail) and to the
    /// reader: `Body`, then `SenderChecked`, then its files.
    fn deliver_body(&mut self, path: &str, message_id: u32, uid: u32, raw: &[u8]) {
        let (body, check, items) = render_with_attachments(raw, Some(&self.account.email));
        let has_attachments = !items.is_empty();
        let cacheable = body_cacheable(&check);
        if let Some(c) = self.cache.as_ref() {
            if cacheable {
                c.save_body(self.account_id, path, uid, &body);
            }
            c.save_sender_check(self.account_id, path, uid, &check);
            c.set_has_attachment(self.account_id, path, uid, has_attachments);
        }
        (self.emit)(WorkerEvent::Body {
            message_id,
            path: path.to_string(),
            body,
        });
        (self.emit)(WorkerEvent::SenderChecked {
            path: path.to_string(),
            message_id,
            check,
        });
        let asked = take_attachment_load(&mut self.rx, &mut self.backlog, path, uid, message_id);
        if has_attachments {
            // The files go first, asked for or not: on `HasAttachments` alone
            // the app would ask for them, which is a second download.
            self.deliver_attachments(path, message_id, uid, (items, cacheable));
            (self.emit)(WorkerEvent::HasAttachments {
                path: path.to_string(),
                message_id,
            });
        } else {
            (self.emit)(WorkerEvent::NoAttachments {
                path: path.to_string(),
                message_id,
            });
            if asked {
                self.deliver_attachments(path, message_id, uid, (items, cacheable));
            }
        }
    }

    /// A message's files to the reader, and to the cache where they may be
    /// kept.
    fn deliver_attachments(
        &self,
        path: &str,
        message_id: u32,
        uid: u32,
        (items, cacheable): (Vec<Attachment>, bool),
    ) {
        if let Some(c) = self.cache.as_ref().filter(|_| cacheable) {
            c.save_attachments(self.account_id, path, uid, &items);
            c.mark_attachments_checked(self.account_id, path, uid);
        }
        (self.emit)(WorkerEvent::Attachments {
            path: path.to_string(),
            message_id,
            items,
        });
    }
}
