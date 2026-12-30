//! Inline image data is part of the rendered body, not the attachment list.
//! Store the bytes once per cache and put the exact Base64 back on read.

use std::borrow::Cow;
use std::sync::LazyLock;

use base64::prelude::*;
use regex::Regex;
use rusqlite::{params, Connection, OptionalExtension, Result};
use sha2::{Digest, Sha256};

pub(super) static SOURCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i-u)\bsrc\s*=\s*["']data:image/[-a-z0-9.+]+;base64,"#).unwrap()
});

pub(super) struct Packed<'a> {
    pub html: Cow<'a, str>,
    images: Vec<Image>,
}

struct Image {
    offset: usize,
    digest: [u8; 32],
    data: Vec<u8>,
}

pub(super) fn extract(body: &str) -> Packed<'_> {
    let mut html = String::new();
    let mut images = Vec::new();
    let mut copied = 0;
    for prefix in SOURCE.find_iter(body) {
        let rest = &body[prefix.end()..];
        let Some(len) = rest.find(['"', '\'']) else {
            continue;
        };
        // A small icon can cost more in keys and indexes than it saves.
        if len < 1024 {
            continue;
        }
        // The strict decoder rejects missing padding and nonzero trailing
        // bits. Leave anything we cannot reproduce verbatim in the HTML.
        let Ok(data) = BASE64_STANDARD.decode(&rest[..len]) else {
            continue;
        };
        html.push_str(&body[copied..prefix.end()]);
        images.push(Image {
            offset: html.len(),
            digest: Sha256::digest(&data).into(),
            data,
        });
        copied = prefix.end() + len;
    }
    let html = if images.is_empty() {
        Cow::Borrowed(body)
    } else {
        html.push_str(&body[copied..]);
        Cow::Owned(html)
    };
    Packed { html, images }
}

// The body write already holds the writer lock. Use the digest to narrow
// the lookup, then compare the bytes before sharing a row across messages.
fn image_id(conn: &Connection, image: &Image) -> Result<i64> {
    let values = params![image.digest, image.data];
    if let Some(id) = conn
        .query_row(
            "SELECT id FROM inline_images WHERE digest = ?1 AND data = ?2",
            values,
            |r| r.get(0),
        )
        .optional()?
    {
        return Ok(id);
    }
    conn.execute(
        "INSERT INTO inline_images (digest, data) VALUES (?1, ?2)",
        values,
    )?;
    Ok(conn.last_insert_rowid())
}

impl Packed<'_> {
    pub(super) fn save(&self, conn: &Connection, account: u32, path: &str, uid: u32) -> Result<()> {
        for image in &self.images {
            let id = image_id(conn, image)?;
            conn.execute(
                "INSERT INTO body_images (account_id, folder_path, uid, offset, image_id)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![account, path, uid, image.offset, id],
            )?;
        }
        Ok(())
    }
}

pub(super) fn restore(
    conn: &Connection,
    account: u32,
    path: &str,
    uid: u32,
    html: String,
) -> Result<String> {
    if !SOURCE.is_match(&html) {
        return Ok(html);
    }
    let mut stmt = conn.prepare_cached(
        "SELECT b.offset, i.data FROM body_images b JOIN inline_images i ON i.id = b.image_id
         WHERE b.account_id = ?1 AND b.folder_path = ?2 AND b.uid = ?3 ORDER BY b.offset",
    )?;
    let mut rows = stmt.query(params![account, path, uid])?;
    let mut body = String::new();
    let mut copied = 0;
    while let Some(row) = rows.next()? {
        let offset = row.get(0)?;
        body.push_str(
            html.get(copied..offset)
                .ok_or(rusqlite::Error::InvalidQuery)?,
        );
        BASE64_STANDARD.encode_string(row.get_ref(1)?.as_blob()?, &mut body);
        copied = offset;
    }
    body.push_str(&html[copied..]);
    Ok(body)
}

impl super::Cache {
    /// Convert older mail a body at a time, outside startup and without
    /// changing rowids (the search index) or fetching anything again.
    pub(crate) fn backfill_inline_images(&self) -> Result<()> {
        let mut next = self.conn.prepare(
            "SELECT rowid, account_id, folder_path, uid, body FROM bodies
             WHERE rowid <= (SELECT last FROM inline_backfill)
               AND retained = 4 AND octet_length(body) >= 1024 AND body LIKE '%;base64,%'
             ORDER BY rowid DESC LIMIT 1",
        )?;
        while let Some((row, account, path, uid, html)) = next
            .query_row([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, u32>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, u32>(3)?,
                    r.get::<_, String>(4)?,
                ))
            })
            .optional()?
        {
            let packed = extract(&html);
            let tx = self.conn.unchecked_transaction()?;
            // A cleanup, move or new download may have won during decoding.
            if !packed.images.is_empty()
                && tx.execute(
                    "UPDATE bodies SET body = ?1 WHERE rowid = ?2 AND account_id = ?3
                 AND folder_path = ?4 AND uid = ?5 AND body = ?6 AND retained = 4",
                    params![packed.html, row, account, path, uid, html],
                )? == 1
            {
                packed.save(&tx, account, &path, uid)?;
            }
            tx.execute("UPDATE inline_backfill SET last = ?1", [row - 1])?;
            tx.commit()?;
        }
        self.conn.execute("DELETE FROM inline_backfill", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::at_rest::{convert, Key, Protection};
    use crate::cache::test_util::{add_msg, TempDb};
    use crate::cache::Cache;

    fn sample() -> String {
        let a = BASE64_STANDARD.encode([1; 1024]);
        let b = BASE64_STANDARD.encode([2; 1025]);
        format!(
            r#"<p>東京 café</p><img src="data:image/png;base64,{a}"><img SRC='data:image/jpeg;base64,{b}'><img src="data:image/png;base64,{a}">"#
        )
    }

    fn images(c: &Cache) -> i64 {
        c.conn
            .query_row("SELECT count(*) FROM inline_images", [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn shared_images_outlive_the_first_message_and_its_account() {
        let db = TempDb::new("shared");
        let c = Cache::open_at(&db.0, Protection::Plain).unwrap();
        c.claim_accounts(&[(1, "a".into()), (2, "b".into())])
            .unwrap();
        let a = Cache::open_at(&db.0, Protection::Plain).unwrap();
        a.serve_only(1, "a").unwrap();
        let html = sample();
        let other = html.replace(
            &BASE64_STANDARD.encode([2; 1025]),
            &BASE64_STANDARD.encode([3; 1025]),
        );
        a.save_body(1, "INBOX", 1, &html);
        a.save_body(1, "INBOX", 2, &html);
        c.save_body(2, "INBOX", 1, &other);
        assert_eq!(images(&c), 3);
        c.delete_message(1, "INBOX", 1);
        c.relocate_message(1, "INBOX", 2, "Archive", 5);
        c.rename_folder_rows(1, "Archive", "Saved");
        assert_eq!(c.load_body(1, "Saved", 5).as_ref(), Some(&html));
        assert_eq!(c.load_body(2, "INBOX", 1).as_ref(), Some(&other));

        c.claim_accounts(&[(1, "b".into())]).unwrap();
        a.save_body(1, "INBOX", 1, &html);
        assert_eq!(images(&c), 2);
        assert_eq!(c.load_body(1, "Saved", 5), None);
        assert_eq!(c.load_body(1, "INBOX", 1).as_ref(), Some(&other));
        c.save_body(1, "INBOX", 1, "replacement");
        assert_eq!(images(&c), 0);
    }

    #[test]
    fn cleanup_keeps_shared_images_needed_by_local_mail() {
        let c = Cache::in_memory().unwrap();
        let html = sample();
        add_msg(&c, "INBOX", 1, "a", "old", 10);
        c.save_body(1, "INBOX", 1, &html);
        c.save_body(1, "INBOX", 2, &html);
        c.save_body(2, "Saved", 1, &html);
        assert_eq!(images(&c), 2);
        assert_eq!(
            c.downloaded_size().0,
            2049 + 3 * extract(&html).html.len() as u64
        );
        assert_eq!(c.remove_downloaded(Some(20), &[2]).unwrap(), 1);
        assert_eq!(c.load_body(1, "INBOX", 2).as_ref(), Some(&html));
        assert_eq!(c.remove_downloaded(None, &[2]).unwrap(), 1);
        assert_eq!(c.load_body(2, "Saved", 1).as_ref(), Some(&html));
        c.remove_downloaded(None, &[]).unwrap();
        assert_eq!(c.downloaded_size(), (0, 0));
    }

    #[test]
    fn equal_digests_alone_do_not_share_image_data() {
        let c = Cache::in_memory().unwrap();
        let html = sample();
        let mut packed = extract(&html);
        packed.images[1].digest = packed.images[0].digest;
        c.save_body(1, "INBOX", 1, &packed.html);
        packed.save(&c.conn, 1, "INBOX", 1).unwrap();
        assert_eq!(images(&c), 2);
        assert_eq!(c.load_body(1, "INBOX", 1).as_ref(), Some(&html));
    }

    #[test]
    fn upgrading_can_resume_and_keeps_the_original_body_and_index() {
        let db = TempDb::new("inline");
        let c = Cache::open_at(&db.0, Protection::Plain).unwrap();
        let html = sample();
        // Simulate two bodies stored by the previous version.
        c.conn.execute_batch("DROP TABLE inline_backfill").unwrap();
        for uid in [1, 2] {
            c.conn
                .execute(
                    "INSERT INTO bodies (account_id, folder_path, uid, body) VALUES (1, 'INBOX', ?1, ?2)",
                    params![uid, html],
                )
                .unwrap();
            c.index_body(c.conn.last_insert_rowid(), &html).unwrap();
        }
        drop(c);
        let c = Cache::open_at(&db.0, Protection::Plain).unwrap();
        c.conn
            .execute_batch(
                "CREATE TEMP TRIGGER stop BEFORE INSERT ON body_images
            WHEN new.uid = 1 BEGIN SELECT RAISE(ABORT,'stop'); END;",
            )
            .unwrap();
        assert!(c.backfill_inline_images().is_err());
        for uid in [1, 2] {
            assert_eq!(c.load_body(1, "INBOX", uid).as_ref(), Some(&html));
        }
        drop(c);
        let c = Cache::open_at(&db.0, Protection::Plain).unwrap();
        c.backfill_inline_images().unwrap();
        assert_eq!(
            c.downloaded_size().0,
            2049 + 2 * extract(&html).html.len() as u64
        );
        drop(c);
        let key = Protection::Encrypted(Key::generate().unwrap());
        convert(&db.0, &Protection::Plain, &key).unwrap();
        let c = Cache::open_at(&db.0, key).unwrap();
        assert_eq!(c.load_body(1, "INBOX", 1).as_ref(), Some(&html));
        assert_eq!(c.find_body_text("cafe", 10).len(), 2);
    }
}
