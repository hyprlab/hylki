//! The cache's tables and the version numbers that decide what an
//! upgrade drops. Both are the on-disk format: see `open.rs` for how an
//! older database is brought up to date.

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS folders (
    account_id INTEGER NOT NULL,
    path       TEXT    NOT NULL,
    name       TEXT    NOT NULL,
    kind       INTEGER NOT NULL,
    unread     INTEGER NOT NULL,
    ord        INTEGER NOT NULL,
    childless  INTEGER NOT NULL DEFAULT 0,
    id         INTEGER NOT NULL DEFAULT 0,
    total      INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (account_id, path)
);
-- How an IMAP account's folders nest (#554), as its server said at the
-- last connect: the delimiter (NULL for a flat server), the personal
-- namespace (NULL for none) and whether the server said it (0 without
-- NAMESPACE). Known before the next connect, so the sidebar draws the
-- tree and folders can be made at once.
CREATE TABLE IF NOT EXISTS imap_hierarchy (
    account_id INTEGER NOT NULL PRIMARY KEY,
    delimiter  TEXT,
    prefix     TEXT,
    said       INTEGER NOT NULL DEFAULT 1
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
CREATE TABLE IF NOT EXISTS label_fill (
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
    gmail_labels   TEXT    NOT NULL DEFAULT '',
    answered       INTEGER NOT NULL DEFAULT 0,
    forwarded      INTEGER NOT NULL DEFAULT 0,
    bcc            TEXT    NOT NULL DEFAULT '',
    reply_to_name  TEXT    NOT NULL DEFAULT '',
    PRIMARY KEY (account_id, folder_path, uid)
);
CREATE INDEX IF NOT EXISTS messages_by_message_id ON messages (message_id);
-- Starred mail across an account's folders (the unified Starred view, #482,
-- and smart folders asking for stars): a few rows out of a whole mailbox.
CREATE INDEX IF NOT EXISTS messages_starred ON messages (account_id, ts) WHERE starred = 1;
-- A folder's newest messages, read first so a list shows before the rest of
-- a large folder is in.
CREATE INDEX IF NOT EXISTS messages_by_folder_ts ON messages (account_id, folder_path, ts);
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
    retained    INTEGER NOT NULL DEFAULT 4,
    PRIMARY KEY (account_id, folder_path, uid)
);
-- A covering index avoids reading large bodies to check their offline level.
CREATE INDEX IF NOT EXISTS body_levels ON bodies (account_id, folder_path, uid, retained);
-- Snapshot the upper bound once. A fresh cache has no old bodies.
CREATE TABLE IF NOT EXISTS inline_backfill AS
    SELECT rowid AS last FROM bodies ORDER BY rowid DESC LIMIT 1;
-- Only the body references belong to an account. Each occurrence
-- records a byte offset in the shortened HTML, never a sender-chosen key.
CREATE TABLE IF NOT EXISTS inline_images (
    id         INTEGER PRIMARY KEY,
    digest     BLOB NOT NULL,
    data       BLOB NOT NULL
);
CREATE INDEX IF NOT EXISTS inline_images_by_digest ON inline_images (digest);
CREATE TABLE IF NOT EXISTS body_images (
    account_id  INTEGER NOT NULL,
    folder_path TEXT NOT NULL,
    uid         INTEGER NOT NULL,
    offset      INTEGER NOT NULL,
    image_id    INTEGER NOT NULL REFERENCES inline_images(id),
    PRIMARY KEY (account_id, folder_path, uid, offset),
    FOREIGN KEY (account_id, folder_path, uid) REFERENCES bodies
        ON UPDATE CASCADE ON DELETE CASCADE
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS body_images_by_image ON body_images (image_id);
CREATE TRIGGER IF NOT EXISTS body_image_gone AFTER DELETE ON body_images BEGIN
    DELETE FROM inline_images WHERE id = old.image_id
        AND NOT EXISTS (SELECT 1 FROM body_images WHERE image_id = old.image_id);
END;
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
    label       TEXT NOT NULL DEFAULT '',
    receipt     TEXT NOT NULL DEFAULT '',
    authority   TEXT,
    from_domain TEXT NOT NULL DEFAULT '',
    smime       TEXT NOT NULL DEFAULT '',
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
    send_at     INTEGER,
    forwards    TEXT    NOT NULL DEFAULT '',
    sent_raw    BLOB,
    bcc_of      INTEGER
);
-- A message that went out but whose copy the server would not take into
-- Sent (#678). Kept until an APPEND succeeds: by then it is the only copy
-- left, the draft it was written in having been deleted on send.
CREATE TABLE IF NOT EXISTS sent_copies (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id  INTEGER NOT NULL,
    raw         BLOB    NOT NULL,
    reply_path  TEXT,
    sent_path   TEXT,
    queued_at   INTEGER NOT NULL,
    attempts    INTEGER NOT NULL DEFAULT 1,
    last_error  TEXT    NOT NULL DEFAULT ''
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
CREATE TABLE IF NOT EXISTS account_owner (
    account_id INTEGER PRIMARY KEY,
    email      TEXT    NOT NULL
);
-- A reduction can finish just before the app quits or a writer blocks VACUUM.
CREATE TABLE IF NOT EXISTS pending_compaction (id INTEGER PRIMARY KEY);
CREATE TABLE IF NOT EXISTS account_storage (
    account_id INTEGER PRIMARY KEY,
    content    INTEGER NOT NULL CHECK (content BETWEEN 0 AND 4),
    files      INTEGER NOT NULL
);
-- Keep the message identity across refreshes. Only successfully indexed
-- files get a part, so a failed sibling can be retried independently.
CREATE TABLE IF NOT EXISTS document_accounts (account_id INTEGER PRIMARY KEY);
CREATE TABLE IF NOT EXISTS documents (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id INTEGER NOT NULL,
    folder_path TEXT NOT NULL,
    uid INTEGER NOT NULL,
    complete INTEGER NOT NULL DEFAULT 0,
    UNIQUE (account_id, folder_path, uid),
    FOREIGN KEY (account_id, folder_path, uid) REFERENCES bodies
        ON UPDATE CASCADE ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS document_parts (
    id INTEGER PRIMARY KEY,
    document_id INTEGER NOT NULL REFERENCES documents ON DELETE CASCADE,
    digest BLOB NOT NULL,
    ocr INTEGER NOT NULL DEFAULT 0,
    UNIQUE (document_id, digest)
);
CREATE TABLE IF NOT EXISTS document_queue (
    document_id INTEGER NOT NULL REFERENCES documents ON DELETE CASCADE,
    digest BLOB NOT NULL,
    data BLOB NOT NULL,
    UNIQUE (document_id, digest)
);
CREATE VIRTUAL TABLE IF NOT EXISTS document_text USING fts5(
    text, content='', contentless_delete=1, tokenize='unicode61 remove_diacritics 2'
);
CREATE TRIGGER IF NOT EXISTS document_part_gone AFTER DELETE ON document_parts BEGIN
    DELETE FROM document_text WHERE rowid = old.id;
END;
-- The words of each body on disk, for search (#509), by the body's rowid.
-- No copy of the text is kept; a body that goes takes its row with it.
CREATE VIRTUAL TABLE IF NOT EXISTS body_text USING fts5(
    text, content='', contentless_delete=1, tokenize='unicode61 remove_diacritics 2'
);
CREATE TRIGGER IF NOT EXISTS body_text_gone AFTER DELETE ON bodies BEGIN
    DELETE FROM body_text WHERE rowid = old.rowid;
END;
-- Revisit only bodies already on disk when the new word breaks arrive.
CREATE TABLE IF NOT EXISTS word_backfill AS
    SELECT rowid AS last FROM bodies ORDER BY rowid DESC LIMIT 1;
-- The mail of an account copied to On This Computer (#552), by Message-ID,
-- or where it has none by its place. The local tree keeps the same list,
-- which fills this table again after the cache is dropped.
CREATE TABLE IF NOT EXISTS local_copies (
    account_id  INTEGER NOT NULL,
    message_id  TEXT    NOT NULL,
    folder_path TEXT    NOT NULL,
    uid         INTEGER NOT NULL,
    PRIMARY KEY (account_id, message_id, folder_path, uid)
);
-- Drafts and templates as their own bytes, fetched ahead of time, so one
-- opens in the editor without waiting on the server. The Message-ID and
-- date tell a copy from a message that took its place at the same UID.
CREATE TABLE IF NOT EXISTS draft_copies (
    account_id  INTEGER NOT NULL,
    folder_path TEXT    NOT NULL,
    uid         INTEGER NOT NULL,
    message_id  TEXT    NOT NULL,
    ts          INTEGER NOT NULL,
    raw         BLOB    NOT NULL,
    PRIMARY KEY (account_id, folder_path, uid)
);
-- When a POP3 account's Trash and Junk were first seen to hold a message
-- (Unix time), which is what their automatic emptying counts from: the
-- folders are only here, and no server says when mail came into them.
CREATE TABLE IF NOT EXISTS filed_mail (
    account_id  INTEGER NOT NULL,
    folder_path TEXT    NOT NULL,
    uid         INTEGER NOT NULL,
    seen_at     INTEGER NOT NULL,
    PRIMARY KEY (account_id, folder_path, uid)
);
-- OpenPGP correspondents (Autocrypt Level 1 peer state, plus what a WKD or
-- keyserver lookup found), by lowercased address. Keys are fingerprints in
-- Hylki's own keyring of discovered keys, never the keys themselves.
CREATE TABLE IF NOT EXISTS pgp_peers (
    addr                TEXT    PRIMARY KEY,
    last_seen           INTEGER NOT NULL DEFAULT 0,
    autocrypt_timestamp INTEGER NOT NULL DEFAULT 0,
    autocrypt_key       TEXT    NOT NULL DEFAULT '',
    autocrypt_digest    TEXT    NOT NULL DEFAULT '',
    prefer_encrypt      INTEGER NOT NULL DEFAULT 0,
    gossip_timestamp    INTEGER NOT NULL DEFAULT 0,
    gossip_key          TEXT    NOT NULL DEFAULT '',
    gossip_digest       TEXT    NOT NULL DEFAULT '',
    found_key           TEXT    NOT NULL DEFAULT '',
    found_by            TEXT    NOT NULL DEFAULT '',
    found_checked       INTEGER NOT NULL DEFAULT 0,
    -- The Autocrypt key was learned before v28 and not seen since in mail a
    -- known server checked.
    unconfirmed         INTEGER NOT NULL DEFAULT 0
);
";

/// Every table whose rows belong to one account, by `account_id`. An account's
/// id is its place in the account list, so `Cache::claim_accounts` moves
/// these rows when the places change.
pub(super) const ACCOUNT_TABLES: [&str; 18] = [
    "document_accounts",
    "account_storage",
    "folders",
    "imap_hierarchy",
    "refs_repair",
    "messages",
    "local_tags",
    "bodies",
    "sender_checks",
    "attachments",
    "outbox",
    "sent_copies",
    "attachments_checked",
    "attachment_meta",
    "attachment_scan",
    "local_copies",
    "draft_copies",
    "filed_mail",
];

/// The tables of what can be had again from a server, by the folder it is
/// in, which go with a folder the account no longer has. Not `draft_copies`,
/// which prune themselves, or `local_copies`, which remembers what has been
/// copied whichever folder it came from.
pub(super) const FOLDER_TABLES: [&str; 10] = [
    "messages",
    "bodies",
    "sender_checks",
    "attachments",
    "attachments_checked",
    "attachment_meta",
    "attachment_scan",
    "refs_repair",
    "label_fill",
    "filed_mail",
];

/// The tables holding what was downloaded for one message, which are
/// dropped together.
pub(super) const DOWNLOADED_TABLES: [&str; 3] = ["bodies", "attachments", "attachments_checked"];

/// Bump when the table layout changes; older rows are dropped on open.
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
/// v21: a Reply-To on another domain no longer marks a verified sender
/// suspicious unless replies go to a mailbox host (A1 mail from a1.at
/// answered on email.a1.net was flagged). Suspicious verdicts stored earlier,
/// and the bodies served with them, are dropped once so those messages are
/// checked again when next opened; every other cached body stays.
/// v22: a sender check records whose `Authentication-Results` it read and
/// the From: domain, which the reader learns the account's provider from,
/// and ignores headers from another site than the topmost one. Verdicts
/// stored earlier have neither, so they are checked again.
/// v23: the one-click unsubscribe POST goes only to an https handle, and
/// only for a sender with nothing wrong or a DKIM signature over the header
/// (#596). Stored routes lose a one-click handle these rules would not give
/// them, in place: the banner opens the list's page for those instead.
/// v24: `format=flowed` plain text is shown with its soft line breaks joined
/// (#606). Plain bodies with a space before a line break are dropped once to
/// render again; the rest of the cache stays.
/// v25: plain text links email addresses, Matrix IDs and fediverse handles
/// (#653). Plain bodies holding an `@` are dropped once to render again.
/// v26: S/MIME mail is decrypted and its signature checked (#847). Messages
/// known to carry a `smime.p7m` or `smime.p7s` are dropped once: their
/// cached bodies are blank, or have no verdict.
/// v28: keys learned from Autocrypt headers are marked unconfirmed, as a
/// sender could forge the check they were taken on (v27 was never released).
pub(super) const SCHEMA_VERSION: i64 = 28;

/// The newest version whose change altered how bodies are *rendered* or how
/// senders are checked. Opening a database older than this drops `bodies` and
/// `sender_checks` so they rebuild; a later purely-additive bump must not,
/// or every such release would cost users a full re-fetch of everything they
/// had read. Raise this only when the rendering itself changes.
pub(super) const RENDER_VERSION: i64 = 22;

/// (Adding a *new* table needs no bump: `SCHEMA` runs `CREATE TABLE IF NOT
/// EXISTS` on every open, so an existing cache gains it in place. A bump is for
/// changing or invalidating what is already stored — it costs users a re-render
/// or a re-sync.)
///
/// The first version whose table *layout* matches the current `SCHEMA`. At or
/// above this, an upgrade only needs to drop the derived caches, not the
/// expensive message index (which would force a whole-mailbox re-sync).
pub(super) const LAYOUT_VERSION: i64 = 6;
