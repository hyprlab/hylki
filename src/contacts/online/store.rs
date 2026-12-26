//! The copy kept here of one address book on a server: an SQLite file the
//! readers of the other books read the same way, holding the changes the
//! server does not have yet beside the cards it gave.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

use super::cards;

pub(in crate::contacts) const FILE: &str = "book.db";

/// `card` and `card_email` are what [`crate::contacts::read`] reads. The
/// changes not sent yet are the cards whose `state` is not [`State::Clean`],
/// and the deleted ones in `gone`.
const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS card (
    id     INTEGER PRIMARY KEY,
    uid    TEXT NOT NULL,
    vcard  TEXT NOT NULL,
    href   TEXT UNIQUE,
    etag   TEXT NOT NULL DEFAULT '',
    server TEXT,
    state  INTEGER NOT NULL DEFAULT 0,
    photo  INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS card_uid ON card(uid);
CREATE TABLE IF NOT EXISTS card_email (uid TEXT NOT NULL, value TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS card_email_uid ON card_email(uid);
CREATE TABLE IF NOT EXISTS gone (
    href  TEXT PRIMARY KEY,
    etag  TEXT NOT NULL,
    uid   TEXT NOT NULL,
    vcard TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS mark (name TEXT PRIMARY KEY, value TEXT NOT NULL);
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum State {
    /// As the server has it.
    Clean = 0,
    /// Made here, not on the server yet.
    New = 1,
    /// Changed here since the server gave it.
    Changed = 2,
}

/// A card as the server has it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Fetched {
    pub(super) href: String,
    pub(super) etag: String,
    pub(super) text: String,
}

/// A card as it is kept.
#[derive(Debug, Clone)]
pub(super) struct Kept {
    pub(super) id: i64,
    pub(super) uid: String,
    /// The card shown, with its photo in it.
    pub(super) vcard: String,
    pub(super) href: Option<String>,
    pub(super) etag: String,
    /// The card as the server gave it; the same as `vcard` when that is
    /// no different.
    pub(super) server: String,
    pub(super) state: State,
}

/// A card deleted here that the server still has.
#[derive(Debug, Clone)]
pub(super) struct Deleted {
    pub(super) href: String,
    pub(super) etag: String,
    pub(super) uid: String,
    pub(super) vcard: String,
}

pub(super) struct Store {
    conn: Connection,
}

const COLUMNS: &str = "id, uid, vcard, href, etag, COALESCE(server, vcard), state";

fn kept(row: &rusqlite::Row) -> rusqlite::Result<Kept> {
    Ok(Kept {
        id: row.get(0)?,
        uid: row.get(1)?,
        vcard: row.get(2)?,
        href: row.get(3)?,
        etag: row.get(4)?,
        server: row.get(5)?,
        state: match row.get::<_, i64>(6)? {
            1 => State::New,
            2 => State::Changed,
            _ => State::Clean,
        },
    })
}

type Res<T> = Result<T, String>;

fn sql(e: rusqlite::Error) -> String {
    e.to_string()
}

/// A UID for a card whose server gave it none: the same each time it is
/// read.
fn uid_for(href: &str) -> String {
    use sha2::{Digest, Sha256};
    let hash = Sha256::digest(href.as_bytes());
    let hex: String = hash.iter().take(16).map(|b| format!("{b:02x}")).collect();
    format!("hylki-{hex}")
}

impl Store {
    /// Open the book in `dir`, made when it is not there, for the owner
    /// alone.
    pub(super) fn open(dir: &Path) -> Res<Store> {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?;
        let path: PathBuf = dir.join(FILE);
        let _ = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(&path);
        let conn = Connection::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        conn.busy_timeout(Duration::from_secs(10)).map_err(sql)?;
        conn.execute_batch(SCHEMA).map_err(sql)?;
        Ok(Store { conn })
    }

    pub(super) fn mark(&self, name: &str) -> Res<Option<String>> {
        self.conn
            .query_row("SELECT value FROM mark WHERE name = ?1", [name], |r| {
                r.get(0)
            })
            .optional()
            .map_err(sql)
    }

    /// Set a mark, or with an empty value take it away.
    pub(super) fn set_mark(&self, name: &str, value: &str) -> Res<()> {
        if value.is_empty() {
            self.conn
                .execute("DELETE FROM mark WHERE name = ?1", [name])
        } else {
            self.conn.execute(
                "INSERT INTO mark(name, value) VALUES(?1, ?2)
                 ON CONFLICT(name) DO UPDATE SET value = excluded.value",
                [name, value],
            )
        }
        .map(|_| ())
        .map_err(sql)
    }

    fn one(&self, wher: &str, value: &dyn rusqlite::ToSql) -> Res<Option<Kept>> {
        self.conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM card WHERE {wher} = ?1 ORDER BY id LIMIT 1"),
                [value],
                kept,
            )
            .optional()
            .map_err(sql)
    }

    pub(super) fn by_uid(&self, uid: &str) -> Res<Option<Kept>> {
        self.one("uid", &uid)
    }

    pub(super) fn by_href(&self, href: &str) -> Res<Option<Kept>> {
        self.one("href", &href)
    }

    pub(super) fn by_id(&self, id: i64) -> Res<Option<Kept>> {
        self.one("id", &id)
    }

    fn many(&self, wher: &str) -> Res<Vec<Kept>> {
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT {COLUMNS} FROM card {wher} ORDER BY id"))
            .map_err(sql)?;
        let rows = stmt.query_map([], kept).map_err(sql)?;
        rows.collect::<Result<_, _>>().map_err(sql)
    }

    /// Every card, the changed and new ones too.
    pub(super) fn all(&self) -> Res<Vec<Kept>> {
        self.many("")
    }

    /// The cards the server does not have as they are here.
    pub(super) fn unsent(&self) -> Res<Vec<Kept>> {
        self.many("WHERE state != 0")
    }

    pub(super) fn deleted(&self) -> Res<Vec<Deleted>> {
        let mut stmt = self
            .conn
            .prepare("SELECT href, etag, uid, vcard FROM gone")
            .map_err(sql)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Deleted {
                    href: r.get(0)?,
                    etag: r.get(1)?,
                    uid: r.get(2)?,
                    vcard: r.get(3)?,
                })
            })
            .map_err(sql)?;
        rows.collect::<Result<_, _>>().map_err(sql)
    }

    /// The ETag of every card the server gave, by its address there.
    pub(super) fn etags(&self) -> Res<HashMap<String, String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT href, etag FROM card WHERE href IS NOT NULL")
            .map_err(sql)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(sql)?;
        rows.collect::<Result<_, _>>().map_err(sql)
    }

    /// Run `f` as one change, undone whole when it fails. Nobody else writes
    /// to the book meanwhile, so what `f` reads is still so when it writes.
    pub(super) fn together<T>(&self, f: impl FnOnce() -> Res<T>) -> Res<T> {
        let tx =
            Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate).map_err(sql)?;
        let out = f()?;
        tx.commit().map_err(sql)?;
        Ok(out)
    }

    fn index(&self, uid: &str, vcard: &str) -> Res<()> {
        self.conn
            .execute("DELETE FROM card_email WHERE uid = ?1", [uid])
            .map_err(sql)?;
        for value in cards::emails(vcard) {
            self.conn
                .execute(
                    "INSERT INTO card_email(uid, value) VALUES(?1, ?2)",
                    [uid, &value],
                )
                .map_err(sql)?;
        }
        Ok(())
    }

    /// Keep a card as the server has it, over the row `id` when it is one
    /// that is here already. `shown` is the card with its photo when that is
    /// at hand. Answers the row.
    pub(super) fn keep(&self, id: Option<i64>, card: &Fetched, shown: Option<String>) -> Res<i64> {
        let text = shown.unwrap_or_else(|| card.text.clone());
        let vcard = cards::with_uid(&text, &uid_for(&card.href));
        let uid = cards::uid_of(&vcard).unwrap_or_default();
        let server = (vcard != card.text).then_some(&card.text);
        let id = match id {
            Some(id) => {
                if let Some(old) = self.by_id(id)?.filter(|o| o.uid != uid) {
                    self.conn
                        .execute("DELETE FROM card_email WHERE uid = ?1", [&old.uid])
                        .map_err(sql)?;
                }
                self.conn
                    .execute(
                        "UPDATE card SET uid=?2, vcard=?3, href=?4, etag=?5, server=?6, state=0
                         WHERE id=?1",
                        params![id, uid, vcard, card.href, card.etag, server],
                    )
                    .map_err(sql)?;
                id
            }
            None => {
                self.conn
                    .execute(
                        "INSERT INTO card(uid, vcard, href, etag, server) VALUES(?1,?2,?3,?4,?5)",
                        params![uid, vcard, card.href, card.etag, server],
                    )
                    .map_err(sql)?;
                self.conn.last_insert_rowid()
            }
        };
        self.index(&uid, &vcard)?;
        Ok(id)
    }

    /// Keep a card made here until the server has it.
    pub(super) fn add_new(&self, uid: &str, vcard: &str) -> Res<i64> {
        self.conn
            .execute(
                "INSERT INTO card(uid, vcard, state) VALUES(?1, ?2, ?3)",
                params![uid, vcard, State::New as i64],
            )
            .map_err(sql)?;
        let id = self.conn.last_insert_rowid();
        self.index(uid, vcard)?;
        Ok(id)
    }

    /// Keep a change made here to a card, and what the server had, until
    /// the server has the change.
    pub(super) fn change(&self, card: &Kept, vcard: &str) -> Res<()> {
        let state = match card.state {
            State::New => State::New,
            _ => State::Changed,
        };
        self.conn
            .execute(
                "UPDATE card SET vcard=?2, server=?3, state=?4 WHERE id=?1",
                params![card.id, vcard, card.server, state as i64],
            )
            .map_err(sql)?;
        self.index(&card.uid, vcard)
    }

    /// Whether a card is still as it was read: the user may save another
    /// change while one is on its way to the server.
    pub(super) fn untouched(&self, card: &Kept) -> Res<bool> {
        Ok(self
            .by_id(card.id)?
            .is_some_and(|now| now.vcard == card.vcard && now.state == card.state))
    }

    /// The server took `card`, which the user changed or deleted here again
    /// while it was on its way: keep that for the next round.
    pub(super) fn overtaken(&self, card: &Kept, there: &Fetched) -> Res<()> {
        if self.by_id(card.id)?.is_some() {
            return self
                .conn
                .execute(
                    "UPDATE card SET href=?2, etag=?3, server=?4, state=2 WHERE id=?1",
                    params![card.id, there.href, there.etag, there.text],
                )
                .map(|_| ())
                .map_err(sql);
        }
        self.conn
            .execute(
                "INSERT OR REPLACE INTO gone(href, etag, uid, vcard) VALUES(?1,?2,?3,?4)",
                params![there.href, there.etag, card.uid, there.text],
            )
            .map(|_| ())
            .map_err(sql)
    }

    /// A card the server no longer has, though it was changed here: it is
    /// sent as a new one.
    pub(super) fn orphan(&self, id: i64) -> Res<()> {
        self.conn
            .execute(
                "UPDATE card SET href=NULL, etag='', server=NULL, state=1 WHERE id=?1",
                [id],
            )
            .map(|_| ())
            .map_err(sql)
    }

    /// Delete a card here, to be deleted on the server too if it is there.
    pub(super) fn delete(&self, card: &Kept) -> Res<()> {
        if let Some(href) = &card.href {
            self.conn
                .execute(
                    "INSERT OR REPLACE INTO gone(href, etag, uid, vcard) VALUES(?1,?2,?3,?4)",
                    params![href, card.etag, card.uid, card.server],
                )
                .map_err(sql)?;
        }
        self.forget(card)
    }

    /// Take a card out, and nothing more.
    pub(super) fn forget(&self, card: &Kept) -> Res<()> {
        self.conn
            .execute("DELETE FROM card WHERE id = ?1", [card.id])
            .map_err(sql)?;
        self.conn
            .execute("DELETE FROM card_email WHERE uid = ?1", [&card.uid])
            .map_err(sql)?;
        // Another card of the same UID keeps its addresses.
        if let Some(other) = self.by_uid(&card.uid)? {
            self.index(&other.uid, &other.vcard)?;
        }
        Ok(())
    }

    /// The server has deleted a card, or never will.
    pub(super) fn settle_deleted(&self, href: &str) -> Res<()> {
        self.conn
            .execute("DELETE FROM gone WHERE href = ?1", [href])
            .map(|_| ())
            .map_err(sql)
    }

    /// Whether the card at `href` is one deleted here.
    pub(super) fn is_deleted(&self, href: &str) -> Res<bool> {
        self.conn
            .query_row("SELECT 1 FROM gone WHERE href = ?1", [href], |_| Ok(()))
            .optional()
            .map(|r| r.is_some())
            .map_err(sql)
    }

    /// Note whether a card's photo is still to be fetched.
    pub(super) fn set_photo_wanted(&self, id: i64, wanted: bool) -> Res<()> {
        self.conn
            .execute(
                "UPDATE card SET photo=?2 WHERE id=?1",
                params![id, wanted as i64],
            )
            .map(|_| ())
            .map_err(sql)
    }

    pub(super) fn photos_wanted(&self) -> Res<Vec<Kept>> {
        self.many("WHERE photo != 0 AND state = 0")
    }

    /// Show a card with its photo, just fetched, unless it changed since.
    pub(super) fn show(&self, card: &Kept, vcard: &str) -> Res<()> {
        self.conn
            .execute(
                "UPDATE card SET vcard=?2, server=?3, photo=0
                 WHERE id=?1 AND state=0 AND vcard=?4",
                params![card.id, vcard, card.server, card.vcard],
            )
            .map(|_| ())
            .map_err(sql)
    }

    #[cfg(test)]
    pub(super) fn count(&self) -> usize {
        self.all().map(|a| a.len()).unwrap_or_default()
    }
}
