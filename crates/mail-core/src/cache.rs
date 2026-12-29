//! Local SQLite cache for folders, message summaries, and bodies.
//!
//! The cache lets the app show mail instantly on startup, read offline, and
//! avoid re-fetching message bodies. Each per-account worker opens its own
//! connection (so the `!Send` `rusqlite::Connection` never crosses threads);
//! WAL mode keeps concurrent access from contending. Everything is keyed by
//! account so two accounts can both have an "INBOX". Legacy cache reads are
//! best-effort; schema upgrades, mailbox identity changes and delivery-state
//! transitions fail closed and return errors rather than losing durable mail.

use std::time::Duration;

use rusqlite::{params, Connection, OptionalExtension};

use crate::models::{
    Attachment, Folder, FolderKind, GallerySort, Message, ThreadLatest, ThreadSummary,
};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS folders (
    account_id INTEGER NOT NULL,
    path       TEXT    NOT NULL,
    name       TEXT    NOT NULL,
    kind       INTEGER NOT NULL,
    unread     INTEGER NOT NULL,
    ord        INTEGER NOT NULL,
    PRIMARY KEY (account_id, path)
);
CREATE TABLE IF NOT EXISTS msgid_case (
    lower TEXT NOT NULL PRIMARY KEY,
    exact TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS refs_repair (
    account_id  INTEGER NOT NULL,
    folder_path TEXT    NOT NULL,
    next_uid    INTEGER NOT NULL,
    done        INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (account_id, folder_path)
);
CREATE TABLE IF NOT EXISTS messages (
    account_id     INTEGER NOT NULL,
    folder_path    TEXT    NOT NULL,
    uid            INTEGER NOT NULL,
    from_name      TEXT    NOT NULL,
    from_addr      TEXT    NOT NULL,
    recipients     TEXT    NOT NULL DEFAULT '',
    cc             TEXT    NOT NULL DEFAULT '',
    subject        TEXT    NOT NULL,
    date           TEXT    NOT NULL,
    ts             INTEGER NOT NULL,
    unread         INTEGER NOT NULL,
    starred        INTEGER NOT NULL,
    has_attachment INTEGER NOT NULL,
    message_id     TEXT    NOT NULL DEFAULT '',
    references_    TEXT    NOT NULL DEFAULT '',
    preview        TEXT    NOT NULL DEFAULT '',
    reply_to       TEXT    NOT NULL DEFAULT '',
    keywords       TEXT    NOT NULL DEFAULT '',
    importance     INTEGER NOT NULL DEFAULT 0,
    due            INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (account_id, folder_path, uid)
);
CREATE INDEX IF NOT EXISTS messages_by_message_id ON messages (message_id);
CREATE INDEX IF NOT EXISTS messages_by_date ON messages (account_id, folder_path, ts, uid);
CREATE INDEX IF NOT EXISTS messages_by_date_desc ON messages (account_id, folder_path, ts DESC, uid DESC);
CREATE INDEX IF NOT EXISTS messages_by_sender ON messages (account_id, folder_path, lower(from_addr), uid);
CREATE INDEX IF NOT EXISTS messages_by_subject ON messages (account_id, folder_path, lower(subject), uid);
CREATE INDEX IF NOT EXISTS messages_by_unread ON messages (account_id, folder_path, unread, uid);
CREATE TABLE IF NOT EXISTS local_tags (
    account_id  INTEGER NOT NULL,
    message_id  TEXT    NOT NULL,
    keyword     TEXT    NOT NULL,
    PRIMARY KEY (account_id, message_id, keyword)
);
CREATE TABLE IF NOT EXISTS bodies (
    account_id  INTEGER NOT NULL,
    folder_path TEXT NOT NULL,
    uid         INTEGER NOT NULL,
    body        TEXT NOT NULL,
    PRIMARY KEY (account_id, folder_path, uid)
);
CREATE TABLE IF NOT EXISTS sender_checks (
    account_id  INTEGER NOT NULL,
    folder_path TEXT NOT NULL,
    uid         INTEGER NOT NULL,
    trust       TEXT NOT NULL,
    summary     TEXT NOT NULL,
    findings    TEXT NOT NULL,
    pgp         TEXT NOT NULL DEFAULT '',
    unsubscribe TEXT NOT NULL DEFAULT '',
    invite      TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (account_id, folder_path, uid)
);
CREATE TABLE IF NOT EXISTS attachments (
    account_id  INTEGER NOT NULL,
    folder_path TEXT NOT NULL,
    uid         INTEGER NOT NULL,
    idx         INTEGER NOT NULL,
    name        TEXT NOT NULL,
    data        BLOB NOT NULL,
    PRIMARY KEY (account_id, folder_path, uid, idx)
);
CREATE TABLE IF NOT EXISTS addresses (
    email TEXT PRIMARY KEY,
    name  TEXT NOT NULL DEFAULT '',
    count INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS outbox (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id  INTEGER NOT NULL,
    from_addr   TEXT    NOT NULL,
    rcpts       TEXT    NOT NULL,
    recipients  TEXT    NOT NULL,
    subject     TEXT    NOT NULL,
    preview     TEXT    NOT NULL DEFAULT '',
    raw         BLOB    NOT NULL,
    sent_path   TEXT,
    queued_at   INTEGER NOT NULL,
    attempts    INTEGER NOT NULL DEFAULT 0,
    last_error  TEXT    NOT NULL DEFAULT '',
    send_at     INTEGER
);
CREATE TABLE IF NOT EXISTS attachments_checked (
    account_id  INTEGER NOT NULL,
    folder_path TEXT NOT NULL,
    uid         INTEGER NOT NULL,
    PRIMARY KEY (account_id, folder_path, uid)
);
CREATE TABLE IF NOT EXISTS attachment_meta (
    account_id  INTEGER NOT NULL,
    folder_path TEXT NOT NULL,
    uid         INTEGER NOT NULL,
    idx         INTEGER NOT NULL,
    name        TEXT    NOT NULL,
    mime        TEXT    NOT NULL DEFAULT '',
    size        INTEGER NOT NULL DEFAULT 0,
    section     TEXT    NOT NULL DEFAULT '',
    ext         TEXT    NOT NULL DEFAULT '',
    bucket      INTEGER NOT NULL DEFAULT 6,
    keywords    TEXT    NOT NULL DEFAULT '',
    PRIMARY KEY (account_id, folder_path, uid, idx)
);
CREATE TABLE IF NOT EXISTS attachment_scan (
    account_id  INTEGER NOT NULL,
    folder_path TEXT NOT NULL,
    uid         INTEGER NOT NULL,
    PRIMARY KEY (account_id, folder_path, uid)
);
CREATE INDEX IF NOT EXISTS attachment_meta_by_folder
    ON attachment_meta (account_id, folder_path);
CREATE TABLE IF NOT EXISTS mailbox_epochs (
    account_id INTEGER NOT NULL,
    folder_path TEXT NOT NULL,
    uid_validity INTEGER NOT NULL CHECK (uid_validity > 0),
    generation INTEGER NOT NULL CHECK (generation > 0),
    PRIMARY KEY (account_id, folder_path)
);
CREATE TABLE IF NOT EXISTS outbox_delivery (
    account_id INTEGER NOT NULL,
    outbox_id INTEGER NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('ready', 'in_flight', 'accepted', 'refused', 'uncertain')),
    PRIMARY KEY (account_id, outbox_id)
);
CREATE TRIGGER IF NOT EXISTS outbox_delivery_delete AFTER DELETE ON outbox
BEGIN
    DELETE FROM outbox_delivery WHERE account_id = OLD.account_id AND outbox_id = OLD.id;
END;
";

/// Bump when the table layout changes. Upgrades are atomic; unsupported
/// layouts fail closed, preserving the database for explicit recovery.
/// v8: bodies are re-rendered with clickable links, so cached bodies (which
/// `LoadBody` serves without re-fetching) must be dropped and rebuilt on open.
/// v9: re-decode subjects cached as raw RFC 2047 encoded-words by builds that
/// aborted on over-long encoded-words (e.g. Mailchimp newsletters).
/// v10: bodies are re-rendered with `cid:` image references resolved to `data:`
/// URIs, so cached bodies showing a broken image must be dropped and rebuilt.
/// v11: sender authentication is computed from the raw message at the same
/// moment the body is rendered, so dropping `bodies` re-fetches both together
/// and every cached message gains a verdict.
/// v12: plain-text bodies no longer bake `padding:16px` into the cached
/// document — the reader injects the default inset at render time — so cached
/// bodies carrying the old baked padding must be dropped and re-rendered.
/// v13: builds before the declared-attachment exemption dropped small files a
/// web-Gmail sender attached, and stored one blob copy per Gmail label. The
/// checked table remembers those messages as done, so the wrong lists would
/// survive forever — drop both tables and let attachments re-fetch on demand.
/// v14: `attachment_meta`/`attachment_scan` for the gallery — purely additive,
/// so nothing cached is dropped for it (see [`RENDER_VERSION`]).
/// v15: the first attachment scan wrote off a whole batch when one message's
/// BODYSTRUCTURE would not parse, so up to 200 messages were recorded as
/// holding nothing when several held files. Messages marked as scanned with
/// nothing to show are re-queued once, to be asked about again by the scan that
/// now isolates the one message at fault.
/// v19: the message is also read for a meeting invitation (its
/// `text/calendar` part, #223), which rides with the sender check — and a
/// calendar part now counts as an attachment, which the stored attachment
/// lists and "already scanned" marks predate.
/// v18: the unsubscribe scan now reads the body as well as the headers
/// (a footer link, a mailto link, "reply with UNSUBSCRIBE"), so a verdict
/// stored by an earlier build knows only what its headers said.
/// v17: the sender check now carries the message's unsubscribe handles
/// (List-Unsubscribe, RFC 8058), read from the raw headers at the fetch. A
/// check stored by an earlier build knows nothing of them, and a cached
/// body is served without ever re-fetching — so the derived tables are
/// dropped once and every message read again gains its Unsubscribe banner.
/// v20: sender names and subjects were stored with the backslash escapes of
/// the server's quoted string, and a name with the header's own quotes
/// around it (#312). The rows are cleaned in place, see
/// [`Cache::clean_quoted_names`].
// v21: persisted mailbox generations and durable outbox delivery states.
// v22: (dev only) superseded by v23.
// v23: only the last HTML alternative of a multipart/alternative is rendered,
// as its own document (stacked alternatives also lost dir="rtl").
const SCHEMA_VERSION: i64 = 23;

/// The newest version whose change altered how bodies are *rendered* or how
/// senders are checked. Opening a database older than this drops `bodies` and
/// `sender_checks` so they rebuild; a later purely-additive bump must not,
/// or every such release would cost users a full re-fetch of everything they
/// had read. Raise this only when the rendering itself changes.
const RENDER_VERSION: i64 = 23;

/// A message's keywords as one column: the server's, then any tag kept
/// locally for the same Message-ID (POP3, or an IMAP server that refuses
/// custom keywords). `local_tags` is small and keyed for this lookup, so the
/// correlated subquery is an index seek per row.
const KEYWORDS_COL: &str =
    "messages.keywords || ' ' || COALESCE((SELECT group_concat(lt.keyword, ' ') \
    FROM local_tags lt WHERE lt.account_id = messages.account_id \
    AND messages.message_id <> '' AND lt.message_id = messages.message_id), '')";

/// Split a keywords column back into the list a [`Message`] carries.
fn split_keywords(col: String) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for k in col.split_whitespace() {
        if !out.iter().any(|o| o.eq_ignore_ascii_case(k)) {
            out.push(k.to_string());
        }
    }
    out
}

/// Build a `LIKE` substring pattern from literal user text using `!` as the
/// SQL escape character. This keeps searches such as `50%_off` literal.
fn like_literal_pattern(query: &str) -> String {
    let mut pattern = String::with_capacity(query.len() + 2);
    pattern.push('%');
    for ch in query.chars() {
        if matches!(ch, '!' | '%' | '_') {
            pattern.push('!');
        }
        pattern.push(ch);
    }
    pattern.push('%');
    pattern
}

/// Most messages one tag view lists per account; the list pages within it.
const TAG_VIEW_LIMIT: i64 = 5000;

/// Rowids written into a query as a literal list: they are integers, and a
/// conversation can match more rows than a statement takes bound values.
fn rowid_list(rowids: &[i64]) -> String {
    rowids
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// Most Message-IDs one cross-folder conversation lookup matches against. A
/// thread's ancestry is short in practice, and the references half of that query
/// is a scan — this keeps a pathological References header (some mailing lists
/// accumulate hundreds) from turning a message-open into a long one.
const THREAD_ID_LIMIT: usize = 24;

/// How many messages one conversation may pull in from other folders. A
/// conversation is rendered as a single document with every member's body
/// inlined, so this bounds both the fetching and the rendering.
const THREAD_MEMBER_LIMIT: usize = 100;

/// Most Message-IDs one *batched* conversation count matches against, across
/// every thread on the page put together (#222). The references half of the
/// lookup is a scan, and batching exists precisely so a page of threads costs
/// one scan instead of fifty; the cap bounds how much a page of long
/// mailing-list threads can pull in. Threads past the cap keep their
/// folder-local count.
const THREAD_COUNT_ID_LIMIT: usize = 256;

/// Most rows one batched conversation count inspects. Counting is per-thread,
/// so this is the whole page's budget, not one thread's.
const THREAD_COUNT_ROW_LIMIT: i64 = 5_000;

/// (Adding a *new* table needs no bump: `SCHEMA` runs `CREATE TABLE IF NOT
/// EXISTS` on every open, so an existing cache gains it in place. A bump is for
/// changing or invalidating what is already stored — it costs users a re-render
/// or a re-sync.)
///
/// The first version whose table *layout* matches the current `SCHEMA`. At or
/// above this, an upgrade only needs to drop the derived caches, not the
/// expensive message index (which would force a whole-mailbox re-sync).
const LAYOUT_VERSION: i64 = 6;

pub struct Cache {
    conn: Connection,
}

/// One cached message belonging to a subscription group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscriptionMessageRef {
    pub folder_path: String,
    pub uid: u32,
    pub message_id: String,
    pub subject: String,
    pub preview: String,
}

/// One account- and List-ID-scoped row of [`Cache::subscription_senders`].
#[derive(Debug, Clone)]
pub struct SubscriptionSender {
    pub address: String,
    pub name: String,
    pub account_id: u32,
    /// Lowercased `List-Id` when present; empty when keyed by sender address.
    pub list_id: String,
    pub count: u32,
    pub last_ts: i64,
    pub unsubscribe: Option<String>,
    /// Distinct folders containing messages for this `(account_id, list_key)`.
    pub folders: Vec<String>,
    /// Up to 3 recent distinct sample subjects for this subscription.
    pub sample_subjects: Vec<String>,
    /// Exact cached messages belonging to this `(account_id, list_key)`.
    pub messages: Vec<SubscriptionMessageRef>,
    /// Other inbound messages from the same `(account_id, address)` outside this list key,
    /// used by the store/UI to surface protected receipts/invoices that stay untouched.
    pub same_sender_other_messages: Vec<SubscriptionMessageRef>,
    /// Most recent timestamp of a Sent message from this account addressed to this sender.
    pub last_human_interaction_ts: Option<i64>,
}

/// The validated remote UID namespace for one account/folder. Generation zero
/// means unknown legacy/offline identity; it is not online validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MailboxEpoch {
    pub uid_validity: Option<u32>,
    pub generation: u64,
    /// True only on the observation which committed scoped invalidation.
    pub invalidated: bool,
}

/// A stable continuation point for message summaries ordered by descending UID.
/// The next page contains UIDs strictly lower than `before_uid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MessageCursor {
    pub before_uid: u32,
}

/// Trusted cache ordering; user text never becomes an SQL identifier.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SortKey {
    #[default]
    Uid,
    Date,
    Sender,
    Subject,
    Unread,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PageOrder {
    pub key: SortKey,
    pub reverse: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct SortCursor {
    pub value: rusqlite::types::Value,
    pub uid: u32,
}

/// One bounded page of cached message summaries.
#[derive(Debug, Clone, PartialEq)]
pub struct MessagePage {
    pub rows: Vec<Message>,
    /// Present only when at least one more matching row exists.
    pub next_cursor: Option<MessageCursor>,
    pub next_sorted: Option<SortCursor>,
}

/// Hard ceiling for mailbox summary pages. Search can cover a large folder,
/// but each result sent to the UI stays small and bounded.
pub const MESSAGE_PAGE_LIMIT_MAX: usize = 500;

/// Message-IDs are stored lowercased so a thread matches however a client
/// spelt an id, but the wire is case-sensitive (RFC 5322): a reply whose
/// In-Reply-To names the parent in the wrong case is a reply to nothing for
/// any server that looks the parent up by its exact id. Proton Bridge does —
/// it files the copy of a reply sent through it without In-Reply-To or
/// References when the lookup misses, so the reply never joined its
/// conversation. Every exact spelling seen while parsing headers is noted
/// here and written to the cache with the next batch of messages, and a
/// message about to be sent gets its ids spelt back the way they arrived
/// ([`Cache::exact_msgids`]). Only ids that actually differ from their
/// lowercase form are kept.
static MSGID_CASE_PENDING: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<String, String>>,
> = std::sync::OnceLock::new();

fn msgid_case_pending() -> &'static std::sync::Mutex<std::collections::HashMap<String, String>> {
    MSGID_CASE_PENDING.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

/// The most a parse can note before a batch of messages carries it to disk;
/// past this the notes are dropped rather than growing without bound.
const MSGID_CASE_PENDING_CAP: usize = 50_000;

/// Remember how `exact` (one Message-ID, no angle brackets) is spelt, when
/// that differs from the lowercase form the cache stores.
pub fn note_msgid_case(exact: &str) {
    if exact.is_empty() || !exact.bytes().any(|b| b.is_ascii_uppercase()) {
        return;
    }
    let mut pending = msgid_case_pending()
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    if pending.len() >= MSGID_CASE_PENDING_CAP {
        return;
    }
    pending
        .entry(exact.to_ascii_lowercase())
        .or_insert_with(|| exact.to_string());
}

/// Narrow an existing path's permissions to `mode`, if it exists.
///
/// Best-effort by design: a missing sidecar or a filesystem without Unix modes
/// is not a reason to refuse to open the cache.
#[cfg(unix)]
fn restrict(path: &std::path::Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    if path.exists() {
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
    }
}

#[cfg(not(unix))]
fn restrict(_path: &std::path::Path, _mode: u32) {}

/// What the attachments gallery is asking for: the scope, the search and the
/// ordering, all of which have to reach the database — the archive holds far
/// more attachments than the UI can hold in memory, so filtering after the fact
/// would page through the wrong set.
pub struct GalleryQuery<'a> {
    /// `(account id, folder path)` pairs whose attachments are in scope. Empty
    /// means "every folder", which is what a gallery opened before the folder
    /// list arrives should show.
    pub folders: &'a [(u32, String)],
    /// Narrow to one account, as the footer's account dropdown does.
    pub account_id: Option<u32>,
    /// Search words; a row has to match every one of them somewhere.
    pub tokens: &'a [String],
    /// A [`crate::models::type_bucket`] value, or 0 for every type.
    pub bucket: u32,
    pub sort: GallerySort,
    pub limit: u32,
    pub offset: u32,
    /// Largest cached file whose bytes ride along with the page.
    pub data_cap: i64,
}

impl GalleryQuery<'_> {
    /// The WHERE clause and its bound values, numbering placeholders from
    /// `first` so the caller's own leading parameters are not trodden on.
    fn where_clause(&self, first: usize) -> (String, Vec<rusqlite::types::Value>) {
        use rusqlite::types::Value;
        let mut clauses: Vec<String> = Vec::new();
        let mut params: Vec<Value> = Vec::new();
        let mut n = first;
        let mut next = |params: &mut Vec<Value>, v: Value| {
            params.push(v);
            let at = n;
            n += 1;
            format!("?{at}")
        };

        if let Some(id) = self.account_id {
            let p = next(&mut params, Value::Integer(id as i64));
            clauses.push(format!("am.account_id = {p}"));
        }
        if !self.folders.is_empty() {
            let ors: Vec<String> = self
                .folders
                .iter()
                .map(|(id, path)| {
                    let a = next(&mut params, Value::Integer(*id as i64));
                    let f = next(&mut params, Value::Text(path.clone()));
                    format!("(am.account_id = {a} AND am.folder_path = {f})")
                })
                .collect();
            clauses.push(format!("({})", ors.join(" OR ")));
        }
        if self.bucket != 0 {
            let p = next(&mut params, Value::Integer(self.bucket as i64));
            clauses.push(format!("am.bucket = {p}"));
        }
        // The same columns the old in-memory haystack joined: filename, the
        // type words stored beside it, sender, subject and folder. The folder
        // is matched on its raw path rather than its decoded label, so a
        // non-ASCII mailbox name is searched as the server spells it.
        for token in self.tokens {
            let pattern = format!("%{}%", like_escape(&token.to_lowercase()));
            let fields = [
                "LOWER(am.name)",
                "am.keywords",
                "LOWER(COALESCE(m.from_name, ''))",
                "LOWER(COALESCE(m.subject, ''))",
                "LOWER(am.folder_path)",
            ];
            let ors: Vec<String> = fields
                .iter()
                .map(|f| {
                    let p = next(&mut params, Value::Text(pattern.clone()));
                    format!("{f} LIKE {p} ESCAPE '\\'")
                })
                .collect();
            clauses.push(format!("({})", ors.join(" OR ")));
        }

        let sql = if clauses.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", clauses.join(" AND "))
        };
        (sql, params)
    }
}

/// Neutralise the wildcards in a user's search word so typing `%` looks for a
/// percent sign rather than matching everything.
fn like_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The ORDER BY for a sort criterion. Every one ends with the same tie-break so
/// a row can never drift between pages: without it two files of equal size (or
/// date, or name) could swap places between one page and the next and be shown
/// twice, or not at all.
fn order_by(sort: GallerySort) -> String {
    let head = match sort {
        GallerySort::Newest => "COALESCE(m.ts, 0) DESC",
        GallerySort::Oldest => "COALESCE(m.ts, 0) ASC",
        GallerySort::Name => "am.name COLLATE NOCASE ASC",
        GallerySort::NameDesc => "am.name COLLATE NOCASE DESC",
        GallerySort::Sender => "COALESCE(m.from_name, '') COLLATE NOCASE ASC",
        GallerySort::SenderDesc => "COALESCE(m.from_name, '') COLLATE NOCASE DESC",
        GallerySort::Largest => "am.size DESC",
        GallerySort::Smallest => "am.size ASC",
        GallerySort::Type => "am.ext ASC, am.name COLLATE NOCASE ASC",
        GallerySort::TypeDesc => "am.ext DESC, am.name COLLATE NOCASE DESC",
    };
    format!("{head}, am.account_id ASC, am.uid DESC, am.idx ASC")
}

impl Cache {
    /// Every cached copy of a message with this (normalized: no brackets,
    /// lowercase) Message-ID, as `(account_id, folder_path, uid)`, newest
    /// first — a `mid:` link (#130) is resolved from here before any server
    /// is asked.
    pub fn locate_by_message_id(&self, message_id: &str) -> Vec<(u32, String, u32)> {
        if message_id.is_empty() {
            return Vec::new();
        }
        let Ok(mut stmt) = self.conn.prepare(
            "SELECT account_id, folder_path, uid FROM messages WHERE message_id = ?1 ORDER BY ts DESC",
        ) else {
            return Vec::new();
        };
        stmt.query_map([message_id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
    }

    /// Open (creating if needed) the cache DB at `~/.local/share/hylki/cache.db`.
    /// A cache that lives only in memory, for the offline demo: the demo's
    /// sample mail must never reach the real `cache.db`, and running it through
    /// the same schema and the same queries is the point — the gallery's
    /// paging, search and sort are SQL, so a demo that bypassed them would
    /// exercise nothing.
    pub fn in_memory() -> rusqlite::Result<Cache> {
        let conn = Connection::open_in_memory()?;
        Self::initialize(&conn)?;
        Ok(Cache { conn })
    }

    /// A separate WAL reader over an already-initialized cache. Background
    /// lookups need another connection, not another migration and cleanup pass.
    pub fn read_connection(&self) -> rusqlite::Result<Cache> {
        self.read_connection_with(|_| Ok(()))
    }

    /// Initialize a separate read-only WAL connection before publishing it.
    /// The caller can register crate-specific SQLite functions without exposing
    /// this cache's private connection or importing that caller's query module.
    /// Setup errors close the new connection; they do not migrate or reset data.
    pub fn read_connection_with<F>(&self, configure: F) -> rusqlite::Result<Cache>
    where
        F: FnOnce(&Connection) -> rusqlite::Result<()>,
    {
        let path = self.conn.path().ok_or_else(|| {
            rusqlite::Error::InvalidPath(std::path::PathBuf::from("cache has no database file"))
        })?;
        let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        configure(&conn)?;
        Ok(Cache { conn })
    }

    pub fn open() -> rusqlite::Result<Cache> {
        // No `temp_dir` fallback: this database holds message bodies, attachment
        // bytes and the harvested address book, and a shared world-writable
        // directory is the wrong place for any of it. Without a data dir there
        // is no acceptable location, so fail instead of picking a bad one.
        let path = crate::config::data_base()
            .ok_or_else(|| {
                rusqlite::Error::InvalidPath(std::path::PathBuf::from(
                    "no XDG data directory for the mail cache",
                ))
            })?
            .join("hylki");
        let _ = std::fs::create_dir_all(&path);
        restrict(&path, 0o700);
        Self::open_at(&path.join("cache.db"))
    }

    /// Open an explicit cache file through the production upgrade seam. The
    /// caller owns the directory; synthetic fixtures never resolve profiles.
    pub fn open_at(db: &std::path::Path) -> rusqlite::Result<Cache> {
        let conn = Connection::open(db)?;
        // The whole mailbox lives here, so it gets at least the care
        // `accounts.toml` gets.
        restrict(&db, 0o600);

        conn.busy_timeout(Duration::from_secs(5))?;
        Self::initialize(&conn)?;

        // Concurrency: multiple account workers share this file.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "FULL")?;

        // SQLite creates the WAL sidecars itself, and only once WAL mode is on —
        // hence here rather than beside the `Connection::open` above. They hold
        // the same message data mid-transaction, so they get the same mode. The
        // 0700 on the directory is what actually keeps other users out; this is
        // in case the cache is ever moved somewhere less private.
        for suffix in ["-wal", "-shm", "-journal"] {
            let mut side = db.as_os_str().to_os_string();
            side.push(suffix);
            restrict(std::path::Path::new(&side), 0o600);
        }

        Ok(Cache { conn })
    }

    /// Initialize or upgrade through the same transaction used by fixture tests.
    /// Unsupported, unversioned nonempty, and future schemas are preserved and
    /// rejected, never treated as permission to wipe mail or queued sends.
    fn initialize(conn: &Connection) -> rusqlite::Result<()> {
        let tx =
            rusqlite::Transaction::new_unchecked(conn, rusqlite::TransactionBehavior::Immediate)?;
        let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let tables: i64 = tx.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            [],
            |r| r.get(0),
        )?;
        if version > SCHEMA_VERSION || (version < LAYOUT_VERSION && (version != 0 || tables != 0)) {
            return Err(rusqlite::Error::InvalidParameterName(format!(
                "cache schema {version} requires explicit recovery; database retained"
            )));
        }
        tx.execute_batch(SCHEMA)?;
        for (table, column, definition) in [
            ("messages", "preview", "TEXT NOT NULL DEFAULT ''"),
            ("messages", "reply_to", "TEXT NOT NULL DEFAULT ''"),
            ("messages", "keywords", "TEXT NOT NULL DEFAULT ''"),
            ("messages", "importance", "INTEGER NOT NULL DEFAULT 0"),
            ("messages", "due", "INTEGER NOT NULL DEFAULT 0"),
            ("outbox", "send_at", "INTEGER"),
            ("sender_checks", "pgp", "TEXT NOT NULL DEFAULT ''"),
            ("sender_checks", "unsubscribe", "TEXT NOT NULL DEFAULT ''"),
            ("sender_checks", "invite", "TEXT NOT NULL DEFAULT ''"),
        ] {
            Self::ensure_column(&tx, table, column, definition)?;
        }
        // Validate required durable columns even if CREATE IF NOT EXISTS met
        // a malformed historical table. Do not stamp a partially usable schema.
        tx.prepare("SELECT id, account_id, from_addr, rcpts, recipients, subject, preview, raw, sent_path, queued_at, attempts, last_error, send_at FROM outbox LIMIT 0")?;
        tx.prepare("SELECT account_id, folder_path, uid, from_name, from_addr, recipients, cc, subject, date, ts, unread, starred, has_attachment, message_id, references_, preview, reply_to, keywords, importance, due FROM messages LIMIT 0")?;
        for sql in [
            "SELECT account_id, path, name, kind, unread, ord FROM folders LIMIT 0",
            "SELECT account_id, folder_path, uid, body FROM bodies LIMIT 0",
            "SELECT account_id, folder_path, uid, trust, summary, findings, pgp, unsubscribe, invite FROM sender_checks LIMIT 0",
            "SELECT account_id, folder_path, uid, idx, name, data FROM attachments LIMIT 0",
            "SELECT account_id, folder_path, uid FROM attachments_checked LIMIT 0",
            "SELECT account_id, folder_path, uid, idx, name, mime, size, section, ext, bucket, keywords FROM attachment_meta LIMIT 0",
            "SELECT account_id, folder_path, uid FROM attachment_scan LIMIT 0",
            "SELECT account_id, folder_path, next_uid, done FROM refs_repair LIMIT 0",
            "SELECT account_id, message_id, keyword FROM local_tags LIMIT 0",
            "SELECT email, name, count FROM addresses LIMIT 0",
            "SELECT lower, exact FROM msgid_case LIMIT 0",
            "SELECT account_id, folder_path, uid_validity, generation FROM mailbox_epochs LIMIT 0",
            "SELECT account_id, outbox_id, state FROM outbox_delivery LIMIT 0",
        ] {
            tx.prepare(sql)?;
        }
        // Preserve encrypted-mail exclusions BEFORE removing old verdicts;
        // otherwise their PGP marker would disappear before blob cleanup.
        for table in ["bodies", "attachments", "attachments_checked"] {
            tx.execute(
                &format!("DELETE FROM {table} WHERE EXISTS (SELECT 1 FROM sender_checks s WHERE s.account_id = {table}.account_id AND s.folder_path = {table}.folder_path AND s.uid = {table}.uid AND s.pgp != '')"),
                [],
            )?;
        }
        if version > 0 && version < RENDER_VERSION {
            // These are reconstructible remote render products, not mail
            // headers, local drafts, tags or durable delivery intents.
            tx.execute_batch(
                "DELETE FROM bodies WHERE uid > 0; DELETE FROM sender_checks WHERE uid > 0;",
            )?;
            if version < 13 {
                tx.execute_batch("DELETE FROM attachments WHERE uid > 0; DELETE FROM attachments_checked WHERE uid > 0;")?;
            }
        }
        if version < SCHEMA_VERSION {
            tx.execute("UPDATE messages SET preview = '' WHERE preview LIKE '--%' OR preview LIKE '( http%'", [])?;
            tx.execute(
                "UPDATE messages SET preview = ?1 WHERE preview LIKE 'Version: 1' OR preview = 'Encrypted message'",
                [crate::models::ENCRYPTED_PREVIEW],
            )?;
            if version >= LAYOUT_VERSION {
                Self::redecode_encoded_subjects(&tx)?;
                if version < 20 {
                    Self::clean_quoted_names(&tx)?;
                }
            }
            if version > 0 && version < 14 {
                Self::seed_attachment_meta(&tx)?;
            }
            if version > 0 && version < 19 {
                tx.execute_batch("DELETE FROM attachment_scan; DELETE FROM attachments_checked;")?;
            }
            if (14..15).contains(&version) {
                tx.execute("DELETE FROM attachment_scan WHERE NOT EXISTS (SELECT 1 FROM attachment_meta am WHERE am.account_id = attachment_scan.account_id AND am.folder_path = attachment_scan.folder_path AND am.uid = attachment_scan.uid)", [])?;
            }
            // Historical rows have no reliable submission-phase evidence.
            // Conservatively hold them for review, including scheduled rows.
            tx.execute(
                "INSERT OR IGNORE INTO outbox_delivery(account_id, outbox_id, state) SELECT account_id, id, 'uncertain' FROM outbox",
                [],
            )?;
        }
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        ensure_body_index(&tx);
        tx.commit()
    }

    fn ensure_column(
        conn: &Connection,
        table: &str,
        column: &str,
        definition: &str,
    ) -> rusqlite::Result<()> {
        let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let columns = stmt
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if !columns.iter().any(|name| name == column) {
            conn.execute(
                &format!("ALTER TABLE {table} ADD COLUMN {column} {definition}"),
                [],
            )?;
        }
        Ok(())
    }

    /// One-time upgrade fix: earlier builds cached a message's subject verbatim
    /// when the RFC 2047 decoder aborted on an over-long encoded-word (a single
    /// `=?utf-8?Q?…?=` far past the 75-char limit, as Mailchimp emits). Now that
    /// [`crate::worker::decode_header`] decodes those, re-decode any subject
    /// still stored as a raw encoded-word — in place, so no re-sync is needed.
    fn redecode_encoded_subjects(conn: &Connection) -> rusqlite::Result<()> {
        let rows: Vec<(u32, String, u32, String)> = {
            let mut stmt = conn.prepare(
                "SELECT account_id, folder_path, uid, subject FROM messages \
                 WHERE subject LIKE '%=?%?=%'",
            )?;
            let mapped =
                stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
            mapped.collect::<rusqlite::Result<Vec<_>>>()?
        };
        for (account_id, folder_path, uid, subject) in rows {
            let decoded = crate::worker::decode_header(subject.as_bytes());
            if decoded != subject {
                conn.execute(
                    "UPDATE messages SET subject = ?1 \
                     WHERE account_id = ?2 AND folder_path = ?3 AND uid = ?4",
                    params![decoded, account_id, folder_path, uid],
                )?;
            }
        }
        Ok(())
    }

    /// Clean the names and subjects an earlier build stored as the server
    /// quoted them (#312). Only rows holding a backslash or a leading quote
    /// are read, which is a handful in a large mailbox.
    fn clean_quoted_names(conn: &Connection) -> rusqlite::Result<()> {
        let rows: Vec<(i64, String, String)> = {
            let mut stmt = conn.prepare(
                "SELECT rowid, from_name, subject FROM messages \
                 WHERE from_name LIKE '%\\%' OR from_name LIKE '\"%' OR subject LIKE '%\\%'",
            )?;
            let mapped = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            mapped.collect::<rusqlite::Result<Vec<_>>>()?
        };
        for (rowid, name, subject) in rows {
            let clean_name = crate::worker::clean_display_name(&name);
            let clean_subject = crate::worker::unescape_quoted_str(&subject);
            if clean_name != name || clean_subject != subject {
                conn.execute(
                    "UPDATE messages SET from_name = ?1, subject = ?2 WHERE rowid = ?3",
                    params![clean_name, clean_subject, rowid],
                )?;
            }
        }
        // A reply to such a sender recorded the name as it was shown.
        let names: Vec<(String, String)> = {
            let mut stmt = conn.prepare(
                "SELECT email, name FROM addresses WHERE name LIKE '%\\%' OR name LIKE '\"%'",
            )?;
            let mapped = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            mapped.collect::<rusqlite::Result<Vec<_>>>()?
        };
        for (email, name) in names {
            let clean = crate::worker::clean_display_name(&name);
            if clean != name {
                conn.execute(
                    "UPDATE addresses SET name = ?1 WHERE email = ?2",
                    params![clean, email],
                )?;
            }
        }
        Ok(())
    }

    /// Read the persisted namespace. Unknown (generation zero) is suitable
    /// only for labeled offline reading, never online UID mutation.
    pub fn mailbox_epoch(
        &self,
        account_id: u32,
        folder_path: &str,
    ) -> rusqlite::Result<MailboxEpoch> {
        Self::read_epoch(&self.conn, account_id, folder_path)
    }

    fn read_epoch(
        conn: &Connection,
        account_id: u32,
        folder_path: &str,
    ) -> rusqlite::Result<MailboxEpoch> {
        let epoch = conn.query_row(
            "SELECT uid_validity, generation FROM mailbox_epochs WHERE account_id = ?1 AND folder_path = ?2",
            params![account_id, folder_path],
            |r| Ok(MailboxEpoch { uid_validity: Some(r.get(0)?), generation: r.get(1)?, invalidated: false }),
        ).optional()?;
        Ok(epoch.unwrap_or(MailboxEpoch {
            uid_validity: None,
            generation: 0,
            invalidated: false,
        }))
    }

    /// Observe SELECT/EXAMINE UIDVALIDITY and atomically invalidate only the
    /// remote UID copies in that account/folder when changed or previously
    /// unknown. No outbox, local tags, address history, or sibling scope is lost.
    /// Callers must retire stale selections and prevent old-generation writes.
    /// Returns an error without publishing a new epoch if invalidation fails.
    pub fn observe_uid_validity(
        &self,
        account_id: u32,
        folder_path: &str,
        uid_validity: u32,
    ) -> rusqlite::Result<MailboxEpoch> {
        if uid_validity == 0 || folder_path.is_empty() {
            return Err(rusqlite::Error::InvalidParameterName(
                "nonzero UIDVALIDITY and a remote folder are required".into(),
            ));
        }
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        let old = Self::read_epoch(&tx, account_id, folder_path)?;
        if old.uid_validity == Some(uid_validity) {
            tx.commit()?;
            return Ok(old);
        }
        let generation = old
            .generation
            .checked_add(1)
            .filter(|g| *g <= i64::MAX as u64)
            .ok_or_else(|| {
                rusqlite::Error::InvalidParameterName("mailbox generation exhausted".into())
            })?;
        for table in [
            "messages",
            "bodies",
            "sender_checks",
            "attachments",
            "attachments_checked",
            "attachment_meta",
            "attachment_scan",
        ] {
            tx.execute(
                &format!(
                    "DELETE FROM {table} WHERE account_id = ?1 AND folder_path = ?2 AND uid > 0"
                ),
                params![account_id, folder_path],
            )?;
        }
        tx.execute(
            "DELETE FROM refs_repair WHERE account_id = ?1 AND folder_path = ?2",
            params![account_id, folder_path],
        )?;
        tx.execute(
            "UPDATE folders SET unread = 0 WHERE account_id = ?1 AND path = ?2",
            params![account_id, folder_path],
        )?;
        tx.execute(
            "INSERT INTO mailbox_epochs(account_id, folder_path, uid_validity, generation) VALUES (?1, ?2, ?3, ?4) ON CONFLICT(account_id, folder_path) DO UPDATE SET uid_validity = excluded.uid_validity, generation = excluded.generation",
            params![account_id, folder_path, uid_validity, generation as i64],
        )?;
        tx.commit()?;
        Ok(MailboxEpoch {
            uid_validity: Some(uid_validity),
            generation,
            invalidated: true,
        })
    }

    pub fn load_folders(&self, account_id: u32) -> Vec<Folder> {
        let run = || -> rusqlite::Result<Vec<Folder>> {
            let mut stmt = self.conn.prepare(
                "SELECT path, name, kind, unread FROM folders WHERE account_id = ?1 ORDER BY ord",
            )?;
            let rows = stmt.query_map([account_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, u32>(3)?,
                ))
            })?;
            let mut folders = Vec::new();
            for (i, r) in rows.enumerate() {
                let (path, name, kind, unread) = r?;
                folders.push(Folder {
                    id: i as u32 + 1,
                    account_id,
                    name,
                    path,
                    kind: kind_from_i64(kind),
                    unread,
                });
            }
            Ok(folders)
        };
        run().unwrap_or_else(|e| {
            tracing::warn!("cache load_folders failed: {e}");
            Vec::new()
        })
    }

    pub fn save_folders(&self, account_id: u32, folders: &[Folder]) {
        let run = || -> rusqlite::Result<()> {
            let tx = self.conn.unchecked_transaction()?;
            tx.execute("DELETE FROM folders WHERE account_id = ?1", [account_id])?;
            for (i, f) in folders.iter().enumerate() {
                tx.execute(
                    "INSERT INTO folders (account_id, path, name, kind, unread, ord)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        account_id,
                        f.path,
                        f.name,
                        kind_to_i64(f.kind),
                        f.unread,
                        i as i64
                    ],
                )?;
            }
            tx.commit()
        };
        if let Err(e) = run() {
            tracing::warn!("cache save_folders failed: {e}");
        }
    }

    fn message_from_row(
        account_id: u32,
        folder_id: u32,
        row: &rusqlite::Row<'_>,
    ) -> rusqlite::Result<Message> {
        let uid: u32 = row.get(0)?;
        let mut m = Message {
            id: uid,
            account_id,
            folder_id,
            uid,
            from_name: row.get(1)?,
            from_addr: row.get(2)?,
            reply_to: row.get(14)?,
            to: row.get(9)?,
            cc: row.get(10)?,
            subject: row.get(3)?,
            preview: row.get(13)?,
            body: String::new(),
            date: row.get(4)?,
            timestamp: row.get(5)?,
            unread: row.get(6)?,
            starred: row.get(7)?,
            keywords: split_keywords(row.get(15)?),
            has_attachment: row.get(8)?,
            message_id: row.get(11)?,
            references: row.get(12)?,
            importance: crate::models::Importance::from_i64(row.get(16)?),
            due: row.get(17)?,
        };
        // Rows written before NUL-scrubbing existed may still carry
        // one; GTK labels abort on interior NULs.
        m.scrub_nuls();
        Ok(m)
    }

    fn correct_attachmentless_flags(
        &self,
        account_id: u32,
        folder_path: &str,
        messages: &mut [Message],
    ) {
        // Correct false "has attachment" flags: a message we've already fetched
        // and found to hold no real attachments (e.g. iCloud marketing mail that
        // is multipart/mixed but only wraps inline `cid:` images) should not show
        // the paperclip, even though its summary flag said otherwise.
        let attachmentless = self.attachmentless_uids(account_id, folder_path);
        if !attachmentless.is_empty() {
            for m in messages.iter_mut() {
                if m.has_attachment && attachmentless.contains(&m.uid) {
                    m.has_attachment = false;
                }
            }
        }
    }

    pub fn load_messages(
        &self,
        account_id: u32,
        folder_path: &str,
        folder_id: u32,
    ) -> Vec<Message> {
        let run = || -> rusqlite::Result<Vec<Message>> {
            let mut stmt = self.conn.prepare(&format!(
                "SELECT uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment, recipients, cc, message_id, references_, preview, reply_to, {KEYWORDS_COL}, importance, due
                 FROM messages WHERE account_id = ?1 AND folder_path = ?2 ORDER BY uid DESC",
            ))?;
            let rows = stmt.query_map(params![account_id, folder_path], |row| {
                Self::message_from_row(account_id, folder_id, row)
            })?;
            rows.collect()
        };
        let mut messages = run().unwrap_or_else(|e| {
            tracing::warn!("cache load_messages failed: {e}");
            Vec::new()
        });
        self.correct_attachmentless_flags(account_id, folder_path, &mut messages);
        messages
    }

    /// Load up to `limit` most recent cached message headers for a folder using
    /// the indexed `ORDER BY ts DESC, uid DESC LIMIT ?3` path.
    pub fn list_recent_headers(
        &self,
        account_id: u32,
        folder_path: &str,
        folder_id: u32,
        limit: usize,
    ) -> Vec<Message> {
        if limit == 0 {
            return Vec::new();
        }
        let limit_i64 = i64::try_from(limit).unwrap_or(i64::MAX);
        let run = || -> rusqlite::Result<Vec<Message>> {
            let mut stmt = self.conn.prepare(&format!(
                "SELECT uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment, recipients, cc, message_id, references_, preview, reply_to, {KEYWORDS_COL}, importance, due
                 FROM messages WHERE account_id = ?1 AND folder_path = ?2
                 ORDER BY ts DESC, uid DESC
                 LIMIT ?3",
            ))?;
            let rows = stmt.query_map(params![account_id, folder_path, limit_i64], |row| {
                Self::message_from_row(account_id, folder_id, row)
            })?;
            rows.collect()
        };
        let mut messages = run().unwrap_or_else(|e| {
            tracing::warn!("cache list_recent_headers failed: {e}");
            Vec::new()
        });
        self.correct_attachmentless_flags(account_id, folder_path, &mut messages);
        messages
    }

    /// Return one bounded page of summaries for a folder. Rows are ordered by
    /// descending UID, and a continuation cursor excludes the last UID already
    /// returned. Search checks only cached header/preview columns; it never
    /// reads or materializes the `bodies` table.
    ///
    /// `query` is a literal substring (SQLite's default ASCII-insensitive
    /// `LIKE` behavior applies). `%`, `_`, and the escape character itself are
    /// escaped, so user input cannot turn into a wildcard expression. A zero
    /// limit is treated as one and larger limits are capped at
    /// [`MESSAGE_PAGE_LIMIT_MAX`].
    pub fn message_page(
        &self,
        account_id: u32,
        folder_path: &str,
        folder_id: u32,
        query: &str,
        cursor: Option<MessageCursor>,
        limit: usize,
    ) -> rusqlite::Result<MessagePage> {
        let pattern = if query.trim().is_empty() {
            String::new()
        } else {
            like_literal_pattern(query.trim())
        };
        let values = vec![rusqlite::types::Value::Text(pattern); 5];
        self.message_page_predicate(account_id, folder_path, folder_id,
            "(? = '' OR m.from_name LIKE ? ESCAPE '!' OR m.from_addr LIKE ? ESCAPE '!' OR m.subject LIKE ? ESCAPE '!' OR m.preview LIKE ? ESCAPE '!')",
            &values, cursor, limit)
    }

    /// Background-only parsed search. The predicate is generated by trusted code;
    /// all user text must remain in bindings, never in the SQL fragment.
    pub fn message_page_predicate(
        &self,
        account_id: u32,
        folder_path: &str,
        folder_id: u32,
        predicate: &str,
        values: &[rusqlite::types::Value],
        cursor: Option<MessageCursor>,
        limit: usize,
    ) -> rusqlite::Result<MessagePage> {
        self.message_page_ordered(
            account_id,
            folder_path,
            folder_id,
            predicate,
            values,
            cursor,
            None,
            PageOrder::default(),
            limit,
        )
    }

    pub fn message_page_ordered(
        &self,
        account_id: u32,
        folder_path: &str,
        folder_id: u32,
        predicate: &str,
        values: &[rusqlite::types::Value],
        cursor: Option<MessageCursor>,
        sorted: Option<&SortCursor>,
        order: PageOrder,
        limit: usize,
    ) -> rusqlite::Result<MessagePage> {
        use rusqlite::types::Value;
        let limit = limit.clamp(1, MESSAGE_PAGE_LIMIT_MAX);
        let sort_key = match order.key {
            SortKey::Uid => "m.uid",
            SortKey::Date => "m.ts",
            SortKey::Sender => "lower(m.from_addr)",
            SortKey::Subject => "lower(m.subject)",
            SortKey::Unread => "m.unread",
        };
        let ascending = matches!(order.key, SortKey::Sender | SortKey::Subject) != order.reverse;
        let direction = if ascending { "ASC" } else { "DESC" };
        let comparison = if ascending { ">" } else { "<" };
        let legacy = cursor
            .filter(|_| order.key == SortKey::Uid && !order.reverse)
            .map(|c| SortCursor {
                value: Value::Integer(c.before_uid.into()),
                uid: c.before_uid,
            });
        let after = sorted.or(legacy.as_ref());
        let mut bindings = vec![
            Value::Integer(account_id.into()),
            Value::Text(folder_path.into()),
            if after.is_some() {
                Value::Integer(1)
            } else {
                Value::Null
            },
            after.map_or(Value::Null, |c| c.value.clone()),
            after.map_or(Value::Null, |c| Value::Integer(c.uid.into())),
        ];
        bindings.extend_from_slice(values);
        bindings.push(Value::Integer((limit + 1) as i64));
        let keywords = KEYWORDS_COL.replace("messages.", "m.");
        let attachment_flag = "CASE WHEN m.has_attachment != 0
                         AND EXISTS (SELECT 1 FROM attachments_checked ac WHERE ac.account_id = m.account_id AND ac.folder_path = m.folder_path AND ac.uid = m.uid)
                         AND NOT EXISTS (SELECT 1 FROM attachments a WHERE a.account_id = m.account_id AND a.folder_path = m.folder_path AND a.uid = m.uid)
                    THEN 0 ELSE m.has_attachment END";
        // Generated predicates and displayed rows must use the same corrected flag.
        let predicate = predicate.replace("m.has_attachment", &format!("({attachment_flag})"));
        let mut stmt = self.conn.prepare(&format!(
            "SELECT m.uid, m.from_name, m.from_addr, m.subject, m.date, m.ts,
                    m.unread, m.starred,
                    {attachment_flag}, m.recipients, m.cc,
                    m.message_id, m.references_, m.preview, m.reply_to,
                    {keywords}, m.importance, m.due, {sort_key}
             FROM messages m LEFT JOIN bodies b
               ON b.account_id = m.account_id AND b.folder_path = m.folder_path AND b.uid = m.uid
              AND NOT EXISTS (SELECT 1 FROM sender_checks s WHERE s.account_id = m.account_id
                  AND s.folder_path = m.folder_path AND s.uid = m.uid AND s.pgp != '')
             WHERE m.account_id = ? AND m.folder_path = ?
               AND (? IS NULL OR ({sort_key}, m.uid) {comparison} (?, ?)) AND ({predicate})
             ORDER BY {sort_key} {direction}, m.uid {direction} LIMIT ?"
        ))?;
        let mut rows = stmt
            .query_map(rusqlite::params_from_iter(bindings), |row| {
                let uid = row.get(0)?;
                let mut message = Message {
                    id: uid,
                    account_id,
                    folder_id,
                    uid,
                    from_name: row.get(1)?,
                    from_addr: row.get(2)?,
                    subject: row.get(3)?,
                    date: row.get(4)?,
                    timestamp: row.get(5)?,
                    unread: row.get(6)?,
                    starred: row.get(7)?,
                    has_attachment: row.get(8)?,
                    to: row.get(9)?,
                    cc: row.get(10)?,
                    message_id: row.get(11)?,
                    references: row.get(12)?,
                    preview: row.get(13)?,
                    reply_to: row.get(14)?,
                    keywords: split_keywords(row.get(15)?),
                    importance: crate::models::Importance::from_i64(row.get(16)?),
                    due: row.get(17)?,
                    body: String::new(),
                };
                message.scrub_nuls();
                Ok((message, row.get::<_, Value>(18)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let has_more = rows.len() > limit;
        rows.truncate(limit);
        let next_cursor = has_more.then(|| MessageCursor {
            before_uid: rows.last().unwrap().0.uid,
        });
        let next_sorted = has_more.then(|| {
            let (message, value) = rows.last().unwrap();
            SortCursor {
                value: value.clone(),
                uid: message.uid,
            }
        });
        let rows = rows.into_iter().map(|(message, _)| message).collect();
        Ok(MessagePage {
            rows,
            next_cursor,
            next_sorted,
        })
    }

    /// UIDs whose attachments have been fetched (`attachments_checked`) but which
    /// turned out to hold no real attachments — used to correct false "has
    /// attachment" summary flags.
    pub fn attachmentless_uids(
        &self,
        account_id: u32,
        folder_path: &str,
    ) -> std::collections::HashSet<u32> {
        let run = || -> rusqlite::Result<std::collections::HashSet<u32>> {
            let mut stmt = self.conn.prepare(
                "SELECT ac.uid FROM attachments_checked ac
                 WHERE ac.account_id = ?1 AND ac.folder_path = ?2
                   AND NOT EXISTS (
                       SELECT 1 FROM attachments a
                       WHERE a.account_id = ac.account_id
                         AND a.folder_path = ac.folder_path
                         AND a.uid = ac.uid
                   )",
            )?;
            let rows =
                stmt.query_map(params![account_id, folder_path], |row| row.get::<_, u32>(0))?;
            rows.collect()
        };
        run().unwrap_or_default()
    }

    pub fn save_messages(&self, account_id: u32, folder_path: &str, messages: &[Message]) {
        let run = || -> rusqlite::Result<()> {
            let tx = self.conn.unchecked_transaction()?;
            tx.execute(
                "DELETE FROM messages WHERE account_id = ?1 AND folder_path = ?2",
                params![account_id, folder_path],
            )?;
            for m in messages {
                tx.execute(
                    "INSERT INTO messages
                     (account_id, folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment, recipients, cc, message_id, references_, preview, reply_to, keywords, importance, due)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
                    params![
                        account_id, folder_path, m.uid, m.from_name, m.from_addr, m.subject,
                        m.date, m.timestamp, m.unread, m.starred, m.has_attachment, m.to, m.cc,
                        m.message_id, m.references, m.preview, m.reply_to, m.keywords.join(" "),
                        m.importance.to_i64(), m.due
                    ],
                )?;
            }
            tx.commit()
        };
        if let Err(e) = run() {
            tracing::warn!("cache save_messages failed: {e}");
        }
    }

    /// Insert-or-replace message summaries without clearing the folder first.
    /// Used to grow the search index (fast first page + background backfill)
    /// without wiping already-indexed messages.
    pub fn upsert_messages(&self, account_id: u32, folder_path: &str, messages: &[Message]) {
        let run = || -> rusqlite::Result<()> {
            let tx = self.conn.unchecked_transaction()?;
            // The exact spellings noted while these (and any earlier) headers
            // were parsed ride along in the same transaction.
            let noted: Vec<(String, String)> = {
                let mut pending = msgid_case_pending()
                    .lock()
                    .unwrap_or_else(|p| p.into_inner());
                pending.drain().collect()
            };
            for (lower, exact) in &noted {
                tx.execute(
                    "INSERT OR REPLACE INTO msgid_case (lower, exact) VALUES (?1, ?2)",
                    params![lower, exact],
                )?;
            }
            for m in messages {
                // Upsert rather than REPLACE so an empty preview cannot erase one
                // already stored: the background backfill re-fetches summaries
                // without asking for a body slice, and every message it touched
                // lost its preview.
                tx.execute(
                    "INSERT INTO messages
                     (account_id, folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment, recipients, cc, message_id, references_, preview, reply_to, keywords, importance, due)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)
                     ON CONFLICT(account_id, folder_path, uid) DO UPDATE SET
                       from_name = excluded.from_name,
                       from_addr = excluded.from_addr,
                       subject = excluded.subject,
                       date = excluded.date,
                       ts = excluded.ts,
                       unread = excluded.unread,
                       starred = excluded.starred,
                       has_attachment = excluded.has_attachment,
                       recipients = excluded.recipients,
                       cc = excluded.cc,
                       message_id = excluded.message_id,
                       references_ = excluded.references_,
                       preview = CASE WHEN excluded.preview = '' THEN messages.preview ELSE excluded.preview END,
                       reply_to = excluded.reply_to,
                       keywords = excluded.keywords,
                       importance = excluded.importance,
                       due = excluded.due",
                    params![
                        account_id, folder_path, m.uid, m.from_name, m.from_addr, m.subject,
                        m.date, m.timestamp, m.unread, m.starred, m.has_attachment, m.to, m.cc,
                        m.message_id, m.references, m.preview, m.reply_to, m.keywords.join(" "),
                        m.importance.to_i64(), m.due
                    ],
                )?;
            }
            tx.commit()
        };
        if let Err(e) = run() {
            tracing::warn!("cache upsert_messages failed: {e}");
        }
    }

    /// The exact spelling of one stored (lowercased) Message-ID, if a header
    /// parsed so far spelt it with capitals; `None` means the lowercase form
    /// is the spelling (or the only one known).
    fn exact_msgid(&self, lower: &str) -> Option<String> {
        if let Some(hit) = msgid_case_pending()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(lower)
        {
            return Some(hit.clone());
        }
        self.conn
            .query_row(
                "SELECT exact FROM msgid_case WHERE lower = ?1",
                params![lower],
                |r| r.get::<_, String>(0),
            )
            .ok()
    }

    /// A space-separated list of stored Message-IDs (In-Reply-To, References)
    /// spelt the way each arrived, for a header about to go on the wire. Ids
    /// never seen with capitals go out as stored.
    pub fn exact_msgids(&self, ids: &str) -> String {
        ids.split_whitespace()
            .map(|id| self.exact_msgid(id).unwrap_or_else(|| id.to_string()))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The set of message UIDs already cached for a folder (for backfill diffing).
    pub fn cached_uids(
        &self,
        account_id: u32,
        folder_path: &str,
    ) -> std::collections::HashSet<u32> {
        let run = || -> rusqlite::Result<std::collections::HashSet<u32>> {
            let mut stmt = self
                .conn
                .prepare("SELECT uid FROM messages WHERE account_id = ?1 AND folder_path = ?2")?;
            let rows =
                stmt.query_map(params![account_id, folder_path], |row| row.get::<_, u32>(0))?;
            rows.collect()
        };
        run().unwrap_or_default()
    }

    /// The rows of the account's messages that are one of `ids` or name one
    /// of them in their References: what both conversation lookups match on.
    ///
    /// The own-id half is answered by the index. The References half is a
    /// scan either way, but it is one pass over the column with every token
    /// looked up in a set. It used to be SQL, an `instr` per id on every
    /// row, which cost rows times ids: four seconds for one page's badges
    /// over a 95,000-message Gmail cache, on the cache lane that every
    /// cached body waits behind (#259).
    fn thread_member_rowids(&self, account_id: u32, ids: &[&String]) -> rusqlite::Result<Vec<i64>> {
        let wanted: std::collections::HashSet<&str> = ids.iter().map(|i| i.as_str()).collect();
        let mut rowids: Vec<i64> = Vec::new();
        let slots = (0..ids.len())
            .map(|i| format!("?{}", i + 2))
            .collect::<Vec<_>>()
            .join(", ");
        let mut stmt = self.conn.prepare(&format!(
            "SELECT rowid FROM messages WHERE account_id = ?1 AND message_id IN ({slots})"
        ))?;
        let mut binds: Vec<&dyn rusqlite::ToSql> = vec![&account_id];
        for i in ids {
            binds.push(*i as &dyn rusqlite::ToSql);
        }
        let own = stmt.query_map(binds.as_slice(), |row| row.get::<_, i64>(0))?;
        for rowid in own {
            rowids.push(rowid?);
        }
        let mut stmt = self.conn.prepare_cached(
            "SELECT rowid, references_ FROM messages WHERE account_id = ?1 AND references_ <> ''",
        )?;
        let mut rows = stmt.query([account_id])?;
        while let Some(row) = rows.next()? {
            let refs = row.get_ref(1)?.as_str().unwrap_or("");
            if refs.split_whitespace().any(|r| wanted.contains(r)) {
                rowids.push(row.get(0)?);
            }
        }
        rowids.sort_unstable();
        rowids.dedup();
        Ok(rowids)
    }

    /// Every cached message across the account's folders that belongs to the same
    /// conversation as `ids` — messages naming one of those ids as their own
    /// Message-ID (an ancestor), or referencing one (a descendant, e.g. the reply
    /// you sent, filed away in Sent).
    ///
    /// Returns each message with the folder path it lives in, since the caller
    /// needs that both to label it and to fetch its body. Cache-only: the point
    /// is to assemble a conversation without going near the network (#21).
    /// A message's age is not a factor — what it answers is written in its
    /// headers whenever it was sent. [`THREAD_MEMBER_LIMIT`] caps what one
    /// conversation can drag in, which is the bound that matters: every member
    /// found is a body the reader will load and render.
    pub fn messages_by_thread_ids(
        &self,
        account_id: u32,
        ids: &[String],
    ) -> Vec<(String, Message)> {
        let ids: Vec<&String> = ids
            .iter()
            .filter(|i| !i.is_empty())
            .take(THREAD_ID_LIMIT)
            .collect();
        if ids.is_empty() {
            return Vec::new();
        }
        let run = || -> rusqlite::Result<Vec<(String, Message)>> {
            let members = self.thread_member_rowids(account_id, &ids)?;
            if members.is_empty() {
                return Ok(Vec::new());
            }
            let sql = format!(
                "SELECT folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, \
                        has_attachment, recipients, cc, message_id, references_, preview, reply_to, {keywords}, importance, due \
                 FROM messages WHERE rowid IN ({members}) ORDER BY ts DESC LIMIT ?1",
                keywords = KEYWORDS_COL,
                members = rowid_list(&members),
            );
            let mut stmt = self.conn.prepare(&sql)?;
            let rows = stmt.query_map([THREAD_MEMBER_LIMIT as i64], |row| {
                let uid: u32 = row.get(1)?;
                let mut m = Message {
                    id: uid,
                    account_id,
                    folder_id: 0, // filled in by the caller, which knows the ids
                    uid,
                    from_name: row.get(2)?,
                    from_addr: row.get(3)?,
                    reply_to: row.get(15)?,
                    to: row.get(10)?,
                    cc: row.get(11)?,
                    subject: row.get(4)?,
                    preview: row.get(14)?,
                    body: String::new(),
                    date: row.get(5)?,
                    timestamp: row.get(6)?,
                    unread: row.get(7)?,
                    starred: row.get(8)?,
                    keywords: split_keywords(row.get(16)?),
                    has_attachment: row.get(9)?,
                    message_id: row.get(12)?,
                    references: row.get(13)?,
                    importance: crate::models::Importance::from_i64(row.get(17)?),
                    due: row.get(18)?,
                };
                m.scrub_nuls();
                Ok((row.get::<_, String>(0)?, m))
            })?;
            rows.collect()
        };
        run().unwrap_or_else(|e| {
            tracing::warn!("cache messages_by_thread_ids failed: {e}");
            Vec::new()
        })
    }

    /// What each of `groups` looks like across the account's *other* folders:
    /// how many messages it really holds (#222) and which of them is the
    /// newest (#236).
    ///
    /// The list can only count what it lists: a thread sitting in the Inbox
    /// shows a badge of 2 when the conversation is 2 inbox messages and the
    /// three replies you sent, because Sent is a different folder and often
    /// isn't even loaded. For the same reason the row reads as though the
    /// other side spoke last, whatever you answered. [`messages_by_thread_ids`]
    /// is what the reader uses to fill that gap when a conversation is
    /// *opened*; this answers the same question for a whole page of threads at
    /// once, without hydrating a single `Message`.
    ///
    /// Each group is `(tag, ids)` — an opaque tag echoed back, and the
    /// Message-IDs its known members are threaded by. The answer holds one
    /// entry per group that matched anything, and counts *distinct mail*: a
    /// Gmail conversation filed under All Mail and a label is one message, not
    /// two, the same trap `dedupe_label_copies` exists for. It dedupes on the
    /// Message-ID alone where the reader also compares sender and time, so two
    /// different mails sharing an id would be counted once and shown twice —
    /// malformed, vanishingly rare, and erring low is the safe direction here
    /// (the row never shows fewer than the messages under it). Trash and Junk
    /// are left out, as they are for the reader; a draft is left out of the
    /// newest message too, since a reply you have not sent is not one the
    /// other side has heard.
    pub fn thread_summaries(
        &self,
        account_id: u32,
        groups: &[(String, Vec<String>)],
    ) -> Vec<(String, ThreadSummary)> {
        use std::collections::{HashMap, HashSet};

        /// One matched message: what it is threaded by, and what it would
        /// look like on a row.
        struct Row {
            folder_path: String,
            message_id: String,
            references: String,
            latest: ThreadLatest,
        }

        // The union of every group's ids, deduped and capped: one scan for the
        // page. A group whose ids all fall past the cap simply gets no answer,
        // and the row keeps the count the list worked out for itself.
        let mut seen: HashSet<&str> = HashSet::new();
        let mut ids: Vec<&String> = Vec::new();
        for (_, group) in groups {
            for id in group {
                if id.is_empty() || !seen.insert(id.as_str()) {
                    continue;
                }
                ids.push(id);
                if ids.len() == THREAD_COUNT_ID_LIMIT {
                    break;
                }
            }
            if ids.len() == THREAD_COUNT_ID_LIMIT {
                break;
            }
        }
        if ids.is_empty() || groups.is_empty() {
            return Vec::new();
        }

        // Same matching as `messages_by_thread_ids`: the id itself, or the id
        // as a whole token inside someone's References.
        let run = || -> rusqlite::Result<Vec<Row>> {
            let members = self.thread_member_rowids(account_id, &ids)?;
            if members.is_empty() {
                return Ok(Vec::new());
            }
            let sql = format!(
                "SELECT folder_path, message_id, references_, from_name, from_addr, preview, date, ts \
                 FROM messages WHERE rowid IN ({members}) ORDER BY ts DESC LIMIT ?1",
                members = rowid_list(&members),
            );
            let mut stmt = self.conn.prepare(&sql)?;
            let rows = stmt.query_map([THREAD_COUNT_ROW_LIMIT], |row| {
                Ok(Row {
                    folder_path: row.get(0)?,
                    message_id: row.get(1)?,
                    references: row.get(2)?,
                    latest: ThreadLatest {
                        from_name: row.get(3)?,
                        from_addr: row.get(4)?,
                        preview: row.get(5)?,
                        date: row.get(6)?,
                        timestamp: row.get(7)?,
                    },
                })
            })?;
            rows.collect()
        };
        let rows = run().unwrap_or_else(|e| {
            tracing::warn!("cache thread_summaries failed: {e}");
            Vec::new()
        });
        if rows.is_empty() {
            return Vec::new();
        }

        // A conversation the reader won't show isn't one the badge should
        // promise: deleted and spam copies are dropped here as they are in
        // `related_from_cache`.
        let folders = self.load_folders(account_id);
        let hidden: HashSet<String> = folders
            .iter()
            .filter(|f| {
                matches!(
                    f.kind,
                    FolderKind::Trash | FolderKind::Junk | FolderKind::Templates
                )
            })
            .map(|f| f.path.clone())
            .collect();
        // Counted, but never the message a row is shown as: a draft is a
        // reply you are still writing.
        let unsent: HashSet<String> = folders
            .iter()
            .filter(|f| matches!(f.kind, FolderKind::Drafts))
            .map(|f| f.path.clone())
            .collect();

        // Which groups an id belongs to, so each row is placed by lookup
        // rather than by walking every group.
        let mut owners: HashMap<&str, Vec<usize>> = HashMap::new();
        for (gi, (_, group)) in groups.iter().enumerate() {
            for id in group {
                if !id.is_empty() {
                    owners.entry(id.as_str()).or_default().push(gi);
                }
            }
        }

        // Distinct mail per group. A message with no Message-ID can't be told
        // apart from another one, so it is counted where it sits.
        let mut named: Vec<HashSet<&str>> = vec![HashSet::new(); groups.len()];
        let mut anonymous: Vec<usize> = vec![0; groups.len()];
        // The scan is newest-first, so the first row a group accepts for
        // display is its newest message and later ones are ignored.
        let mut latest: Vec<Option<&ThreadLatest>> = vec![None; groups.len()];
        for row in &rows {
            let Row {
                folder_path,
                message_id,
                references,
                latest: this,
            } = row;
            if hidden.contains(folder_path) {
                continue;
            }
            let showable = !unsent.contains(folder_path);
            let mut place = |gi: usize| {
                if message_id.is_empty() {
                    anonymous[gi] += 1;
                } else {
                    named[gi].insert(message_id.as_str());
                }
                if showable && latest[gi].is_none() {
                    latest[gi] = Some(this);
                }
            };
            let mut placed: HashSet<usize> = HashSet::new();
            for gi in owners.get(message_id.as_str()).into_iter().flatten() {
                if placed.insert(*gi) {
                    place(*gi);
                }
            }
            for r in references.split_whitespace() {
                for gi in owners.get(r).into_iter().flatten() {
                    if placed.insert(*gi) {
                        place(*gi);
                    }
                }
            }
        }

        groups
            .iter()
            .enumerate()
            .filter_map(|(gi, (tag, _))| {
                let n = named[gi].len() + anonymous[gi];
                (n > 0).then(|| {
                    (
                        tag.clone(),
                        ThreadSummary {
                            count: n,
                            latest: latest[gi].cloned(),
                            members: Vec::new(),
                        },
                    )
                })
            })
            .collect()
    }

    /// The next chunk of *replies* whose threading references are still the
    /// In-Reply-To-only ones an ENVELOPE fetch gives — a single id, or none.
    ///
    /// Replies only, and that is the whole economy of this: a message that opens
    /// a conversation has no References and never will, so asking the server for
    /// its header buys nothing. On a real 71k-message cache 68k rows hold a thin
    /// reference and only 3.9k of them are replies, so targeting them turns days
    /// of fetching into minutes.
    ///
    /// "None at all" cannot be told from a message that genuinely has no
    /// References, hence the `next_uid` watermark: each pass walks strictly
    /// downwards, so a message with nothing to find is visited once and never
    /// again.
    pub fn uids_needing_references(
        &self,
        account_id: u32,
        folder_path: &str,
        below_uid: u32,
        limit: usize,
    ) -> Vec<(u32, String)> {
        let run = || -> rusqlite::Result<Vec<(u32, String)>> {
            let mut stmt = self.conn.prepare(
                "SELECT uid, references_ FROM messages \
                 WHERE account_id = ?1 AND folder_path = ?2 AND uid < ?3 \
                   AND instr(trim(references_), ' ') = 0 \
                   AND (references_ <> '' OR subject LIKE 'Re:%' OR subject LIKE 'Fwd:%' \
                        OR subject LIKE 'Fw:%' OR subject LIKE 'Aw:%' OR subject LIKE 'Sv:%') \
                 ORDER BY uid DESC LIMIT ?4",
            )?;
            let rows = stmt.query_map(
                params![account_id, folder_path, below_uid, limit as i64],
                |row| Ok((row.get::<_, u32>(0)?, row.get::<_, String>(1)?)),
            )?;
            rows.collect()
        };
        run().unwrap_or_default()
    }

    pub fn set_references(&self, account_id: u32, folder_path: &str, uid: u32, references: &str) {
        let _ = self.conn.execute(
            "UPDATE messages SET references_ = ?1 \
             WHERE account_id = ?2 AND folder_path = ?3 AND uid = ?4",
            params![references, account_id, folder_path, uid],
        );
    }

    /// How far down a folder's References repair has walked: the uid to look
    /// below next, and whether the pass has finished. A folder never touched
    /// starts at the top (`u32::MAX`), so the first chunk is its newest mail.
    pub fn refs_repair_state(&self, account_id: u32, folder_path: &str) -> (u32, bool) {
        self.conn
            .query_row(
                "SELECT next_uid, done FROM refs_repair \
                 WHERE account_id = ?1 AND folder_path = ?2",
                params![account_id, folder_path],
                |row| Ok((row.get::<_, u32>(0)?, row.get::<_, i64>(1)? != 0)),
            )
            .unwrap_or((u32::MAX, false))
    }

    pub fn set_refs_repair_state(
        &self,
        account_id: u32,
        folder_path: &str,
        next_uid: u32,
        done: bool,
    ) {
        let _ = self.conn.execute(
            "INSERT INTO refs_repair (account_id, folder_path, next_uid, done) \
             VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT(account_id, folder_path) DO UPDATE SET next_uid = ?3, done = ?4",
            params![account_id, folder_path, next_uid, done as i64],
        );
    }

    pub fn load_body(&self, account_id: u32, folder_path: &str, uid: u32) -> Option<String> {
        self.body_of(account_id, folder_path, uid).or_else(|| {
            self.sibling_copies(account_id, folder_path, uid)
                .into_iter()
                .find_map(|(p, u)| self.body_of(account_id, &p, u))
        })
    }

    fn body_of(&self, account_id: u32, folder_path: &str, uid: u32) -> Option<String> {
        self.conn
            .query_row(
                "SELECT body FROM bodies WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
                params![account_id, folder_path, uid],
                |row| row.get::<_, String>(0),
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
    fn sibling_copies(&self, account_id: u32, folder_path: &str, uid: u32) -> Vec<(String, u32)> {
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
    pub fn delete_body(&self, account_id: u32, folder_path: &str, uid: u32) {
        let _ = self.conn.execute(
            "DELETE FROM bodies WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
            params![account_id, folder_path, uid],
        );
    }

    /// Whether this cache has the full-text body index (SQLite with FTS5).
    pub fn has_body_index(&self) -> bool {
        self.conn
            .query_row(
                "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'body_fts'",
                [],
                |_| Ok(()),
            )
            .is_ok()
    }

    pub fn save_body(&self, account_id: u32, folder_path: &str, uid: u32, body: &str) {
        if let Err(e) = self.conn.execute(
            "INSERT OR REPLACE INTO bodies (account_id, folder_path, uid, body) VALUES (?1, ?2, ?3, ?4)",
            params![account_id, folder_path, uid, body],
        ) {
            tracing::warn!("cache save_body failed: {e}");
            return;
        }
        let rowid = self.conn.last_insert_rowid();
        index_body_text(&self.conn, rowid, body);
    }

    /// The cached sender-authentication verdict for a message, if one was stored
    /// when its body was fetched.
    pub fn load_sender_check(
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

    fn sender_check_from_row(
        row: &rusqlite::Row<'_>,
        offset: usize,
    ) -> rusqlite::Result<crate::models::SenderCheck> {
        Ok(crate::models::SenderCheck {
            trust: crate::models::SenderTrust::from_tag(&row.get::<_, String>(offset)?),
            summary: row.get(offset + 1)?,
            findings: row
                .get::<_, String>(offset + 2)?
                .lines()
                .filter(|l| !l.is_empty())
                .map(str::to_string)
                .collect(),
            // The stored verdict is a marker only (see the
            // cleanup in `open`): a served verdict must be fresh.
            pgp: None,
            unsubscribe: serde_json::from_str(&row.get::<_, String>(offset + 4)?).ok(),
            invite: serde_json::from_str(&row.get::<_, String>(offset + 5)?).ok(),
        })
    }

    fn sender_check_of(
        &self,
        account_id: u32,
        folder_path: &str,
        uid: u32,
    ) -> Option<crate::models::SenderCheck> {
        self.conn
            .query_row(
                "SELECT trust, summary, findings, pgp, unsubscribe, invite FROM sender_checks \
                 WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
                params![account_id, folder_path, uid],
                |row| Self::sender_check_from_row(row, 0),
            )
            .ok()
    }

    /// Batch-fetch cached sender-authentication verdicts for a set of UIDs in
    /// one folder using chunked `IN (...)` queries (plus a batched sibling-copy
    /// fallback for misses), eliminating per-message SQLite round-trips on startup.
    pub fn get_sender_checks_batch(
        &self,
        account_id: u32,
        folder_path: &str,
        uids: &[u32],
    ) -> std::collections::HashMap<u32, crate::models::SenderCheck> {
        use rusqlite::types::Value;
        const CHUNK_SIZE: usize = 500;

        let mut out = std::collections::HashMap::new();
        if uids.is_empty() {
            return out;
        }

        let run_chunk = |chunk: &[u32],
                         out: &mut std::collections::HashMap<u32, crate::models::SenderCheck>|
         -> rusqlite::Result<()> {
            let placeholders = std::iter::repeat_n("?", chunk.len())
                .collect::<Vec<_>>()
                .join(",");
            let mut bindings = Vec::with_capacity(chunk.len() + 2);
            bindings.push(Value::Integer(i64::from(account_id)));
            bindings.push(Value::Text(folder_path.to_owned()));
            for &uid in chunk {
                bindings.push(Value::Integer(i64::from(uid)));
            }
            let sql = format!(
                "SELECT uid, trust, summary, findings, pgp, unsubscribe, invite \
                 FROM sender_checks \
                 WHERE account_id = ? AND folder_path = ? AND uid IN ({placeholders})"
            );
            let mut stmt = self.conn.prepare(&sql)?;
            let rows = stmt.query_map(rusqlite::params_from_iter(bindings), |row| {
                let uid: u32 = row.get(0)?;
                let check = Self::sender_check_from_row(row, 1)?;
                Ok((uid, check))
            })?;
            for row in rows.flatten() {
                out.insert(row.0, row.1);
            }
            Ok(())
        };

        for chunk in uids.chunks(CHUNK_SIZE) {
            if let Err(e) = run_chunk(chunk, &mut out) {
                tracing::warn!("cache get_sender_checks_batch failed: {e}");
            }
        }

        // Batched sibling-copy fallback for any UIDs that didn't have a verdict
        // stored directly under `folder_path` (e.g., Gmail label copies).
        let missing: Vec<u32> = uids
            .iter()
            .copied()
            .filter(|uid| !out.contains_key(uid))
            .collect();
        for chunk in missing.chunks(CHUNK_SIZE) {
            let placeholders = std::iter::repeat_n("?", chunk.len())
                .collect::<Vec<_>>()
                .join(",");
            let mut bindings = Vec::with_capacity(chunk.len() + 2);
            bindings.push(Value::Integer(i64::from(account_id)));
            bindings.push(Value::Text(folder_path.to_owned()));
            for &uid in chunk {
                bindings.push(Value::Integer(i64::from(uid)));
            }
            let sql = format!(
                "SELECT orig.uid, sc.trust, sc.summary, sc.findings, sc.pgp, sc.unsubscribe, sc.invite \
                 FROM messages orig \
                 JOIN messages sib \
                   ON sib.account_id = orig.account_id \
                  AND orig.message_id != '' \
                  AND sib.message_id = orig.message_id \
                  AND sib.from_addr = orig.from_addr \
                  AND sib.ts = orig.ts \
                  AND NOT (sib.folder_path = orig.folder_path AND sib.uid = orig.uid) \
                 JOIN sender_checks sc \
                   ON sc.account_id = sib.account_id \
                  AND sc.folder_path = sib.folder_path \
                  AND sc.uid = sib.uid \
                 WHERE orig.account_id = ? AND orig.folder_path = ? AND orig.uid IN ({placeholders})"
            );
            let run_sib = || -> rusqlite::Result<()> {
                let mut stmt = self.conn.prepare(&sql)?;
                let rows = stmt.query_map(rusqlite::params_from_iter(bindings), |row| {
                    let uid: u32 = row.get(0)?;
                    let check = Self::sender_check_from_row(row, 1)?;
                    Ok((uid, check))
                })?;
                for row in rows.flatten() {
                    out.entry(row.0).or_insert(row.1);
                }
                Ok(())
            };
            if let Err(e) = run_sib() {
                tracing::warn!("cache get_sender_checks_batch sibling lookup failed: {e}");
            }
        }

        out
    }

    pub fn save_sender_check(
        &self,
        account_id: u32,
        folder_path: &str,
        uid: u32,
        check: &crate::models::SenderCheck,
    ) {
        if let Err(e) = self.conn.execute(
            "INSERT OR REPLACE INTO sender_checks \
             (account_id, folder_path, uid, trust, summary, findings, pgp, unsubscribe, invite) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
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
                    .unwrap_or_default()
            ],
        ) {
            tracing::warn!("cache save_sender_check failed: {e}");
        }
    }

    /// Give every already-downloaded attachment a `attachment_meta` row, and
    /// mark its message scanned: the bytes are in hand, so there is nothing the
    /// server could tell us about it. Runs once, on the upgrade to schema v14.
    fn seed_attachment_meta(conn: &Connection) -> rusqlite::Result<()> {
        let rows: Vec<(u32, String, u32, u32, String, i64)> = {
            let mut stmt = conn.prepare(
                "SELECT account_id, folder_path, uid, idx, name, LENGTH(data) FROM attachments",
            )?;
            let mapped = stmt.query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })?;
            mapped.collect::<rusqlite::Result<Vec<_>>>()?
        };
        for (account_id, folder_path, uid, idx, name, size) in rows {
            conn.execute(
                "INSERT OR IGNORE INTO attachment_meta                  (account_id, folder_path, uid, idx, name, mime, size, section, bucket, keywords)                  VALUES (?1, ?2, ?3, ?4, ?5, '', ?6, '', ?7, ?8)",
                params![
                    account_id,
                    &folder_path,
                    uid,
                    idx,
                    &name,
                    size,
                    crate::models::type_bucket(&name),
                    crate::models::type_keywords(&name),
                ],
            )?;
            conn.execute(
                "INSERT OR IGNORE INTO attachment_scan (account_id, folder_path, uid)                  VALUES (?1, ?2, ?3)",
                params![account_id, &folder_path, uid],
            )?;
        }
        Ok(())
    }

    /// One page of the attachments gallery, filtered and ordered by the
    /// database rather than in the UI: with two decades of archive indexed
    /// there are far more attachments than any window can hold, so the scope,
    /// the search and the sort all have to narrow the rows *before* the page is
    /// cut, or paging would show an arbitrary slice of the wrong set.
    ///
    /// Rows come from `attachment_meta` — everything known to exist — left
    /// joined to `attachments`, which holds the few whose bytes were actually
    /// downloaded. Bytes ride along only for a cached file under `data_cap`, so
    /// a page stays small however far back it reaches.
    pub fn gallery_page(&self, q: &GalleryQuery) -> Vec<crate::models::GalleryItem> {
        // Three leading parameters of our own, so the scope starts at ?4.
        let (where_sql, params) = q.where_clause(4);
        let sql = format!(
            "SELECT am.account_id, am.folder_path, am.uid, am.idx, am.name, am.size, \
                    COALESCE(m.from_name, ''), COALESCE(m.subject, ''), COALESCE(m.ts, 0), \
                    CASE WHEN a.data IS NOT NULL AND LENGTH(a.data) <= ?1 THEN a.data ELSE NULL END, \
                    a.uid IS NOT NULL \
             FROM attachment_meta am \
             LEFT JOIN messages m \
               ON m.account_id = am.account_id AND m.folder_path = am.folder_path AND m.uid = am.uid \
             LEFT JOIN attachments a \
               ON a.account_id = am.account_id AND a.folder_path = am.folder_path \
              AND a.uid = am.uid AND a.idx = am.idx \
             {where_sql} ORDER BY {} LIMIT ?2 OFFSET ?3",
            order_by(q.sort),
        );
        let run = || -> rusqlite::Result<Vec<crate::models::GalleryItem>> {
            let mut stmt = self.conn.prepare(&sql)?;
            let mut bound: Vec<&dyn rusqlite::ToSql> = vec![&q.data_cap, &q.limit, &q.offset];
            bound.extend(params.iter().map(|p| p as &dyn rusqlite::ToSql));
            let rows = stmt.query_map(bound.as_slice(), |row| {
                Ok(crate::models::GalleryItem {
                    account_id: row.get(0)?,
                    folder_path: row.get(1)?,
                    uid: row.get(2)?,
                    name: row.get(4)?,
                    size: row.get::<_, i64>(5)?.max(0) as u64,
                    from_name: row.get(6)?,
                    subject: row.get(7)?,
                    timestamp: row.get(8)?,
                    data: row.get(9)?,
                    downloaded: row.get(10)?,
                })
            })?;
            rows.collect()
        };
        run().unwrap_or_else(|e| {
            tracing::warn!("cache gallery_page failed: {e}");
            Vec::new()
        })
    }

    /// How many attachments the same query matches in total — what the footer
    /// counts up to, and how the UI knows whether another page exists.
    pub fn gallery_total(&self, q: &GalleryQuery) -> u32 {
        let (where_sql, params) = q.where_clause(1);
        let sql = format!(
            "SELECT COUNT(*) FROM attachment_meta am \
             LEFT JOIN messages m \
               ON m.account_id = am.account_id AND m.folder_path = am.folder_path AND m.uid = am.uid \
             {where_sql}"
        );
        let run = || -> rusqlite::Result<i64> {
            let bound: Vec<&dyn rusqlite::ToSql> =
                params.iter().map(|p| p as &dyn rusqlite::ToSql).collect();
            self.conn.query_row(&sql, bound.as_slice(), |r| r.get(0))
        };
        run().unwrap_or_else(|e| {
            tracing::warn!("cache gallery_total failed: {e}");
            0
        }) as u32
    }

    /// Record what a message's attachments are, without their bytes: one row
    /// per attachment plus a scan mark, so a message with none is never asked
    /// about again. Replaces any earlier answer for that message.
    pub fn save_attachment_meta(
        &self,
        account_id: u32,
        folder_path: &str,
        uid: u32,
        metas: &[crate::models::AttachmentMeta],
    ) {
        let _ = self.conn.execute(
            "DELETE FROM attachment_meta WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
            params![account_id, folder_path, uid],
        );
        for m in metas {
            if let Err(e) = self.conn.execute(
                "INSERT OR REPLACE INTO attachment_meta \
                 (account_id, folder_path, uid, idx, name, mime, size, section, ext, bucket, keywords) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    account_id,
                    folder_path,
                    uid,
                    m.idx,
                    &m.name,
                    &m.mime,
                    m.size as i64,
                    &m.section,
                    crate::models::ext_of(&m.name),
                    crate::models::type_bucket(&m.name),
                    crate::models::type_keywords(&m.name),
                ],
            ) {
                tracing::warn!("cache save_attachment_meta failed: {e}");
            }
        }
        let _ = self.conn.execute(
            "INSERT OR IGNORE INTO attachment_scan (account_id, folder_path, uid) VALUES (?1, ?2, ?3)",
            params![account_id, folder_path, uid],
        );
    }

    /// The next `limit` messages in a folder that carry an attachment and have
    /// not been scanned yet, newest first — the gallery's backfill work queue.
    pub fn unscanned_attachment_uids(
        &self,
        account_id: u32,
        folder_path: &str,
        limit: u32,
    ) -> Vec<u32> {
        let run = || -> rusqlite::Result<Vec<u32>> {
            let mut stmt = self.conn.prepare(
                "SELECT m.uid FROM messages m \
                 WHERE m.account_id = ?1 AND m.folder_path = ?2 AND m.has_attachment = 1 \
                   AND NOT EXISTS (SELECT 1 FROM attachment_scan s \
                       WHERE s.account_id = m.account_id AND s.folder_path = m.folder_path \
                         AND s.uid = m.uid) \
                 ORDER BY m.ts DESC LIMIT ?3",
            )?;
            let rows = stmt.query_map(params![account_id, folder_path, limit], |r| r.get(0))?;
            rows.collect()
        };
        run().unwrap_or_else(|e| {
            tracing::warn!("cache unscanned_attachment_uids failed: {e}");
            Vec::new()
        })
    }

    /// How many attachment-carrying messages in a folder are still unscanned —
    /// what the gallery reports as work outstanding.
    pub fn unscanned_attachment_count(&self, account_id: u32, folder_path: &str) -> u32 {
        self.conn
            .query_row(
                "SELECT COUNT(*) FROM messages m \
                 WHERE m.account_id = ?1 AND m.folder_path = ?2 AND m.has_attachment = 1 \
                   AND NOT EXISTS (SELECT 1 FROM attachment_scan s \
                       WHERE s.account_id = m.account_id AND s.folder_path = m.folder_path \
                         AND s.uid = m.uid)",
                params![account_id, folder_path],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0) as u32
    }

    pub fn load_attachments(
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
                    data: row.get(1)?,
                })
            })?;
            rows.collect()
        };
        run().unwrap_or_else(|e| {
            tracing::warn!("cache load_attachments failed: {e}");
            Vec::new()
        })
    }

    pub fn save_attachments(
        &self,
        account_id: u32,
        folder_path: &str,
        uid: u32,
        items: &[Attachment],
    ) {
        let run = || -> rusqlite::Result<()> {
            let tx = self.conn.unchecked_transaction()?;
            tx.execute(
                "DELETE FROM attachments WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
                params![account_id, folder_path, uid],
            )?;
            for (i, a) in items.iter().enumerate() {
                tx.execute(
                    "INSERT INTO attachments (account_id, folder_path, uid, idx, name, data)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![account_id, folder_path, uid, i as i64, a.name, a.data],
                )?;
            }
            tx.commit()
        };
        if let Err(e) = run() {
            tracing::warn!("cache save_attachments failed: {e}");
        }
    }

    /// Mark a message's attachments as fetched (even if it turned out to have
    /// none), so the background prefetch never re-downloads it to re-check.
    pub fn mark_attachments_checked(&self, account_id: u32, folder_path: &str, uid: u32) {
        let _ = self.conn.execute(
            "INSERT OR IGNORE INTO attachments_checked (account_id, folder_path, uid) VALUES (?1, ?2, ?3)",
            params![account_id, folder_path, uid],
        );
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
    pub fn attachments_checked(&self, account_id: u32, folder_path: &str, uid: u32) -> bool {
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

    pub fn set_unread(&self, account_id: u32, folder_path: &str, uid: u32, unread: bool) {
        let _ = self.conn.execute(
            "UPDATE messages SET unread = ?1 WHERE account_id = ?2 AND folder_path = ?3 AND uid = ?4",
            params![unread, account_id, folder_path, uid],
        );
    }

    /// Record recipients the user has sent to, so they autocomplete even before
    /// the Sent folder syncs. Each send bumps the address's frequency. The app
    /// records at the moment of sending, whatever route the message then
    /// takes (straight out, the Outbox, Send Later).
    pub fn record_addresses(&self, entries: &[(String, String)]) {
        for (name, email) in entries {
            let email = email.trim().to_lowercase();
            if email.is_empty() || !email.contains('@') {
                continue;
            }
            if let Err(e) = self.conn.execute(
                "INSERT INTO addresses(email, name, count) VALUES(?1, ?2, 1) \
                 ON CONFLICT(email) DO UPDATE SET count = count + 1, \
                   name = CASE WHEN excluded.name <> '' THEN excluded.name ELSE addresses.name END",
                params![email, name.trim()],
            ) {
                tracing::warn!("could not record recipient {email}: {e}");
            }
        }
    }

    // -----------------------------------------------------------------------
    // Outbox: messages that could not be sent yet
    // -----------------------------------------------------------------------

    /// Queue a message that failed to send. Returns its Outbox id.
    #[allow(clippy::too_many_arguments)]
    pub fn queue_outbox(
        &self,
        account_id: u32,
        from_addr: &str,
        rcpts: &[String],
        recipients: &str,
        subject: &str,
        preview: &str,
        raw: &[u8],
        sent_path: Option<&str>,
        error: &str,
        send_at: Option<i64>,
    ) -> Option<u32> {
        self.queue_outbox_replacing(
            account_id, from_addr, rcpts, recipients, subject, preview, raw, sent_path, error,
            send_at, None,
        )
    }

    /// Atomically queue and retire a superseded ready intent owned by this
    /// account. Held refused/uncertain/in-flight/accepted rows cannot be replaced:
    /// editing them must not bypass their duplicate-send review requirement.
    /// A failure preserves the old bytes and creates no new ready intent.
    #[allow(clippy::too_many_arguments)]
    pub fn queue_outbox_replacing(
        &self,
        account_id: u32,
        from_addr: &str,
        rcpts: &[String],
        recipients: &str,
        subject: &str,
        preview: &str,
        raw: &[u8],
        sent_path: Option<&str>,
        error: &str,
        send_at: Option<i64>,
        replaces: Option<u32>,
    ) -> Option<u32> {
        let queued_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let run = || -> rusqlite::Result<u32> {
            let tx = rusqlite::Transaction::new_unchecked(
                &self.conn,
                rusqlite::TransactionBehavior::Immediate,
            )?;
            if let Some(old) = replaces {
                let replaceable: bool = tx.query_row(
                    "SELECT EXISTS (SELECT 1 FROM outbox o JOIN outbox_delivery d ON d.account_id = o.account_id AND d.outbox_id = o.id WHERE o.account_id = ?1 AND o.id = ?2 AND d.state = 'ready')",
                    params![account_id, old], |r| r.get(0),
                )?;
                if !replaceable {
                    return Err(rusqlite::Error::InvalidParameterName(
                        "superseded outbox item is not replaceable in this account".into(),
                    ));
                }
            }
            tx.execute(
                "INSERT INTO outbox(account_id, from_addr, rcpts, recipients, subject, preview, raw, sent_path, queued_at, attempts, last_error, send_at) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 1, ?10, ?11)",
                params![account_id, from_addr, rcpts.join("\n"), recipients, subject, preview, raw, sent_path, queued_at, error, send_at],
            )?;
            let id = u32::try_from(tx.last_insert_rowid())
                .map_err(|_| rusqlite::Error::InvalidParameterName("outbox ID exhausted".into()))?;
            tx.execute(
                "INSERT INTO outbox_delivery(account_id, outbox_id, state) VALUES (?1, ?2, 'ready')",
                params![account_id, id],
            )?;
            if let Some(old) = replaces {
                tx.execute(
                    "DELETE FROM outbox WHERE account_id = ?1 AND id = ?2",
                    params![account_id, old],
                )?;
            }
            tx.commit()?;
            Ok(id)
        };
        run()
            .map_err(|e| tracing::warn!("could not queue the message: {e}"))
            .ok()
    }

    /// All durable items, including held uncertain/accepted sends. This is a
    /// UI view, NOT permission to transmit. Existing GTK shape is preserved.
    pub fn outbox_items(&self, account_id: u32) -> Vec<crate::models::OutboxItem> {
        self.read_outbox(account_id, false).unwrap_or_else(|e| {
            tracing::warn!("could not read the outbox: {e}");
            Vec::new()
        })
    }

    /// Eligible delivery intents only; missing state, in-flight, uncertain,
    /// refused and accepted rows are never implicitly retried. The worker
    /// still owns scheduling and must claim each intent before SMTP.
    pub fn outbox_ready_items(
        &self,
        account_id: u32,
    ) -> rusqlite::Result<Vec<crate::models::OutboxItem>> {
        self.read_outbox(account_id, true)
    }

    fn read_outbox(
        &self,
        account_id: u32,
        ready_only: bool,
    ) -> rusqlite::Result<Vec<crate::models::OutboxItem>> {
        let mut stmt = self.conn.prepare(
            "SELECT o.id, o.account_id, o.from_addr, o.rcpts, o.recipients, o.subject, o.preview, o.raw,
             o.sent_path, o.queued_at, o.attempts, o.last_error, o.send_at, COALESCE(d.state, 'uncertain')
             FROM outbox o LEFT JOIN outbox_delivery d ON d.account_id = o.account_id AND d.outbox_id = o.id
             WHERE o.account_id = ?1 AND (?2 = 0 OR d.state = 'ready') ORDER BY o.queued_at, o.id",
        )?;
        let rows = stmt.query_map(params![account_id, ready_only], |r| {
            let rcpts: String = r.get(3)?;
            let error: String = r.get(11)?;
            let state: String = r.get(13)?;
            let notice = match state.as_str() {
                "ready" => "",
                "accepted" => "SMTP accepted; retained local copy. Do not resend.",
                "refused" => "Delivery refused; review required before retry.",
                _ => "Delivery uncertain; may already have been accepted. Review required before retry.",
            };
            Ok(crate::models::OutboxItem {
                id: r.get(0)?,
                account_id: r.get(1)?,
                from_addr: r.get(2)?,
                rcpts: rcpts.lines().map(str::to_string).collect(),
                recipients: r.get(4)?,
                subject: r.get(5)?,
                preview: r.get(6)?,
                raw: r.get(7)?,
                sent_path: r.get(8)?,
                queued_at: r.get(9)?,
                attempts: r.get(10)?,
                last_error: if notice.is_empty() { error } else if error.is_empty() {
                    notice.to_string()
                } else { format!("{notice} {error}") },
                send_at: r.get(12)?,
                phase: match state.as_str() {
                    "ready" => crate::models::OutboxPhase::Ready,
                    "in_flight" => crate::models::OutboxPhase::InFlight,
                    "accepted" => crate::models::OutboxPhase::Accepted,
                    "refused" => crate::models::OutboxPhase::Refused,
                    _ => crate::models::OutboxPhase::Uncertain,
                },
            })
        })?;
        rows.collect()
    }

    /// Cancel only the exact ready intent while it is still unclaimed.
    pub fn cancel_queued_outbox(
        &self,
        account: u32,
        id: u32,
        at: Option<i64>,
        now: i64,
    ) -> rusqlite::Result<bool> {
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        let canceled = tx.execute("DELETE FROM outbox WHERE account_id = ?1 AND id = ?2 AND ((?3 IS NULL AND send_at IS NULL) OR (send_at = ?3 AND send_at > ?4)) AND EXISTS (SELECT 1 FROM outbox_delivery d WHERE d.account_id = outbox.account_id AND d.outbox_id = outbox.id AND d.state = 'ready')",
            params![account, id, at, now])? == 1;
        tx.commit()?;
        Ok(canceled)
    }

    /// Persisted delivery phase; absent rows return None, absent side-state is
    /// conservatively uncertain. In-flight is held uncertainty after a crash.
    pub fn outbox_delivery_state(
        &self,
        account_id: u32,
        id: u32,
    ) -> rusqlite::Result<Option<String>> {
        self.conn.query_row(
            "SELECT COALESCE(d.state, 'uncertain') FROM outbox o LEFT JOIN outbox_delivery d ON d.account_id = o.account_id AND d.outbox_id = o.id WHERE o.account_id = ?1 AND o.id = ?2",
            params![account_id, id], |r| r.get(0),
        ).optional()
    }

    /// Atomic ready -> in-flight durable claim. Only true permits SMTP.
    /// Errors or false require the caller to stop before transmission.
    pub fn mark_outbox_before_transmission(
        &self,
        account_id: u32,
        id: u32,
    ) -> rusqlite::Result<bool> {
        self.transition_outbox(account_id, id, "ready", "in_flight", "", true)
    }

    /// SMTP accepted (not proof of delivery). Persist before Sent append or
    /// deletion; retain raw if saving the Sent copy fails.
    pub fn mark_outbox_accepted(&self, account_id: u32, id: u32) -> rusqlite::Result<bool> {
        self.transition_outbox(account_id, id, "in_flight", "accepted", "", false)
    }

    /// Permanent explicit refusal; held until user review.
    pub fn mark_outbox_refused(
        &self,
        account_id: u32,
        id: u32,
        error: &str,
    ) -> rusqlite::Result<bool> {
        self.transition_outbox(account_id, id, "in_flight", "refused", error, false)
    }

    /// Unknown submission outcome. Never release this via ordinary Retry.
    pub fn mark_outbox_uncertain(
        &self,
        account_id: u32,
        id: u32,
        error: &str,
    ) -> rusqlite::Result<bool> {
        self.transition_outbox(account_id, id, "in_flight", "uncertain", error, false)
    }

    /// Only a definite pre-acceptance transient failure may return to ready.
    /// Do not call for an IO/timeout whose SMTP phase is unknown.
    pub fn mark_outbox_retryable(
        &self,
        account_id: u32,
        id: u32,
        error: &str,
    ) -> rusqlite::Result<bool> {
        self.transition_outbox(account_id, id, "in_flight", "ready", error, false)
    }

    fn transition_outbox(
        &self,
        account_id: u32,
        id: u32,
        from: &str,
        to: &str,
        error: &str,
        attempt: bool,
    ) -> rusqlite::Result<bool> {
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        let changed = tx.execute(
            "UPDATE outbox_delivery SET state = ?4 WHERE account_id = ?1 AND outbox_id = ?2 AND state = ?3 AND EXISTS (SELECT 1 FROM outbox WHERE account_id = ?1 AND id = ?2)",
            params![account_id, id, from, to],
        )? == 1;
        if changed {
            tx.execute(
                "UPDATE outbox SET last_error = ?3, attempts = attempts + ?4 WHERE account_id = ?1 AND id = ?2",
                params![account_id, id, error, i64::from(attempt)],
            )?;
        }
        tx.commit()?;
        Ok(changed)
    }

    /// Release a held intent ONLY after informed user review acknowledging
    /// duplicate-send risk. Ordinary Retry must NOT call this. Accepted rows
    /// cannot be released. The account's send lane MUST be quiescent before
    /// review releases an in-flight item; these compatibility APIs do not carry
    /// attempt tokens. There is no timer or restart reset.
    pub fn retry_outbox_after_review(&self, account_id: u32, id: u32) -> rusqlite::Result<bool> {
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        // Side-state missing on a retained row is uncertainty, not readiness.
        tx.execute(
            "INSERT OR IGNORE INTO outbox_delivery(account_id, outbox_id, state) SELECT account_id, id, 'uncertain' FROM outbox WHERE account_id = ?1 AND id = ?2",
            params![account_id, id],
        )?;
        let changed = tx.execute(
            "UPDATE outbox_delivery SET state = 'ready' WHERE account_id = ?1 AND outbox_id = ?2 AND state IN ('in_flight', 'uncertain', 'refused') AND EXISTS (SELECT 1 FROM outbox WHERE account_id = ?1 AND id = ?2)",
            params![account_id, id],
        )? == 1;
        if changed {
            tx.execute(
                "UPDATE outbox SET last_error = '' WHERE account_id = ?1 AND id = ?2",
                params![account_id, id],
            )?;
        }
        tx.commit()?;
        Ok(changed)
    }

    /// Account-scoped discard/retirement; deletion trigger removes side-state
    /// in the same SQL transaction. Active in-flight intents cannot be deleted,
    /// even by another writer. Worker acceptance must be persisted first.
    pub fn delete_outbox_scoped(&self, account_id: u32, id: u32) -> rusqlite::Result<bool> {
        Ok(self.conn.execute(
            "DELETE FROM outbox WHERE account_id = ?1 AND id = ?2 AND NOT EXISTS (SELECT 1 FROM outbox_delivery d WHERE d.account_id = outbox.account_id AND d.outbox_id = outbox.id AND d.state = 'in_flight')",
            params![account_id, id],
        )? == 1)
    }

    /// Correct a message's attachment flag once its body has proved the answer,
    /// so the paperclip survives a restart rather than being re-guessed.
    pub fn set_has_attachment(&self, account_id: u32, folder_path: &str, uid: u32, has: bool) {
        let _ = self.conn.execute(
            "UPDATE messages SET has_attachment = ?4 \
             WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
            params![account_id, folder_path, uid, has],
        );
    }

    /// Drop a queued message — it went out, or the user discarded it.
    pub fn delete_outbox(&self, id: u32) {
        let _ = self
            .conn
            .execute("DELETE FROM outbox WHERE id = ?1", params![id]);
    }

    /// Record another failed attempt, so the list can say what went wrong.
    pub fn record_outbox_failure(&self, id: u32, error: &str) {
        let _ = self.conn.execute(
            "UPDATE outbox SET attempts = attempts + 1, last_error = ?2 WHERE id = ?1",
            params![id, error],
        );
    }

    /// Account- and `List-Id`-scoped mailing-list subscriptions since `since_ts`
    /// (inbound folders only), keyed strictly by `(account_id, list_key)` so two
    /// accounts or a newsletter and invoice from the same sender never merge.
    pub fn subscription_senders(&self, since_ts: i64) -> Vec<SubscriptionSender> {
        use std::collections::{BTreeMap, HashMap, HashSet};

        struct GroupAcc {
            account_id: u32,
            address: String,
            name: String,
            list_id: String,
            count: u32,
            last_ts: i64,
            unsubscribe: Option<String>,
            unsubscribe_in_headers: bool,
            has_route: bool,
            folders: Vec<String>,
            seen_folders: HashSet<String>,
            sample_subjects: Vec<String>,
            seen_subjects: HashSet<String>,
            seen_msg_ids: HashSet<String>,
            seen_folder_uids: HashSet<(String, u32)>,
            messages: Vec<SubscriptionMessageRef>,
        }

        fn extract_emails_lower(raw: &str) -> Vec<String> {
            raw.split(|c: char| {
                c.is_whitespace() || matches!(c, ',' | ';' | '<' | '>' | '"' | '\'' | '(' | ')')
            })
            .filter(|tok| tok.contains('@') && tok.len() >= 3)
            .map(|tok| tok.to_ascii_lowercase())
            .collect()
        }

        let sql = "SELECT m.account_id, lower(m.from_addr), m.from_name, m.folder_path, m.uid, \
                          m.message_id, m.subject, m.preview, m.ts, sc.unsubscribe \
                   FROM messages m \
                   JOIN sender_checks sc \
                     ON sc.account_id = m.account_id \
                    AND sc.folder_path = m.folder_path \
                    AND sc.uid = m.uid \
                   WHERE m.ts >= ?1 AND m.from_addr LIKE '%@%' \
                     AND sc.unsubscribe NOT IN ('', 'null') \
                     AND lower(m.folder_path) NOT LIKE '%sent%' AND lower(m.folder_path) NOT LIKE '%draft%' \
                     AND lower(m.folder_path) NOT LIKE '%trash%' AND lower(m.folder_path) NOT LIKE '%spam%' \
                     AND lower(m.folder_path) NOT LIKE '%junk%' AND lower(m.folder_path) NOT LIKE '%outbox%' \
                   ORDER BY m.ts DESC \
                   LIMIT 4000";
        let Ok(mut stmt) = self.conn.prepare(sql) else {
            return Vec::new();
        };
        let rows: Vec<(
            u32,
            String,
            String,
            String,
            u32,
            String,
            String,
            String,
            i64,
            String,
        )> = stmt
            .query_map([since_ts], |r| {
                Ok((
                    r.get(0)?,
                    r.get::<_, String>(1).unwrap_or_default(),
                    r.get::<_, String>(2).unwrap_or_default(),
                    r.get::<_, String>(3).unwrap_or_default(),
                    r.get(4)?,
                    r.get::<_, String>(5).unwrap_or_default(),
                    r.get::<_, String>(6).unwrap_or_default(),
                    r.get::<_, String>(7).unwrap_or_default(),
                    r.get(8)?,
                    r.get::<_, String>(9).unwrap_or_default(),
                ))
            })
            .map(|it| it.flatten().collect())
            .unwrap_or_default();

        let mut groups: BTreeMap<(u32, String), GroupAcc> = BTreeMap::new();
        let mut sender_keys: HashSet<(u32, String)> = HashSet::new();
        let mut accounts: HashSet<u32> = HashSet::new();

        for (
            account_id,
            address,
            from_name,
            folder_path,
            uid,
            message_id,
            subject,
            preview,
            ts,
            unsub_json,
        ) in rows
        {
            let Ok(parsed) = serde_json::from_str::<crate::models::Unsubscribe>(&unsub_json) else {
                continue;
            };
            let list_id = parsed.list_id.trim().to_ascii_lowercase();
            let row_has_route = parsed.one_click.is_some()
                || parsed.mailto.is_some()
                || parsed.web.is_some()
                || parsed.reply.is_some();
            if list_id.is_empty() && !row_has_route {
                continue;
            }
            let list_key = if list_id.is_empty() {
                format!("from:{address}")
            } else {
                format!("list:{list_id}")
            };

            accounts.insert(account_id);
            sender_keys.insert((account_id, address.clone()));

            let entry = groups
                .entry((account_id, list_key))
                .or_insert_with(|| GroupAcc {
                    account_id,
                    address: address.clone(),
                    name: String::new(),
                    list_id: list_id.clone(),
                    count: 0,
                    last_ts: ts,
                    unsubscribe: None,
                    unsubscribe_in_headers: false,
                    has_route: false,
                    folders: Vec::new(),
                    seen_folders: HashSet::new(),
                    sample_subjects: Vec::new(),
                    seen_subjects: HashSet::new(),
                    seen_msg_ids: HashSet::new(),
                    seen_folder_uids: HashSet::new(),
                    messages: Vec::new(),
                });

            if ts > entry.last_ts {
                entry.last_ts = ts;
            }
            if entry.name.is_empty() && !from_name.trim().is_empty() {
                entry.name = from_name.trim().to_owned();
            }
            let replace_unsub = match (
                &entry.unsubscribe,
                parsed.in_headers,
                entry.unsubscribe_in_headers,
            ) {
                (None, _, _) => true,
                (Some(_), true, false) => true,
                (Some(_), same_hdr, cur_hdr) if same_hdr == cur_hdr => {
                    row_has_route && !entry.has_route
                }
                _ => false,
            };
            if replace_unsub {
                entry.unsubscribe = Some(unsub_json);
                entry.unsubscribe_in_headers = parsed.in_headers;
                entry.has_route = row_has_route;
            }

            if entry.seen_folders.insert(folder_path.clone()) {
                entry.folders.push(folder_path.clone());
            }
            let trimmed_subject = subject.trim();
            if !trimmed_subject.is_empty()
                && entry.sample_subjects.len() < 3
                && entry
                    .seen_subjects
                    .insert(trimmed_subject.to_ascii_lowercase())
            {
                entry.sample_subjects.push(trimmed_subject.to_owned());
            }

            let is_new_copy = entry.seen_folder_uids.insert((folder_path.clone(), uid));
            if is_new_copy {
                let is_unique_msg = if message_id.trim().is_empty() {
                    true
                } else {
                    entry
                        .seen_msg_ids
                        .insert(message_id.trim().to_ascii_lowercase())
                };
                if is_unique_msg {
                    entry.count = entry.count.saturating_add(1);
                }
                entry.messages.push(SubscriptionMessageRef {
                    folder_path,
                    uid,
                    message_id,
                    subject,
                    preview,
                });
            }
        }

        if groups.is_empty() {
            return Vec::new();
        }

        // Collect other inbound messages from the same `(account_id, from_addr)` so
        // callers can flag protected receipts/invoices that will not be touched.
        let mut all_sender_msgs: HashMap<(u32, String), Vec<SubscriptionMessageRef>> =
            HashMap::new();
        let other_sql = "SELECT m.account_id, lower(m.from_addr), m.folder_path, m.uid, \
                                m.message_id, m.subject, m.preview \
                         FROM messages m \
                         WHERE m.ts >= ?1 AND m.from_addr LIKE '%@%' \
                           AND lower(m.folder_path) NOT LIKE '%sent%' AND lower(m.folder_path) NOT LIKE '%draft%' \
                           AND lower(m.folder_path) NOT LIKE '%trash%' AND lower(m.folder_path) NOT LIKE '%spam%' \
                           AND lower(m.folder_path) NOT LIKE '%junk%' AND lower(m.folder_path) NOT LIKE '%outbox%' \
                         ORDER BY m.ts DESC \
                         LIMIT 6000";
        if let Ok(mut other_stmt) = self.conn.prepare(other_sql) {
            if let Ok(iter) = other_stmt.query_map([since_ts], |r| {
                Ok((
                    r.get::<_, u32>(0)?,
                    r.get::<_, String>(1).unwrap_or_default(),
                    r.get::<_, String>(2).unwrap_or_default(),
                    r.get::<_, u32>(3)?,
                    r.get::<_, String>(4).unwrap_or_default(),
                    r.get::<_, String>(5).unwrap_or_default(),
                    r.get::<_, String>(6).unwrap_or_default(),
                ))
            }) {
                for (account_id, addr, folder_path, uid, message_id, subject, preview) in
                    iter.flatten()
                {
                    if !sender_keys.contains(&(account_id, addr.clone())) {
                        continue;
                    }
                    let bucket = all_sender_msgs.entry((account_id, addr)).or_default();
                    if bucket.len() < 64 {
                        bucket.push(SubscriptionMessageRef {
                            folder_path,
                            uid,
                            message_id,
                            subject,
                            preview,
                        });
                    }
                }
            }
        }

        // Compute last human interaction timestamp per `(account_id, sender_addr)` from Sent folders.
        let mut last_sent_to: HashMap<(u32, String), i64> = HashMap::new();
        let sent_sql = "SELECT account_id, recipients, cc, ts \
                        FROM messages \
                        WHERE lower(folder_path) LIKE '%sent%' \
                        ORDER BY ts DESC \
                        LIMIT 2000";
        if let Ok(mut sent_stmt) = self.conn.prepare(sent_sql) {
            if let Ok(iter) = sent_stmt.query_map([], |r| {
                Ok((
                    r.get::<_, u32>(0)?,
                    r.get::<_, String>(1).unwrap_or_default(),
                    r.get::<_, String>(2).unwrap_or_default(),
                    r.get::<_, i64>(3)?,
                ))
            }) {
                for (account_id, recipients, cc, ts) in iter.flatten() {
                    if !accounts.contains(&account_id) {
                        continue;
                    }
                    for addr in extract_emails_lower(&recipients)
                        .into_iter()
                        .chain(extract_emails_lower(&cc))
                    {
                        if sender_keys.contains(&(account_id, addr.clone())) {
                            last_sent_to
                                .entry((account_id, addr))
                                .and_modify(|prev| {
                                    if ts > *prev {
                                        *prev = ts;
                                    }
                                })
                                .or_insert(ts);
                        }
                    }
                }
            }
        }

        let mut ranked: Vec<(bool, SubscriptionSender)> = groups
            .into_values()
            .map(|g| {
                let other_msgs = all_sender_msgs
                    .get(&(g.account_id, g.address.clone()))
                    .map(|list| {
                        list.iter()
                            .filter(|m| {
                                !g.seen_folder_uids.contains(&(m.folder_path.clone(), m.uid))
                            })
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default();
                let last_human_interaction_ts = last_sent_to
                    .get(&(g.account_id, g.address.clone()))
                    .copied();
                (
                    g.has_route,
                    SubscriptionSender {
                        address: g.address,
                        name: g.name,
                        account_id: g.account_id,
                        list_id: g.list_id,
                        count: g.count,
                        last_ts: g.last_ts,
                        unsubscribe: g.unsubscribe,
                        folders: g.folders,
                        sample_subjects: g.sample_subjects,
                        messages: g.messages,
                        same_sender_other_messages: other_msgs,
                        last_human_interaction_ts,
                    },
                )
            })
            .collect();

        ranked.sort_by(|(a_route, a), (b_route, b)| {
            b_route
                .cmp(a_route)
                .then(b.count.cmp(&a.count))
                .then(b.last_ts.cmp(&a.last_ts))
                .then(a.account_id.cmp(&b.account_id))
                .then(a.list_id.cmp(&b.list_id))
                .then(a.address.cmp(&b.address))
        });
        ranked.truncate(400);
        ranked.into_iter().map(|(_, s)| s).collect()
    }

    /// Aggregate every address seen in stored mail (senders received +
    /// recipients sent/recorded), as (name, email, frequency), most-frequent first.
    pub fn address_history(&self) -> Vec<(String, String, u32)> {
        use std::collections::HashMap;
        let mut counts: HashMap<String, (String, u32)> = HashMap::new();
        fn bump(counts: &mut HashMap<String, (String, u32)>, name: &str, email: &str, n: u32) {
            let email = email.trim();
            if email.is_empty() || !email.contains('@') {
                return;
            }
            let key = email.to_lowercase();
            let entry = counts.entry(key).or_insert_with(|| (String::new(), 0));
            entry.1 += n;
            if entry.0.is_empty() && !name.trim().is_empty() && name.trim() != email {
                entry.0 = name.trim().to_string();
            }
            if entry.0.is_empty() {
                entry.0 = email.to_string();
            }
        }

        if let Ok(mut stmt) = self
            .conn
            .prepare("SELECT from_name, from_addr, recipients, cc FROM messages")
        {
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0).unwrap_or_default(),
                    r.get::<_, String>(1).unwrap_or_default(),
                    r.get::<_, String>(2).unwrap_or_default(),
                    r.get::<_, String>(3).unwrap_or_default(),
                ))
            });
            if let Ok(rows) = rows {
                for (from_name, from_addr, to, cc) in rows.flatten() {
                    bump(&mut counts, &from_name, &from_addr, 1);
                    for list in [to, cc] {
                        for addr in list.split(',') {
                            bump(&mut counts, addr.trim(), addr.trim(), 1);
                        }
                    }
                }
            }
        }

        if let Ok(mut stmt) = self
            .conn
            .prepare("SELECT name, email, count FROM addresses")
        {
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0).unwrap_or_default(),
                    r.get::<_, String>(1).unwrap_or_default(),
                    r.get::<_, u32>(2).unwrap_or(0),
                ))
            });
            if let Ok(rows) = rows {
                for (name, email, c) in rows.flatten() {
                    bump(&mut counts, &name, &email, c);
                }
            }
        }

        let mut out: Vec<(String, String, u32)> = counts
            .into_iter()
            .map(|(email, (name, n))| (name, email, n))
            .collect();
        out.sort_by(|a, b| b.2.cmp(&a.2));
        out
    }

    pub fn mark_folder_read(&self, account_id: u32, folder_path: &str) {
        let _ = self.conn.execute(
            "UPDATE messages SET unread = 0 WHERE account_id = ?1 AND folder_path = ?2",
            params![account_id, folder_path],
        );
    }

    pub fn set_starred(&self, account_id: u32, folder_path: &str, uid: u32, starred: bool) {
        let _ = self.conn.execute(
            "UPDATE messages SET starred = ?1 WHERE account_id = ?2 AND folder_path = ?3 AND uid = ?4",
            params![starred, account_id, folder_path, uid],
        );
    }

    /// Add or drop a keyword on a cached row (the server copy just changed).
    pub fn set_keyword(
        &self,
        account_id: u32,
        folder_path: &str,
        uid: u32,
        keyword: &str,
        add: bool,
    ) -> bool {
        let mut current = self.keywords_of(account_id, folder_path, uid);
        current.retain(|k| !k.eq_ignore_ascii_case(keyword));
        if add {
            current.push(keyword.to_string());
        }
        self.conn
            .execute(
                "UPDATE messages SET keywords = ?1 WHERE account_id = ?2 AND folder_path = ?3 AND uid = ?4",
                params![current.join(" "), account_id, folder_path, uid],
            )
            .is_ok_and(|n| n > 0)
    }

    /// The uids in one folder whose cached server-side keywords include
    /// `keyword` (the keyword re-sync of #166 diffs this against the
    /// server's own search).
    pub fn uids_with_keyword(&self, account_id: u32, folder_path: &str, keyword: &str) -> Vec<u32> {
        let needle = format!(" {} ", keyword.to_ascii_lowercase());
        let run = || -> rusqlite::Result<Vec<u32>> {
            let mut stmt = self.conn.prepare(
                "SELECT uid FROM messages \
                 WHERE account_id = ?1 AND folder_path = ?2 \
                   AND instr(' ' || lower(keywords) || ' ', ?3) > 0",
            )?;
            let rows = stmt.query_map(params![account_id, folder_path, needle], |r| r.get(0))?;
            rows.collect()
        };
        run().unwrap_or_default()
    }

    /// The server-side keywords cached for one message (local tags excluded).
    pub fn keywords_of(&self, account_id: u32, folder_path: &str, uid: u32) -> Vec<String> {
        self.conn
            .query_row(
                "SELECT keywords FROM messages WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
                params![account_id, folder_path, uid],
                |r| r.get::<_, String>(0),
            )
            .map(split_keywords)
            .unwrap_or_default()
    }

    /// Add or drop a tag kept in Hylki only (#71), for accounts whose server
    /// can't hold it: POP3, or IMAP without `\*` in PERMANENTFLAGS. Keyed by
    /// Message-ID so the tag follows the message between folders and
    /// survives a re-sync of the row.
    pub fn set_local_tag(&self, account_id: u32, message_id: &str, keyword: &str, add: bool) {
        if message_id.is_empty() {
            return;
        }
        let _ = if add {
            self.conn.execute(
                "INSERT OR IGNORE INTO local_tags (account_id, message_id, keyword) VALUES (?1, ?2, ?3)",
                params![account_id, message_id, keyword],
            )
        } else {
            self.conn.execute(
                "DELETE FROM local_tags WHERE account_id = ?1 AND message_id = ?2 AND lower(keyword) = lower(?3)",
                params![account_id, message_id, keyword],
            )
        };
    }

    /// Fold the account's locally-kept tags into freshly fetched summaries, so
    /// what the worker hands the app matches what a cache load would show.
    pub fn apply_local_tags(&self, account_id: u32, messages: &mut [Message]) {
        let run = || -> rusqlite::Result<Vec<(String, String)>> {
            let mut stmt = self
                .conn
                .prepare("SELECT message_id, keyword FROM local_tags WHERE account_id = ?1")?;
            let rows = stmt.query_map(params![account_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect()
        };
        let local = run().unwrap_or_default();
        if local.is_empty() {
            return;
        }
        for m in messages.iter_mut().filter(|m| !m.message_id.is_empty()) {
            for (_, kw) in local.iter().filter(|(id, _)| *id == m.message_id) {
                if !m.has_keyword(kw) {
                    m.keywords.push(kw.clone());
                }
            }
        }
    }

    /// How many cached messages of the account carry `keyword` (server or
    /// local), for the tag finder's report where the server itself gives no
    /// count (Microsoft 365 categories).
    pub fn count_with_keyword(&self, account_id: u32, keyword: &str) -> usize {
        let needle = format!(" {} ", keyword.to_ascii_lowercase());
        let sql = format!(
            "SELECT count(*) FROM messages \
             WHERE account_id = ?1 AND instr(' ' || lower({KEYWORDS_COL}) || ' ', ?2) > 0"
        );
        self.conn
            .query_row(&sql, params![account_id, needle], |row| {
                row.get::<_, i64>(0)
            })
            .map(|n| n.max(0) as usize)
            .unwrap_or(0)
    }

    /// Every cached message of the account carrying `keyword` — on the server
    /// or locally — newest first, with the folder each sits in. Backs the
    /// sidebar's tag views (#71); the caller maps paths to folder ids and
    /// drops the copies Gmail keeps per label.
    pub fn messages_with_keyword(&self, account_id: u32, keyword: &str) -> Vec<(String, Message)> {
        let needle = format!(" {} ", keyword.to_ascii_lowercase());
        let sql = format!(
            "SELECT folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, \
                    has_attachment, recipients, cc, message_id, references_, preview, reply_to, {KEYWORDS_COL}, importance, due \
             FROM messages \
             WHERE account_id = ?1 AND instr(' ' || lower({KEYWORDS_COL}) || ' ', ?2) > 0 \
             ORDER BY ts DESC LIMIT ?3"
        );
        let run = || -> rusqlite::Result<Vec<(String, Message)>> {
            let mut stmt = self.conn.prepare(&sql)?;
            let rows = stmt.query_map(params![account_id, needle, TAG_VIEW_LIMIT], |row| {
                let uid: u32 = row.get(1)?;
                let mut m = Message {
                    id: uid,
                    account_id,
                    folder_id: 0, // filled in by the caller, which knows the ids
                    uid,
                    from_name: row.get(2)?,
                    from_addr: row.get(3)?,
                    reply_to: row.get(15)?,
                    to: row.get(10)?,
                    cc: row.get(11)?,
                    subject: row.get(4)?,
                    preview: row.get(14)?,
                    body: String::new(),
                    date: row.get(5)?,
                    timestamp: row.get(6)?,
                    unread: row.get(7)?,
                    starred: row.get(8)?,
                    keywords: split_keywords(row.get(16)?),
                    has_attachment: row.get(9)?,
                    message_id: row.get(12)?,
                    references: row.get(13)?,
                    importance: crate::models::Importance::from_i64(row.get(17)?),
                    due: row.get(18)?,
                };
                m.scrub_nuls();
                Ok((row.get::<_, String>(0)?, m))
            })?;
            rows.collect()
        };
        run().unwrap_or_else(|e| {
            tracing::warn!("cache messages_with_keyword failed: {e}");
            Vec::new()
        })
    }

    /// Gmail files one message under every label it carries, and moving it
    /// to Trash or Spam takes all of them off: the copies cached under All
    /// Mail, Important and the rest are gone from the server too, but only
    /// the folder the move started in is ever told. Left behind, they put
    /// the conversation back together, as blank cards, the next time a
    /// reply arrived (#257). Drops every cached copy of the messages at
    /// `uids` in `from_path`, found by Message-ID, except the one in
    /// `keep_path` (where they went) and the rows in `from_path` itself,
    /// which the caller removes. Returns how many were dropped.
    pub fn drop_label_copies(
        &self,
        account_id: u32,
        from_path: &str,
        uids: &[u32],
        keep_path: &str,
    ) -> usize {
        if uids.is_empty() {
            return 0;
        }
        let mut copies: Vec<(String, u32)> = Vec::new();
        let Ok(mut msgid_stmt) = self.conn.prepare(
            "SELECT message_id FROM messages WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
        ) else {
            return 0;
        };
        let Ok(mut copy_stmt) = self.conn.prepare(
            "SELECT folder_path, uid FROM messages \
             WHERE account_id = ?1 AND message_id = ?2 AND folder_path <> ?3 AND folder_path <> ?4",
        ) else {
            return 0;
        };
        for uid in uids {
            let msgid: Option<String> = msgid_stmt
                .query_row(params![account_id, from_path, uid], |row| row.get(0))
                .ok();
            let Some(msgid) = msgid.filter(|m| !m.is_empty()) else {
                continue;
            };
            let found: Vec<(String, u32)> = copy_stmt
                .query_map(params![account_id, msgid, from_path, keep_path], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, u32>(1)?))
                })
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default();
            copies.extend(found);
        }
        drop(msgid_stmt);
        drop(copy_stmt);
        if copies.is_empty() {
            return 0;
        }
        if let Ok(tx) = self.conn.unchecked_transaction() {
            let del_msgs = tx.prepare(
                "DELETE FROM messages WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
            );
            let del_bodies = tx.prepare(
                "DELETE FROM bodies WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
            );
            let del_att = tx.prepare(
                "DELETE FROM attachments WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
            );
            let del_chk = tx.prepare(
                "DELETE FROM attachments_checked WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
            );
            if let (Ok(mut s1), Ok(mut s2), Ok(mut s3), Ok(mut s4)) =
                (del_msgs, del_bodies, del_att, del_chk)
            {
                for (path, uid) in &copies {
                    let _ = s1.execute(params![account_id, path, *uid]);
                    let _ = s2.execute(params![account_id, path, *uid]);
                    let _ = s3.execute(params![account_id, path, *uid]);
                    let _ = s4.execute(params![account_id, path, *uid]);
                }
            }
            let _ = tx.commit();
        }
        copies.len()
    }

    /// Batch-delete messages and their bodies/attachments in a single SQLite transaction.
    pub fn delete_messages_batch(&self, account_id: u32, folder_path: &str, uids: &[u32]) {
        if uids.is_empty() {
            return;
        }
        let Ok(tx) = self.conn.unchecked_transaction() else {
            for &uid in uids {
                self.delete_message(account_id, folder_path, uid);
            }
            return;
        };
        let del_msgs = tx.prepare(
            "DELETE FROM messages WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
        );
        let del_bodies = tx
            .prepare("DELETE FROM bodies WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3");
        let del_att = tx.prepare(
            "DELETE FROM attachments WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
        );
        let del_chk = tx.prepare(
            "DELETE FROM attachments_checked WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
        );
        if let (Ok(mut s1), Ok(mut s2), Ok(mut s3), Ok(mut s4)) =
            (del_msgs, del_bodies, del_att, del_chk)
        {
            for &uid in uids {
                let _ = s1.execute(params![account_id, folder_path, uid]);
                let _ = s2.execute(params![account_id, folder_path, uid]);
                let _ = s3.execute(params![account_id, folder_path, uid]);
                let _ = s4.execute(params![account_id, folder_path, uid]);
            }
        }
        let _ = tx.commit();
    }

    pub fn delete_message(&self, account_id: u32, folder_path: &str, uid: u32) {
        let _ = self.conn.execute(
            "DELETE FROM messages WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
            params![account_id, folder_path, uid],
        );
        let _ = self.conn.execute(
            "DELETE FROM bodies WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
            params![account_id, folder_path, uid],
        );
        let _ = self.conn.execute(
            "DELETE FROM attachments WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
            params![account_id, folder_path, uid],
        );
        let _ = self.conn.execute(
            "DELETE FROM attachments_checked WHERE account_id = ?1 AND folder_path = ?2 AND uid = ?3",
            params![account_id, folder_path, uid],
        );
    }
}

/// Compare folder lists ignoring the volatile id, but including unread counts so
/// a changed count re-emits the list and refreshes the sidebar badges.
pub fn folders_equal(a: &[Folder], b: &[Folder]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            x.path == y.path && x.name == y.name && x.kind == y.kind && x.unread == y.unread
        })
}

fn kind_to_i64(kind: FolderKind) -> i64 {
    match kind {
        FolderKind::Inbox => 0,
        FolderKind::Starred => 1,
        FolderKind::Sent => 2,
        FolderKind::Drafts => 3,
        FolderKind::Archive => 4,
        FolderKind::Junk => 5,
        FolderKind::Trash => 6,
        FolderKind::Custom => 7,
        // After Custom: the numbers are stored, and the older ones keep
        // their meaning.
        FolderKind::Templates => 8,
    }
}

fn kind_from_i64(v: i64) -> FolderKind {
    match v {
        0 => FolderKind::Inbox,
        1 => FolderKind::Starred,
        2 => FolderKind::Sent,
        3 => FolderKind::Drafts,
        4 => FolderKind::Archive,
        5 => FolderKind::Junk,
        6 => FolderKind::Trash,
        8 => FolderKind::Templates,
        _ => FolderKind::Custom,
    }
}

#[cfg(test)]
mod integrity_tests {
    use super::*;

    struct Fixture(std::path::PathBuf);
    impl Fixture {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "megamail-integrity-{}-{}-{}.db",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .unwrap();
            Self(path)
        }
        fn open(&self) -> Cache {
            Cache::open_at(&self.0).unwrap()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            for suffix in ["", "-wal", "-shm", "-journal"] {
                let _ = std::fs::remove_file(format!("{}{suffix}", self.0.display()));
            }
        }
    }

    fn queued(c: &Cache, account: u32) -> u32 {
        c.queue_outbox(
            account,
            "sender@example.test",
            &["recipient@example.test".into()],
            "Recipient",
            "Synthetic",
            "Preview",
            b"synthetic raw",
            Some("Sent"),
            "",
            None,
        )
        .unwrap()
    }

    fn seed_copy(c: &Cache, account: u32, folder: &str, uid: u32) {
        c.conn.execute("INSERT INTO messages(account_id, folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment) VALUES (?1, ?2, ?3, 'Sender', 'sender@example.test', 'Synthetic', '', 1, 1, 0, 1)", params![account, folder, uid]).unwrap();
        c.save_body(account, folder, uid, "synthetic cached body");
        c.conn.execute("INSERT INTO sender_checks(account_id, folder_path, uid, trust, summary, findings) VALUES (?1, ?2, ?3, 'unknown', '', '')", params![account, folder, uid]).unwrap();
        c.conn.execute("INSERT INTO attachments(account_id, folder_path, uid, idx, name, data) VALUES (?1, ?2, ?3, 0, 'fixture.txt', X'00')", params![account, folder, uid]).unwrap();
        c.conn.execute("INSERT INTO attachment_meta(account_id, folder_path, uid, idx, name) VALUES (?1, ?2, ?3, 0, 'fixture.txt')", params![account, folder, uid]).unwrap();
        for table in ["attachments_checked", "attachment_scan"] {
            c.conn
                .execute(
                    &format!(
                        "INSERT INTO {table}(account_id, folder_path, uid) VALUES (?1, ?2, ?3)"
                    ),
                    params![account, folder, uid],
                )
                .unwrap();
        }
    }

    fn copy_count(c: &Cache, table: &str, account: u32, folder: &str) -> i64 {
        c.conn
            .query_row(
                &format!("SELECT count(*) FROM {table} WHERE account_id = ?1 AND folder_path = ?2"),
                params![account, folder],
                |r| r.get(0),
            )
            .unwrap()
    }

    #[test]
    fn uid_validity_invalidates_remote_copies_not_siblings_outbox_or_local_drafts() {
        let c = Cache::in_memory().unwrap();
        for (account, folder, uid) in [
            (1, "INBOX", 7),
            (1, "Archive", 7),
            (2, "INBOX", 7),
            (1, "local://Drafts", 7),
            (1, "INBOX", 0),
        ] {
            seed_copy(&c, account, folder, uid);
        }
        let id = queued(&c, 1);
        c.conn
            .execute(
                "INSERT INTO local_tags VALUES (1, 'synthetic@id', 'keep')",
                [],
            )
            .unwrap();
        c.conn
            .execute("INSERT INTO refs_repair VALUES (1, 'INBOX', 8, 0)", [])
            .unwrap();
        let first = c.observe_uid_validity(1, "INBOX", 100).unwrap();
        assert!(first.invalidated);
        assert_eq!(first.generation, 1);
        for table in [
            "messages",
            "bodies",
            "sender_checks",
            "attachments",
            "attachments_checked",
            "attachment_meta",
            "attachment_scan",
        ] {
            assert_eq!(
                copy_count(&c, table, 1, "INBOX"),
                1,
                "UID zero local sentinel survives in {table}"
            );
            assert_eq!(copy_count(&c, table, 1, "Archive"), 1);
            assert_eq!(copy_count(&c, table, 2, "INBOX"), 1);
            assert_eq!(copy_count(&c, table, 1, "local://Drafts"), 1);
        }
        seed_copy(&c, 1, "INBOX", 7);
        assert!(!c.observe_uid_validity(1, "INBOX", 100).unwrap().invalidated);
        assert_eq!(copy_count(&c, "messages", 1, "INBOX"), 2);
        assert_eq!(
            c.observe_uid_validity(1, "INBOX", 200).unwrap().generation,
            2
        );
        assert_eq!(copy_count(&c, "messages", 1, "INBOX"), 1);
        assert_eq!(c.outbox_items(1)[0].id, id);
        assert_eq!(
            c.conn
                .query_row("SELECT count(*) FROM local_tags", [], |r| r
                    .get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            c.conn
                .query_row("SELECT count(*) FROM refs_repair", [], |r| r
                    .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert!(c.observe_uid_validity(1, "INBOX", 0).is_err());
        assert_eq!(c.mailbox_epoch(1, "INBOX").unwrap().uid_validity, Some(200));
    }

    #[test]
    fn failed_invalidation_rolls_back_every_copy_and_epoch_then_recovers() {
        let c = Cache::in_memory().unwrap();
        c.observe_uid_validity(1, "INBOX", 100).unwrap();
        seed_copy(&c, 1, "INBOX", 7);
        c.conn.execute_batch("CREATE TRIGGER fail_invalidation BEFORE DELETE ON attachment_meta BEGIN SELECT RAISE(ABORT, 'synthetic failure'); END;").unwrap();
        assert!(c.observe_uid_validity(1, "INBOX", 200).is_err());
        assert_eq!(c.mailbox_epoch(1, "INBOX").unwrap().uid_validity, Some(100));
        for table in [
            "messages",
            "bodies",
            "sender_checks",
            "attachments",
            "attachments_checked",
            "attachment_meta",
            "attachment_scan",
        ] {
            assert_eq!(
                copy_count(&c, table, 1, "INBOX"),
                1,
                "rollback preserved {table}"
            );
        }
        c.conn
            .execute_batch("DROP TRIGGER fail_invalidation;")
            .unwrap();
        assert_eq!(
            c.observe_uid_validity(1, "INBOX", 200).unwrap().generation,
            2
        );
    }

    #[test]
    fn durable_claim_is_scoped_and_held_after_restart_until_informed_review() {
        let fixture = Fixture::new();
        let c = fixture.open();
        let id = queued(&c, 1);
        let sibling = queued(&c, 2);
        assert!(!c.mark_outbox_before_transmission(2, id).unwrap());
        assert!(c.mark_outbox_before_transmission(1, id).unwrap());
        assert!(!c.mark_outbox_before_transmission(1, id).unwrap());
        c.observe_uid_validity(1, "INBOX", 300).unwrap();
        drop(c);
        let c = fixture.open();
        assert_eq!(c.mailbox_epoch(1, "INBOX").unwrap().generation, 1);
        assert!(c.outbox_ready_items(1).unwrap().is_empty());
        assert!(c.outbox_items(1)[0]
            .last_error
            .contains("Delivery uncertain"));
        assert_eq!(c.outbox_ready_items(2).unwrap()[0].id, sibling);
        assert!(c
            .mark_outbox_uncertain(1, id, "acknowledgment lost")
            .unwrap());
        assert!(!c.mark_outbox_retryable(1, id, "ordinary retry").unwrap());
        assert!(!c.retry_outbox_after_review(2, id).unwrap());
        assert!(c.retry_outbox_after_review(1, id).unwrap());
        assert!(c.mark_outbox_before_transmission(1, id).unwrap());
        assert!(c.mark_outbox_accepted(1, id).unwrap());
        drop(c);
        let c = fixture.open();
        assert_eq!(
            c.outbox_delivery_state(1, id).unwrap().as_deref(),
            Some("accepted")
        );
        assert!(!c.retry_outbox_after_review(1, id).unwrap());
        assert!(c.outbox_ready_items(1).unwrap().is_empty());
        assert_eq!(c.outbox_items(1)[0].raw, b"synthetic raw");
        assert!(!c.delete_outbox_scoped(2, id).unwrap());
        assert!(c.delete_outbox_scoped(1, id).unwrap());
        assert_eq!(c.outbox_delivery_state(1, id).unwrap(), None);
    }

    #[test]
    fn second_connection_cannot_claim_or_reset_an_active_durable_attempt() {
        let fixture = Fixture::new();
        let first = fixture.open();
        let id = queued(&first, 1);
        assert!(first.mark_outbox_before_transmission(1, id).unwrap());
        let second = fixture.open();
        assert!(!second.mark_outbox_before_transmission(1, id).unwrap());
        assert_eq!(
            second.outbox_delivery_state(1, id).unwrap().as_deref(),
            Some("in_flight")
        );
        assert!(second.outbox_ready_items(1).unwrap().is_empty());
        assert!(!second.delete_outbox_scoped(1, id).unwrap());
        assert_eq!(first.outbox_items(1)[0].raw, b"synthetic raw");
        assert_eq!(
            first.outbox_delivery_state(1, id).unwrap().as_deref(),
            Some("in_flight")
        );
        assert!(first
            .mark_outbox_uncertain(1, id, "transport ended without acknowledgment")
            .unwrap());
        assert!(second.delete_outbox_scoped(1, id).unwrap());
        assert!(first.outbox_items(1).is_empty());
        assert_eq!(first.outbox_delivery_state(1, id).unwrap(), None);
    }

    #[test]
    fn disk_full_outcome_write_keeps_in_flight_held_and_raw_recoverable() {
        let c = Cache::in_memory().unwrap();
        let id = queued(&c, 1);
        c.mark_outbox_before_transmission(1, id).unwrap();
        let pages: i64 = c
            .conn
            .query_row("PRAGMA page_count", [], |r| r.get(0))
            .unwrap();
        c.conn.pragma_update(None, "max_page_count", pages).unwrap();
        let error = c
            .mark_outbox_uncertain(1, id, &"x".repeat(1024 * 1024))
            .unwrap_err();
        assert_eq!(
            error.sqlite_error_code(),
            Some(rusqlite::ErrorCode::DiskFull)
        );
        assert_eq!(
            c.outbox_delivery_state(1, id).unwrap().as_deref(),
            Some("in_flight")
        );
        assert!(c.outbox_ready_items(1).unwrap().is_empty());
        assert_eq!(c.outbox_items(1)[0].raw, b"synthetic raw");
        assert!(c.outbox_items(1)[0]
            .last_error
            .contains("Delivery uncertain"));
    }

    #[test]
    fn definite_failure_can_retry_but_permanent_refusal_stays_held() {
        let c = Cache::in_memory().unwrap();
        let id = queued(&c, 1);
        c.mark_outbox_before_transmission(1, id).unwrap();
        assert!(c
            .mark_outbox_retryable(1, id, "explicit pre-acceptance 4xx")
            .unwrap());
        assert_eq!(c.outbox_ready_items(1).unwrap().len(), 1);
        c.mark_outbox_before_transmission(1, id).unwrap();
        assert!(c.mark_outbox_refused(1, id, "explicit 5xx").unwrap());
        assert!(c.outbox_ready_items(1).unwrap().is_empty());
        assert!(!c.mark_outbox_retryable(1, id, "ordinary retry").unwrap());
        assert!(c.outbox_items(1)[0].last_error.contains("Delivery refused"));
    }

    #[test]
    fn failed_delivery_state_transaction_preserves_ready_intent() {
        let c = Cache::in_memory().unwrap();
        let id = queued(&c, 1);
        c.conn.execute_batch("CREATE TRIGGER fail_attempt BEFORE UPDATE ON outbox BEGIN SELECT RAISE(ABORT, 'synthetic failure'); END;").unwrap();
        assert!(c.mark_outbox_before_transmission(1, id).is_err());
        assert_eq!(
            c.outbox_delivery_state(1, id).unwrap().as_deref(),
            Some("ready")
        );
        assert_eq!(c.outbox_ready_items(1).unwrap().len(), 1);
        c.conn.execute_batch("DROP TRIGGER fail_attempt;").unwrap();
        assert!(c.mark_outbox_before_transmission(1, id).unwrap());
    }

    #[test]
    fn replacement_is_atomic_and_cannot_bypass_unknown_or_other_account() {
        let c = Cache::in_memory().unwrap();
        let old = queued(&c, 1);
        let replace = |account| {
            c.queue_outbox_replacing(
                account,
                "sender@example.test",
                &["recipient@example.test".into()],
                "Recipient",
                "Replacement",
                "",
                b"new raw",
                None,
                "",
                None,
                Some(old),
            )
        };
        assert!(replace(2).is_none());
        c.conn.execute_batch("CREATE TRIGGER fail_replacement BEFORE DELETE ON outbox BEGIN SELECT RAISE(ABORT, 'synthetic failure'); END;").unwrap();
        assert!(replace(1).is_none());
        assert_eq!(c.outbox_ready_items(1).unwrap()[0].id, old);
        assert_eq!(c.outbox_items(1).len(), 1);
        c.conn
            .execute_batch("DROP TRIGGER fail_replacement;")
            .unwrap();
        c.mark_outbox_before_transmission(1, old).unwrap();
        c.mark_outbox_refused(1, old, "permanent refusal").unwrap();
        assert!(replace(1).is_none());
        c.retry_outbox_after_review(1, old).unwrap();
        c.mark_outbox_before_transmission(1, old).unwrap();
        assert!(replace(1).is_none());
        c.mark_outbox_uncertain(1, old, "lost ack").unwrap();
        assert!(replace(1).is_none());
        c.retry_outbox_after_review(1, old).unwrap();
        let new = replace(1).unwrap();
        assert_ne!(new, old);
        assert_eq!(c.outbox_items(1).len(), 1);
        assert_eq!(c.outbox_ready_items(1).unwrap()[0].raw, b"new raw");
        assert_eq!(c.outbox_delivery_state(1, old).unwrap(), None);
    }

    #[test]
    fn disk_full_queue_creates_no_partial_delivery_intent() {
        let c = Cache::in_memory().unwrap();
        let existing = queued(&c, 1);
        let pages: i64 = c
            .conn
            .query_row("PRAGMA page_count", [], |r| r.get(0))
            .unwrap();
        c.conn.pragma_update(None, "max_page_count", pages).unwrap();
        assert!(c
            .queue_outbox(
                1,
                "sender@example.test",
                &["recipient@example.test".into()],
                "Recipient",
                "Full",
                "",
                &vec![0; 1024 * 1024],
                None,
                "",
                None
            )
            .is_none());
        assert!(c
            .queue_outbox_replacing(
                1,
                "sender@example.test",
                &["recipient@example.test".into()],
                "Recipient",
                "Full replacement",
                "",
                &vec![0; 1024 * 1024],
                None,
                "",
                None,
                Some(existing)
            )
            .is_none());
        assert_eq!(c.outbox_items(1).len(), 1);
        assert_eq!(c.outbox_ready_items(1).unwrap()[0].id, existing);
        assert_eq!(c.outbox_items(1)[0].raw, b"synthetic raw");
        assert_eq!(
            c.conn
                .query_row("SELECT count(*) FROM outbox_delivery", [], |r| r
                    .get::<_, i64>(0))
                .unwrap(),
            1
        );
    }

    #[test]
    fn legacy_upgrade_preserves_headers_and_holds_ambiguous_outbox() {
        let fixture = Fixture::new();
        let c = fixture.open();
        seed_copy(&c, 1, "INBOX", 7);
        let id = queued(&c, 1);
        c.conn
            .execute_batch("DELETE FROM outbox_delivery; PRAGMA user_version = 20;")
            .unwrap();
        drop(c);
        let c = fixture.open();
        assert_eq!(
            c.conn
                .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            SCHEMA_VERSION
        );
        assert_eq!(copy_count(&c, "messages", 1, "INBOX"), 1);
        // v20 predates RENDER_VERSION 23: rendered bodies are rebuilt, headers kept.
        assert_eq!(copy_count(&c, "bodies", 1, "INBOX"), 0);
        assert_eq!(c.mailbox_epoch(1, "INBOX").unwrap().generation, 0);
        assert!(c.outbox_ready_items(1).unwrap().is_empty());
        assert_eq!(c.outbox_items(1)[0].id, id);
        assert!(c.outbox_items(1)[0]
            .last_error
            .contains("Delivery uncertain"));
    }

    #[test]
    fn failed_upgrade_rolls_back_schema_and_version_then_recovers() {
        let c = Cache::in_memory().unwrap();
        seed_copy(&c, 1, "INBOX", 7);
        let id = queued(&c, 1);
        c.conn.execute_batch("DELETE FROM outbox_delivery; ALTER TABLE outbox DROP COLUMN send_at; PRAGMA user_version = 20; CREATE TRIGGER fail_upgrade BEFORE INSERT ON outbox_delivery BEGIN SELECT RAISE(ABORT, 'synthetic failure'); END;").unwrap();
        assert!(Cache::initialize(&c.conn).is_err());
        assert_eq!(
            c.conn
                .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            20
        );
        assert_eq!(copy_count(&c, "messages", 1, "INBOX"), 1);
        assert_eq!(
            c.conn
                .query_row("SELECT id FROM outbox", [], |r| r.get::<_, u32>(0))
                .unwrap(),
            id
        );
        assert!(c.conn.prepare("SELECT send_at FROM outbox").is_err());
        c.conn.execute_batch("DROP TRIGGER fail_upgrade;").unwrap();
        Cache::initialize(&c.conn).unwrap();
        assert!(c.outbox_ready_items(1).unwrap().is_empty());
        assert_eq!(c.outbox_items(1)[0].raw, b"synthetic raw");
    }

    #[test]
    fn disk_full_upgrade_preserves_version_and_mail_then_recovers() {
        let conn = Connection::open_in_memory().unwrap();
        // Construct actual previous schema, not a separate migration model.
        conn.execute_batch(
            SCHEMA
                .split("CREATE TABLE IF NOT EXISTS mailbox_epochs")
                .next()
                .unwrap(),
        )
        .unwrap();
        conn.execute_batch("INSERT INTO outbox(account_id, from_addr, rcpts, recipients, subject, raw, queued_at) VALUES (1, 'sender@example.test', 'recipient@example.test', 'Recipient', 'Synthetic', X'0102', 1); PRAGMA user_version = 20;").unwrap();
        let pages: i64 = conn
            .query_row("PRAGMA page_count", [], |r| r.get(0))
            .unwrap();
        conn.pragma_update(None, "max_page_count", pages).unwrap();
        let error = Cache::initialize(&conn).unwrap_err();
        assert_eq!(
            error.sqlite_error_code(),
            Some(rusqlite::ErrorCode::DiskFull)
        );
        assert_eq!(
            conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            20
        );
        assert_eq!(
            conn.query_row("SELECT raw FROM outbox", [], |r| r.get::<_, Vec<u8>>(0))
                .unwrap(),
            vec![1, 2]
        );
        assert!(conn.prepare("SELECT * FROM mailbox_epochs").is_err());
        conn.pragma_update(None, "max_page_count", pages + 100)
            .unwrap();
        Cache::initialize(&conn).unwrap();
        let c = Cache { conn };
        assert!(c.outbox_ready_items(1).unwrap().is_empty());
        assert!(c.outbox_items(1)[0]
            .last_error
            .contains("Delivery uncertain"));
    }

    #[test]
    fn unsupported_or_future_schema_is_not_destructively_reset() {
        let c = Cache::in_memory().unwrap();
        seed_copy(&c, 1, "local://Drafts", 7);
        queued(&c, 1);
        for version in [0, 5, SCHEMA_VERSION + 1] {
            c.conn.pragma_update(None, "user_version", version).unwrap();
            assert!(Cache::initialize(&c.conn).is_err());
            assert_eq!(copy_count(&c, "bodies", 1, "local://Drafts"), 1);
            assert_eq!(c.outbox_items(1).len(), 1);
            assert_eq!(
                c.conn
                    .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                    .unwrap(),
                version
            );
        }
    }

    #[test]
    fn encrypted_blob_cleanup_precedes_old_verdict_removal() {
        let c = Cache::in_memory().unwrap();
        seed_copy(&c, 1, "INBOX", 7);
        c.conn
            .execute_batch(
                "UPDATE sender_checks SET pgp = 'synthetic marker'; PRAGMA user_version = 18;",
            )
            .unwrap();
        Cache::initialize(&c.conn).unwrap();
        assert_eq!(copy_count(&c, "attachments", 1, "INBOX"), 0);
        assert_eq!(copy_count(&c, "bodies", 1, "INBOX"), 0);
        assert_eq!(copy_count(&c, "messages", 1, "INBOX"), 1);
    }
}

#[cfg(test)]
mod tests {

    /// How long the conversation lookups take on a real cache (#259):
    /// `HYLKI_CACHE_TIMING=<copy of cache.db> cargo test --release --bin hylki
    /// cache::tests::thread_lookup_timing -- --ignored --nocapture`. Takes
    /// each account's newest 256 Message-IDs as one page of badges, and the
    /// newest reply's ids as one opened conversation.
    #[test]
    #[ignore]
    fn thread_lookup_timing() {
        let Ok(path) = std::env::var("HYLKI_CACHE_TIMING") else {
            return;
        };
        let c = Cache {
            conn: Connection::open(path).unwrap(),
        };
        let accounts: Vec<u32> = c
            .conn
            .prepare("SELECT DISTINCT account_id FROM messages")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .flatten()
            .collect();
        for account in accounts {
            let ids: Vec<String> = c
                .conn
                .prepare("SELECT message_id FROM messages WHERE account_id = ?1 AND message_id <> '' ORDER BY ts DESC LIMIT 256")
                .unwrap()
                .query_map([account], |r| r.get(0))
                .unwrap()
                .flatten()
                .collect();
            let groups: Vec<(String, Vec<String>)> =
                ids.iter().map(|i| (i.clone(), vec![i.clone()])).collect();
            let at = std::time::Instant::now();
            let found = c.thread_summaries(account, &groups).len();
            let page = at.elapsed();
            let open_ids: Vec<String> = ids.iter().take(3).cloned().collect();
            let at = std::time::Instant::now();
            let members = c.messages_by_thread_ids(account, &open_ids).len();
            println!(
                "account {account}: page of {} ids {page:.1?} ({found} groups), open {:.1?} ({members} members)",
                ids.len(),
                at.elapsed()
            );
        }
    }
    use super::*;

    #[test]
    fn background_reader_sees_wal_updates_without_writing() {
        let path = std::env::temp_dir().join(format!(
            "hylki-cache-reader-{}-{}.db",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        let cache = Cache {
            conn: Connection::open(&path).unwrap(),
        };
        cache.conn.execute_batch(SCHEMA).unwrap();
        cache
            .conn
            .pragma_update(None, "journal_mode", "WAL")
            .unwrap();
        cache.save_body(1, "INBOX", 42, "first");
        let reader = cache.read_connection().unwrap();
        assert_eq!(reader.load_body(1, "INBOX", 42).as_deref(), Some("first"));
        cache.save_body(1, "INBOX", 42, "updated");
        assert_eq!(reader.load_body(1, "INBOX", 42).as_deref(), Some("updated"));
        let error = reader.conn.execute("DELETE FROM bodies", []).unwrap_err();
        assert_eq!(
            error.sqlite_error_code(),
            Some(rusqlite::ErrorCode::ReadOnly)
        );
        drop(reader);
        drop(cache);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn message_pages_are_bounded_stable_and_folder_scoped() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        for uid in 1..=6 {
            add_msg(&c, "INBOX", uid, "Sender", "Page", uid as i64);
        }
        add_msg(&c, "Archive", 1, "Sender", "Page", 1);
        c.conn
            .execute(
                "INSERT INTO messages (account_id, folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment) \
                 VALUES (2, 'INBOX', 99, 'Sender', '', 'Page', '', 99, 0, 0, 0)",
                [],
            )
            .unwrap();

        let first = c.message_page(1, "INBOX", 7, "", None, 2).unwrap();
        assert_eq!(first.rows.iter().map(|m| m.uid).collect::<Vec<_>>(), [6, 5]);
        assert_eq!(first.rows[0].folder_id, 7);
        let second = c
            .message_page(1, "INBOX", 7, "", first.next_cursor, 2)
            .unwrap();
        assert_eq!(
            second.rows.iter().map(|m| m.uid).collect::<Vec<_>>(),
            [4, 3]
        );
        let last = c
            .message_page(1, "INBOX", 7, "", second.next_cursor, 2)
            .unwrap();
        assert_eq!(last.rows.iter().map(|m| m.uid).collect::<Vec<_>>(), [2, 1]);
        assert_eq!(last.next_cursor, None);

        let account_two = c.message_page(2, "INBOX", 8, "", None, 20).unwrap();
        assert_eq!(
            account_two.rows.iter().map(|m| m.uid).collect::<Vec<_>>(),
            [99]
        );
        let other_folder = c.message_page(1, "Archive", 9, "", None, 20).unwrap();
        assert_eq!(
            other_folder.rows.iter().map(|m| m.uid).collect::<Vec<_>>(),
            [1]
        );

        c.mark_attachments_checked(1, "INBOX", 6);
        let corrected = c.message_page(1, "INBOX", 7, "", None, 1).unwrap();
        assert!(!corrected.rows[0].has_attachment);
        let attached = c
            .message_page_predicate(1, "INBOX", 7, "m.has_attachment != 0", &[], None, 20)
            .unwrap();
        assert!(!attached.rows.iter().any(|m| m.uid == 6));
        let absent = c
            .message_page_predicate(1, "INBOX", 7, "m.has_attachment = 0", &[], None, 20)
            .unwrap();
        assert_eq!(absent.rows.iter().map(|m| m.uid).collect::<Vec<_>>(), [6]);
    }

    #[test]
    fn message_search_escapes_like_wildcards_and_skips_bodies() {
        let c = Cache::in_memory().unwrap();
        c.conn
            .execute(
                "INSERT INTO messages (account_id, folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment, preview) \
                 VALUES (1, 'INBOX', 10, 'Needle Sender', '', 'sale 50%_off!', '', 10, 0, 0, 0, '')",
                [],
            )
            .unwrap();
        c.conn
            .execute(
                "INSERT INTO messages (account_id, folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment, preview) \
                 VALUES (1, 'INBOX', 9, 'Other', '', 'sale 50XQoff!', '', 9, 0, 0, 0, '')",
                [],
            )
            .unwrap();
        c.conn
            .execute(
                "INSERT INTO messages (account_id, folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment, preview) \
                 VALUES (1, 'INBOX', 8, 'Other', '', 'No match', '', 8, 0, 0, 0, 'preview-needle')",
                [],
            )
            .unwrap();
        c.conn
            .execute(
                "INSERT INTO messages (account_id, folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment) \
                 VALUES (2, 'INBOX', 7, 'Needle Sender', '', 'cross-account', '', 7, 0, 0, 0)",
                [],
            )
            .unwrap();
        c.save_body(1, "INBOX", 10, "body-only-token");

        let literal = c.message_page(1, "INBOX", 3, "50%_off!", None, 20).unwrap();
        assert_eq!(literal.rows.iter().map(|m| m.uid).collect::<Vec<_>>(), [10]);
        let from_name = c
            .message_page(1, "INBOX", 3, "needle sender", None, 20)
            .unwrap();
        assert_eq!(
            from_name.rows.iter().map(|m| m.uid).collect::<Vec<_>>(),
            [10]
        );
        let preview = c
            .message_page(1, "INBOX", 3, "preview-needle", None, 20)
            .unwrap();
        assert_eq!(preview.rows.iter().map(|m| m.uid).collect::<Vec<_>>(), [8]);
        let body_only = c
            .message_page(1, "INBOX", 3, "body-only-token", None, 20)
            .unwrap();
        assert!(body_only.rows.is_empty());
    }

    #[test]
    fn message_page_clamps_large_limits_to_five_hundred() {
        let c = Cache::in_memory().unwrap();
        let tx = c.conn.unchecked_transaction().unwrap();
        for uid in 1..=501 {
            tx.execute(
                "INSERT INTO messages (account_id, folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment) \
                 VALUES (1, 'INBOX', ?1, 'Sender', '', 'Page', '', ?1, 0, 0, 0)",
                [uid],
            )
            .unwrap();
        }
        tx.commit().unwrap();

        let page = c.message_page(1, "INBOX", 1, "", None, usize::MAX).unwrap();
        assert_eq!(page.rows.len(), MESSAGE_PAGE_LIMIT_MAX);
        assert_eq!(page.rows.first().unwrap().uid, 501);
        assert_eq!(page.rows.last().unwrap().uid, 2);
        assert_eq!(page.next_cursor, Some(MessageCursor { before_uid: 2 }));
    }

    /// The cache holds message bodies, attachment bytes and the address book, so
    /// it should be no more readable than `accounts.toml` is.
    ///
    /// Ignored by default: it sets `XDG_DATA_HOME`, which is process-global and
    /// would leak into tests running beside it. Run it on its own:
    ///
    /// ```text
    /// cargo test -- --ignored --test-threads=1 the_cache_is_not_world_readable
    /// ```
    #[test]
    #[ignore = "mutates process-global environment"]
    #[cfg(unix)]
    fn the_cache_is_not_world_readable() {
        use std::os::unix::fs::PermissionsExt;

        let base = std::env::temp_dir().join(format!("hylki-cache-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        std::env::set_var("XDG_DATA_HOME", &base);

        let dir = crate::config::data_base().unwrap().join("hylki");
        // Start from the permissions the old code left behind, to prove an
        // existing cache is tightened rather than only a freshly created one.
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(dir.join("cache.db"), b"").unwrap();
        std::fs::set_permissions(dir.join("cache.db"), std::fs::Permissions::from_mode(0o644))
            .unwrap();

        let cache = Cache::open().expect("cache opens");
        drop(cache);

        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&dir), 0o700, "cache directory");
        assert_eq!(mode(&dir.join("cache.db")), 0o600, "cache.db");
        for side in ["cache.db-wal", "cache.db-shm"] {
            let p = dir.join(side);
            if p.exists() {
                assert_eq!(mode(&p), 0o600, "{side}");
            }
        }

        std::env::remove_var("XDG_DATA_HOME");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn folder_kinds_keep_their_stored_numbers() {
        // #360: Templates came after Custom; a cache written before it
        // still reads every folder as it was.
        for kind in [
            FolderKind::Inbox,
            FolderKind::Starred,
            FolderKind::Sent,
            FolderKind::Drafts,
            FolderKind::Templates,
            FolderKind::Archive,
            FolderKind::Junk,
            FolderKind::Trash,
            FolderKind::Custom,
        ] {
            assert_eq!(kind_from_i64(kind_to_i64(kind)), kind);
        }
        assert_eq!(kind_to_i64(FolderKind::Custom), 7);
        assert_eq!(kind_to_i64(FolderKind::Templates), 8);
    }

    #[test]
    fn message_ids_go_back_on_the_wire_in_the_case_they_arrived() {
        let c = Cache::in_memory().unwrap();
        note_msgid_case("vireo-12tPxIJKt7PhQVbIiO@gmail.com");
        note_msgid_case("plain@example.com"); // all lowercase: nothing to note
                                              // Known before it is on disk (noted, not yet carried by a batch).
        assert_eq!(
            c.exact_msgids("vireo-12tpxijkt7phqvbiio@gmail.com plain@example.com"),
            "vireo-12tPxIJKt7PhQVbIiO@gmail.com plain@example.com"
        );
        // The next batch of messages writes it down; then it is on disk.
        c.upsert_messages(1, "INBOX", &[]);
        assert!(
            msgid_case_pending().lock().unwrap().is_empty(),
            "drained by the batch"
        );
        assert_eq!(
            c.exact_msgids("vireo-12tpxijkt7phqvbiio@gmail.com"),
            "vireo-12tPxIJKt7PhQVbIiO@gmail.com"
        );
        // An id never seen with capitals is left as stored.
        assert_eq!(c.exact_msgids("unknown@x"), "unknown@x");
        assert_eq!(c.exact_msgids(""), "");
    }

    #[test]
    fn outbox_round_trips_a_queued_message() {
        let c = Cache::in_memory().unwrap();
        let rcpts = vec!["ada@example.com".to_string(), "bcc@example.com".to_string()];
        let id = c
            .queue_outbox(
                1,
                "me@example.com",
                &rcpts,
                "Ada Lovelace <ada@example.com>",
                "Notes",
                "the body preview",
                b"From: me\r\n\r\nbody",
                Some("Sent"),
                "connection refused",
                None,
            )
            .expect("queued");

        let items = c.outbox_items(1);
        assert_eq!(items.len(), 1);
        let item = &items[0];
        assert_eq!(item.id, id);
        // The envelope has to survive verbatim — Bcc exists only here, so losing a
        // recipient silently drops someone from the message.
        assert_eq!(item.rcpts, rcpts);
        assert_eq!(item.from_addr, "me@example.com");
        assert_eq!(item.subject, "Notes");
        assert_eq!(item.preview, "the body preview");
        assert_eq!(item.raw, b"From: me\r\n\r\nbody");
        assert_eq!(item.sent_path.as_deref(), Some("Sent"));
        assert_eq!(item.attempts, 1);
        assert_eq!(item.last_error, "connection refused");
        assert!(item.queued_at > 0);

        // Another account's queue is its own.
        assert!(c.outbox_items(2).is_empty());

        c.record_outbox_failure(id, "no route to host");
        let item = c.outbox_items(1).remove(0);
        assert_eq!(item.attempts, 2);
        assert_eq!(item.last_error, "no route to host");

        c.delete_outbox(id);
        assert!(c.outbox_items(1).is_empty());
    }

    /// Send Later (#145): the scheduled time survives the round trip, and a
    /// message queued to go now has none.
    #[test]
    fn scheduled_cancel_requires_exact_account_time_and_unclaimed_future_intent() {
        let c = Cache::in_memory().unwrap();
        let queued = || {
            c.queue_outbox(
                7,
                "owner@example.test",
                &["recipient@example.test".into()],
                "recipient",
                "Fixture",
                "",
                b"private raw",
                None,
                "",
                Some(2000),
            )
            .unwrap()
        };
        let id = queued();
        assert_eq!(
            c.outbox_items(7)[0].phase,
            crate::models::OutboxPhase::Ready
        );
        assert!(!c.cancel_queued_outbox(8, id, Some(2000), 1000).unwrap());
        assert!(!c.cancel_queued_outbox(7, id, Some(2001), 1000).unwrap());
        assert!(!c.cancel_queued_outbox(7, id, Some(2000), 2000).unwrap());
        assert_eq!(c.outbox_items(7)[0].raw, b"private raw");
        assert!(c.cancel_queued_outbox(7, id, Some(2000), 1000).unwrap());
        assert!(!c.cancel_queued_outbox(7, id, Some(2000), 1000).unwrap());
        assert!(c.outbox_items(7).is_empty());
        assert!(!c.mark_outbox_before_transmission(7, id).unwrap());
        let next = queued();
        assert!(next > id);
        assert!(c.mark_outbox_before_transmission(7, next).unwrap());
        assert_eq!(
            c.outbox_items(7)[0].phase,
            crate::models::OutboxPhase::InFlight
        );
        assert!(!c.cancel_queued_outbox(7, next, Some(2000), 1000).unwrap());
        assert!(c.mark_outbox_accepted(7, next).unwrap());
        assert!(!c.cancel_queued_outbox(7, next, Some(2000), 1000).unwrap());
        assert_eq!(c.outbox_items(7)[0].raw, b"private raw");
    }

    #[test]
    fn outbox_keeps_a_scheduled_time() {
        let c = Cache::in_memory().unwrap();
        let rcpts = vec!["ada@example.com".to_string()];
        let later = c
            .queue_outbox(
                1,
                "me@example.com",
                &rcpts,
                "ada",
                "Later",
                "",
                b"raw",
                None,
                "",
                Some(1_900_000_000),
            )
            .expect("queued");
        let now = c
            .queue_outbox(
                1,
                "me@example.com",
                &rcpts,
                "ada",
                "Now",
                "",
                b"raw",
                None,
                "",
                None,
            )
            .expect("queued");
        let items = c.outbox_items(1);
        let by = |id: u32| items.iter().find(|i| i.id == id).expect("listed");
        assert_eq!(by(later).send_at, Some(1_900_000_000));
        assert_eq!(by(now).send_at, None);
        assert!(
            by(later).as_message().preview.starts_with("Scheduled for "),
            "{}",
            by(later).as_message().preview
        );
    }

    #[test]
    fn outbox_keeps_the_order_messages_were_queued_in() {
        let c = Cache::in_memory().unwrap();
        for (subject, at) in [("second", 200), ("first", 100), ("third", 300)] {
            c.conn
                .execute(
                    "INSERT INTO outbox(account_id, from_addr, rcpts, recipients, subject, \
                     preview, raw, sent_path, queued_at, attempts, last_error) \
                     VALUES(1, 'me@example.com', 'a@b.com', '', ?1, '', x'00', NULL, ?2, 1, '')",
                    params![subject, at],
                )
                .unwrap();
        }
        let subjects: Vec<String> = c.outbox_items(1).into_iter().map(|i| i.subject).collect();
        assert_eq!(subjects, ["first", "second", "third"]);
    }

    /// Graph, JMAP and POP3 store a folder whole. The preview went missing
    /// on the way, so the list served from the cache had none and every sync
    /// blanked the previews until the server's answer came in (#330).
    #[test]
    fn a_folder_saved_whole_keeps_its_previews() {
        let c = Cache::in_memory().unwrap();
        let m = Message {
            id: 9,
            account_id: 1,
            folder_id: 2,
            uid: 9,
            from_name: "Ada".into(),
            from_addr: "ada@example.com".into(),
            reply_to: String::new(),
            to: String::new(),
            cc: String::new(),
            subject: "Hello".into(),
            preview: "The first line".into(),
            body: String::new(),
            date: String::new(),
            timestamp: 1,
            unread: false,
            starred: false,
            keywords: Vec::new(),
            has_attachment: false,
            message_id: String::new(),
            references: String::new(),
            importance: Default::default(),
            due: 0,
        };
        c.save_messages(1, "Inbox", std::slice::from_ref(&m));
        assert_eq!(c.load_messages(1, "Inbox", 2), [m]);
    }

    fn add_msg(c: &Cache, folder: &str, uid: u32, from: &str, subject: &str, ts: i64) {
        c.conn.execute(
            "INSERT INTO messages (account_id, folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment) \
             VALUES (1, ?1, ?2, ?3, '', ?4, '', ?5, 0, 0, 1)",
            params![folder, uid, from, subject, ts],
        ).unwrap();
    }
    fn add_att(c: &Cache, folder: &str, uid: u32, idx: u32, name: &str, data: &[u8]) {
        c.conn.execute(
            "INSERT INTO attachments (account_id, folder_path, uid, idx, name, data) VALUES (1, ?1, ?2, ?3, ?4, ?5)",
            params![folder, uid, idx, name, data],
        ).unwrap();
    }
    fn add_folder(c: &Cache, path: &str, kind: FolderKind) {
        c.conn.execute(
            "INSERT INTO folders (account_id, path, name, kind, unread, ord) VALUES (1, ?1, ?1, ?2, 0, 0)",
            params![path, kind_to_i64(kind)],
        ).unwrap();
    }

    /// Describe an attachment without downloading it, as the scan does.
    fn add_meta(c: &Cache, folder: &str, uid: u32, idx: u32, name: &str, size: u64) {
        c.save_attachment_meta(
            1,
            folder,
            uid,
            &[crate::models::AttachmentMeta {
                idx,
                name: name.to_string(),
                mime: String::new(),
                size,
                section: format!("{}", idx + 1),
            }],
        );
    }

    /// A query over everything, ordered newest first.
    fn all(sort: GallerySort, limit: u32, offset: u32) -> GalleryQuery<'static> {
        GalleryQuery {
            folders: &[],
            account_id: None,
            tokens: &[],
            bucket: 0,
            sort,
            limit,
            offset,
            data_cap: 10,
        }
    }

    /// The gallery lists what the scan found, whether or not the bytes were
    /// ever downloaded — the whole point of the metadata tier.
    #[test]
    fn the_gallery_lists_attachments_that_were_never_downloaded() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_folder(&c, "Archive", FolderKind::Archive);
        add_msg(&c, "INBOX", 1, "Alice", "Hi", 100);
        add_msg(&c, "Archive", 2, "Bob", "Report", 200);
        add_meta(&c, "INBOX", 1, 0, "a.png", 4);
        add_meta(&c, "Archive", 2, 0, "old.pdf", 900_000);
        // Only the inbox one has ever been fetched.
        add_att(&c, "INBOX", 1, 0, "a.png", &[0u8; 4]);

        let items = c.gallery_page(&all(GallerySort::Newest, 50, 0));
        assert_eq!(items.len(), 2);
        // Newest message first: Archive/Bob (200) before Inbox/Alice (100).
        assert_eq!(items[0].name, "old.pdf");
        assert!(!items[0].downloaded, "never fetched");
        assert!(items[0].data.is_none());
        assert_eq!(
            items[0].size, 900_000,
            "size comes from the scan, not the blob"
        );
        assert_eq!(items[1].name, "a.png");
        assert!(items[1].downloaded);
        assert_eq!(items[1].data.as_deref(), Some(&[0u8; 4][..]));
    }

    /// A cached file bigger than the page's cap is listed, and known to be
    /// downloaded, but its bytes stay behind — a page has to stay small however
    /// far back it reaches.
    #[test]
    fn a_cached_file_over_the_cap_is_listed_without_its_bytes() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_msg(&c, "INBOX", 1, "Alice", "Hi", 100);
        add_meta(&c, "INBOX", 1, 0, "big.bin", 20);
        add_att(&c, "INBOX", 1, 0, "big.bin", &[0u8; 20]);

        let items = c.gallery_page(&all(GallerySort::Newest, 50, 0));
        assert_eq!(items.len(), 1);
        assert!(items[0].downloaded, "the bytes are in the cache");
        assert!(items[0].data.is_none(), "but over the cap, so not carried");
    }

    /// Paging must not drop or repeat a row. Every item has the same timestamp
    /// here, so only the tie-break keeps the order stable.
    #[test]
    fn paging_covers_every_row_exactly_once_even_when_the_sort_key_ties() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        for uid in 1..=10 {
            add_msg(&c, "INBOX", uid, "X", "S", 500);
            add_meta(&c, "INBOX", uid, 0, "f.png", 2);
        }
        let mut seen: Vec<(u32, String)> = Vec::new();
        for page in 0..4 {
            for item in c.gallery_page(&all(GallerySort::Newest, 3, page * 3)) {
                seen.push((item.uid, item.name.clone()));
            }
        }
        assert_eq!(seen.len(), 10, "every row, once");
        let mut uids: Vec<u32> = seen.iter().map(|(u, _)| *u).collect();
        uids.sort_unstable();
        uids.dedup();
        assert_eq!(uids.len(), 10, "no row served twice");
        assert_eq!(c.gallery_total(&all(GallerySort::Newest, 3, 0)), 10);
    }

    /// The scope reaches the query, so a page is cut from the right set rather
    /// than filtered afterwards.
    #[test]
    fn the_folder_scope_narrows_the_query_itself() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_folder(&c, "Sent", FolderKind::Sent);
        add_msg(&c, "INBOX", 1, "Alice", "Hi", 100);
        add_msg(&c, "Sent", 2, "Me", "Out", 200);
        add_meta(&c, "INBOX", 1, 0, "in.png", 2);
        add_meta(&c, "Sent", 2, 0, "out.png", 2);

        let inbox_only = [(1u32, "INBOX".to_string())];
        let q = GalleryQuery {
            folders: &inbox_only,
            ..all(GallerySort::Newest, 50, 0)
        };
        let items = c.gallery_page(&q);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "in.png");
        assert_eq!(c.gallery_total(&q), 1, "the count follows the same scope");
    }

    /// Search matches the filename, the sender, the subject and the type words
    /// stored beside each row — and every word has to match something.
    #[test]
    fn search_matches_across_the_row_and_its_message() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_msg(&c, "INBOX", 1, "Dana Whitfield", "Quarter review", 100);
        add_meta(&c, "INBOX", 1, 0, "budget.xlsx", 2);
        add_msg(&c, "INBOX", 2, "Bob", "Holiday", 200);
        add_meta(&c, "INBOX", 2, 0, "beach.png", 2);

        let hit = |tokens: &[String]| {
            c.gallery_page(&GalleryQuery {
                tokens,
                ..all(GallerySort::Newest, 50, 0)
            })
            .len()
        };
        assert_eq!(hit(&["budget".to_string()]), 1, "filename");
        assert_eq!(hit(&["whitfield".to_string()]), 1, "sender");
        assert_eq!(hit(&["quarter".to_string()]), 1, "subject");
        assert_eq!(hit(&["spreadsheet".to_string()]), 1, "type keyword");
        assert_eq!(hit(&["image".to_string()]), 1, "type keyword, other row");
        assert_eq!(
            hit(&["dana".to_string(), "spreadsheet".to_string()]),
            1,
            "both words have to match"
        );
        assert_eq!(hit(&["dana".to_string(), "holiday".to_string()]), 0);
    }

    /// A search word is matched literally: SQL's own wildcards are not the
    /// user's to type by accident.
    #[test]
    fn a_search_word_cannot_smuggle_in_a_wildcard() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_msg(&c, "INBOX", 1, "A", "S", 100);
        add_meta(&c, "INBOX", 1, 0, "report.pdf", 2);

        let wild = ["%".to_string()];
        let q = GalleryQuery {
            tokens: &wild,
            ..all(GallerySort::Newest, 50, 0)
        };
        assert_eq!(
            c.gallery_page(&q).len(),
            0,
            "% matches a literal percent sign"
        );
    }

    /// The type filter and the type sort both read the bucket stored with the
    /// row, so they agree with the UI's own dropdown.
    #[test]
    fn the_type_filter_uses_the_stored_bucket() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_msg(&c, "INBOX", 1, "A", "S", 100);
        add_meta(&c, "INBOX", 1, 0, "shot.png", 2);
        add_msg(&c, "INBOX", 2, "B", "T", 200);
        add_meta(&c, "INBOX", 2, 0, "doc.pdf", 2);

        let images = GalleryQuery {
            bucket: 1,
            ..all(GallerySort::Newest, 50, 0)
        };
        let items = c.gallery_page(&images);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "shot.png");
        assert_eq!(c.gallery_total(&images), 1);
    }

    /// Each sort criterion orders by what it says it does.
    #[test]
    fn every_sort_criterion_orders_the_page() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_msg(&c, "INBOX", 1, "Zoe", "S", 100);
        add_meta(&c, "INBOX", 1, 0, "apple.pdf", 900);
        add_msg(&c, "INBOX", 2, "Adam", "T", 200);
        add_meta(&c, "INBOX", 2, 0, "zebra.png", 50);

        let first = |sort| c.gallery_page(&all(sort, 50, 0))[0].name.clone();
        assert_eq!(first(GallerySort::Newest), "zebra.png");
        assert_eq!(first(GallerySort::Oldest), "apple.pdf");
        assert_eq!(first(GallerySort::Name), "apple.pdf");
        assert_eq!(first(GallerySort::NameDesc), "zebra.png");
        assert_eq!(first(GallerySort::Largest), "apple.pdf");
        assert_eq!(first(GallerySort::Smallest), "zebra.png");
        assert_eq!(first(GallerySort::Sender), "zebra.png", "Adam before Zoe");
        assert_eq!(first(GallerySort::SenderDesc), "apple.pdf");
        assert_eq!(first(GallerySort::Type), "apple.pdf", "pdf before png");
        assert_eq!(first(GallerySort::TypeDesc), "zebra.png");
    }

    /// Re-describing a message replaces what was known about it, so a message
    /// re-scanned after an edit does not accumulate ghost rows.
    #[test]
    fn rescanning_a_message_replaces_its_attachments() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_msg(&c, "INBOX", 1, "A", "S", 100);
        add_meta(&c, "INBOX", 1, 0, "first.pdf", 2);
        add_meta(&c, "INBOX", 1, 0, "second.pdf", 2);
        let items = c.gallery_page(&all(GallerySort::Newest, 50, 0));
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "second.pdf");
    }

    /// A batch the scan wrote off wholesale must be askable again: the v15
    /// re-queue drops the scan mark from any message recorded as holding
    /// nothing, so the scan that now isolates the one message at fault gets
    /// another look at its neighbours.
    #[test]
    fn messages_recorded_as_holding_nothing_can_be_re_queued() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_msg(&c, "INBOX", 1, "A", "S", 100);
        add_msg(&c, "INBOX", 2, "B", "T", 200);
        add_meta(&c, "INBOX", 1, 0, "real.pdf", 2);
        c.save_attachment_meta(1, "INBOX", 2, &[]); // written off
        assert_eq!(c.unscanned_attachment_count(1, "INBOX"), 0);

        c.conn
            .execute(
                "DELETE FROM attachment_scan WHERE NOT EXISTS (\
                     SELECT 1 FROM attachment_meta am \
                     WHERE am.account_id = attachment_scan.account_id \
                       AND am.folder_path = attachment_scan.folder_path \
                       AND am.uid = attachment_scan.uid)",
                [],
            )
            .unwrap();

        assert_eq!(
            c.unscanned_attachment_uids(1, "INBOX", 10),
            vec![2],
            "only the empty one"
        );
        assert_eq!(
            c.gallery_page(&all(GallerySort::Newest, 50, 0)).len(),
            1,
            "the described one is untouched"
        );
    }

    /// The scan's work queue: messages flagged as carrying an attachment that
    /// have not been described. A message with nothing in it is still marked,
    /// or it would be asked about on every pass forever.
    #[test]
    fn the_scan_queue_empties_even_for_messages_holding_nothing() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_msg(&c, "INBOX", 1, "A", "S", 100);
        add_msg(&c, "INBOX", 2, "B", "T", 200);
        // A third with no paperclip: never in the queue.
        c.conn
            .execute(
                "INSERT INTO messages (account_id, folder_path, uid, from_name, from_addr, \
                 subject, date, ts, unread, starred, has_attachment) \
                 VALUES (1, 'INBOX', 3, 'C', '', 'U', '', 300, 0, 0, 0)",
                [],
            )
            .unwrap();

        assert_eq!(c.unscanned_attachment_count(1, "INBOX"), 2);
        assert_eq!(
            c.unscanned_attachment_uids(1, "INBOX", 10),
            vec![2, 1],
            "newest first"
        );

        c.save_attachment_meta(1, "INBOX", 2, &[]); // described, holds nothing
        assert_eq!(c.unscanned_attachment_count(1, "INBOX"), 1);
        add_meta(&c, "INBOX", 1, 0, "x.pdf", 2);
        assert_eq!(c.unscanned_attachment_count(1, "INBOX"), 0);
        assert!(c.unscanned_attachment_uids(1, "INBOX", 10).is_empty());
    }

    #[test]
    fn redecode_encoded_subjects_fixes_raw_encoded_words_in_place() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        // A subject an older build stored raw after aborting on the over-long word.
        let raw = "=?utf-8?Q?92=2Dyear=2Dold=20artist=20Sheila=20Hicks?=";
        add_msg(&c, "INBOX", 1, "Popova", raw, 100);
        add_msg(&c, "INBOX", 2, "Plain", "Already fine", 200);

        Cache::redecode_encoded_subjects(&c.conn).expect("subject migration");

        let subj: String = c
            .conn
            .query_row("SELECT subject FROM messages WHERE uid = 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(subj, "92-year-old artist Sheila Hicks");
        let plain: String = c
            .conn
            .query_row("SELECT subject FROM messages WHERE uid = 2", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(plain, "Already fine");
    }

    #[test]
    fn clean_quoted_names_strips_the_escapes_in_place() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_msg(
            &c,
            "INBOX",
            1,
            r#"\"Sender Name\""#,
            r#"Re: \"Plans\""#,
            100,
        );
        add_msg(&c, "INBOX", 2, "Plain Name", "Already fine", 200);

        Cache::clean_quoted_names(&c.conn).expect("name migration");

        let row = |uid: u32| -> (String, String) {
            c.conn
                .query_row(
                    "SELECT from_name, subject FROM messages WHERE uid = ?1",
                    [uid],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap()
        };
        assert_eq!(
            row(1),
            ("Sender Name".to_string(), r#"Re: "Plans""#.to_string())
        );
        assert_eq!(
            row(2),
            ("Plain Name".to_string(), "Already fine".to_string())
        );
    }

    /// Insert a message carrying threading headers.
    /// Like [`add_threaded`], but with a sender — for the checks that a shared
    /// Message-ID alone is not enough to call two rows the same mail.
    fn add_from(c: &Cache, folder: &str, uid: u32, ts: i64, msgid: &str, from: &str) {
        c.conn
            .execute(
                "INSERT INTO messages (account_id, folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment, message_id, references_) \
                 VALUES (1, ?1, ?2, 'X', ?5, 'S', '', ?3, 0, 0, 0, ?4, '')",
                params![folder, uid, ts, msgid, from],
            )
            .unwrap();
    }

    /// Just the sizes, for the tests that predate the newest-message half of
    /// the answer.
    fn counts(c: &Cache, groups: &[(String, Vec<String>)]) -> Vec<(String, usize)> {
        c.thread_summaries(1, groups)
            .into_iter()
            .map(|(tag, s)| (tag, s.count))
            .collect()
    }

    /// As [`add_threaded`], with the sender and preview a row would show.
    fn add_shown(
        c: &Cache,
        folder: &str,
        uid: u32,
        ts: i64,
        msgid: &str,
        refs: &str,
        from: &str,
        preview: &str,
    ) {
        c.conn
            .execute(
                "INSERT INTO messages (account_id, folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment, message_id, references_, preview) \
                 VALUES (1, ?1, ?2, ?6, ?6, 'S', '', ?3, 0, 0, 0, ?4, ?5, ?7)",
                params![folder, uid, ts, msgid, refs, from, preview],
            )
            .unwrap();
    }

    fn add_threaded(c: &Cache, folder: &str, uid: u32, ts: i64, msgid: &str, refs: &str) {
        c.conn
            .execute(
                "INSERT INTO messages (account_id, folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment, message_id, references_) \
                 VALUES (1, ?1, ?2, 'X', '', 'S', '', ?3, 0, 0, 0, ?4, ?5)",
                params![folder, uid, ts, msgid, refs],
            )
            .unwrap();
    }

    /// A conversation lookup must return the messages that actually reference the
    /// one being opened — nothing else.
    ///
    /// The bind indices for the `references_` comparisons were off by a slot, so
    /// the last one ran against the *account id*. Coerced to text, `instr` then
    /// matched every message whose References merely contained that digit, and
    /// one click dragged thousands of messages into the reader — each of them a
    /// body to fetch and re-render. That is worth a test.
    /// The repair asks the server only about replies. A message that opens a
    /// conversation has no References and never will, so fetching its header
    /// buys nothing — and on a real cache that distinction is the difference
    /// between 68k messages and 4k.
    #[test]
    fn only_replies_are_worth_repairing() {
        let c = Cache::in_memory().unwrap();
        // A reply whose References is the single id an ENVELOPE gives.
        c.conn.execute(
            "INSERT INTO messages (account_id, folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment, message_id, references_) \
             VALUES (1,'INBOX',10,'X','','Re: hello','',1,0,0,0,'a@x','parent@x')",
            [],
        ).unwrap();
        // A thread opener: no prefix, no references. Nothing to find.
        c.conn.execute(
            "INSERT INTO messages (account_id, folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment, message_id, references_) \
             VALUES (1,'INBOX',11,'X','','hello','',1,0,0,0,'b@x','')",
            [],
        ).unwrap();
        // Already complete: two ids, from a full header parse.
        c.conn.execute(
            "INSERT INTO messages (account_id, folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment, message_id, references_) \
             VALUES (1,'INBOX',12,'X','','Re: hello','',1,0,0,0,'c@x','root@x parent@x')",
            [],
        ).unwrap();

        let want = c.uids_needing_references(1, "INBOX", u32::MAX, 100);
        let uids: Vec<u32> = want.iter().map(|(u, _)| *u).collect();
        assert_eq!(uids, vec![10], "only the thin reply");
    }

    /// The watermark walks strictly down, so a message with nothing to find is
    /// asked about once rather than on every pass forever.
    #[test]
    fn the_repair_walks_downwards_and_finishes() {
        let c = Cache::in_memory().unwrap();
        for uid in [10u32, 20, 30] {
            c.conn.execute(
                "INSERT INTO messages (account_id, folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment, message_id, references_) \
                 VALUES (1,'INBOX',?1,'X','','Re: t','',1,0,0,0,'m@x','p@x')",
                params![uid],
            ).unwrap();
        }
        assert_eq!(
            c.refs_repair_state(1, "INBOX"),
            (u32::MAX, false),
            "starts at the top"
        );
        let first = c.uids_needing_references(1, "INBOX", u32::MAX, 2);
        assert_eq!(
            first.iter().map(|(u, _)| *u).collect::<Vec<_>>(),
            vec![30, 20],
            "newest first"
        );

        c.set_refs_repair_state(1, "INBOX", 20, false);
        let next = c.uids_needing_references(1, "INBOX", 20, 2);
        assert_eq!(
            next.iter().map(|(u, _)| *u).collect::<Vec<_>>(),
            vec![10],
            "strictly below"
        );

        c.set_refs_repair_state(1, "INBOX", 0, true);
        assert!(c.refs_repair_state(1, "INBOX").1, "and it finishes");
    }

    #[test]
    fn a_conversation_holds_only_messages_that_reference_it() {
        let c = Cache::in_memory().unwrap();
        add_threaded(&c, "INBOX", 1, 500, "root@x", "");
        add_threaded(&c, "Sent", 2, 600, "reply@x", "root@x");
        // Unrelated, but its References contain the digit "1" — the account id.
        add_threaded(&c, "Archive", 3, 550, "other@x", "31337@elsewhere");

        let found = c.messages_by_thread_ids(1, &["root@x".to_string()]);
        let ids: Vec<&str> = found.iter().map(|(_, m)| m.message_id.as_str()).collect();
        assert_eq!(ids, vec!["reply@x", "root@x"], "only the real conversation");
    }

    /// The badge on a thread row said how much of the conversation this folder
    /// holds, which for anything you have answered is the wrong number: the
    /// replies are in Sent (#222).
    #[test]
    fn a_conversation_is_counted_across_folders() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_folder(&c, "Sent", FolderKind::Sent);
        add_threaded(&c, "INBOX", 1, 500, "root@x", "");
        add_threaded(&c, "Sent", 2, 600, "mine@x", "root@x");
        add_threaded(&c, "Sent", 3, 700, "mine2@x", "root@x mine@x");

        let groups = vec![("t".to_string(), vec!["root@x".to_string()])];
        assert_eq!(counts(&c, &groups), vec![("t".to_string(), 3)]);
    }

    /// Each thread gets its own number, and threads share the one scan.
    #[test]
    fn batched_counts_stay_with_their_own_thread() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_folder(&c, "Sent", FolderKind::Sent);
        add_threaded(&c, "INBOX", 1, 500, "a@x", "");
        add_threaded(&c, "Sent", 2, 600, "a-reply@x", "a@x");
        add_threaded(&c, "INBOX", 3, 550, "b@x", "");

        let groups = vec![
            ("a".to_string(), vec!["a@x".to_string()]),
            ("b".to_string(), vec!["b@x".to_string()]),
        ];
        let mut got = counts(&c, &groups);
        got.sort();
        assert_eq!(got, vec![("a".to_string(), 2), ("b".to_string(), 1)]);
    }

    /// The reader leaves deleted and spam copies out of a conversation, so a
    /// badge that counted them would promise cards that never appear.
    #[test]
    fn trash_and_junk_are_left_out_of_the_count() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_folder(&c, "Trash", FolderKind::Trash);
        add_folder(&c, "Junk", FolderKind::Junk);
        add_threaded(&c, "INBOX", 1, 500, "root@x", "");
        add_threaded(&c, "Trash", 2, 600, "binned@x", "root@x");
        add_threaded(&c, "Junk", 3, 700, "spam@x", "root@x");

        let groups = vec![("t".to_string(), vec!["root@x".to_string()])];
        assert_eq!(counts(&c, &groups), vec![("t".to_string(), 1)]);
    }

    /// Gmail files one message under every label it carries, so counting rows
    /// would say a two-message conversation has five. It is one mail per
    /// Message-ID, which is how the reader merges them too.
    #[test]
    fn gmail_label_copies_count_once() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_folder(&c, "[Gmail]/All Mail", FolderKind::Archive);
        add_folder(&c, "Work", FolderKind::Custom);
        add_threaded(&c, "INBOX", 1, 500, "root@x", "");
        add_threaded(&c, "[Gmail]/All Mail", 10, 500, "root@x", "");
        add_threaded(&c, "Work", 20, 500, "root@x", "");
        add_threaded(&c, "[Gmail]/All Mail", 11, 600, "reply@x", "root@x");
        add_threaded(&c, "Work", 21, 600, "reply@x", "root@x");

        let groups = vec![("t".to_string(), vec!["root@x".to_string()])];
        assert_eq!(counts(&c, &groups), vec![("t".to_string(), 2)]);
    }

    /// Moving mail to Trash on Gmail takes it out of every label, so its
    /// copies go from the cache too, but not the one in Trash and not an
    /// unrelated message (#257).
    #[test]
    fn label_copies_go_with_a_move_to_trash() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_folder(&c, "[Gmail]/All Mail", FolderKind::Archive);
        add_folder(&c, "[Gmail]/Trash", FolderKind::Trash);
        add_threaded(&c, "INBOX", 1, 500, "root@x", "");
        add_threaded(&c, "[Gmail]/All Mail", 10, 500, "root@x", "");
        add_threaded(&c, "[Gmail]/Trash", 30, 500, "root@x", "");
        add_threaded(&c, "INBOX", 2, 600, "other@x", "");
        add_threaded(&c, "[Gmail]/All Mail", 11, 600, "other@x", "");

        assert_eq!(c.drop_label_copies(1, "INBOX", &[1], "[Gmail]/Trash"), 1);
        let left = c.locate_by_message_id("root@x");
        assert_eq!(left.len(), 2);
        assert!(left.iter().any(|(_, p, u)| p == "INBOX" && *u == 1));
        assert!(left
            .iter()
            .any(|(_, p, u)| p == "[Gmail]/Trash" && *u == 30));
        assert_eq!(c.locate_by_message_id("other@x").len(), 2);
    }

    /// An id that matches nothing gets no entry at all, so the row keeps the
    /// count the list worked out for itself rather than being told "0".
    #[test]
    fn a_thread_the_cache_does_not_know_gets_no_answer() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_threaded(&c, "INBOX", 1, 500, "root@x", "");

        let groups = vec![("gone".to_string(), vec!["nothing@x".to_string()])];
        assert!(counts(&c, &groups).is_empty());
    }

    /// The row said the other side spoke last however recently you had
    /// answered: the reply is in Sent and the Inbox list cannot see it (#236).
    #[test]
    fn the_newest_message_of_a_conversation_is_found_in_sent() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_folder(&c, "Sent", FolderKind::Sent);
        add_shown(
            &c,
            "INBOX",
            1,
            500,
            "root@x",
            "",
            "Ada",
            "Can you take a look?",
        );
        add_shown(
            &c,
            "Sent",
            2,
            600,
            "mine@x",
            "root@x",
            "Me",
            "Looked, all good",
        );

        let groups = vec![("t".to_string(), vec!["root@x".to_string()])];
        let got = c.thread_summaries(1, &groups);
        let latest = got[0].1.latest.as_ref().expect("the reply is the newest");
        assert_eq!(latest.from_name, "Me");
        assert_eq!(latest.preview, "Looked, all good");
        assert_eq!(latest.timestamp, 600);
    }

    /// A reply still being written is not one the row should speak for, so
    /// drafts are counted but never shown.
    #[test]
    fn a_draft_is_not_the_newest_message() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_folder(&c, "Drafts", FolderKind::Drafts);
        add_shown(
            &c,
            "INBOX",
            1,
            500,
            "root@x",
            "",
            "Ada",
            "Can you take a look?",
        );
        add_shown(
            &c,
            "Drafts",
            2,
            900,
            "draft@x",
            "root@x",
            "Me",
            "Half an answ",
        );

        let groups = vec![("t".to_string(), vec!["root@x".to_string()])];
        let got = c.thread_summaries(1, &groups);
        let latest = got[0].1.latest.as_ref().expect("the received mail is left");
        assert_eq!(latest.from_name, "Ada");
        assert_eq!(latest.timestamp, 500);
    }

    /// What the reader leaves out of a conversation, the row must not quote.
    #[test]
    fn a_binned_reply_is_not_the_newest_message() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_folder(&c, "Trash", FolderKind::Trash);
        add_shown(
            &c,
            "INBOX",
            1,
            500,
            "root@x",
            "",
            "Ada",
            "Can you take a look?",
        );
        add_shown(
            &c,
            "Trash",
            2,
            900,
            "binned@x",
            "root@x",
            "Ada",
            "Never mind",
        );

        let groups = vec![("t".to_string(), vec!["root@x".to_string()])];
        let got = c.thread_summaries(1, &groups);
        let latest = got[0].1.latest.as_ref().expect("the received mail is left");
        assert_eq!(latest.preview, "Can you take a look?");
    }

    /// The same off-by-a-slot bind bug `a_conversation_holds_only_messages_that_reference_it`
    /// guards, in the batched query this time: an unrelated message whose
    /// References merely contain the account id must not be counted.
    #[test]
    fn counting_does_not_sweep_in_unrelated_mail() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_folder(&c, "Archive", FolderKind::Archive);
        add_threaded(&c, "INBOX", 1, 500, "root@x", "");
        add_threaded(&c, "Archive", 3, 550, "other@x", "31337@elsewhere");

        let groups = vec![("t".to_string(), vec!["root@x".to_string()])];
        assert_eq!(counts(&c, &groups), vec![("t".to_string(), 1)]);
    }

    /// Gmail stores one message under every label it carries, so INBOX, All Mail
    /// and Important hold three copies with three UIDs. A body read under one
    /// label has to answer for the others, or opening the conversation from the
    /// Inbox re-downloads mail already in hand — and its attachments come back
    /// as a "Load attachments" button rather than the files themselves.
    #[test]
    fn a_body_cached_under_one_gmail_label_answers_for_the_others() {
        let c = Cache::in_memory().unwrap();
        add_threaded(&c, "INBOX", 42, 500, "same@x", "");
        add_threaded(&c, "[Gmail]/All Mail", 900, 500, "same@x", "");
        c.save_body(1, "[Gmail]/All Mail", 900, "the real body");

        assert_eq!(
            c.load_body(1, "INBOX", 42).as_deref(),
            Some("the real body")
        );
        // The copy that actually holds it still answers directly.
        assert_eq!(
            c.load_body(1, "[Gmail]/All Mail", 900).as_deref(),
            Some("the real body")
        );
    }

    #[test]
    fn attachments_downloaded_under_one_label_answer_for_the_others() {
        let c = Cache::in_memory().unwrap();
        add_threaded(&c, "INBOX", 42, 500, "same@x", "");
        add_threaded(&c, "Paratype", 7, 500, "same@x", "");
        c.save_attachments(
            1,
            "Paratype",
            7,
            &[Attachment {
                name: "spec.pdf".into(),
                data: vec![1, 2, 3],
            }],
        );

        let found = c.load_attachments(1, "INBOX", 42);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "spec.pdf");
    }

    /// One message under two labels is one download, not two. `load_attachments`
    /// already answers for every label from whichever copy was fetched, so
    /// fetching the others only stores the same blobs again.
    #[test]
    fn attachments_fetched_under_one_label_count_as_fetched_for_the_others() {
        let c = Cache::in_memory().unwrap();
        add_threaded(&c, "INBOX", 42, 500, "same@x", "");
        add_threaded(&c, "Work", 7, 500, "same@x", "");
        c.mark_attachments_checked(1, "Work", 7);

        assert!(c.attachments_checked(1, "INBOX", 42));
    }

    /// The reach stops at the message: an unrelated mail is still unfetched.
    #[test]
    fn another_message_being_fetched_does_not_count_as_this_one() {
        let c = Cache::in_memory().unwrap();
        add_threaded(&c, "INBOX", 42, 500, "mine@x", "");
        add_threaded(&c, "Work", 7, 500, "someone-else@x", "");
        c.mark_attachments_checked(1, "Work", 7);

        assert!(!c.attachments_checked(1, "INBOX", 42));
    }

    /// Two different messages must never answer for each other — the fallback
    /// keys on Message-ID, and a message that has none has nothing to match.
    #[test]
    fn a_different_message_never_answers_for_this_one() {
        let c = Cache::in_memory().unwrap();
        add_threaded(&c, "INBOX", 42, 500, "mine@x", "");
        add_threaded(&c, "[Gmail]/All Mail", 900, 500, "someone-else@x", "");
        c.save_body(1, "[Gmail]/All Mail", 900, "not yours");
        assert_eq!(c.load_body(1, "INBOX", 42), None);

        add_threaded(&c, "INBOX", 43, 500, "", "");
        add_threaded(&c, "Archive", 44, 500, "", "");
        c.save_body(1, "Archive", 44, "unrelated");
        assert_eq!(
            c.load_body(1, "INBOX", 43),
            None,
            "an empty Message-ID matches nothing, not everything"
        );
    }

    /// Message-ID is written by the sender, and spam reuses one across unrelated
    /// mail. Serving one message's body for another would be worse than the
    /// cache miss the fallback exists to avoid, so sender and timestamp have to
    /// agree too.
    #[test]
    fn a_reused_message_id_from_a_different_sender_answers_for_nothing() {
        let c = Cache::in_memory().unwrap();
        add_from(&c, "INBOX", 42, 500, "dup@x", "me@real.example");
        add_from(&c, "Archive", 900, 500, "dup@x", "spammer@fake.example");
        c.save_body(1, "Archive", 900, "not the same mail");
        assert_eq!(c.load_body(1, "INBOX", 42), None);

        // Same sender, but a different message that happens to reuse the id.
        add_from(&c, "INBOX", 43, 500, "dup2@x", "me@real.example");
        add_from(&c, "Archive", 901, 900, "dup2@x", "me@real.example");
        c.save_body(1, "Archive", 901, "a different day's mail");
        assert_eq!(c.load_body(1, "INBOX", 43), None);
    }

    /// Re-adding an account re-downloads mail that is all older than the moment
    /// it was added. Threading reads what a message answers, not when it was
    /// sent, so every member belongs to the conversation regardless of age.
    #[test]
    fn a_conversation_holds_its_members_however_old_they_are() {
        let c = Cache::in_memory().unwrap();
        add_threaded(&c, "INBOX", 1, 500, "root@x", "");
        add_threaded(&c, "Sent", 2, 400, "old-reply@x", "root@x");
        add_threaded(&c, "Sent", 3, 600, "new-reply@x", "root@x");

        let found = c.messages_by_thread_ids(1, &["root@x".to_string()]);
        let mut ids: Vec<&str> = found.iter().map(|(_, m)| m.message_id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(
            ids,
            vec!["new-reply@x", "old-reply@x", "root@x"],
            "all three, any age"
        );
    }

    fn make_header_msg(
        uid: u32,
        folder_id: u32,
        from_addr: &str,
        subject: &str,
        timestamp: i64,
    ) -> Message {
        Message {
            id: uid,
            account_id: 1,
            folder_id,
            uid,
            from_name: from_addr.to_owned(),
            from_addr: from_addr.to_owned(),
            reply_to: String::new(),
            to: "me@example.com".into(),
            cc: String::new(),
            subject: subject.to_owned(),
            preview: String::new(),
            body: String::new(),
            date: String::new(),
            timestamp,
            unread: true,
            starred: false,
            keywords: Vec::new(),
            has_attachment: false,
            message_id: String::new(),
            references: String::new(),
            importance: crate::models::Importance::Normal,
            due: 0,
        }
    }

    #[test]
    fn list_recent_headers_uses_desc_index_and_bounds_results() {
        let c = Cache::in_memory().unwrap();
        let mut batch = Vec::new();
        for uid in 1..=25u32 {
            // Two UIDs share the same timestamp every 5th message to verify uid DESC tie-breaking.
            let ts = if uid % 5 == 0 {
                1000 + i64::from(uid - 1) * 10
            } else {
                1000 + i64::from(uid) * 10
            };
            let mut m = make_header_msg(uid, 1, "alice@example.com", &format!("Subj {uid}"), ts);
            m.has_attachment = uid == 24;
            batch.push(m);
        }
        c.save_messages(1, "INBOX", &batch);
        // Mark UID 24 as checked with no actual attachments so false flag is cleared.
        c.mark_attachments_checked(1, "INBOX", 24);

        let top5 = c.list_recent_headers(1, "INBOX", 1, 5);
        assert_eq!(top5.len(), 5);
        // UID 25 (ts=1240) and UID 24 (ts=1240): uid 25 must sort ahead of uid 24.
        assert_eq!(
            top5.iter().map(|m| m.uid).collect::<Vec<_>>(),
            vec![25, 24, 23, 22, 21]
        );
        assert!(
            !top5[1].has_attachment,
            "false attachment flag should be cleared on list_recent_headers"
        );
        assert!(c.list_recent_headers(1, "INBOX", 1, 0).is_empty());

        // Verify SQLite uses the descending date index with no temporary B-tree sort.
        let plan: Vec<String> = c
            .conn
            .prepare(
                "EXPLAIN QUERY PLAN \
                 SELECT uid FROM messages \
                 WHERE account_id = ?1 AND folder_path = ?2 \
                 ORDER BY ts DESC, uid DESC LIMIT ?3",
            )
            .unwrap()
            .query_map(params![1u32, "INBOX", 5i64], |r| r.get::<_, String>(3))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        let joined = plan.join(" | ");
        assert!(
            joined.contains("messages_by_date_desc") || joined.contains("messages_by_date"),
            "expected indexed scan, got plan: {joined}"
        );
        assert!(
            !joined.contains("USE TEMP B-TREE FOR ORDER BY"),
            "query must not sort via temp B-tree: {joined}"
        );
    }

    #[test]
    fn get_sender_checks_batch_handles_chunks_and_sibling_fallback() {
        use crate::models::{SenderCheck, SenderTrust};

        let c = Cache::in_memory().unwrap();
        // Insert 620 messages to exercise >500 chunk boundary.
        let mut msgs = Vec::with_capacity(620);
        for uid in 1..=620u32 {
            let mut m = make_header_msg(
                uid,
                1,
                "sender@example.com",
                &format!("M{uid}"),
                i64::from(uid) * 10,
            );
            m.message_id = format!("m-{uid}@example.com");
            msgs.push(m);
        }
        c.save_messages(1, "INBOX", &msgs);

        // Store direct checks on UIDs 1, 250, 501, 620.
        for (uid, trust) in [
            (1u32, SenderTrust::Pass),
            (250, SenderTrust::Suspicious),
            (501, SenderTrust::Fail),
            (620, SenderTrust::Pass),
        ] {
            c.save_sender_check(
                1,
                "INBOX",
                uid,
                &SenderCheck {
                    trust,
                    summary: format!("check-{uid}"),
                    findings: vec!["spf=pass".into()],
                    pgp: None,
                    unsubscribe: None,
                    invite: None,
                },
            );
        }

        // Store a sibling copy of UID 400 in All Mail with a sender_check only under All Mail.
        let mut sib = make_header_msg(9001, 2, "sender@example.com", "M400", 4000);
        sib.message_id = "m-400@example.com".into();
        c.save_messages(1, "[Gmail]/All Mail", &[sib]);
        c.save_sender_check(
            1,
            "[Gmail]/All Mail",
            9001,
            &SenderCheck {
                trust: SenderTrust::Pass,
                summary: "sibling-hit".into(),
                findings: vec![],
                pgp: None,
                unsubscribe: None,
                invite: None,
            },
        );

        let all_uids: Vec<u32> = (1..=620).collect();
        let batch = c.get_sender_checks_batch(1, "INBOX", &all_uids);
        assert_eq!(batch.len(), 5);
        assert_eq!(batch[&1].trust, SenderTrust::Pass);
        assert_eq!(batch[&250].trust, SenderTrust::Suspicious);
        assert_eq!(batch[&501].trust, SenderTrust::Fail);
        assert_eq!(batch[&620].trust, SenderTrust::Pass);
        assert_eq!(batch[&400].summary, "sibling-hit");
        assert!(c.get_sender_checks_batch(1, "INBOX", &[]).is_empty());
    }

    #[test]
    fn subscription_senders_keys_by_account_and_list_id_excluding_invoices() {
        use crate::models::{SenderCheck, SenderTrust, Unsubscribe};

        let c = Cache::in_memory().unwrap();
        let now = 1_700_000_000i64;

        // Account 1: 2 newsletters (List-Id: weekly.acme.com) + 1 invoice from the same sender
        let mut a1_news_1 = make_header_msg(10, 1, "updates@acme.com", "Acme Weekly #1", now - 200);
        a1_news_1.message_id = "<a1-n1@acme.com>".into();
        let mut a1_news_2 = make_header_msg(11, 1, "updates@acme.com", "Acme Weekly #2", now - 100);
        a1_news_2.message_id = "<a1-n2@acme.com>".into();
        let mut a1_inv = make_header_msg(
            12,
            1,
            "updates@acme.com",
            "Invoice #1042 - $299.00",
            now - 50,
        );
        a1_inv.message_id = "<a1-inv@acme.com>".into();
        c.save_messages(1, "INBOX", &[a1_news_1, a1_news_2, a1_inv]);

        // Account 1: a Sent reply to updates@acme.com (human interaction)
        let mut a1_sent = make_header_msg(50, 2, "me@acct1.test", "Re: Billing question", now - 40);
        a1_sent.to = "Acme Billing <updates@acme.com>".into();
        c.save_messages(1, "Sent", &[a1_sent]);

        // Account 2: 1 newsletter from the exact same sender & List-Id + 1 different list from same sender
        let mut a2_news = make_header_msg(20, 1, "updates@acme.com", "Acme Weekly #2", now - 90);
        a2_news.message_id = "<a2-n1@acme.com>".into();
        let mut a2_prod = make_header_msg(21, 1, "updates@acme.com", "Product Changelog", now - 80);
        a2_prod.message_id = "<a2-p1@acme.com>".into();
        c.save_messages(2, "INBOX", &[a2_news, a2_prod]);

        let weekly_unsub = Unsubscribe {
            one_click: Some("https://acme.com/unsub/weekly".into()),
            mailto: None,
            reply: None,
            web: Some("https://acme.com/prefs".into()),
            list_id: "weekly.acme.com".into(),
            in_headers: true,
        };
        let prod_unsub = Unsubscribe {
            one_click: None,
            mailto: None,
            reply: None,
            web: Some("https://acme.com/unsub/product".into()),
            list_id: "product.acme.com".into(),
            in_headers: true,
        };

        for (acct, uid, unsub) in [
            (1u32, 10u32, &weekly_unsub),
            (1u32, 11u32, &weekly_unsub),
            (2u32, 20u32, &weekly_unsub),
            (2u32, 21u32, &prod_unsub),
        ] {
            c.save_sender_check(
                acct,
                "INBOX",
                uid,
                &SenderCheck {
                    trust: SenderTrust::Pass,
                    summary: String::new(),
                    findings: vec![],
                    pgp: None,
                    unsubscribe: Some(unsub.clone()),
                    invite: None,
                },
            );
        }

        let rows = c.subscription_senders(now - 10_000);
        assert_eq!(rows.len(), 3, "must separate by (account_id, list_id)");

        let a1_weekly = rows
            .iter()
            .find(|r| r.account_id == 1 && r.list_id == "weekly.acme.com")
            .expect("account 1 weekly list");
        assert_eq!(a1_weekly.count, 2);
        assert_eq!(a1_weekly.messages.len(), 2);
        assert!(
            a1_weekly.messages.iter().all(|m| m.uid != 12),
            "invoice without List-Id must not join weekly newsletter targets"
        );
        assert_eq!(a1_weekly.same_sender_other_messages.len(), 1);
        assert_eq!(a1_weekly.same_sender_other_messages[0].uid, 12);
        assert_eq!(a1_weekly.last_human_interaction_ts, Some(now - 40));
        assert_eq!(a1_weekly.folders, vec!["INBOX".to_string()]);
        assert_eq!(a1_weekly.sample_subjects.len(), 2);

        let a2_weekly = rows
            .iter()
            .find(|r| r.account_id == 2 && r.list_id == "weekly.acme.com")
            .expect("account 2 weekly list");
        assert_eq!(a2_weekly.count, 1);
        assert_eq!(a2_weekly.messages.len(), 1);
        assert_eq!(a2_weekly.messages[0].uid, 20);
        assert_eq!(
            a2_weekly.last_human_interaction_ts, None,
            "human interaction must stay scoped per account"
        );

        let a2_prod = rows
            .iter()
            .find(|r| r.account_id == 2 && r.list_id == "product.acme.com")
            .expect("account 2 product list");
        assert_eq!(a2_prod.count, 1);
        assert_eq!(a2_prod.messages[0].uid, 21);
    }
}

/// Full-text index of each cached body's visible text, keyed by the
/// `bodies` rowid. Optional: a SQLite without FTS5 simply has no index and
/// search keeps its exact substring scan. Stale rows are harmless — every
/// lookup joins back through `bodies`, and a reused rowid is reindexed on save.
const BODY_FTS: &str = "CREATE VIRTUAL TABLE IF NOT EXISTS body_fts USING fts5(text, tokenize = 'unicode61 remove_diacritics 2', prefix = '2 3')";

/// Plain-text projection of a cached body for the index (tags, styles and
/// scripts dropped; the reader's own text conversion).
fn visible_text(body: &str) -> String {
    let text = if body.trim_start().starts_with('<') {
        crate::markdown::plain_text(body)
    } else {
        body.to_owned()
    };
    text.replace('\0', " ")
}

fn index_body_text(conn: &Connection, rowid: i64, body: &str) {
    let has_index = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'body_fts'",
            [],
            |_| Ok(()),
        )
        .is_ok();
    if !has_index {
        return;
    }
    let text = visible_text(body);
    let _ = conn.execute("DELETE FROM body_fts WHERE rowid = ?1", params![rowid]);
    if let Err(e) = conn.execute(
        "INSERT INTO body_fts (rowid, text) VALUES (?1, ?2)",
        params![rowid, text],
    ) {
        tracing::warn!("cache body index failed: {e}");
    }
}

/// Create the body index when this SQLite supports FTS5, and fill it once
/// from bodies cached before it existed.
fn ensure_body_index(conn: &Connection) {
    if conn.execute_batch(BODY_FTS).is_err() {
        return;
    }
    let indexed: i64 = conn
        .query_row("SELECT count(*) FROM body_fts", [], |r| r.get(0))
        .unwrap_or(0);
    if indexed > 0 {
        return;
    }
    let rows: Vec<(i64, String)> = match conn.prepare("SELECT rowid, body FROM bodies") {
        Ok(mut stmt) => stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default(),
        Err(_) => return,
    };
    for (rowid, body) in rows {
        let _ = conn.execute(
            "INSERT INTO body_fts (rowid, text) VALUES (?1, ?2)",
            params![rowid, visible_text(&body)],
        );
    }
}
