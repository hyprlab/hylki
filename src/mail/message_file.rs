//! A message kept as a file: a `.eml` saved whole, an Outlook `.msg`, an
//! mbox file of several, or a message attached to another one (#398, #622).

/// Whether a file name says it holds a message: `.eml`, the usual name for a
/// message saved whole, or Outlook's `.msg`.
pub(crate) fn has_message_suffix(name: &str) -> bool {
    std::path::Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("eml") || e.eq_ignore_ascii_case("msg"))
}

/// Whether a file name is a whole message's, as every attached message is
/// listed (see [`attached_message_name`]).
pub(crate) fn is_eml(name: &str) -> bool {
    std::path::Path::new(name)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("eml"))
}

/// Whether a file is a message to read, by its name or, for a name with no
/// suffix at all, by its first lines. An attached message saved before
/// #622 is called `attachment-1`, and the desktop hands such a file back to
/// the app it sniffed as mail, so the name alone cannot decide. Thunderbird
/// keeps its folders as mbox files with no suffix either.
pub(crate) fn is_message(name: &str, data: &[u8]) -> bool {
    let suffix = std::path::Path::new(name)
        .extension()
        .and_then(|e| e.to_str());
    match suffix {
        Some(e) if e.eq_ignore_ascii_case("eml") => true,
        // Other programs name files .msg too (Tcl's catalogues), so only an
        // Outlook compound file counts.
        Some(e) if e.eq_ignore_ascii_case("msg") => crate::mail::outlook_msg::is_msg(data),
        Some(e) if MBOX_SUFFIXES.iter().any(|m| e.eq_ignore_ascii_case(m)) => is_mbox(data),
        Some(_) => false,
        None => starts_with_headers(data) || is_mbox(data),
    }
}

/// The suffixes mbox files go by: Hylki's and Apple Mail's `.mbox`,
/// Eudora's `.mbx`, Pegasus's `.mbs`.
pub(crate) const MBOX_SUFFIXES: [&str; 3] = ["mbox", "mbx", "mbs"];

/// Whether bytes are an mbox file: a `From ` line, then a message's headers.
pub(crate) fn is_mbox(data: &[u8]) -> bool {
    data.starts_with(b"From ")
        && data
            .iter()
            .position(|b| *b == b'\n')
            .is_some_and(|n| starts_with_headers(&data[n + 1..]))
}

/// The messages of an mbox file, in the file's order (#398). A message the
/// file marks as deleted, which Thunderbird keeps until the folder is
/// compacted, is left out.
pub(crate) fn mbox_messages(data: &[u8]) -> Vec<Vec<u8>> {
    let mut starts = Vec::new();
    let mut offset = 0;
    let mut blank_before = true;
    for line in data.split_inclusive(|b| *b == b'\n') {
        if blank_before && line.starts_with(b"From ") {
            starts.push((offset + line.len(), offset));
        }
        blank_before = line == b"\n" || line == b"\r\n";
        offset += line.len();
    }
    starts
        .iter()
        .enumerate()
        .filter_map(|(i, (start, _))| {
            let end = starts.get(i + 1).map_or(data.len(), |next| next.1);
            let raw = mbox_entry(&data[*start..end]);
            mbox_flags(&raw).map(|_| raw)
        })
        .collect()
}

/// One message of an mbox file from the bytes after its `From ` line.
pub(crate) fn mbox_entry(stretch: &[u8]) -> Vec<u8> {
    // The blank line before the next `From ` is the separator's.
    let raw = stretch
        .strip_suffix(b"\r\n")
        .or_else(|| stretch.strip_suffix(b"\n"))
        .unwrap_or(stretch);
    unescape_from(raw)
}

/// An mbox body line `>From ` (or `>>From `…) loses one `>`: the writer
/// added it so the line would not read as the next message.
fn unescape_from(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    for line in raw.split_inclusive(|b| *b == b'\n') {
        let quoted = line.iter().take_while(|b| **b == b'>').count();
        if quoted > 0 && line[quoted..].starts_with(b"From ") {
            out.extend_from_slice(&line[1..]);
        } else {
            out.extend_from_slice(line);
        }
    }
    out
}

/// The Maildir flags an mbox message's headers give: `Status` and
/// `X-Status` as mutt and Evolution write them, Thunderbird's
/// `X-Mozilla-Status`. `None` when they mark it deleted.
pub(crate) fn mbox_flags(raw: &[u8]) -> Option<String> {
    let mut flags = std::collections::BTreeSet::new();
    let header_end = raw
        .windows(2)
        .position(|w| w == b"\n\n")
        .or_else(|| raw.windows(4).position(|w| w == b"\r\n\r\n"))
        .unwrap_or(raw.len());
    let head = String::from_utf8_lossy(&raw[..header_end]);
    for line in head.lines() {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match name.trim().to_ascii_lowercase().as_str() {
            "status" if value.contains('R') => {
                flags.insert('S');
            }
            "x-status" => {
                if value.contains('D') {
                    return None;
                }
                if value.contains('F') {
                    flags.insert('F');
                }
                if value.contains('A') {
                    flags.insert('R');
                }
            }
            "x-mozilla-status" => {
                let bits = u16::from_str_radix(value, 16).unwrap_or(0);
                if bits & 0x0008 != 0 {
                    return None;
                }
                for (bit, flag) in [(0x0001, 'S'), (0x0002, 'R'), (0x0004, 'F'), (0x1000, 'P')] {
                    if bits & bit != 0 {
                        flags.insert(flag);
                    }
                }
            }
            _ => {}
        }
    }
    Some(flags.into_iter().collect())
}

/// Whether bytes open with a mail header block that has a `From:` in it.
/// GIO's sniffing knows only a few first lines (`From:`, `Received:`), and an
/// attached message often starts with `MIME-Version:` or `Date:`.
pub(crate) fn starts_with_headers(data: &[u8]) -> bool {
    let head = &data[..data.len().min(16 * 1024)];
    let Ok(head) = std::str::from_utf8(head).or_else(|e| {
        // The cut may fall inside a character; the headers before it are ASCII.
        std::str::from_utf8(&head[..e.valid_up_to()])
    }) else {
        return false;
    };
    let mut fields = 0;
    let mut from = false;
    for line in head.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.is_empty() {
            break;
        }
        if line.starts_with([' ', '\t']) {
            if fields == 0 {
                return false;
            }
            continue;
        }
        let Some((field, _)) = line.split_once(':') else {
            return false;
        };
        if field.is_empty() || !field.bytes().all(|b| b.is_ascii_graphic()) {
            return false;
        }
        fields += 1;
        from |= field.eq_ignore_ascii_case("from");
    }
    from && fields >= 2
}

/// A file name for a message: its subject, without what a file name cannot
/// hold, and `.eml`.
pub(crate) fn eml_file_name(subject: &str) -> String {
    let stem = eml_stem(subject);
    if stem.is_empty() {
        "message.eml".to_string()
    } else {
        format!("{stem}.eml")
    }
}

/// A file name for a conversation saved as one mbox file (#398).
pub(crate) fn mbox_file_name(subject: &str) -> String {
    let stem = eml_stem(subject);
    if stem.is_empty() {
        "conversation.mbox".to_string()
    } else {
        format!("{stem}.mbox")
    }
}

/// Messages, each with its time in seconds, as one mboxrd file (#398): a
/// `From ` line before each, and `>` before any body line that would read
/// as one, which the importer of On This Computer takes off again.
pub(crate) fn mbox_of(messages: &[(i64, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (time, raw) in messages {
        let date = chrono::DateTime::from_timestamp(*time, 0)
            .unwrap_or_default()
            .format("%a %b %e %H:%M:%S %Y");
        out.extend_from_slice(format!("From MAILER-DAEMON {date}\n").as_bytes());
        for line in raw.split_inclusive(|b| *b == b'\n') {
            let quoted = line.iter().take_while(|b| **b == b'>').count();
            if line[quoted..].starts_with(b"From ") {
                out.push(b'>');
            }
            out.extend_from_slice(line);
        }
        if !raw.ends_with(b"\n") {
            out.extend_from_slice(if raw.contains(&b'\r') { b"\r\n" } else { b"\n" });
        }
        // The blank line that parts one message from the next.
        out.push(b'\n');
    }
    out
}

fn eml_stem(subject: &str) -> String {
    let stem: String = subject
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect();
    let stem = stem.trim().trim_matches('.');
    stem.chars().take(80).collect()
}

/// Whether a MIME type is a whole message carried as a part.
pub(crate) fn is_message_type(ty: &str, subtype: &str) -> bool {
    ty.eq_ignore_ascii_case("message")
        && (subtype.eq_ignore_ascii_case("rfc822") || subtype.eq_ignore_ascii_case("global"))
}

/// The name an attached message is listed and opened under (#622): the name
/// the sender gave it, with `.eml` added when it has none (Outlook names
/// one by its subject alone), or else its own subject. Without the suffix
/// it shows as a blank file and the desktop cannot tell what opens it.
pub(crate) fn attached_message_name(
    given: Option<&str>,
    subject: Option<&str>,
    n: usize,
) -> String {
    if let Some(given) = given.map(str::trim).filter(|g| !g.is_empty()) {
        return if has_message_suffix(given) {
            given.to_string()
        } else {
            format!("{given}.eml")
        };
    }
    match subject.map(eml_stem).filter(|s| !s.is_empty()) {
        Some(stem) => format!("{stem}.eml"),
        None => format!("attachment-{n}.eml"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_by_subject() {
        assert_eq!(
            eml_file_name("Re: Q3 roadmap / review?"),
            "Re- Q3 roadmap - review-.eml"
        );
        assert_eq!(eml_file_name("   "), "message.eml");
        assert_eq!(eml_file_name("..."), "message.eml");
    }

    #[test]
    fn writes_mboxrd() {
        let mbox = mbox_of(&[
            (0, b"From: a@b\r\nSubject: one\r\n\r\nFrom here\r\n>From there".to_vec()),
            (86_400, b"From: c@d\n\nsecond\n".to_vec()),
        ]);
        assert_eq!(
            String::from_utf8(mbox).unwrap(),
            "From MAILER-DAEMON Thu Jan  1 00:00:00 1970\n\
             From: a@b\r\nSubject: one\r\n\r\n>From here\r\n>>From there\r\n\n\
             From MAILER-DAEMON Fri Jan  2 00:00:00 1970\n\
             From: c@d\n\nsecond\n\n"
        );
        assert_eq!(mbox_file_name("Re: plans"), "Re- plans.mbox");
        assert_eq!(mbox_file_name(""), "conversation.mbox");
    }

    #[test]
    fn reads_back_what_it_writes() {
        let one = b"From: a@b\r\nSubject: one\r\n\r\nFrom here\r\n>From there".to_vec();
        let two = b"From: c@d\nSubject: two\n\nsecond\n".to_vec();
        let mbox = mbox_of(&[(0, one.clone()), (86_400, two.clone())]);
        let mut one_ended = one.clone();
        one_ended.extend_from_slice(b"\r\n");
        assert_eq!(mbox_messages(&mbox), vec![one_ended, two]);
        assert!(is_message("Re- plans.mbox", &mbox));
        assert!(is_message("Inbox", &mbox));
        assert!(!is_message("notes.mbox", b"From me, with love\n"));
        assert!(!is_message("Inbox", b"From me, with love\n"));
    }

    #[test]
    fn leaves_out_messages_marked_deleted() {
        let mbox = b"From - Mon Nov  9 09:00:00 2026\n\
                     From: a@b\nX-Mozilla-Status: 0009\n\ngone\n\n\
                     From - Mon Nov  9 09:00:00 2026\n\
                     From: c@d\nX-Mozilla-Status: 0001\n\nkept\n";
        assert_eq!(
            mbox_messages(mbox),
            vec![b"From: c@d\nX-Mozilla-Status: 0001\n\nkept".to_vec()]
        );
    }

    #[test]
    fn attached_messages_get_eml() {
        assert_eq!(
            attached_message_name(None, Some("Invoice 42"), 1),
            "Invoice 42.eml"
        );
        assert_eq!(
            attached_message_name(None, Some("  "), 3),
            "attachment-3.eml"
        );
        assert_eq!(attached_message_name(None, None, 2), "attachment-2.eml");
        assert_eq!(
            attached_message_name(Some("Re: lunch"), Some("x"), 1),
            "Re: lunch.eml"
        );
        assert_eq!(
            attached_message_name(Some("saved.EML"), None, 1),
            "saved.EML"
        );
    }

    #[test]
    fn tells_a_message_by_name_or_headers() {
        assert!(is_message("A.EML", b""));
        assert!(!is_message("a.pdf", b"From: a@b\r\nTo: c@d\r\n\r\n"));
        assert!(!is_message("strings.msg", b"msgcat::mcset en hi"));
        assert!(is_message(
            "attachment-1",
            b"MIME-Version: 1.0\r\nDate: Mon, 9 Nov 2026 09:00:00 +0000\r\n\
              From: Ann <ann@example.org>\r\nSubject: hi\r\n\tthere\r\n\r\nbody"
        ));
        assert!(is_message("attachment-1", b"From: a@b\nSubject: s\n\nx"));
        // A header block needs a sender, and a line that is not a field ends it.
        assert!(!is_message(
            "attachment-1",
            b"Date: Mon\r\nSubject: s\r\n\r\n"
        ));
        assert!(!is_message("notes", b"From: me\r\nsome notes here\r\n"));
        assert!(!is_message("attachment-1", b"\x89PNG\r\n"));
        assert!(!is_message("attachment-1", b""));
    }
}
