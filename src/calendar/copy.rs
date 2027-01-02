//! Copies of meetings kept elsewhere (#933). A calendar on this computer
//! knows its owner by no address, so a meeting there that one of the user's
//! own addresses organizes looks like one made there, and changing it would
//! mail its guests. One that came by invitation says so itself.

use super::edit::Change;
use super::model::{Book, Comp};
use super::tree::Node;

const MARK: &str = "X-HYLKI-COPY";

/// Say on `node` whether it is a copy of a meeting kept elsewhere.
pub(crate) fn mark(node: &mut Node, copy: bool) {
    if copy {
        node.replace(format!("{MARK}:TRUE"));
    } else {
        node.remove(MARK);
    }
}

/// [`mark`] every event `changes` writes as a copy.
pub(crate) fn mark_changes(changes: &mut [Change]) {
    for c in changes {
        if let Change::Create(n) | Change::Replace(n) = c {
            mark(n, true);
        }
    }
}

pub(crate) fn is_copy(comp: &Comp) -> bool {
    comp.node.text(MARK).eq_ignore_ascii_case("TRUE")
}

/// Whether an invitation to `uid` put in `book` is a copy: it is not when
/// the meeting itself is already there.
pub(super) fn would_be(book: &Book, uid: &str) -> bool {
    book.series
        .get(uid)
        .is_none_or(|s| s.master.iter().chain(&s.changed).any(|c| is_copy(c)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::time::Zones;

    fn book(extra: &str) -> Book {
        let text = format!("BEGIN:VEVENT\nUID:m\nDTSTART:20261218T150000Z\n{extra}END:VEVENT\n");
        Book::read(&[text], &mut Zones::default())
    }

    #[test]
    fn an_invitation_to_a_meeting_kept_here_is_no_copy() {
        assert!(would_be(&Book::default(), "m"));
        assert!(!would_be(&book(""), "m"));
        assert!(would_be(&book("X-HYLKI-COPY:TRUE\n"), "m"));
        assert!(would_be(&book(""), "other"));
    }

    #[test]
    fn a_mark_is_set_once_and_taken_off() {
        let b = book("X-HYLKI-COPY:TRUE\n");
        let comp = b.series["m"].master.as_ref().unwrap();
        assert!(is_copy(comp));
        let mut node = comp.node.clone();
        mark(&mut node, true);
        assert_eq!(node.all(MARK).len(), 1);
        mark(&mut node, false);
        assert!(!is_copy(&Comp::read(&node).unwrap()));
    }
}
