//! Who wrote in a conversation, for its row's name line (#752).

use std::collections::HashSet;

use crate::i18n::i18n;
use crate::models::Message;
use crate::ui::message_row::Writer;

/// The people who wrote in a conversation, each once and you as "me":
/// whoever started it first, then the rest in the order they last wrote, so
/// the name at the end is who the conversation waits on, as the row's
/// preview and date are. `msgs` pairs each message with whether it counts as
/// unread here; the parts filed in other folders never do, as with the
/// row's dot. Empty when fewer than two people wrote: the row names the one
/// sender as it always has.
pub(super) fn thread_writers(msgs: &[(&Message, bool)]) -> Vec<Writer> {
    let mut sorted = msgs.to_vec();
    sorted.sort_by_key(|(m, _)| m.timestamp);
    let mut keys: Vec<String> = Vec::new();
    // Each writer, and when they last wrote.
    let mut found: Vec<(Writer, i64)> = Vec::new();
    for (m, unread) in sorted {
        let own = crate::services::avatar::account_face(&m.from_addr).is_some();
        let key = if own {
            String::new()
        } else {
            m.shown_from_addr().to_ascii_lowercase()
        };
        if let Some(at) = keys.iter().position(|k| *k == key) {
            let (writer, last) = &mut found[at];
            writer.unread |= unread;
            *last = m.timestamp;
            continue;
        }
        let name = if own {
            i18n("me")
        } else {
            m.shown_from_name_or_addr().into_owned()
        };
        let short = if own { name.clone() } else { first_name(&name) };
        keys.push(key);
        found.push((
            Writer {
                name,
                short,
                unread,
            },
            m.timestamp,
        ));
    }
    if found.len() < 2 {
        return Vec::new();
    }
    let first = found.remove(0);
    // Stable: two who last wrote at the same time keep the order they
    // joined in.
    found.sort_by_key(|(_, last)| *last);
    std::iter::once(first)
        .chain(found)
        .map(|(writer, _)| writer)
        .collect()
}

/// Whose face a conversation's row wears when `last`, who wrote last, is
/// you: the other person who wrote last, as (name, address), so answering a
/// message does not put your own picture on it. `None` when the last word
/// is not yours, or nobody else wrote.
pub(super) fn face_of_other<'a>(
    msgs: impl Iterator<Item = &'a Message>,
    last: &str,
    own: &HashSet<String>,
) -> Option<(String, String)> {
    let is_own = |addr: &str| own.contains(&addr.trim().to_lowercase());
    if !is_own(last) {
        return None;
    }
    let other = msgs
        .filter(|m| !is_own(&m.from_addr))
        .max_by_key(|m| m.timestamp)?;
    let (name, addr) = other.sender();
    Some((name.to_string(), addr.to_string()))
}

/// The name a row of several writers calls someone by, as Gmail does: the
/// first word of their name, the one after the comma of "Turner, Sophie",
/// or the part of a bare address before the @.
pub(super) fn first_name(name: &str) -> String {
    let name = name.trim();
    if !name.contains(' ') {
        if let Some((local, _)) = name.split_once('@') {
            if !local.is_empty() {
                return local.to_string();
            }
        }
    }
    let given = match name.split_once(',') {
        Some((_, given)) if !given.trim().is_empty() => given,
        _ => name,
    };
    given.split_whitespace().next().unwrap_or(name).to_string()
}
