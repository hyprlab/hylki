//! The account's disk policy applies to every writer, including a worker
//! finishing an older request after the account settings changed.

use std::borrow::Cow;
use std::sync::LazyLock;

use regex::Regex;
use rusqlite::{params, OptionalExtension, Result, TransactionBehavior};

use super::Cache;
use crate::config::{AccountConfig, OfflineContent, Protocol};

impl OfflineContent {
    /// The index still uses the original rendered body. Search alone keeps
    /// just the key in bodies, so moves, expiry and erasure include the index.
    pub(super) fn retain(self, html: &str) -> Cow<'_, str> {
        match self {
            Self::List | Self::Search => Cow::Borrowed(""),
            Self::Plain => Cow::Owned(crate::mail::markdown::offline_text(html)),
            Self::Formatted => {
                // Include small icons and CSS backgrounds as well as the
                // larger images that would be stored in inline_images.
                static IMAGE: LazyLock<Regex> = LazyLock::new(|| {
                    Regex::new(r#"(?i)((?:["'=]|url\(|&(?:quot|apos|#0*(?:34|39)|#x0*(?:22|27));)\s*)data:image/[^;"'<>\s)]+(?:;[^,"'<>]*)?,[^"'<>)&]*"#).unwrap()
                });
                IMAGE.replace_all(html, "${1}data:,")
            }
            Self::Images => Cow::Borrowed(html),
        }
    }
}

impl Cache {
    pub(crate) fn has_search_only(&self) -> bool {
        self.conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM bodies INDEXED BY body_levels WHERE retained = 1)",
                [],
                |r| r.get(0),
            )
            .unwrap_or(false)
    }

    pub(crate) fn configure_storage(&self, accounts: &[AccountConfig]) -> Result<()> {
        let reduce = self.set_storage(accounts)?;
        if accounts.iter().any(|a| a.search_documents) && crate::documents::available() {
            super::documents::backfill(reduce);
        } else if reduce {
            std::thread::spawn(|| {
                let result = Cache::open().and_then(|c| c.finish_reduction());
                if let Err(e) = result {
                    tracing::warn!("cache: could not finish reducing downloaded mail: {e}");
                }
            });
        }
        Ok(())
    }

    pub(super) fn finish_reduction(&self) -> Result<()> {
        // Only one pass may clear the pending flag at a time.
        static CLEANUP: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = CLEANUP.lock().unwrap_or_else(|e| e.into_inner());
        let mut retries = [1, 2, 4].into_iter();
        while let Err(e) = self.reduce_downloads() {
            let busy = matches!(
                e.sqlite_error_code(),
                Some(rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked)
            );
            let Some(delay) = retries.next().filter(|_| busy) else {
                return Err(e);
            };
            std::thread::sleep(std::time::Duration::from_secs(delay));
        }
        Ok(())
    }

    fn compaction_pending(&self) -> Result<bool> {
        self.conn
            .prepare("SELECT 1 FROM pending_compaction")?
            .exists([])
    }

    fn set_storage(&self, accounts: &[AccountConfig]) -> Result<bool> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM account_storage", [])?;
        tx.execute("DELETE FROM document_accounts", [])?;
        let mut reduce = false;
        for (account, id) in accounts.iter().zip(1_u32..) {
            let local = matches!(account.protocol, Protocol::Pop3 | Protocol::Local);
            if account.search_documents
                && (local || account.offline_content != Some(OfflineContent::List))
            {
                tx.execute("INSERT INTO document_accounts VALUES (?1)", [id])?;
            }
            // A POP3 server may have removed its copy. Local mail, the
            // outbox and independently saved draft copies are never reduced.
            if local {
                continue;
            }
            if let Some(content) = account.offline_content {
                tx.execute(
                    "INSERT INTO account_storage (account_id, content, files) VALUES (?1, ?2, ?3)",
                    params![id, content as u32, account.offline_attachments],
                )?;
                reduce |= content < OfflineContent::Images || !account.offline_attachments;
            }
        }
        if tx.execute("DELETE FROM documents WHERE account_id NOT IN (SELECT account_id FROM document_accounts)", [])? > 0 {
            tx.execute("INSERT OR IGNORE INTO pending_compaction VALUES (1)", [])?;
        }
        tx.commit()?;
        Ok(reduce || self.compaction_pending()?)
    }

    pub(crate) fn storage(&self, account: u32, path: &str) -> Result<(OfflineContent, bool)> {
        // Drafts and templates may still be in use by the composer.
        Ok(self
            .conn
            .query_row(
                "SELECT content, files FROM account_storage WHERE account_id = ?1 AND NOT EXISTS
              (SELECT 1 FROM folders WHERE account_id = ?1 AND path = ?2 AND kind IN (3, 8))",
                params![account, path],
                |r| Ok((OfflineContent::ALL[r.get::<_, usize>(0)?], r.get(1)?)),
            )
            .optional()?
            .unwrap_or((OfflineContent::Images, true)))
    }

    pub(crate) fn has_body_index(&self, account: u32, path: &str, uid: u32) -> bool {
        self.best_body(account, path, uid).is_some()
    }

    /// A label can still hold the old representation after another was upgraded.
    pub(super) fn best_body(
        &self,
        account: u32,
        path: &str,
        uid: u32,
    ) -> Option<(String, u32, OfflineContent)> {
        let level = |path: &str, uid| {
            self.conn.query_row(
                "SELECT retained FROM bodies INDEXED BY body_levels WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
                params![account, path, uid],
                |r| r.get::<_, usize>(0),
            ).ok().and_then(|n| OfflineContent::ALL.get(n).copied())
        };
        let mut best = level(path, uid).map(|n| (path.to_string(), uid, n));
        if !matches!(best, Some((_, _, OfflineContent::Images))) {
            for (p, u) in self.sibling_copies(account, path, uid) {
                if let Some(n) = level(&p, u) {
                    if best.as_ref().is_none_or(|b| n > b.2) {
                        best = Some((p, u, n));
                    }
                }
            }
        }
        best
    }

    /// Resume after interruption by looking at each representation still
    /// above the requested level. Never discard a readable copy on upgrade.
    fn reduce_downloads(&self) -> Result<()> {
        const PENDING: &str = "INSERT OR IGNORE INTO pending_compaction VALUES (1)";
        let tx = self.conn.unchecked_transaction()?;
        let mut files = 0;
        for table in ["attachments", "attachments_checked"] {
            files += tx.execute(&format!(
                "DELETE FROM {table} WHERE account_id IN (SELECT account_id FROM account_storage WHERE files = 0)
                 AND NOT EXISTS (SELECT 1 FROM folders f WHERE f.account_id = {table}.account_id
                 AND f.path = {table}.folder_path AND f.kind IN (3, 8))"), [])?;
        }
        if files > 0 {
            tx.execute(PENDING, [])?;
        }
        tx.commit()?;
        let mut after = (0_u32, String::new(), 0_u32);
        loop {
            let next = self
                .conn
                .prepare_cached(
                    "SELECT b.rowid, b.account_id, b.folder_path, b.uid, b.body, s.content, b.retained
                 FROM bodies b INDEXED BY body_levels JOIN account_storage s ON s.account_id = b.account_id
                 WHERE (b.account_id, b.folder_path, b.uid) > (?1, ?2, ?3) AND b.retained > s.content
                 AND NOT EXISTS (SELECT 1 FROM folders f WHERE f.account_id=b.account_id
                   AND f.path=b.folder_path AND f.kind IN (3, 8))
                 ORDER BY b.account_id, b.folder_path, b.uid LIMIT 1",
                )?
                .query_row(params![after.0, after.1, after.2], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, u32>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, u32>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, usize>(5)?,
                        r.get::<_, usize>(6)?,
                    ))
                })
                .optional()?;
            let Some((row, account, path, uid, html, level, previous)) = next else {
                break;
            };
            after = (account, path.clone(), uid);
            let content = OfflineContent::ALL[level];
            // Packed images are already absent from the HTML. No need to
            // reconstruct them just to throw them away.
            let reduced = content.retain(&html);
            let tx =
                rusqlite::Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
            if self.storage(account, &path)?.0 != content {
                continue;
            }
            if content == OfflineContent::List {
                tx.execute("DELETE FROM bodies WHERE rowid=?1 AND account_id=?2 AND folder_path=?3 AND uid=?4",
                    params![row, account, path, uid])?;
            } else if tx.execute(
                "UPDATE bodies SET body=?1, retained=?2 WHERE rowid=?3 AND account_id=?4 AND folder_path=?5
                 AND uid=?6 AND body=?7 AND retained=?8",
                params![reduced, level, row, account, path, uid, html, previous])? == 1 {
                // A pending word-break upgrade still needs the original HTML.
                // Finish its index entry before this transaction discards it.
                if previous >= OfflineContent::Formatted as usize && tx.prepare_cached(
                    "SELECT 1 WHERE ?1 <= (SELECT last FROM word_backfill)
                     OR NOT EXISTS (SELECT 1 FROM body_text WHERE rowid=?1)"
                )?.exists([row])? {
                    tx.execute("DELETE FROM body_text WHERE rowid=?1", [row])?;
                    self.index_body(row, &html)?;
                }
                tx.execute("DELETE FROM body_images WHERE account_id=?1 AND folder_path=?2 AND uid=?3",
                    params![account,path,uid])?;
            }
            tx.prepare_cached(PENDING)?.execute([])?;
            tx.commit()?;
        }
        if self.compaction_pending()? {
            self.compact()?;
            self.conn.execute("DELETE FROM pending_compaction", [])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::test_util::{add_folder, add_msg};
    use crate::models::{Attachment, FolderKind};

    fn choose(c: &Cache, content: OfflineContent, files: bool) {
        c.set_storage(&[AccountConfig {
            protocol: Protocol::Imap,
            offline_content: Some(content),
            offline_attachments: files,
            ..crate::config::blank_account()
        }])
        .unwrap();
        c.finish_reduction().unwrap();
    }

    #[test]
    fn document_words_follow_the_copy_and_late_results_cannot_restore_them() {
        let c = Cache::in_memory().unwrap();
        let mut account = crate::config::blank_account();
        account.offline_content = Some(OfflineContent::Search);
        account.search_documents = true;
        c.set_storage(&[account.clone()]).unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_msg(&c, "INBOX", 3, "Ann", "topic", 100);
        c.save_body(1, "INBOX", 3, "receipt");
        c.save_body(2, "INBOX", 3, "other");
        assert_eq!(c.document_job(2, "INBOX", 3).unwrap(), None);
        let id = c.document_job(1, "INBOX", 3).unwrap().unwrap();
        c.relocate_message(1, "INBOX", 3, "Saved", 7);
        c.save_document_text(id, b"file", "receipt blueberry", true)
            .unwrap();
        assert_eq!(c.find_body_text("receipt", 10).len(), 1);
        assert_eq!(c.find_body_text("blueberry", 10)[0].2, 7);

        c.save_body(1, "Saved", 7, "replacement");
        assert_eq!(c.find_body_text("blueberry", 10).len(), 1);
        c.delete_body(1, "Saved", 7);
        c.save_document_text(id, b"late", "blueberry", true)
            .unwrap();
        assert!(c.find_body_text("blueberry", 10).is_empty());
        c.save_body(1, "Saved", 7, "replacement");
        let new = c.document_job(1, "Saved", 7).unwrap().unwrap();
        assert_ne!(new, id);
        account.search_documents = false;
        c.set_storage(&[account]).unwrap();
        c.save_document_text(new, b"file", "blueberry", true)
            .unwrap();
        assert!(c.find_body_text("blueberry", 10).is_empty());
        assert_eq!(c.find_body_text("replacement", 10).len(), 1);
    }

    #[test]
    fn a_late_document_result_tracks_its_account_when_an_id_is_reused() {
        let c = Cache::in_memory().unwrap();
        c.claim_accounts(&[(1, "a@x".into()), (2, "b@x".into())])
            .unwrap();
        let mut account = crate::config::blank_account();
        account.search_documents = true;
        c.set_storage(&[account.clone(), account]).unwrap();
        c.save_body(1, "INBOX", 7, "first");
        c.save_body(2, "INBOX", 7, "second");
        let first = c.document_job(1, "INBOX", 7).unwrap().unwrap();
        let second = c.document_job(2, "INBOX", 7).unwrap().unwrap();
        c.claim_accounts(&[(1, "b@x".into())]).unwrap();
        c.save_document_text(first, b"file", "removed", true)
            .unwrap();
        c.save_document_text(second, b"file", "kept", true).unwrap();
        assert!(c.find_body_text("removed", 10).is_empty());
        assert_eq!(c.find_body_text("kept", 10), c.find_body_text("second", 10));
        assert_eq!(c.find_body_text("kept", 10)[0].0, 1);
        c.remove_downloaded(None, &[]).unwrap();
        assert!(c.find_body_text("kept", 10).is_empty());
    }

    #[test]
    fn reduction_during_a_word_break_upgrade_indexes_the_original() {
        for level in [OfflineContent::Search, OfflineContent::Plain] {
            let c = Cache::in_memory().unwrap();
            add_folder(&c, "INBOX", FolderKind::Inbox);
            add_msg(&c, "INBOX", 7, "Ann", "topic", 100);
            c.save_body(1, "INBOX", 7, "<p>您的银行账户 &lt;ABC123&gt; warranty</p>");
            c.conn.execute_batch(
                "DELETE FROM body_text;
                 INSERT INTO body_text(rowid,text) SELECT rowid,'您的银行账户 ABC123 warranty' FROM bodies;
                 INSERT INTO word_backfill SELECT max(rowid) FROM bodies;"
            ).unwrap();
            assert!(c.find_body_text("银行", 10).is_empty());
            choose(&c, level, false);
            c.update_word_breaks().unwrap();
            for term in ["银行", "ABC123", "warranty"] {
                assert_eq!(c.find_body_text(term, 10).len(), 1, "{level:?} {term}");
            }
        }
    }

    #[test]
    fn search_without_a_body_follows_moves_and_cleanup() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_msg(&c, "INBOX", 3, "Ann", "topic", 100);
        let html = format!(
            r#"<b>apricots</b><img src="data:image/png;base64,{}">"#,
            "A".repeat(2048)
        );
        c.save_body(1, "INBOX", 3, &html);
        c.save_body(2, "INBOX", 3, &html);
        choose(&c, OfflineContent::Search, false);
        assert_eq!(c.load_body(1, "INBOX", 3), None);
        assert!(c.has_search_only());
        assert_eq!(c.load_body(2, "INBOX", 3).as_ref(), Some(&html));
        assert_eq!(c.find_body_text("apricots", 10).len(), 2);
        assert!(c
            .offline_missing(1, Some(0), false, false, &[], 10)
            .is_empty());
        c.delete_message(2, "INBOX", 3);
        assert_eq!(c.downloaded_size(), (0, 0));
        c.save_body(1, "INBOX", 3, "peaches");
        assert!(c.find_body_text("apricots", 10).is_empty());
        c.relocate_message(1, "INBOX", 3, "Saved", 7);
        assert_eq!(
            c.find_body_text("peaches", 10),
            vec![(1, "Saved".into(), 7, String::new())]
        );
        c.remove_downloaded(Some(200), &[]).unwrap();
        assert!(c.find_body_text("peaches", 10).is_empty());
        assert!(!c.has_search_only());
    }

    #[test]
    fn files_and_body_levels_change_independently() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_msg(&c, "INBOX", 3, "Ann", "topic", 100);
        let missing = || c.offline_missing(1, Some(0), true, false, &[], 10).len();
        let files = [Attachment {
            name: "a.txt".into(),
            data: vec![7; 128].into(),
        }];
        choose(&c, OfflineContent::List, true);
        assert_eq!(missing(), 1);
        c.save_body(1, "INBOX", 3, "raspberry");
        c.save_attachments(1, "INBOX", 3, &files);
        assert_eq!(c.downloaded_size(), (0, 128));
        assert_eq!(missing(), 0);
        assert!(c.find_body_text("raspberry", 10).is_empty());
        choose(&c, OfflineContent::Plain, false);
        assert_eq!(missing(), 1);
        c.save_body(1, "INBOX", 3, "<p>raspberry &lt;b&gt;</p>");
        c.save_attachments(1, "INBOX", 3, &files);
        assert_eq!(missing(), 0);
        assert!(c.load_attachments(1, "INBOX", 3).is_empty());
        assert!(!c.attachments_checked(1, "INBOX", 3));
        choose(&c, OfflineContent::Images, true);
        assert_eq!(missing(), 1);
        assert!(c
            .load_body(1, "INBOX", 3)
            .unwrap()
            .contains("raspberry &lt;b&gt;"));
        choose(&c, OfflineContent::List, false);
        assert!(c.find_body_text("raspberry", 10).is_empty());
        assert_eq!(missing(), 0);
    }

    #[test]
    fn local_pop_and_drafts_keep_their_copies() {
        let c = Cache::in_memory().unwrap();
        let accounts = [Protocol::Local, Protocol::Pop3].map(|protocol| AccountConfig {
            protocol,
            offline_content: Some(OfflineContent::List),
            ..crate::config::blank_account()
        });
        c.configure_storage(&accounts).unwrap();
        for account in 1..=2 {
            c.save_body(account, "Saved", 7, "original");
            assert_eq!(
                c.load_body(account, "Saved", 7).as_deref(),
                Some("original")
            );
        }
        add_folder(&c, "Drafts", FolderKind::Drafts);
        c.save_body(1, "Drafts", 3, "unfinished");
        choose(&c, OfflineContent::List, false);
        assert_eq!(c.load_body(1, "Drafts", 3).as_deref(), Some("unfinished"));
    }

    #[test]
    fn each_server_account_can_upgrade_a_plain_copy_on_open() {
        let c = Cache::in_memory().unwrap();
        let mut accounts =
            [Protocol::Imap, Protocol::Jmap, Protocol::Graph].map(|protocol| AccountConfig {
                protocol,
                offline_content: Some(OfflineContent::Plain),
                ..crate::config::blank_account()
            });
        c.set_storage(&accounts).unwrap();
        let html = r#"<p><a href="https://example.org/receipt">Receipt</a></p><pre>one
  two</pre><img alt="QR code" src="data:image/png;base64,AAAA">"#;
        for id in 1..=3 {
            c.save_body(id, "INBOX", 1, html);
            let (body, current) = c.reader_body(id, "INBOX", 1).unwrap();
            assert!(current && body.starts_with(crate::cache::REDUCED_BODY));
            assert!(body.contains("https://example.org/receipt"));
            assert!(body.contains("one\n  two") && body.contains("QR code"));
            assert!(!body.contains("data:image"));
        }
        for id in 1..=3 {
            accounts[id as usize - 1].offline_content = Some(OfflineContent::Images);
            c.set_storage(&accounts).unwrap();
            let (fallback, current) = c.reader_body(id, "INBOX", 1).unwrap();
            assert!(!current && fallback.contains("Receipt"));
            c.save_body(id, "INBOX", 1, html);
            assert_eq!(c.reader_body(id, "INBOX", 1), Some((html.into(), true)));
        }
    }

    #[test]
    fn failed_attachment_writes_stay_in_the_download_queue() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_msg(&c, "INBOX", 3, "Ann", "file", 100);
        choose(&c, OfflineContent::List, true);
        c.conn
            .execute_batch(
                "CREATE TEMP TRIGGER fail BEFORE INSERT ON attachments_checked
            BEGIN SELECT RAISE(ABORT, 'write failed'); END;",
            )
            .unwrap();
        c.save_attachments(
            1,
            "INBOX",
            3,
            &[Attachment {
                name: "a".into(),
                data: vec![1].into(),
            }],
        );
        assert_eq!(c.downloaded_size(), (0, 0));
        assert!(!c.attachments_checked(1, "INBOX", 3));
        assert_eq!(c.offline_missing(1, Some(0), true, false, &[], 10).len(), 1);
    }

    #[test]
    fn reduction_keeps_text_and_removes_quoted_background_images() {
        let html = r#"<div style="background:url(&quot;data:image/png;base64,AAAA&quot;)"><div><p>One</p></div></div><pre>  Two</pre>"#;
        let formatted = OfflineContent::Formatted.retain(html);
        assert!(formatted.contains("url(&quot;data:,&quot;)"));
        assert_eq!(OfflineContent::Plain.retain(&formatted), "One\n\n  Two");
    }

    #[test]
    fn interrupted_compaction_resumes_without_another_downgrade() {
        use crate::cache::{at_rest::Protection, test_util::TempDb};
        let db = TempDb::new("busy-checkpoint");
        let c = Cache::open_at(&db.0, Protection::Plain).unwrap();
        c.conn.busy_timeout(std::time::Duration::ZERO).unwrap();
        let reader = rusqlite::Connection::open(&db.0).unwrap();
        reader.execute_batch("BEGIN; SELECT * FROM bodies").unwrap();
        c.conn
            .execute("INSERT INTO pending_compaction VALUES (1)", [])
            .unwrap();
        let err = c.reduce_downloads().unwrap_err();
        assert_eq!(
            err.sqlite_error_code(),
            Some(rusqlite::ErrorCode::DatabaseBusy)
        );
        reader.execute_batch("COMMIT").unwrap();
        assert!(c.set_storage(&[]).unwrap());
        c.finish_reduction().unwrap();
        assert!(!c.compaction_pending().unwrap());
    }
}
