//! Mail imported from a file into an IMAP folder (#398): filed under the
//! date it was sent, and left out when the folder holds it already.

use async_imap::error::Error;
use async_imap::types::Fetch;
use futures::TryStreamExt;

use super::mutate::import_flags;
use super::wire::{append_dated, fetch_uids, search_uids, sel, uid_set};
use super::ImapSession;
use crate::worker::import_plan::exact_message_id;
use crate::worker::jmap::crlf_line_endings;
use crate::worker::{FromFile, Stored};

/// Store `raw` in `path`, unless it is there: `cached` are the UIDs the
/// cache lists it under.
pub(super) async fn append_from_file(
    sess: &mut ImapSession,
    path: &str,
    raw: &[u8],
    (seen, flagged): (bool, bool),
    file: FromFile,
    cached: &[u32],
) -> Result<Stored, Error> {
    if !file.new_folder && holds(sess, path, raw, cached).await? {
        return Ok(Stored::AlreadyThere);
    }
    let flags = import_flags(seen, flagged, file.answered);
    let date = file.received.and_then(append_date);
    // Files written on Linux end their lines with a bare LF, which some
    // servers refuse.
    let raw = crlf_line_endings(raw);
    append_dated(sess, path, flags.as_deref(), date.as_deref(), &raw).await?;
    Ok(Stored::New)
}

/// Whether the folder has the message. The cache alone is not taken at its
/// word, as another client may have deleted it since; a server whose
/// search finds nothing by header (Stalwart) is asked for what the cache
/// knows.
async fn holds(
    sess: &mut ImapSession,
    path: &str,
    raw: &[u8],
    cached: &[u32],
) -> Result<bool, Error> {
    let Some(id) = exact_message_id(raw) else {
        return Ok(false);
    };
    sel(sess, path).await?;
    if !cached.is_empty() {
        let there: Vec<Fetch> = fetch_uids(sess, uid_set(cached), "(UID)")
            .await?
            .try_collect()
            .await?;
        if !there.is_empty() {
            return Ok(true);
        }
    }
    let Some(query) = search_for(&id) else {
        return Ok(false);
    };
    match search_uids(sess, query).await {
        Ok(uids) => Ok(!uids.is_empty()),
        // No header search here: better twice than not at all.
        Err(Error::No(_) | Error::Bad(_)) => Ok(false),
        Err(e) => Err(e),
    }
}

/// The search for one Message-ID, in its brackets so that no longer id
/// ending the same way matches. `None` for an id that would not fit in a
/// quoted string: it comes from a file, which can say anything.
fn search_for(id: &str) -> Option<String> {
    id.bytes()
        .all(|b| b.is_ascii_graphic() && !matches!(b, b'"' | b'\\'))
        .then(|| format!("HEADER Message-ID \"<{id}>\""))
}

/// A time as APPEND takes it.
fn append_date(at: i64) -> Option<String> {
    chrono::DateTime::from_timestamp(at, 0)
        .map(|d| d.format("\"%d-%b-%Y %H:%M:%S +0000\"").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_id_that_fits_a_quoted_string_is_searched_for() {
        assert_eq!(
            search_for("a.1@x").as_deref(),
            Some("HEADER Message-ID \"<a.1@x>\"")
        );
        assert_eq!(search_for("a\" DELETED \"b@x"), None);
        assert_eq!(search_for("a@x\r\nA1 LOGOUT"), None);
        assert_eq!(search_for("a\\@x"), None);
    }

    #[test]
    fn the_date_is_an_imap_date_time() {
        assert_eq!(
            append_date(1_751_363_557).as_deref(),
            Some("\"01-Jul-2025 09:52:37 +0000\"")
        );
    }
}
