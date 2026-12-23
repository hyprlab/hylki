//! Take out the spaces DavMail pads its replies with, before async-imap
//! reads them (#846).
//!
//! With its keepalive on, DavMail writes a space now and then while it waits
//! for Exchange, in the middle of the reply it has begun. Up to 6.3 every
//! folder of more than 500 messages opens with `*  3979 EXISTS`, and any
//! version can answer for a large message with `* 5 FETCH (UID 9    BODY[]`.
//! imap-proto takes exactly one space between words, and fails the session.

/// Leave one space where `line` has several, and none after an opening
/// parenthesis. Quoted strings keep theirs. Returns whether any went.
pub(super) fn collapse(line: &mut Vec<u8>) -> bool {
    if !line.windows(2).any(|w| w == b"  " || w == b"( ") {
        return false;
    }
    let before = line.len();
    let mut quoted = false;
    let mut escaped = false;
    let mut last = 0;
    line.retain(|&b| {
        if quoted {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                quoted = false;
            }
        } else if b == b' ' && matches!(last, b' ' | b'(') {
            return false;
        } else if b == b'"' {
            quoted = true;
        }
        last = b;
        true
    });
    line.len() != before
}

#[cfg(test)]
mod tests {
    use super::collapse;

    fn run(line: &str) -> (String, bool) {
        let mut bytes = line.as_bytes().to_vec();
        let changed = collapse(&mut bytes);
        (String::from_utf8(bytes).unwrap(), changed)
    }

    #[test]
    fn davmail_keepalive_spaces_go() {
        for (sent, read) in [
            ("*  3979 EXISTS\r\n", "* 3979 EXISTS\r\n"),
            (
                "*    STATUS \"Archive\" (MESSAGES 3979)\r\n",
                "* STATUS \"Archive\" (MESSAGES 3979)\r\n",
            ),
            (
                "* 5 FETCH (UID 9    BODY[] {2048}\r\n",
                "* 5 FETCH (UID 9 BODY[] {2048}\r\n",
            ),
            (
                "* 5 FETCH (UID 9 ENVELOPE (   \"a  b\" NIL))\r\n",
                "* 5 FETCH (UID 9 ENVELOPE (\"a  b\" NIL))\r\n",
            ),
        ] {
            assert_eq!(run(sent), (read.to_string(), true));
        }
    }

    #[test]
    fn quoted_strings_keep_their_spaces() {
        for line in [
            "* LIST () \"/\" \"My  ( Folder\"\r\n",
            "* 1 FETCH (ENVELOPE (NIL \"say \\\"a  b\\\"  ( c\" NIL))\r\n",
            " FLAGS (\\Seen))\r\n",
            "* 3 EXISTS\r\n",
        ] {
            assert_eq!(run(line), (line.to_string(), false));
        }
    }
}
