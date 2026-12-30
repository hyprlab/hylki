//! A body owns its document search terms. A download may supply bytes that
//! the account never keeps, so stage them in the same protected cache.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, LazyLock};

use base64::prelude::*;
use rusqlite::{params, OptionalExtension, Result};
use sha2::{Digest, Sha256};

use super::{inline_images, Cache};
use crate::documents::{self, MAX_BYTES};

const MAX_FILES: usize = 8;

#[derive(Default)]
struct Files {
    items: Vec<Arc<[u8]>>,
    bytes: usize,
    skipped: bool,
}

impl Files {
    fn add(&mut self, data: Arc<[u8]>) {
        if !documents::supported(&data) || self.items.contains(&data) {
            return;
        }
        if self.items.len() == MAX_FILES || self.bytes + data.len() > MAX_BYTES {
            self.skipped = true;
            return;
        }
        self.bytes += data.len();
        self.items.push(data);
    }

    fn inline(&mut self, html: &str) {
        for (i, prefix) in inline_images::SOURCE.find_iter(html).enumerate() {
            let tail = &html[prefix.end()..];
            let Some(end) = tail.find(['"', '\'']) else {
                continue;
            };
            if i == 64 || self.items.len() == MAX_FILES {
                self.skipped = true;
                break;
            }
            if end > MAX_BYTES * 4 / 3 {
                self.skipped = true;
                continue;
            }
            if let Ok(data) = BASE64_STANDARD.decode(&tail[..end]) {
                self.add(data.into());
            }
        }
    }
}

// Leave room for a foreground open while background downloads pause.
// One wakeup covers any number of files. Never wait for OCR on a mail worker.
const MAX_PENDING: usize = 256 * 1024 * 1024;
const MAX_PARTS: usize = 4096;
static BACKFILL: AtomicBool = AtomicBool::new(false);
static REDUCE: AtomicBool = AtomicBool::new(false);
static READER: LazyLock<mpsc::SyncSender<()>> = LazyLock::new(|| {
    let (send, receive) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        while receive.recv().is_ok() {
            for delay in [1, 2, 4, 0] {
                match Cache::open().and_then(|c| c.read_documents()) {
                    Ok(()) => break,
                    Err(e) => {
                        BACKFILL.store(true, Ordering::Release);
                        tracing::warn!("cache: could not read documents: {e}");
                    }
                }
                std::thread::sleep(std::time::Duration::from_secs(delay));
            }
        }
    });
    send
});

pub(super) fn backfill(reduce: bool) {
    BACKFILL.store(true, Ordering::Release);
    if reduce {
        REDUCE.store(true, Ordering::Release);
    }
    let _ = READER.try_send(());
}

impl Cache {
    fn pending_size(&self) -> Result<(usize, usize)> {
        self.conn.query_row(
            "SELECT coalesce(sum(length(data)),0), count(*) FROM document_queue",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
    }

    pub(crate) fn documents_busy(&self) -> bool {
        documents::available()
            && self
                .pending_size()
                .is_ok_and(|(bytes, count)| bytes >= MAX_PENDING / 2 || count >= MAX_PARTS / 2)
    }

    pub(super) fn queue_documents(
        &self,
        id: i64,
        body: &str,
        items: &[crate::models::Attachment],
    ) -> Result<()> {
        if !documents::available() {
            return Ok(());
        }
        let mut files = Files::default();
        for item in items {
            files.add(item.data.clone());
        }
        files.inline(body);
        if files.items.is_empty() {
            return Ok(());
        }
        // Hash large files before taking the database writer lock.
        let parts: Vec<_> = files
            .items
            .into_iter()
            .map(|data| {
                let digest: [u8; 32] = Sha256::digest(&data).into();
                (digest, data)
            })
            .collect();
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        let (bytes, count) = self.pending_size()?;
        if bytes + files.bytes > MAX_PENDING || count + parts.len() > MAX_PARTS {
            // Several simultaneous downloads can exhaust the reserve. Revisit
            // retained files after the queue drains or on the next open.
            tracing::warn!("cache: document queue full, deferring indexing");
            BACKFILL.store(true, Ordering::Release);
        } else {
            for (digest, data) in parts {
                tx.prepare_cached("INSERT OR IGNORE INTO document_queue(document_id,digest,data)
                   SELECT id,?2,?3 FROM documents WHERE id=?1 AND NOT EXISTS
                    (SELECT 1 FROM document_parts WHERE document_id=?1 AND digest=?2 AND (ocr OR NOT ?4))")?
                    .execute(params![id, digest, data, documents::has_ocr()])?;
            }
        }
        tx.commit()?;
        let _ = READER.try_send(());
        Ok(())
    }

    /// Allocate the identity in the same transaction as the body. Cascades
    /// follow folder moves and account renumbering, including during OCR.
    /// As in storage(), exclude drafts and templates (folder kinds 3 and 8).
    pub(super) fn document_job(&self, account: u32, path: &str, uid: u32) -> Result<Option<i64>> {
        self.conn
            .prepare_cached(
                "INSERT INTO documents(account_id, folder_path, uid)
                 SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM document_accounts WHERE account_id = ?1)
                   AND EXISTS (SELECT 1 FROM bodies WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3)
                   AND NOT EXISTS (SELECT 1 FROM folders WHERE account_id = ?1 AND path = ?2 AND kind IN (3, 8))
                 ON CONFLICT(account_id, folder_path, uid) DO UPDATE SET complete = 0
                 RETURNING id",
            )?
            .query_row(params![account, path, uid], |row| row.get(0))
            .optional()
    }

    fn read_documents(&self) -> Result<()> {
        let mut after = None;
        loop {
            if BACKFILL.swap(false, Ordering::AcqRel) {
                after = Some(0);
            }
            // Read only sources about to be removed before cleanup. An
            // unrelated account's backlog must not hold up the user's change.
            if REDUCE.swap(false, Ordering::AcqRel) {
                if let Err(e) = self.before_reduction() {
                    REDUCE.store(true, Ordering::Release);
                    return Err(e);
                }
            }
            let next = self
                .conn
                .prepare_cached(
                    "SELECT document_id,digest,data FROM document_queue ORDER BY rowid LIMIT 1",
                )?
                .query_row([], |r| {
                    Ok((r.get(0)?, r.get::<_, Vec<u8>>(1)?, r.get::<_, Vec<u8>>(2)?))
                })
                .optional()?;
            if let Some((id, digest, data)) = next {
                self.index_file(id, &digest, &data)?;
                self.conn.execute(
                    "DELETE FROM document_queue WHERE document_id=?1 AND digest=?2",
                    params![id, digest],
                )?;
            } else {
                let Some(cursor) = after.as_mut() else { break };
                if !self.cached_documents(cursor, false)? {
                    break;
                }
            }
        }
        Ok(())
    }

    fn before_reduction(&self) -> Result<()> {
        let mut after = 0;
        while self.cached_documents(&mut after, true)? {}
        self.finish_reduction()
    }

    /// After opt-in or a restart, use only what this account already kept.
    fn cached_documents(&self, after: &mut i64, reducing: bool) -> Result<bool> {
        // Never upgrade a read snapshot to a write transaction. A sync
        // can commit while we are finding the next candidate.
        let id = loop {
            let mut query = self.conn.prepare_cached(
                "SELECT b.rowid, b.account_id, b.folder_path, b.uid, d.id
                 FROM bodies b JOIN document_accounts a ON a.account_id = b.account_id
                 LEFT JOIN documents d USING (account_id, folder_path, uid)
                 LEFT JOIN account_storage s ON s.account_id=b.account_id
                 WHERE b.rowid > ?1 AND coalesce(d.complete, 0) = 0
                   AND NOT EXISTS (SELECT 1 FROM folders f WHERE f.account_id = b.account_id
                       AND f.path = b.folder_path AND f.kind IN (3, 8))
                   AND (((NOT ?2 OR s.files=0) AND EXISTS (SELECT 1 FROM attachments t WHERE t.account_id = b.account_id
                       AND t.folder_path = b.folder_path AND t.uid = b.uid))
                       OR ((NOT ?2 OR s.content<4) AND b.retained = 4 AND b.body LIKE '%data:image/%'))
                 ORDER BY b.rowid LIMIT 1",
            )?;
            let row = query
                .query_row(params![*after, reducing], |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get::<_, String>(2)?,
                        r.get(3)?,
                        r.get::<_, Option<i64>>(4)?,
                    ))
                })
                .optional()?;
            let Some((row, account, path, uid, id)) = row else {
                return Ok(false);
            };
            *after = row;
            if let Some(id) = id {
                break id;
            }
            if let Some(id) = self.document_job(account, &path, uid)? {
                break id;
            }
        };
        // Join by the job id again on every read. The account or folder
        // may have changed since the candidate was selected.
        let mut files = Files::default();
        for table in [
            "attachments",
            "(body_images JOIN inline_images ON image_id=inline_images.id)",
        ] {
            let sql = format!(
                "SELECT data FROM documents d JOIN {table} USING (account_id, folder_path, uid)
                 WHERE d.id = ?1 AND length(data) <= ?2"
            );
            let mut stmt = self.conn.prepare_cached(&sql)?;
            let mut rows = stmt.query(params![id, MAX_BYTES])?;
            while let Some(row) = rows.next()? {
                let data = row.get_ref(0)?.as_blob()?;
                if documents::supported(data) {
                    files.add(Arc::from(data));
                    if files.skipped {
                        break;
                    }
                }
            }
        }
        let html: Option<String> = self
            .conn
            .query_row(
                "SELECT body FROM documents d JOIN bodies USING (account_id,folder_path,uid)
             WHERE d.id=?1 AND retained=4 AND octet_length(body)<=?2",
                params![id, MAX_BYTES],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(html) = html {
            files.inline(&html);
        }
        for data in files.items {
            let digest: [u8; 32] = Sha256::digest(&data).into();
            self.index_file(id, &digest, &data)?;
        }
        // A later installation of Tesseract can add scans to a native PDF.
        if documents::has_ocr() {
            self.conn
                .execute("UPDATE documents SET complete=1 WHERE id=?1", [id])?;
        }
        Ok(true)
    }

    fn index_file(&self, id: i64, digest: &[u8], data: &[u8]) -> Result<()> {
        let ocr = documents::has_ocr();
        let needed = self
            .conn
            .prepare_cached(
                "SELECT 1 FROM documents WHERE id = ?1 AND NOT EXISTS
             (SELECT 1 FROM document_parts WHERE document_id = ?1
              AND digest = ?2 AND (ocr OR NOT ?3))",
            )?
            .exists(params![id, digest, ocr])?;
        if !needed {
            return Ok(());
        }
        // Give a transient reader failure one retry. A corrupt file must
        // not cause an endless series of launches.
        if let Some((words, scanned)) =
            documents::extract(data).or_else(|| documents::extract(data))
        {
            self.save_document_text(id, digest, &words, scanned)?;
        }
        Ok(())
    }

    // Check the identity again after extraction. Deletion or opt-out wins
    // even when a new message has already taken the old UID.
    pub(super) fn save_document_text(
        &self,
        id: i64,
        digest: &[u8],
        text: &str,
        ocr: bool,
    ) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        if ocr {
            tx.execute(
                "DELETE FROM document_parts WHERE document_id = ?1 AND digest = ?2 AND NOT ocr",
                params![id, digest],
            )?;
        }
        let added = tx.execute(
            "INSERT OR IGNORE INTO document_parts(document_id, digest, ocr)
             SELECT id, ?2, ?3 FROM documents WHERE id = ?1",
            params![id, digest, ocr],
        )?;
        if added != 0 && !text.trim().is_empty() {
            tx.execute(
                "INSERT INTO document_text(rowid,text) VALUES (?1,?2)",
                params![
                    tx.last_insert_rowid(),
                    super::text_index::search_text(text).as_ref()
                ],
            )?;
        }
        tx.commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_results_survive_reloads_and_erasure_cancels_queued_files() {
        let c = Cache::in_memory().unwrap();
        c.conn
            .execute("INSERT INTO document_accounts VALUES(1)", [])
            .unwrap();
        c.save_body(1, "INBOX", 7, "hello");
        let id = c.document_job(1, "INBOX", 7).unwrap().unwrap();
        c.save_document_text(id, b"blank", "", true).unwrap();
        let enqueue = || {
            c.conn
                .execute(
                    "INSERT INTO document_queue VALUES(?1,?2,?3)",
                    params![id, b"blank", b"data"],
                )
                .unwrap();
        };
        enqueue();
        c.read_documents().unwrap();
        assert_eq!(c.pending_size().unwrap(), (0, 0));
        assert!(c
            .conn
            .prepare("SELECT 1 FROM document_parts WHERE digest=?1 AND ocr")
            .unwrap()
            .exists([b"blank"])
            .unwrap());
        assert!(!c
            .conn
            .prepare("SELECT 1 FROM document_text")
            .unwrap()
            .exists([])
            .unwrap());
        enqueue();
        c.delete_body(1, "INBOX", 7);
        assert_eq!(c.pending_size().unwrap(), (0, 0));
        assert!(!c
            .conn
            .prepare("SELECT 1 FROM document_parts")
            .unwrap()
            .exists([])
            .unwrap());
    }
}
