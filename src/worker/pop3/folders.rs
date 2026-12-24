//! A POP3 account's folders besides the inbox (#736): Trash, Archive, Junk and
//! any the user makes. POP3 has no folders, so they exist only in the cache,
//! and filing mail into one moves its rows there. The server is touched only
//! to erase mail for good.

use crate::cache::Cache;
use crate::i18n::{i18n, i18n_f};
use crate::models::Folder;
use crate::worker::chores::{auto_empty_due, auto_empty_roles, role_folder_path};
use crate::worker::folders::{classify_with_source, number_folders};
use crate::worker::{SeenMarks, WorkerEvent};

use super::{pop3_delete_all, Pop3Worker, INBOX};

/// The standard local folders a POP3 account offers besides its inbox, named
/// as a server would name them so [`classify_with_source`] gives each its
/// role.
const STANDARD_FOLDERS: [&str; 3] = ["Archive", "Junk", "Trash"];

/// A POP3 account's folder list: the inbox, the standard local folders, the
/// ones the cache listed last, and any it holds mail in or the user hid. The
/// listing the cache keeps leaves hidden folders out, so they are found again
/// by their mail and by the account's list of hidden paths.
pub(super) fn seed_folders(
    account_id: u32,
    cache: Option<&Cache>,
    hidden: &[String],
) -> Vec<Folder> {
    let mut folders = cache
        .map(|c| c.load_folders(account_id))
        .unwrap_or_default();
    let with_mail = cache
        .map(|c| c.message_folder_paths(account_id))
        .unwrap_or_default();
    let paths = [INBOX]
        .into_iter()
        .chain(STANDARD_FOLDERS)
        .chain(with_mail.iter().map(String::as_str))
        .chain(hidden.iter().map(String::as_str));
    for path in paths {
        if !path.is_empty() && !folders.iter().any(|f| f.path == path) {
            folders.push(local_folder(account_id, path));
        }
    }
    folders
}

/// A folder kept on this computer for a POP3 account, its role read off the
/// name the way a server's listing would be.
pub(super) fn local_folder(account_id: u32, path: &str) -> Folder {
    Folder {
        id: 0,
        account_id,
        name: if path == INBOX {
            i18n("Inbox")
        } else {
            leaf_name(path)
        },
        path: path.to_string(),
        kind: classify_with_source(path, Some("/"), &[]).0,
        unread: 0,
        total: 0,
        childless: false,
    }
}

fn leaf_name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

impl<E: Fn(WorkerEvent)> Pop3Worker<E> {
    /// Number the folders, recount them from the cache, and show the ones
    /// not hidden: at startup and after any change to the set. Every folder
    /// stays in `self.folders`, so one unhidden comes back.
    pub(super) fn publish_folders(&mut self) {
        let account_id = self.account_id;
        for f in &mut self.folders {
            f.kind = classify_with_source(&f.path, Some("/"), &[]).0;
            if let Some((total, unread)) = self
                .cache
                .as_ref()
                .map(|c| c.folder_counts(account_id, &f.path))
            {
                f.total = total;
                f.unread = unread;
            }
        }
        // Numbered with the hidden ones, so the others keep their ids.
        number_folders(&mut self.folders, |f| f, |f| f);
        crate::models::assign_folder_roles(&self.account.folder_roles, &mut self.folders);
        let hidden = &self.account.hidden_folders;
        let shown: Vec<Folder> = self
            .folders
            .iter()
            .filter(|f| !crate::models::folder_is_hidden(&f.path, Some("/"), hidden))
            .cloned()
            .collect();
        if let Some(c) = self.cache.as_ref() {
            c.save_folders(account_id, &shown);
        }
        (self.emit)(WorkerEvent::Folders(shown));
    }

    /// A listed folder's id.
    pub(super) fn folder_id(&self, path: &str) -> u32 {
        self.folders
            .iter()
            .find(|f| f.path == path)
            .map_or(0, |f| f.id)
    }

    /// A folder's list and counts, as the cache has them.
    fn show_folder(&self, folder_id: u32, path: &str) {
        let Some(cache) = self.cache.as_ref() else {
            return;
        };
        let messages = cache.load_messages(self.account_id, path, folder_id);
        let unread = messages.iter().filter(|m| m.unread).count() as u32;
        let total = Some(messages.len() as u32);
        (self.emit)(WorkerEvent::Messages {
            folder_id,
            messages,
        });
        (self.emit)(WorkerEvent::FolderUnread {
            folder_id,
            unread,
            total,
        });
    }

    /// Put messages a move took to `path` back in `dest`, found by
    /// Message-ID and marked as `marks` says, and show `dest` again. Answers
    /// the app's undo.
    pub(super) fn move_back(
        &mut self,
        path: &str,
        dest: &str,
        dest_folder_id: u32,
        message_ids: &[String],
        marks: &SeenMarks,
    ) {
        let account_id = self.account_id;
        let Some(cache) = self.cache.as_ref() else {
            return;
        };
        let mut found = cache.load_messages(account_id, path, self.folder_id(path));
        found.retain(|m| message_ids.contains(&m.message_id));
        if found.is_empty() {
            tracing::info!("undo: the messages are no longer where that move put them");
            return;
        }
        for m in &found {
            if marks.covers(&m.message_id) {
                cache.set_unread(account_id, path, m.uid, !marks.seen);
            }
            cache.relocate_message(account_id, path, m.uid, dest, m.uid);
        }
        self.show_folder(dest_folder_id, dest);
    }

    /// Erase messages for good, from the server and then the cache. A row
    /// goes only once the server has committed the deletion: a message left
    /// on the server with no row in a local folder would come back into the
    /// inbox on the next sync.
    async fn erase(&self, rows: &[(String, u32)]) -> Result<(), String> {
        if rows.is_empty() {
            return Ok(());
        }
        let uids: Vec<u32> = rows.iter().map(|(_, uid)| *uid).collect();
        pop3_delete_all(&self.account, &uids).await?;
        if let Some(c) = self.cache.as_ref() {
            for (path, uid) in rows {
                c.delete_message(self.account_id, path, *uid);
            }
        }
        Ok(())
    }

    /// Shift+Delete, or Delete in Trash: the messages are erased. When the
    /// server cannot be reached they stay, and the folder shows them again.
    pub(super) async fn on_purge(&mut self, path: String, uids: Vec<u32>) {
        let rows: Vec<(String, u32)> = uids.iter().map(|uid| (path.clone(), *uid)).collect();
        let erased = self.erase(&rows).await;
        if let Err(e) = &erased {
            (self.emit)(WorkerEvent::error(i18n_f(
                "Could not delete permanently: {e}",
                &[("e", e)],
            )));
            self.show_folder(self.folder_id(&path), &path);
        }
        (self.emit)(WorkerEvent::BulkSettled {
            path,
            uids,
            ok: erased.is_ok(),
        });
    }

    /// Empty Trash / Empty Junk: every message in the folder, erased.
    pub(super) async fn on_empty_folder(&mut self, folder_id: u32, path: String) {
        let rows: Vec<(String, u32)> = self
            .cache
            .as_ref()
            .map(|c| c.cached_uids(self.account_id, &path))
            .unwrap_or_default()
            .into_iter()
            .map(|uid| (path.clone(), uid))
            .collect();
        if let Err(e) = self.erase(&rows).await {
            (self.emit)(WorkerEvent::error(i18n_f(
                "Could not empty the folder: {e}",
                &[("e", &e)],
            )));
        }
        self.show_folder(folder_id, &path);
    }

    /// Erase what has been in Junk or Trash longer than the account's choice
    /// (#140), counted from when it was filed there. Mail the server would
    /// not erase stays, and is tried again at the next look.
    pub(super) async fn auto_empty(&mut self) {
        if !auto_empty_due(&self.account, &mut self.last_auto_empty) {
            return;
        }
        for (kind, role, days) in auto_empty_roles(&self.account) {
            let Some(path) =
                role_folder_path(&self.account, &self.folders, kind, role).filter(|p| p != INBOX)
            else {
                continue;
            };
            let Some(cache) = self.cache.as_ref() else {
                return;
            };
            let now = crate::datefmt::now();
            let cutoff = now - i64::from(days) * 86_400;
            let uids = match cache.filed_before(self.account_id, &path, cutoff, now) {
                Ok(uids) => uids,
                Err(e) => {
                    tracing::warn!("auto-empty: could not look through {path}: {e}");
                    continue;
                }
            };
            if uids.is_empty() {
                continue;
            }
            let rows: Vec<(String, u32)> = uids.iter().map(|uid| (path.clone(), *uid)).collect();
            if let Err(e) = self.erase(&rows).await {
                tracing::warn!("auto-empty: could not empty {path}: {e}");
                self.last_auto_empty = None;
                continue;
            }
            self.show_folder(self.folder_id(&path), &path);
            tracing::info!(
                "auto-empty: deleted {} message(s) older than {days} days from {path} on account {}",
                uids.len(),
                self.account_id
            );
        }
    }

    /// Make a local folder. The app drew it before asking (#554); the listing
    /// then says how it really is.
    pub(super) fn on_create_folder(&mut self, path: String) {
        if !self.folders.iter().any(|f| f.path == path) {
            self.folders.push(local_folder(self.account_id, &path));
        }
        self.publish_folders();
    }

    /// Rename a folder, its rows and any below it following to the new path.
    pub(super) fn on_rename_folder(&mut self, old_path: String, new_path: String) {
        let prefix = format!("{old_path}/");
        for f in &mut self.folders {
            if f.path == old_path {
                f.path = new_path.clone();
                f.name = leaf_name(&new_path);
            } else if let Some(rest) = f.path.strip_prefix(&prefix) {
                f.path = format!("{new_path}/{rest}");
            }
        }
        if let Some(c) = self.cache.as_ref() {
            c.rename_folder_rows(self.account_id, &old_path, &new_path);
        }
        self.publish_folders();
    }

    /// Delete a folder and those below it: their mail moves to `trash` when
    /// given, and is otherwise erased for good. When the erasing fails, the
    /// folders stay with their mail.
    pub(super) async fn on_delete_folder(&mut self, path: String, trash: Option<String>) {
        let account_id = self.account_id;
        let prefix = format!("{path}/");
        let gone = |p: &str| p == path || p.starts_with(&prefix);
        let paths: Vec<String> = self
            .folders
            .iter()
            .filter(|f| gone(&f.path))
            .map(|f| f.path.clone())
            .collect();
        let rows: Vec<(String, u32)> = self
            .cache
            .as_ref()
            .map(|c| {
                paths
                    .iter()
                    .flat_map(|p| {
                        c.cached_uids(account_id, p)
                            .into_iter()
                            .map(|u| (p.clone(), u))
                    })
                    .collect()
            })
            .unwrap_or_default();
        match trash.as_deref().filter(|t| !gone(t)) {
            Some(dest) => {
                if let Some(c) = self.cache.as_ref() {
                    for (p, uid) in &rows {
                        c.relocate_message(account_id, p, *uid, dest, *uid);
                    }
                }
            }
            None => {
                if let Err(e) = self.erase(&rows).await {
                    (self.emit)(WorkerEvent::error(i18n_f(
                        "Could not delete folder: {e}",
                        &[("e", &e)],
                    )));
                    self.publish_folders();
                    return;
                }
            }
        }
        self.folders.retain(|f| !gone(&f.path));
        self.publish_folders();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{FolderKind, Message};
    use crate::worker::MailRequest;

    fn kind_of(folders: &[Folder], path: &str) -> Option<FolderKind> {
        folders.iter().find(|f| f.path == path).map(|f| f.kind)
    }

    #[test]
    fn a_pop3_account_starts_with_inbox_archive_junk_and_trash() {
        // POP3 has no server folders, so the usual places to file mail are
        // kept here, with the roles a server's listing would give them.
        let folders = seed_folders(1, None, &[]);
        assert_eq!(kind_of(&folders, INBOX), Some(FolderKind::Inbox));
        assert_eq!(kind_of(&folders, "Archive"), Some(FolderKind::Archive));
        assert_eq!(kind_of(&folders, "Junk"), Some(FolderKind::Junk));
        assert_eq!(kind_of(&folders, "Trash"), Some(FolderKind::Trash));
    }

    #[test]
    fn a_custom_folder_survives_the_next_seed() {
        let cache = Cache::in_memory().unwrap();
        let mut folders = seed_folders(1, Some(&cache), &[]);
        folders.push(local_folder(1, "Projects"));
        cache.save_folders(1, &folders);

        let again = seed_folders(1, Some(&cache), &[]);
        assert!(again.iter().any(|f| f.path == "Projects"));
        // The standard folders are not added twice.
        assert_eq!(again.iter().filter(|f| f.path == INBOX).count(), 1);
        assert_eq!(again.iter().filter(|f| f.path == "Trash").count(), 1);
    }

    #[test]
    fn a_hidden_folder_is_listed_again_at_the_next_start() {
        // The cached listing leaves hidden folders out; the folder must not
        // be lost with it, empty or holding mail.
        let cache = Cache::in_memory().unwrap();
        cache.save_folders(1, &seed_folders(1, None, &[]));
        cache.save_messages(1, "Work", &[crate::models::test_util::msg(1, 5, 7)]);

        let again = seed_folders(1, Some(&cache), &["Empty".to_string()]);
        assert!(again.iter().any(|f| f.path == "Work"));
        assert!(again.iter().any(|f| f.path == "Empty"));
    }

    #[test]
    fn mail_the_server_did_not_erase_stays_where_it_was() {
        // A row dropped while the message stays on the server would bring the
        // message back into the inbox on the next sync.
        let closed = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .unwrap()
            .port();
        let account = crate::config::AccountConfig {
            imap_host: "127.0.0.1".into(),
            imap_port: closed,
            protocol: crate::config::Protocol::Pop3,
            ..crate::worker::test_support::sample_account()
        };
        let cache = Cache::in_memory().unwrap();
        cache.save_messages(1, "Trash", &[crate::models::test_util::msg(1, 4, 42)]);
        let errors = std::cell::Cell::new(0);
        let mut worker = Pop3Worker {
            account_id: 1,
            account,
            cache: Some(cache),
            emit: |e| {
                if matches!(e, WorkerEvent::Error { .. }) {
                    errors.set(errors.get() + 1);
                }
            },
            offline: crate::worker::offline::Offline::default(),
            folders: seed_folders(1, None, &[]),
            last_auto_empty: None,
        };
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            worker.on_purge("Trash".into(), vec![42]).await;
            worker.on_empty_folder(4, "Trash".into()).await;
            worker.on_delete_folder("Trash".into(), None).await;
        });
        assert_eq!(errors.get(), 3);
        let c = worker.cache.as_ref().unwrap();
        assert!(c.uids_outside(1, INBOX).contains(&42));
        assert!(worker.folders.iter().any(|f| f.path == "Trash"));
    }

    /// Junk and Trash empty themselves (#140) only of mail the server has
    /// erased too, and say nothing when it cannot be reached.
    #[test]
    fn mail_past_its_age_in_trash_stays_until_the_server_erases_it() {
        let closed = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .unwrap()
            .port();
        let account = crate::config::AccountConfig {
            imap_host: "127.0.0.1".into(),
            imap_port: closed,
            protocol: crate::config::Protocol::Pop3,
            empty_trash_days: 7,
            ..crate::worker::test_support::sample_account()
        };
        let cache = Cache::in_memory().unwrap();
        cache.save_messages(1, "Trash", &[crate::models::test_util::msg(1, 4, 42)]);
        let long_ago = crate::datefmt::now() - 8 * 86_400;
        assert!(cache
            .filed_before(1, "Trash", 0, long_ago)
            .unwrap()
            .is_empty());
        let mut worker = Pop3Worker {
            account_id: 1,
            account,
            cache: Some(cache),
            emit: |e| panic!("said something: {e:?}"),
            offline: crate::worker::offline::Offline::default(),
            folders: seed_folders(1, None, &[]),
            last_auto_empty: None,
        };
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(worker.auto_empty());
        let c = worker.cache.as_ref().unwrap();
        assert_eq!(c.folder_counts(1, "Trash").0, 1);
        assert!(worker.last_auto_empty.is_none(), "tried again next time");
    }

    /// Old mail (#842) is found in the inbox kept here and goes to the local
    /// Trash without the server, which a sync then leaves there.
    #[test]
    fn old_mail_goes_to_the_local_trash() {
        let cache = Cache::in_memory().unwrap();
        let row = |uid, timestamp, starred| Message {
            timestamp,
            starred,
            ..crate::models::test_util::msg(1, 1, uid)
        };
        cache.save_messages(
            1,
            INBOX,
            &[row(1, 100, false), row(2, 100, true), row(3, 900, false)],
        );
        let found = std::cell::RefCell::new(None);
        let mut worker = Pop3Worker {
            account_id: 1,
            account: crate::worker::test_support::sample_account(),
            cache: Some(cache),
            emit: |e| {
                if let WorkerEvent::OldFound { gen: 5, uids } = e {
                    *found.borrow_mut() = uids;
                }
            },
            offline: crate::worker::offline::Offline::default(),
            folders: seed_folders(1, None, &[]),
            last_auto_empty: None,
        };
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let path = INBOX.to_string();
            let find = MailRequest::FindOld {
                path: path.clone(),
                before: 500,
                gen: 5,
            };
            worker.handle(find).await;
            let uids = found.borrow_mut().take().expect("an answer");
            assert_eq!(uids, [1]);
            let dest = "Trash".to_string();
            worker
                .handle(MailRequest::MoveMessages { path, uids, dest })
                .await;
        });
        let c = worker.cache.as_ref().unwrap();
        assert_eq!(c.folder_counts(1, INBOX).0, 2);
        assert_eq!(c.folder_counts(1, "Trash").0, 1);
        assert!(c.uids_outside(1, INBOX).contains(&1));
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

    /// Mail marked read on its way to Trash is unread again after an undo,
    /// and the read message that went with it stays read (#850).
    #[test]
    fn an_undo_puts_back_only_the_unread_marks_the_move_took() {
        let cache = Cache::in_memory().unwrap();
        let mut rows = [
            crate::models::test_util::msg(1, 4, 1),
            crate::models::test_util::msg(1, 4, 2),
        ];
        for (m, id) in rows.iter_mut().zip(["a@x", "b@x"]) {
            m.message_id = id.into();
            m.unread = false;
        }
        cache.save_messages(1, "Trash", &rows);
        let mut worker = Pop3Worker {
            account_id: 1,
            account: crate::worker::test_support::sample_account(),
            cache: Some(cache),
            emit: |_| {},
            offline: crate::worker::offline::Offline::default(),
            folders: seed_folders(1, None, &[]),
            last_auto_empty: None,
        };
        let ids = ["a@x".to_string(), "b@x".to_string()];
        worker.move_back("Trash", INBOX, 1, &ids, &SeenMarks::unread(["a@x".into()]));
        let back = worker.cache.as_ref().unwrap().load_messages(1, INBOX, 1);
        let unread: Vec<(&str, bool)> = back
            .iter()
            .map(|m| (m.message_id.as_str(), m.unread))
            .collect();
        assert_eq!(unread.len(), 2);
        assert!(unread.contains(&("a@x", true)) && unread.contains(&("b@x", false)));
    }
}
