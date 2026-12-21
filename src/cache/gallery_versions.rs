//! The versions of one file in a conversation (#841): the same document
//! sent back and forth, changed each time. The gallery can show such a file
//! once, as its newest version, and list the others in the order they were
//! sent.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;
use rusqlite::types::{Value, ValueRef};

use crate::models::GalleryItem;

use super::gallery::{gallery_item, order_by, GalleryQuery, ITEM_COLUMNS, ITEM_JOINS};
use super::Cache;

/// What every version of one file has in common: the conversation, by the
/// Message-ID it began with, and the name less whatever marks the version.
/// `None` for a file that is never a version of another.
pub(super) fn version_key(references: &str, message_id: &str, name: &str) -> Option<String> {
    let root = references
        .split_whitespace()
        .next()
        .or_else(|| message_id.split_whitespace().next())?;
    let name = name.trim().to_lowercase();
    let (stem, ext) = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (stem, ext),
        _ => (name.as_str(), ""),
    };
    // A signature belongs to its own message.
    if matches!(ext, "p7s" | "p7m" | "asc" | "sig") {
        return None;
    }
    let stem = plain_stem(stem);
    if GENERIC.is_match(&stem) {
        return None;
    }
    Some(format!("{root}\u{1f}{stem}\u{1f}{ext}"))
}

/// Names a mail app or a camera makes up, which two unrelated files share:
/// "image001.png" is as a rule the logo in somebody's signature.
static GENERIC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(image|img|photo|picture|screenshot|unnamed|noname|untitled|attachment|file|scan|outlook)?[\s\d]*$")
        .expect("a valid pattern")
});

/// One mark of a version at the end of a name: "(2)", "v3", "rev 2",
/// "final", "2026-03-14". A bare number is none: "invoice 1" and
/// "invoice 2" are two invoices.
static MARK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x)
        (?: \s* \(\d{1,3}\)
          | \s+ (?: v | ver | version | rev | revision | draft ) \s? \d{1,3} (?: \s \d{1,3} )*
          | \s+ (?: draft | final | copy | edited | edits | revised | updated | changes )
          | \s+ (?: 19 | 20 )\d\d \s? [01]\d \s? [0-3]\d
        ) $",
    )
    .expect("a valid pattern")
});

/// A lower-case name without its extension, less every version mark at its
/// end, with one space for each separator.
fn plain_stem(stem: &str) -> String {
    let spaced: String = stem
        .chars()
        .map(|c| if matches!(c, '_' | '-' | '.') { ' ' } else { c })
        .collect();
    let mut stem = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    while let Some(m) = MARK.find(&stem) {
        // The name is nothing but the mark: "(1).pdf".
        if m.start() == 0 {
            break;
        }
        stem.truncate(m.start());
    }
    stem
}

/// One attachment in scope: what telling the versions apart takes, and no
/// more, since every attachment there is gets read for it.
struct Sent {
    rowid: i64,
    folder: String,
    uid: u32,
    ts: i64,
    size: i64,
    message_id: String,
    /// The search keeps it.
    hit: bool,
    /// [`version_key`], led by the account.
    key: Option<String>,
}

/// The versions among `file`, the attachments of one key as places in
/// `rows`, oldest first; `None` where they are different files, since one
/// message holds two of them. The copies a message has in several folders
/// are one version, and a file passed on unchanged is not another.
fn versions(rows: &[Sent], mut file: Vec<usize>) -> Option<Vec<usize>> {
    if file.len() > 1 {
        let mut messages = HashSet::new();
        if !file.iter().all(|&i| messages.insert((&rows[i].folder, rows[i].uid))) {
            return None;
        }
        file.sort_unstable_by_key(|&i| (rows[i].ts, rows[i].uid, rows[i].rowid));
        let mut sent = HashSet::new();
        file.retain(|&i| rows[i].message_id.is_empty() || sent.insert(&rows[i].message_id));
        file.dedup_by_key(|i| match rows[*i].size {
            // Not known, so not known to be the same.
            0 => (0, *i),
            size => (size, 0),
        });
    }
    Some(file)
}

/// The places in `rows` of each file's attachments.
fn by_key(rows: &[Sent]) -> HashMap<&str, Vec<usize>> {
    let mut files: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, row) in rows.iter().enumerate() {
        if let Some(key) = &row.key {
            files.entry(key).or_default().push(i);
        }
    }
    files
}

impl Cache {
    /// A page with each file once, as its newest version, and how many
    /// files there are in all. A file is found by any of its versions.
    pub(super) fn gallery_grouped(&self, q: &GalleryQuery) -> (Vec<GalleryItem>, u32) {
        self.grouped(q).unwrap_or_else(|e| {
            tracing::warn!("cache gallery_grouped failed: {e}");
            Default::default()
        })
    }

    fn grouped(&self, q: &GalleryQuery) -> rusqlite::Result<(Vec<GalleryItem>, u32)> {
        let c = q.conditions(1);
        let hit = match c.narrow.as_slice() {
            [] => "1".to_string(),
            n => n.join(" AND "),
        };
        let rows = self.sent(&hit, &c.scope, &order_by(q.sort), c.params)?;
        // How many versions each row stands for; none for one left out.
        let mut stands_for: Vec<u32> = rows.iter().map(|r| r.hit.into()).collect();
        for file in by_key(&rows).into_values() {
            if file.len() < 2 {
                continue;
            }
            let hit = file.iter().any(|&i| rows[i].hit);
            let Some(versions) = versions(&rows, file.clone()) else {
                continue;
            };
            file.iter().for_each(|&i| stands_for[i] = 0);
            if let Some(&newest) = versions.last().filter(|_| hit) {
                stands_for[newest] = versions.len() as u32;
            }
        }
        let shown = || rows.iter().zip(&stands_for).filter(|(_, n)| **n > 0);
        let total = shown().count() as u32;
        let page: Vec<_> = shown()
            .skip(q.offset as usize)
            .take(q.limit as usize)
            .collect();
        let mut items = self.items(q, page.iter().map(|(row, _)| row.rowid))?;
        for (item, (row, &n)) in items.iter_mut().zip(page) {
            item.versions = n;
            if n > 1 {
                item.version_key = row.key.clone().unwrap_or_default();
            }
        }
        Ok((items, total))
    }

    /// Every version of the file `key` names (a [`GalleryItem::version_key`]
    /// of the same query), oldest first. The search has no say in it.
    pub(crate) fn gallery_versions(&self, q: &GalleryQuery, key: &str) -> Vec<GalleryItem> {
        let run = || {
            let mut c = q.conditions(1);
            c.params.truncate(c.params.len() - c.narrow_values);
            // Only its own conversation has to be read.
            let mut parts = key.split('\u{1f}');
            for (column, part) in [
                ("am.account_id = CAST(?{} AS INTEGER)", parts.next()),
                ("instr(COALESCE(m.references_, '') || ' ' || m.message_id, ?{}) > 0", parts.next()),
            ] {
                c.params.push(Value::Text(part.unwrap_or_default().to_string()));
                c.scope.push(column.replace("{}", &c.params.len().to_string()));
            }
            let mut rows = self.sent("1", &c.scope, "am.rowid", c.params)?;
            rows.retain(|r| r.key.as_deref() == Some(key));
            let versions = versions(&rows, (0..rows.len()).collect()).unwrap_or_default();
            self.items(q, versions.into_iter().map(|i| rows[i].rowid))
        };
        run().unwrap_or_else(|e: rusqlite::Error| {
            tracing::warn!("cache gallery_versions failed: {e}");
            Vec::new()
        })
    }

    /// The attachments in scope, in the order asked for.
    fn sent(
        &self,
        hit: &str,
        scope: &[String],
        order: &str,
        params: Vec<Value>,
    ) -> rusqlite::Result<Vec<Sent>> {
        let scope = match scope {
            [] => String::new(),
            s => format!("WHERE {}", s.join(" AND ")),
        };
        let sql = format!(
            "SELECT am.rowid, am.account_id, am.folder_path, am.uid, COALESCE(m.ts, 0), am.size, \
                    m.message_id, m.references_, am.name, {hit} \
             FROM attachment_meta am \
             LEFT JOIN messages m \
               ON m.account_id = am.account_id AND m.folder_path = am.folder_path AND m.uid = am.uid \
             {scope} ORDER BY {order}"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(params), |row| {
            // NULL, where the message itself is not cached, reads as empty.
            let text = |i| match row.get_ref(i) {
                Ok(v @ ValueRef::Text(_)) => v.as_str().unwrap_or(""),
                _ => "",
            };
            let account: u32 = row.get(1)?;
            Ok(Sent {
                rowid: row.get(0)?,
                folder: row.get(2)?,
                uid: row.get(3)?,
                ts: row.get(4)?,
                size: row.get(5)?,
                message_id: text(6).to_string(),
                hit: row.get(9)?,
                key: version_key(text(7), text(6), text(8))
                    .map(|key| format!("{account}\u{1f}{key}")),
            })
        })?;
        rows.collect()
    }

    /// The gallery's items of these rows, in their order.
    fn items(
        &self,
        q: &GalleryQuery,
        rowids: impl Iterator<Item = i64>,
    ) -> rusqlite::Result<Vec<GalleryItem>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {ITEM_COLUMNS} FROM attachment_meta am {ITEM_JOINS} WHERE am.rowid = ?2"
        ))?;
        rowids
            .map(|rowid| stmt.query_row([q.data_cap, rowid], gallery_item))
            .collect()
    }
}
