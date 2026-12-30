//! What is downloaded per message: rendered bodies, sender checks,
//! attachment bytes, and the space they take.

use rusqlite::params;

use crate::config::OfflineContent;
use crate::models::Attachment;

use super::inline_images;
use super::offline::filed_here;
use super::schema::DOWNLOADED_TABLES;
use super::Cache;

/// Only for the reader. Forwards and edits need the original. Replies may quote offline.
pub(crate) const REDUCED_BODY: &str = "<!--hylki-reduced-->";

impl Cache {
    /// What downloaded mail takes up (#394), in bytes: the message bodies
    /// and the attachment files. The index of every message, which the list
    /// and search read, is not counted: it stays whatever is removed.
    pub(crate) fn downloaded_size(&self) -> (u64, u64) {
        let sum = |sql: &str| -> u64 {
            self.conn
                .query_row(sql, [], |r| r.get::<_, i64>(0))
                .unwrap_or(0)
                .max(0) as u64
        };
        (
            sum("SELECT COALESCE(SUM(octet_length(body)), 0) FROM bodies")
                + sum("SELECT COALESCE(SUM(length(data)), 0) FROM inline_images"),
            sum("SELECT COALESCE(SUM(length(data)), 0) FROM attachments"),
        )
    }

    /// Remove downloaded mail (#394): the bodies and attachment files of
    /// messages older than `before` (a Unix time), or of every message with
    /// `None`. Opening one fetches it again. What the `pop3` accounts hold
    /// outside their inbox stays, as it may be on no server. The message
    /// index stays, so the list and search are as they were. Returns how
    /// many bodies went.
    pub(crate) fn remove_downloaded(
        &self,
        before: Option<i64>,
        pop3: &[u32],
    ) -> rusqlite::Result<usize> {
        let tx = self.conn.unchecked_transaction()?;
        let mut removed = 0;
        for table in DOWNLOADED_TABLES {
            let n = match before {
                // Without a WHERE SQLite empties the table at once.
                None if pop3.is_empty() => tx.execute(&format!("DELETE FROM {table}"), [])?,
                None => tx.execute(
                    &format!("DELETE FROM {table} WHERE NOT {}", filed_here(table, pop3)),
                    [],
                )?,
                Some(ts) => tx.execute(
                    &format!(
                        "DELETE FROM {table} WHERE EXISTS (SELECT 1 FROM messages m \
                         WHERE m.account_id = {table}.account_id AND m.folder_path = {table}.folder_path \
                         AND m.uid = {table}.uid AND m.ts < ?1) AND NOT {}",
                        filed_here(table, pop3)
                    ),
                    [ts],
                )?,
            };
            if table == "bodies" {
                removed = n;
            }
        }
        tx.commit()?;
        Ok(removed)
    }

    /// How big the cache is on disk, with its write-ahead log, in bytes.
    pub(crate) fn file_size() -> u64 {
        let Some(dir) = crate::config::data_base().map(|d| d.join("hylki")) else {
            return 0;
        };
        ["cache.db", "cache.db-wal"]
            .iter()
            .filter_map(|f| std::fs::metadata(dir.join(f)).ok())
            .map(|m| m.len())
            .sum()
    }

    /// Give the space freed by `remove_downloaded` back to the disk. Fails
    /// harmlessly while a worker is writing; the space is then reused.
    pub(crate) fn compact(&self) -> rusqlite::Result<()> {
        // Merge FTS tombstones before reclaiming pages. A VACUUM alone
        // copies deleted words that are still in the index segments.
        self.conn
            .execute("INSERT INTO body_text(body_text) VALUES ('optimize')", [])?;
        self.conn.execute(
            "INSERT INTO document_text(document_text) VALUES ('optimize')",
            [],
        )?;
        // In WAL mode the smaller database stays in the log until a checkpoint.
        self.conn.execute_batch("VACUUM")?;
        // A reader holding the old snapshot reports busy in the first column.
        self.conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| {
                if row.get::<_, bool>(0)? {
                    return Err(rusqlite::Error::SqliteFailure(
                        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
                        None,
                    ));
                }
                Ok(())
            })
    }

    pub(crate) fn load_body(&self, account_id: u32, folder_path: &str, uid: u32) -> Option<String> {
        self.reader_body(account_id, folder_path, uid)
            .map(|(body, _)| body)
    }

    /// Return a readable fallback immediately. The worker can still fetch a
    /// richer copy if the account's storage level has since gone up.
    pub(crate) fn reader_body(
        &self,
        account_id: u32,
        path: &str,
        uid: u32,
    ) -> Option<(String, bool)> {
        let (folder_path, uid, _) = self.best_body(account_id, path, uid)?;
        self.conn
            .query_row(
                "SELECT body, retained FROM bodies WHERE retained >= 2 AND account_id = ?1 AND folder_path = ?2 AND uid = ?3",
                params![account_id, folder_path, uid],
                // Read the images while the same SQLite snapshot is still open.
                |row| {
                    let body: String = row.get(0)?;
                    let level = row.get::<_, u32>(1)?;
                    if level == OfflineContent::Images as u32 {
                        let body = inline_images::restore(&self.conn, account_id, &folder_path, uid, body)?;
                        return Ok((body, true));
                    }
                    let html = if level == OfflineContent::Plain as u32 {
                        crate::worker::plain_document(&body)
                    } else {
                        body
                    };
                    let current = level >= self.storage(account_id, path)?.0 as u32;
                    Ok((format!("{REDUCED_BODY}{html}"), current))
                },
            )
            .ok()
    }

    /// Every other copy of this message in the account, as `(folder_path, uid)`.
    ///
    /// Gmail exposes labels as IMAP folders, so one message is stored several
    /// times over — INBOX, All Mail, Important — under a different UID in each.
    /// Everything keyed by (folder, uid) is therefore per-*copy*: a body read
    /// while the user was in All Mail is invisible to the INBOX copy, and its
    /// attachments would be downloaded a second time. They are the same mail, so
    /// a miss on one copy is answered from another instead of from the network.
    /// On a real cache 176 messages have a body under only some of their labels,
    /// and 31 have their attachments downloaded under only some.
    ///
    /// Copies must agree on sender and timestamp as well as Message-ID. The id is
    /// supposed to be unique, but it is written by whoever sent the mail, and
    /// spam and some list software reuse one across genuinely different messages
    /// — where serving one message's body for another would be worse than the
    /// cache miss this avoids. Gmail's own copies agree on all three (verified
    /// across a real 8300-message cache: no Message-ID there covers two
    /// different senders, subjects or timestamps), so the fallback still fires
    /// where it was meant to. Subject is deliberately not compared: a re-decoded
    /// encoded-word can rewrite it under one label and not another.
    pub(super) fn sibling_copies(
        &self,
        account_id: u32,
        folder_path: &str,
        uid: u32,
    ) -> Vec<(String, u32)> {
        let run = || -> rusqlite::Result<Vec<(String, u32)>> {
            let mut stmt = self.conn.prepare(
                "SELECT m.folder_path, m.uid FROM messages m \
                 JOIN messages orig ON orig.account_id = ?1 \
                                   AND orig.folder_path = ?2 AND orig.uid = ?3 \
                 WHERE m.account_id = ?1 AND m.message_id != '' \
                   AND m.message_id = orig.message_id \
                   AND m.from_addr = orig.from_addr \
                   AND m.ts = orig.ts \
                   AND NOT (m.folder_path = ?2 AND m.uid = ?3)",
            )?;
            let rows = stmt.query_map(params![account_id, folder_path, uid], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?;
            rows.collect()
        };
        run().unwrap_or_else(|e| {
            tracing::warn!("cache sibling_copies failed: {e}");
            Vec::new()
        })
    }

    /// Forget a message's rendered body, so the next open renders it
    /// afresh from the server's copy.
    pub(crate) fn delete_body(&self, account_id: u32, folder_path: &str, uid: u32) {
        let _ = self.conn.execute(
            "DELETE FROM bodies WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
            params![account_id, folder_path, uid],
        );
    }

    /// Drop the cached bodies Always display in plain text (#747) would now render
    /// otherwise, so the next open renders them afresh: switched on, the
    /// formatted ones, as which of them came with a text version was not
    /// recorded; switched off, the plain-text versions alone. Plain mail
    /// stays either way. How many went.
    pub(crate) fn drop_bodies_for_prefer_plain(&self, prefer_plain: bool) -> usize {
        let sql = if prefer_plain {
            "DELETE FROM bodies \
             WHERE retained >= 3 AND instr(body, 'class=\"hylki-plain\"') = 0 \
               AND instr(body, 'sans-serif;white-space:pre-wrap') = 0"
        } else {
            "DELETE FROM bodies WHERE instr(body, ?1) > 0"
        };
        let done = if prefer_plain {
            self.conn.execute(sql, [])
        } else {
            self.conn.execute(sql, [crate::worker::PLAIN_VERSION_MARK])
        };
        done.unwrap_or_else(|e| {
            tracing::warn!("cache: could not drop bodies for Always display in plain text: {e}");
            0
        })
    }

    #[cfg(test)]
    pub(crate) fn save_body(&self, account_id: u32, folder_path: &str, uid: u32, body: &str) {
        self.save_download(account_id, folder_path, uid, body, &[]);
    }

    /// Store a message's rendered body, and its words for search (#509).
    pub(crate) fn save_download(
        &self,
        account_id: u32,
        folder_path: &str,
        uid: u32,
        body: &str,
        items: &[Attachment],
    ) {
        let run = || -> rusqlite::Result<()> {
            let content = self.storage(account_id, folder_path)?.0;
            if content == OfflineContent::List {
                return Ok(());
            }
            // Keep conversion and hashing outside the writer lock. A change
            // while we decoded this message must not restore discarded data.
            let retained = content.retain(body);
            let packed =
                (content == OfflineContent::Images).then(|| inline_images::extract(&retained));
            let html = packed
                .as_ref()
                .map_or(retained.as_ref(), |p| p.html.as_ref());
            let tx = rusqlite::Transaction::new_unchecked(
                &self.conn,
                rusqlite::TransactionBehavior::Immediate,
            )?;
            if self.storage(account_id, folder_path)?.0 != content {
                return Ok(());
            }
            // REPLACE would cascade through the file index, including files
            // whose local copies have already been removed.
            let rowid = tx.query_row(
                "INSERT INTO bodies (account_id, folder_path, uid, body, retained)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(account_id, folder_path, uid) DO UPDATE SET
                     body=excluded.body, retained=excluded.retained
                 RETURNING rowid",
                params![account_id, folder_path, uid, html, content as u32],
                |r| r.get(0),
            )?;
            tx.execute("DELETE FROM body_text WHERE rowid = ?1", [rowid])?;
            self.index_body(rowid, body)?;
            tx.execute(
                "DELETE FROM body_images WHERE account_id=?1 AND folder_path=?2 AND uid=?3",
                params![account_id, folder_path, uid],
            )?;
            if let Some(images) = packed {
                images.save(&tx, account_id, folder_path, uid)?;
            }
            let job = if !items.is_empty() || super::inline_images::SOURCE.is_match(body) {
                self.document_job(account_id, folder_path, uid)?
            } else {
                None
            };
            tx.commit()?;
            if let Some(id) = job {
                self.queue_documents(id, body, items)?;
            }
            Ok(())
        };
        if let Err(e) = run() {
            tracing::warn!("cache save_download failed: {e}");
        }
    }

    /// The cached sender-authentication verdict for a message, if one was stored
    /// when its body was fetched.
    pub(crate) fn load_sender_check(
        &self,
        account_id: u32,
        folder_path: &str,
        uid: u32,
    ) -> Option<crate::models::SenderCheck> {
        self.sender_check_of(account_id, folder_path, uid)
            .or_else(|| {
                self.sibling_copies(account_id, folder_path, uid)
                    .into_iter()
                    .find_map(|(p, u)| self.sender_check_of(account_id, &p, u))
            })
    }

    fn sender_check_of(
        &self,
        account_id: u32,
        folder_path: &str,
        uid: u32,
    ) -> Option<crate::models::SenderCheck> {
        let (mut check, smime) = self
            .conn
            .query_row(
                "SELECT trust, summary, findings, pgp, unsubscribe, invite, label, receipt, authority, from_domain, smime FROM sender_checks \
                 WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
                params![account_id, folder_path, uid],
                |row| {
                    let check = crate::models::SenderCheck {
                        trust: crate::models::SenderTrust::from_tag(&row.get::<_, String>(0)?),
                        summary: row.get(1)?,
                        findings: row
                            .get::<_, String>(2)?
                            .lines()
                            .filter(|l| !l.is_empty())
                            .map(str::to_string)
                            .collect(),
                        // The stored verdict is a marker only (see the
                        // cleanup in `open`): a served verdict must be fresh.
                        pgp: None,
                        unsubscribe: serde_json::from_str(&row.get::<_, String>(4)?).ok(),
                        invite: serde_json::from_str(&row.get::<_, String>(5)?).ok(),
                        label: serde_json::from_str(&row.get::<_, String>(6)?).ok(),
                        receipt: serde_json::from_str(&row.get::<_, String>(7)?).ok(),
                        read: None,
                        authority: row.get(8)?,
                        from_domain: row.get(9)?,
                    };
                    Ok((check, row.get::<_, String>(10)?))
                },
            )
            .ok()?;
        // An S/MIME one is made of what was stored and how the certificate
        // stands now (#847), which gpgsm says.
        if let Ok(signed) = serde_json::from_str(&smime) {
            let gpgsm = crate::mail::smime::Gpgsm::system();
            check.pgp = Some(crate::mail::smime::judge(&signed, &gpgsm));
        }
        Some(check)
    }

    pub(crate) fn save_sender_check(
        &self,
        account_id: u32,
        folder_path: &str,
        uid: u32,
        check: &crate::models::SenderCheck,
    ) {
        // A message only signed with S/MIME: the one kind whose body is
        // cached, and so the one whose verdict is served from here.
        let signed = check
            .pgp
            .as_ref()
            .filter(|p| !p.encrypted)
            .and_then(|p| p.smime.as_ref()?.signed.as_ref());
        if let Err(e) = self.conn.execute(
            "INSERT OR REPLACE INTO sender_checks \
             (account_id, folder_path, uid, trust, summary, findings, pgp, unsubscribe, invite, label, receipt, authority, from_domain, smime) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                account_id,
                folder_path,
                uid,
                check.trust.as_tag(),
                check.summary,
                check.findings.join("\n"),
                check
                    .pgp
                    .as_ref()
                    .filter(|_| signed.is_none())
                    .and_then(|p| serde_json::to_string(p).ok())
                    .unwrap_or_default(),
                check
                    .unsubscribe
                    .as_ref()
                    .and_then(|u| serde_json::to_string(u).ok())
                    .unwrap_or_default(),
                check
                    .invite
                    .as_ref()
                    .and_then(|i| serde_json::to_string(i).ok())
                    .unwrap_or_default(),
                check
                    .label
                    .as_ref()
                    .and_then(|l| serde_json::to_string(l).ok())
                    .unwrap_or_default(),
                check
                    .receipt
                    .as_ref()
                    .and_then(|r| serde_json::to_string(r).ok())
                    .unwrap_or_default(),
                check.authority,
                check.from_domain,
                signed
                    .and_then(|s| serde_json::to_string(s).ok())
                    .unwrap_or_default(),
            ],
        ) {
            tracing::warn!("cache save_sender_check failed: {e}");
        }
    }

    pub(crate) fn load_attachments(
        &self,
        account_id: u32,
        folder_path: &str,
        uid: u32,
    ) -> Vec<Attachment> {
        let own = self.attachments_of(account_id, folder_path, uid);
        if !own.is_empty() {
            return own;
        }
        // Downloaded under another of this message's labels: same mail, same
        // attachments, no reason to fetch them again.
        self.sibling_copies(account_id, folder_path, uid)
            .into_iter()
            .map(|(p, u)| self.attachments_of(account_id, &p, u))
            .find(|items| !items.is_empty())
            .unwrap_or_default()
    }

    fn attachments_of(&self, account_id: u32, folder_path: &str, uid: u32) -> Vec<Attachment> {
        let run = || -> rusqlite::Result<Vec<Attachment>> {
            let mut stmt = self.conn.prepare(
                "SELECT name, data FROM attachments
                 WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3 ORDER BY idx",
            )?;
            let rows = stmt.query_map(params![account_id, folder_path, uid], |row| {
                Ok(Attachment {
                    name: row.get(0)?,
                    data: row.get::<_, Vec<u8>>(1)?.into(),
                })
            })?;
            rows.collect()
        };
        run().unwrap_or_else(|e| {
            tracing::warn!("cache load_attachments failed: {e}");
            Vec::new()
        })
    }

    /// Files fetched separately, after the message body was opened.
    pub(crate) fn save_fetched_attachments(
        &self,
        account_id: u32,
        path: &str,
        uid: u32,
        items: &[Attachment],
    ) {
        self.save_attachments(account_id, path, uid, items);
        if !items.is_empty() {
            let result = self.document_job(account_id, path, uid).and_then(|job| {
                if let Some(id) = job {
                    self.queue_documents(id, "", items)?;
                }
                Ok(())
            });
            if let Err(e) = result {
                tracing::warn!("cache: could not index fetched attachments: {e}");
            }
        }
    }

    pub(crate) fn save_attachments(
        &self,
        account_id: u32,
        folder_path: &str,
        uid: u32,
        items: &[Attachment],
    ) {
        self.replace_attachments(account_id, folder_path, uid, Some(items));
    }

    pub(crate) fn forget_attachments(&self, account_id: u32, folder_path: &str, uid: u32) {
        self.replace_attachments(account_id, folder_path, uid, None);
    }

    /// An empty result is a completed check. A failed download or write is not.
    fn replace_attachments(
        &self,
        account_id: u32,
        folder_path: &str,
        uid: u32,
        items: Option<&[Attachment]>,
    ) {
        let run = || -> rusqlite::Result<()> {
            let tx = self.conn.unchecked_transaction()?;
            tx.execute(
                "DELETE FROM attachments WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
                params![account_id, folder_path, uid],
            )?;
            let keep = self.storage(account_id, folder_path)?.1;
            let Some(items) = items.filter(|_| keep) else {
                tx.execute(
                    "DELETE FROM attachments_checked WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
                    params![account_id, folder_path, uid],
                )?;
                return tx.commit();
            };
            for (i, a) in items.iter().enumerate() {
                tx.execute(
                    "INSERT INTO attachments (account_id, folder_path, uid, idx, name, data)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![account_id, folder_path, uid, i as i64, a.name, a.data],
                )?;
            }
            tx.execute(
                "INSERT OR IGNORE INTO attachments_checked (account_id, folder_path, uid) VALUES (?1, ?2, ?3)",
                params![account_id, folder_path, uid],
            )?;
            tx.commit()
        };
        if let Err(e) = run() {
            tracing::warn!("cache save_attachments failed: {e}");
        }
    }

    /// Whether a message's attachments have already been fetched/checked.
    ///
    /// Gmail shows one message under every label it carries, so the same mail
    /// arrives as INBOX + a label + All Mail. [`load_attachments`] already reads
    /// across those copies; without the same reach here the prefetch treats each
    /// label as unfetched and downloads the message once per label, storing a
    /// full second and third copy of blobs it can already answer from.
    ///
    /// [`load_attachments`]: Self::load_attachments
    pub(crate) fn attachments_checked(&self, account_id: u32, folder_path: &str, uid: u32) -> bool {
        if self.checked_of(account_id, folder_path, uid) {
            return true;
        }
        self.sibling_copies(account_id, folder_path, uid)
            .into_iter()
            .any(|(p, u)| self.checked_of(account_id, &p, u))
    }

    fn checked_of(&self, account_id: u32, folder_path: &str, uid: u32) -> bool {
        self.conn
            .query_row(
                "SELECT 1 FROM attachments_checked WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
                params![account_id, folder_path, uid],
                |_| Ok(()),
            )
            .is_ok()
    }
}

#[cfg(test)]
mod tests {
    use crate::cache::Cache;

    /// Always display in plain text (#747): on drops the formatted bodies, off only the
    /// plain-text versions of formatted mail; plain mail stays both ways.
    #[test]
    fn prefer_plain_drops_only_what_renders_otherwise() {
        let both = concat!(
            "Content-Type: multipart/alternative; boundary=b\r\n\r\n",
            "--b\r\nContent-Type: text/plain\r\n\r\nPlain words\r\n",
            "--b\r\nContent-Type: text/html\r\n\r\n<p>Bold words</p>\r\n",
            "--b--\r\n",
        );
        let version = crate::worker::extract_plain(both.as_bytes()).unwrap();
        let fill = |c: &Cache| {
            c.save_body(1, "INBOX", 1, &crate::worker::wrap_plain("plain mail"));
            c.save_body(1, "INBOX", 2, "<html><body><p>formatted</p></body></html>");
            c.save_body(1, "INBOX", 3, &version);
            c.save_body(
                1,
                "INBOX",
                4,
                &crate::worker::extract_body(b"Content-Type: text/plain\r\n\r\nparts\r\n"),
            );
        };
        let kept = |c: &Cache| {
            (1..=4)
                .map(|uid| c.load_body(1, "INBOX", uid).is_some())
                .collect::<Vec<_>>()
        };

        let c = Cache::in_memory().unwrap();
        fill(&c);
        assert_eq!(c.drop_bodies_for_prefer_plain(true), 1);
        assert_eq!(kept(&c), [true, false, true, true]);

        let c = Cache::in_memory().unwrap();
        fill(&c);
        assert_eq!(c.drop_bodies_for_prefer_plain(false), 1);
        assert_eq!(kept(&c), [true, true, false, true]);
    }
}
