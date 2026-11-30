//! Drop LIST and LSUB attributes that begin with a standard one's name
//! (`\ArchiveInbox`) before async-imap reads them (#730).
//!
//! imap-proto tries the standard attributes as prefixes, so `\ArchiveInbox`
//! reads as `\Archive` followed by a stray `Inbox`, and the whole LIST reply
//! fails: no folders at all. Active24 (imap.websupport.cz) sends it beside
//! the real `\Archive`. Such attributes are private to their server and
//! Hylki reads none of them, so leaving them out loses nothing.

/// The attributes imap-proto knows by name, the ones it matches as a prefix.
const KNOWN: [&[u8]; 11] = [
    b"\\Noinferiors",
    b"\\Noselect",
    b"\\Marked",
    b"\\Unmarked",
    b"\\All",
    b"\\Archive",
    b"\\Drafts",
    b"\\Flagged",
    b"\\Junk",
    b"\\Sent",
    b"\\Trash",
];

/// Whether `line` is a LIST or LSUB reply, in any case.
pub(super) fn is_list(line: &[u8]) -> bool {
    [b"* LIST (", b"* LSUB ("]
        .iter()
        .any(|start| line.len() >= start.len() && line[..start.len()].eq_ignore_ascii_case(*start))
}

/// Copy the LIST or LSUB reply `line` to `out`, leaving out every attribute
/// that a standard one's name is a prefix of. Returns whether one was left
/// out.
pub(super) fn repair(line: &[u8], out: &mut Vec<u8>) -> bool {
    // "* LIST (" and "* LSUB (" are the same length.
    let open = b"* LIST (".len();
    let Some(len) = line[open..].iter().position(|&b| b == b')') else {
        out.extend_from_slice(line);
        return false;
    };
    let list = &line[open..open + len];
    let kept: Vec<&[u8]> = list
        .split(|&b| b == b' ')
        .filter(|attribute| !attribute.is_empty() && !shadowed(attribute))
        .collect();
    if kept.len() == list.split(|&b| b == b' ').filter(|a| !a.is_empty()).count() {
        out.extend_from_slice(line);
        return false;
    }
    out.extend_from_slice(&line[..open]);
    out.extend_from_slice(&kept.join(&b' '));
    out.extend_from_slice(&line[open + len..]);
    true
}

/// Whether imap-proto would read the start of `attribute` as a standard
/// attribute and then stop short of its end.
fn shadowed(attribute: &[u8]) -> bool {
    KNOWN.iter().any(|known| {
        attribute.len() > known.len() && attribute[..known.len()].eq_ignore_ascii_case(known)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed(line: &[u8]) -> (Vec<u8>, bool) {
        let mut out = Vec::new();
        let dropped = repair(line, &mut out);
        (out, dropped)
    }

    #[test]
    fn drops_the_attribute_in_the_report() {
        let line: &[u8] = b"* LIST (\\HasChildren \\Archive \\ArchiveInbox \\Noselect \\iacLookup \\iacRead) \"/\" \"Archive\"\r\n";
        assert!(is_list(line));
        let (out, dropped) = fixed(line);
        assert!(dropped);
        assert_eq!(
            out,
            b"* LIST (\\HasChildren \\Archive \\Noselect \\iacLookup \\iacRead) \"/\" \"Archive\"\r\n"
        );
    }

    #[test]
    fn the_repaired_reply_parses() {
        let line: &[u8] =
            b"* LSUB (\\ArchiveInbox \\allmail \\SentItems) \"/\" \"Archive/2026\"\r\n";
        let (out, _) = fixed(line);
        assert_eq!(out, b"* LSUB () \"/\" \"Archive/2026\"\r\n");
        assert!(async_imap::imap_proto::parser::parse_response(line).is_err());
        assert!(async_imap::imap_proto::parser::parse_response(&out).is_ok());
    }

    #[test]
    fn other_lines_and_attributes_pass_unchanged() {
        let line: &[u8] = b"* LIST (\\HasNoChildren \\Sent \\Marked) \"/\" \"Sent\"\r\n";
        assert_eq!(fixed(line), (line.to_vec(), false));
        assert!(!is_list(b"* FLAGS (\\Archived)\r\n"));
        assert!(!is_list(b"* STATUS \"LIST (\" (MESSAGES 1)\r\n"));
        assert!(is_list(b"* list (\\Noselect) \"/\" a\r\n"));
    }
}
