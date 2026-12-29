//! The IMAP commands as Hylki sends them, each logged for the console
//! (#132): selection, UID sets, mailbox names, and thin wrappers that log
//! the command and its verdict.

use async_imap::error::{Error, ValidateError};
use async_imap::types::Fetch;
use async_imap::Session;
use futures::TryStreamExt;

// ---------------------------------------------------------------------------
// The IMAP conversation, for the console (#132 and every "it failed on my
// server" report): each command Hylki sends is logged as `> …` and the
// server's verdict as `< OK` or `< <error>`, under the `hylki::imap`
// target — commands and results only, never a message body or a password.
// The console keeps it whether or not console mode is on, so "Export log"
// carries it after the fact; stderr sees only the failures.
use crate::worker::imap::fetch_mode::compact_parse_error;

use crate::worker::imap::stream::ImapIo;
use crate::worker::imap::ImapSession;

/// Log a command about to be sent, or refuse it. One command is one line: a
/// line break inside it would start a second one, run by the server as the
/// user's own, and async-imap checks only some of what it is given. Every
/// command comes through here first, whatever its text was made from.
pub(in crate::worker) fn wire(cmd: &str) -> Result<(), Error> {
    if let Some(c) = cmd.chars().find(|c| matches!(c, '\r' | '\n' | '\0')) {
        tracing::warn!(target: "hylki::imap", "not sent, it holds a line break: {cmd:?}");
        return Err(Error::Validate(ValidateError(c)));
    }
    tracing::debug!(target: "hylki::imap", "> {cmd}");
    Ok(())
}

pub(super) fn wired<T>(cmd: &str, r: &Result<T, async_imap::error::Error>) {
    match r {
        Ok(_) => tracing::debug!(target: "hylki::imap", "< OK ({})", cmd_head(cmd)),
        Err(e) => wired_err(cmd, e),
    }
}

/// [`wired`] for a failure the caller still holds.
pub(super) fn wired_err(cmd: &str, e: &async_imap::error::Error) {
    tracing::warn!(target: "hylki::imap", "< {} ({cmd})", compact_parse_error(&e.to_string()))
}

/// The command's verb and first argument, for the terse OK line.
pub(super) fn cmd_head(cmd: &str) -> String {
    cmd.split_whitespace().take(3).collect::<Vec<_>>().join(" ")
}

pub(super) async fn sel(
    session: &mut ImapSession,
    path: &str,
) -> Result<async_imap::types::Mailbox, async_imap::error::Error> {
    let cmd = format!("SELECT {}", quote_mailbox(path));
    wire(&cmd)?;
    session.as_mut().set_selected_folder(None);
    let r = session.select(path).await;
    if r.is_ok() {
        session.as_mut().set_selected_folder(Some(path));
        session.as_mut().set_selected_writable();
    }
    wired(&cmd, &r);
    r
}

pub(super) async fn exam(
    session: &mut ImapSession,
    path: &str,
) -> Result<async_imap::types::Mailbox, async_imap::error::Error> {
    let cmd = format!("EXAMINE {}", quote_mailbox(path));
    wire(&cmd)?;
    session.as_mut().set_selected_folder(None);
    let r = session.examine(path).await;
    if r.is_ok() {
        session.as_mut().set_selected_folder(Some(path));
    }
    wired(&cmd, &r);
    r
}

/// PEEK reads work in either SELECT or EXAMINE. Reusing the mailbox already
/// selected on this connection avoids a round trip for every prefetched body.
/// List syncs still select explicitly to get current metadata, and writes
/// go through [`select_for_write`]. A new connection starts unselected.
pub(super) async fn select_for_read(
    session: &mut ImapSession,
    path: &str,
) -> Result<(), async_imap::error::Error> {
    if !session.as_mut().is_selected(path) {
        sel(session, path).await?;
    }
    Ok(())
}

/// A STORE or MOVE by UID needs the mailbox open read-write and nothing
/// fresher: UIDs do not change while it stays selected. Re-selecting before
/// each one cost a full SELECT per read toggle or archive, 2 to 3 seconds
/// apiece on a large Gmail inbox, and the reader queued behind them (#296).
/// Callers that read the SELECT reply (EXISTS, PERMANENTFLAGS) use [`sel`].
pub(super) async fn select_for_write(
    session: &mut ImapSession,
    path: &str,
) -> Result<(), async_imap::error::Error> {
    if !session.as_mut().is_selected_writable(path) {
        sel(session, path).await?;
    }
    Ok(())
}

pub(super) async fn fetch_uids<'a, S1: AsRef<str>, S2: AsRef<str>>(
    session: &'a mut ImapSession,
    set: S1,
    items: S2,
) -> Result<
    impl futures::Stream<Item = Result<Fetch, async_imap::error::Error>> + 'a + Send + Unpin,
    async_imap::error::Error,
> {
    let (set, items) = (set.as_ref().to_string(), items.as_ref().to_string());
    let cmd = format!("UID FETCH {set} {items}");
    wire(&cmd)?;
    let r = session.uid_fetch(set, items).await;
    wired(&cmd, &r);
    r
}

pub(super) async fn store_uids<'a, S1: AsRef<str>, S2: AsRef<str>>(
    session: &'a mut ImapSession,
    set: S1,
    query: S2,
) -> Result<
    impl futures::Stream<Item = Result<Fetch, async_imap::error::Error>> + 'a + Send + Unpin,
    async_imap::error::Error,
> {
    let (set, query) = (set.as_ref().to_string(), query.as_ref().to_string());
    let cmd = format!("UID STORE {set} {query}");
    wire(&cmd)?;
    let r = session.uid_store(set, query).await;
    wired(&cmd, &r);
    r
}

pub(super) async fn copy_uids(
    session: &mut ImapSession,
    set: &str,
    dest: &str,
) -> Result<(), async_imap::error::Error> {
    let cmd = format!("UID COPY {set} {}", quote_mailbox(dest));
    wire(&cmd)?;
    let r = session.uid_copy(set, quote_mailbox(dest)).await;
    wired(&cmd, &r);
    r
}

pub(super) async fn mv_uids(
    session: &mut ImapSession,
    set: &str,
    dest: &str,
) -> Result<(), async_imap::error::Error> {
    let cmd = format!("UID MOVE {set} {}", quote_mailbox(dest));
    wire(&cmd)?;
    let r = session.uid_mv(set, dest).await;
    wired(&cmd, &r);
    r
}

pub(super) async fn expunge_uids<'a, S: AsRef<str>>(
    session: &'a mut ImapSession,
    set: S,
) -> Result<
    impl futures::Stream<Item = Result<u32, async_imap::error::Error>> + 'a + Send,
    async_imap::error::Error,
> {
    let set = set.as_ref().to_string();
    let cmd = format!("UID EXPUNGE {set}");
    wire(&cmd)?;
    let r = session.uid_expunge(set).await;
    wired(&cmd, &r);
    r
}

pub(super) async fn expunge_all<'a>(
    session: &'a mut ImapSession,
) -> Result<
    impl futures::Stream<Item = Result<u32, async_imap::error::Error>> + 'a + Send,
    async_imap::error::Error,
> {
    let cmd = "EXPUNGE";
    wire(cmd)?;
    let r = session.expunge().await;
    wired(cmd, &r);
    r
}

pub(super) async fn search_uids<S: AsRef<str>>(
    session: &mut ImapSession,
    query: S,
) -> Result<std::collections::HashSet<u32>, async_imap::error::Error> {
    let cmd = format!("UID SEARCH {}", query.as_ref());
    wire(&cmd)?;
    let r = session.uid_search(query.as_ref()).await;
    wired(&cmd, &r);
    r
}

/// Whether the server says that one command covers only so many messages
/// (`MESSAGELIMIT`, RFC 9738).
pub(super) async fn limits_messages(session: &mut ImapSession) -> bool {
    // Reads the capabilities if this connection has not yet.
    has_capability(session, "IMAP4REV1").await.is_some()
        && session
            .as_mut()
            .capabilities()
            .is_some_and(|caps| caps.iter().any(|c| c.starts_with("MESSAGELIMIT=")))
}

/// Whether the server lists `name` among its capabilities, read once per
/// connection; `None` when it would not say.
pub(super) async fn has_capability<S>(session: &mut Session<ImapIo<S>>, name: &str) -> Option<bool>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    if session.as_mut().capabilities().is_none() {
        let cmd = "CAPABILITY";
        wire(cmd).ok()?;
        let r = session.capabilities().await;
        wired(cmd, &r);
        let caps = r.ok()?;
        let list = caps
            .iter()
            .map(|c| match c {
                async_imap::types::Capability::Imap4rev1 => "IMAP4REV1".to_string(),
                async_imap::types::Capability::Auth(a) => format!("AUTH={}", a.to_uppercase()),
                async_imap::types::Capability::Atom(a) => a.to_uppercase(),
            })
            .collect();
        session.as_mut().set_capabilities(list);
    }
    let caps = session.as_mut().capabilities()?;
    Some(caps.iter().any(|c| c.eq_ignore_ascii_case(name)))
}

/// Tell the server who we are (RFC 2971) when it offers `ID`. NetEase's
/// 163/126/yeah.net accounts answer `SELECT` and `EXAMINE` with "Unsafe
/// Login" until the client has sent it, while `LOGIN` and `LIST` work
/// without it, so the account lists its folders and then fails to open any
/// of them. Asked only of servers that advertise `ID`, once per connection.
pub(super) async fn identify<S>(session: &mut Session<ImapIo<S>>)
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    if has_capability(session, "ID").await != Some(true) {
        return;
    }
    let version = env!("CARGO_PKG_VERSION");
    let cmd = format!("ID (\"name\" \"Hylki\" \"version\" \"{version}\" \"vendor\" \"Hyprlab\")");
    if wire(&cmd).is_err() {
        return;
    }
    let r = session
        .id([
            ("name", Some("Hylki")),
            ("version", Some(version)),
            ("vendor", Some("Hyprlab")),
        ])
        .await;
    wired(&cmd, &r);
}

/// How many messages in the selected mailbox match `query`, counted by the
/// server (ESEARCH, RFC 4731) so only the number comes back. `None` when
/// the server has no ESEARCH or its answer does not read as one; the
/// caller then counts the UIDs itself.
///
/// A plain `UID SEARCH UNSEEN` answers with every UID: for a Gmail All Mail
/// holding 234,000 unread messages, about 1.5 MB per count, and the folder
/// watchers counted again on every change (#296).
pub(super) async fn search_count(session: &mut ImapSession, query: &str) -> Option<u32> {
    use async_imap::imap_proto::{Response, Status};
    if !has_capability(session, "ESEARCH").await? {
        return None;
    }
    let cmd = format!("UID SEARCH RETURN (COUNT) {query}");
    wire(&cmd).ok()?;
    session.as_mut().hold_untagged(b"* ESEARCH ");
    let answered = match session.run_command(&cmd).await {
        Ok(id) => loop {
            match session.read_response().await {
                Some(Ok(reply)) => match reply.parsed() {
                    Response::Done { tag, status, .. } if *tag == id => {
                        break matches!(status, Status::Ok);
                    }
                    _ => {}
                },
                Some(Err(_)) | None => break false,
            }
        },
        Err(_) => false,
    };
    let held = session.as_mut().release_namespace();
    if !answered {
        tracing::warn!(target: "hylki::imap", "< no count ({})", cmd_head(&cmd));
        return None;
    }
    let count = esearch_count(held.as_deref().unwrap_or_default());
    tracing::debug!(target: "hylki::imap", "< OK ({}) COUNT {count:?}", cmd_head(&cmd));
    count
}

/// The `COUNT` in an `* ESEARCH` response. A server that found nothing may
/// leave out the response, or the count, altogether: that is zero.
fn esearch_count(raw: &[u8]) -> Option<u32> {
    let text = std::str::from_utf8(raw).ok()?;
    let mut words = text.split_ascii_whitespace();
    while let Some(w) = words.next() {
        if w.eq_ignore_ascii_case("COUNT") {
            return words.next()?.trim_end_matches(')').parse().ok();
        }
    }
    Some(0)
}

pub(super) async fn create_box(
    session: &mut ImapSession,
    path: &str,
) -> Result<(), async_imap::error::Error> {
    let cmd = format!("CREATE {}", quote_mailbox(path));
    wire(&cmd)?;
    let r = session.create(path).await;
    wired(&cmd, &r);
    r
}

pub(super) async fn subscribe_box(
    session: &mut ImapSession,
    path: &str,
) -> Result<(), async_imap::error::Error> {
    let cmd = format!("SUBSCRIBE {}", quote_mailbox(path));
    wire(&cmd)?;
    let r = session.subscribe(path).await;
    wired(&cmd, &r);
    r
}

pub(super) async fn unsubscribe_box(
    session: &mut ImapSession,
    path: &str,
) -> Result<(), async_imap::error::Error> {
    let cmd = format!("UNSUBSCRIBE {}", quote_mailbox(path));
    wire(&cmd)?;
    let r = session.unsubscribe(path).await;
    wired(&cmd, &r);
    r
}

pub(super) async fn rename_box(
    session: &mut ImapSession,
    from: &str,
    to: &str,
) -> Result<(), async_imap::error::Error> {
    let cmd = format!("RENAME {} {}", quote_mailbox(from), quote_mailbox(to));
    wire(&cmd)?;
    let r = session.rename(from, to).await;
    wired(&cmd, &r);
    r
}

pub(super) async fn delete_box(
    session: &mut ImapSession,
    path: &str,
) -> Result<(), async_imap::error::Error> {
    let cmd = format!("DELETE {}", quote_mailbox(path));
    wire(&cmd)?;
    let r = session.delete(path).await;
    wired(&cmd, &r);
    r
}

pub(super) async fn box_status(
    session: &mut ImapSession,
    path: &str,
    items: &str,
) -> Result<async_imap::types::Mailbox, async_imap::error::Error> {
    let cmd = format!("STATUS {} {items}", quote_mailbox(path));
    wire(&cmd)?;
    let r = session.status(path, items).await;
    wired(&cmd, &r);
    r
}

/// async-imap puts the folder name of an APPEND in quotes as it stands,
/// unlike every other command's, so it is escaped here.
pub(super) async fn append_msg(
    session: &mut ImapSession,
    path: &str,
    flags: Option<&str>,
    raw: &[u8],
) -> Result<(), async_imap::error::Error> {
    let cmd = format!(
        "APPEND {} {} ({} bytes)",
        quote_mailbox(path),
        flags.unwrap_or(""),
        raw.len()
    );
    wire(&cmd)?;
    let r = session.append(escaped(path), flags, None, raw).await;
    wired(&cmd, &r);
    r
}

pub(super) async fn append_dated(
    session: &mut ImapSession,
    path: &str,
    flags: Option<&str>,
    date: Option<&str>,
    raw: &[u8],
) -> Result<(), async_imap::error::Error> {
    let cmd = format!(
        "APPEND {} {} {} ({} bytes)",
        quote_mailbox(path),
        flags.unwrap_or(""),
        date.unwrap_or(""),
        raw.len()
    );
    wire(&cmd)?;
    let r = session.append(escaped(path), flags, date, raw).await;
    wired(&cmd, &r);
    r
}

/// Text for the inside of an IMAP quoted string: backslashes and quotes
/// escaped (RFC 3501 §4.3). A line break has no escape; [`wire`] refuses it.
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    for c in text.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Any text as an IMAP quoted string. What a message, a link or a person
/// supplied goes into a command through here and no other way.
pub(super) fn quoted(text: &str) -> String {
    format!("\"{}\"", escaped(text))
}

/// A mailbox name as an IMAP quoted string.
pub(super) fn quote_mailbox(name: &str) -> String {
    quoted(name)
}

/// A LIST or LSUB name as the server meant it. imap-proto hands a quoted
/// string back with its escapes still in, so `"\\All"` arrives as `\\All`
/// and quote_mailbox would escape it a second time (#514). Atoms cannot hold
/// a backslash, so only a literal could be wrongly unescaped, and only one
/// that holds `\\` or `\"`.
pub(super) fn imap_unquote(raw: &str) -> std::borrow::Cow<'_, str> {
    if !raw.contains('\\') {
        return std::borrow::Cow::Borrowed(raw);
    }
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some(next @ ('\\' | '"')) => out.push(next),
                Some(next) => {
                    out.push(c);
                    out.push(next);
                }
                None => out.push(c),
            }
        } else {
            out.push(c);
        }
    }
    std::borrow::Cow::Owned(out)
}

/// A sequence-number FETCH through the conversation log, like the UID
/// wrappers: the summary fetch is the one a server rejects (#226), and its
/// command and verdict were the two lines missing from the export.
pub(super) async fn logged_fetch(
    session: &mut ImapSession,
    range: &str,
    query: &str,
) -> Result<Vec<Fetch>, async_imap::error::Error> {
    let cmd = format!("FETCH {range} {query}");
    wire(&cmd)?;
    let r: Result<Vec<Fetch>, async_imap::error::Error> =
        async { session.fetch(range, query).await?.try_collect().await }.await;
    wired(&cmd, &r);
    r
}

/// A UID list as an IMAP sequence set: sorted, without repeats, and with
/// runs collapsed to ranges (`3,4,5,9` → `3:5,9`). Every command that takes
/// a set goes through here: iCloud (and Exchange) answer an unsorted set —
/// which a selection taken in list order, newest first, always was — with
/// "Parse Error", so a bulk delete or move there failed outright.
pub(super) fn uid_set(uids: &[u32]) -> String {
    let mut sorted: Vec<u32> = uids.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut out = String::new();
    let mut i = 0;
    while i < sorted.len() {
        let start = sorted[i];
        let mut end = start;
        while i + 1 < sorted.len() && sorted[i + 1] == end + 1 {
            i += 1;
            end = sorted[i];
        }
        if !out.is_empty() {
            out.push(',');
        }
        if end > start {
            out.push_str(&format!("{start}:{end}"));
        } else {
            out.push_str(&start.to_string());
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod uid_set_tests {
    use super::{imap_unquote, quote_mailbox, uid_set};
    use crate::worker::imap::wire::cmd_head;

    #[test]
    fn mailbox_names_are_quoted_for_copy() {
        assert_eq!(quote_mailbox("Deleted Messages"), "\"Deleted Messages\"");
        assert_eq!(quote_mailbox("INBOX"), "\"INBOX\"");
        assert_eq!(quote_mailbox("a\"b\\c"), "\"a\\\"b\\\\c\"");
    }

    #[test]
    fn listed_names_go_back_to_the_server_as_listed() {
        use async_imap::imap_proto::{MailboxDatum, Response};
        let line = b"* LIST (\\HasNoChildren) \"\\\\\" \"\\\\All\"\r\n";
        let Ok((
            _,
            Response::MailboxData(MailboxDatum::List {
                delimiter, name, ..
            }),
        )) = async_imap::imap_proto::parser::parse_response(line)
        else {
            panic!("LIST did not parse");
        };
        assert_eq!(imap_unquote(&name), "\\All");
        assert_eq!(
            delimiter.as_deref().map(imap_unquote).as_deref(),
            Some("\\")
        );
        assert_eq!(quote_mailbox(&imap_unquote(&name)), "\"\\\\All\"");
        assert_eq!(imap_unquote("[Gmail]/All Mail"), "[Gmail]/All Mail");
        assert_eq!(imap_unquote("a\\\"b\\x"), "a\"b\\x");
    }

    #[test]
    fn sets_are_sorted_deduplicated_and_ranged() {
        assert_eq!(uid_set(&[1005, 1003, 999, 1004]), "999,1003:1005");
        assert_eq!(uid_set(&[7, 7, 7]), "7");
        assert_eq!(uid_set(&[3, 4, 5, 9]), "3:5,9");
        assert_eq!(uid_set(&[]), "");
    }

    #[test]
    fn the_wire_log_shows_three_words_of_a_command() {
        assert_eq!(cmd_head("UID FETCH 1:5 (FLAGS)"), "UID FETCH 1:5");
        assert_eq!(cmd_head("  NOOP "), "NOOP");
        assert_eq!(cmd_head(""), "");
    }
}

#[cfg(test)]
mod esearch_tests {
    use super::esearch_count;

    #[test]
    fn an_esearch_count_is_read() {
        assert_eq!(
            esearch_count(b"* ESEARCH (TAG \"A12\") UID COUNT 234460\r\n"),
            Some(234460)
        );
        assert_eq!(esearch_count(b"* ESEARCH (TAG \"A1\") UID\r\n"), Some(0));
        assert_eq!(esearch_count(b""), Some(0));
        assert_eq!(esearch_count(b"* ESEARCH UID COUNT many\r\n"), None);
    }
}

#[cfg(test)]
mod identify_tests {
    use super::identify;
    use crate::worker::imap::stream::ImapIo;

    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream};

    /// A session on a duplex stream, past the LOGIN handshake.
    async fn logged_in() -> (
        async_imap::Session<ImapIo<DuplexStream>>,
        BufReader<DuplexStream>,
    ) {
        let (client, server) = tokio::io::duplex(1024);
        let login = tokio::spawn(async move {
            async_imap::Client::new(ImapIo::new(client))
                .login("test", "test")
                .await
                .unwrap()
        });
        let mut server = BufReader::new(server);
        let (tag, _) = read_command(&mut server).await;
        server
            .get_mut()
            .write_all(format!("{tag} OK logged in\r\n").as_bytes())
            .await
            .unwrap();
        (login.await.unwrap(), server)
    }

    /// The next command the server sees: its tag, and the line.
    async fn read_command(server: &mut BufReader<DuplexStream>) -> (String, String) {
        let mut line = String::new();
        server.read_line(&mut line).await.unwrap();
        let tag = line
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_string();
        (tag, line)
    }

    #[tokio::test]
    async fn id_is_sent_when_the_server_offers_it() {
        let (mut session, mut server) = logged_in().await;
        let client = tokio::spawn(async move {
            identify(&mut session).await;
            session
        });

        let (tag, line) = read_command(&mut server).await;
        assert!(line.contains("CAPABILITY"), "{line:?}");
        server
            .get_mut()
            .write_all(format!("* CAPABILITY IMAP4rev1 ID\r\n{tag} OK done\r\n").as_bytes())
            .await
            .unwrap();

        let (tag, line) = read_command(&mut server).await;
        assert!(line.contains("ID ("), "{line:?}");
        assert!(line.contains("\"name\" \"Hylki\""), "{line:?}");
        assert!(line.contains("\"version\""), "{line:?}");
        server
            .get_mut()
            .write_all(format!("{tag} OK ID completed\r\n").as_bytes())
            .await
            .unwrap();

        drop(client.await.unwrap());
    }

    #[tokio::test]
    async fn nothing_is_sent_when_the_server_does_not_offer_id() {
        let (mut session, mut server) = logged_in().await;
        let client = tokio::spawn(async move {
            identify(&mut session).await;
            session
        });

        let (tag, line) = read_command(&mut server).await;
        assert!(line.contains("CAPABILITY"), "{line:?}");
        server
            .get_mut()
            .write_all(format!("* CAPABILITY IMAP4rev1\r\n{tag} OK done\r\n").as_bytes())
            .await
            .unwrap();

        let mut extra = String::new();
        let quiet = tokio::time::timeout(
            std::time::Duration::from_millis(200),
            server.read_line(&mut extra),
        )
        .await;
        assert!(
            quiet.is_err(),
            "unexpected command after CAPABILITY: {extra:?}"
        );

        drop(client.await.unwrap());
    }
}
