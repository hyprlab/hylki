//! Mark as read when moved to Trash (#850): which of the messages a move
//! takes to Trash are marked read on the way, whichever path moves them,
//! and which of them an undo puts back unread.

use std::collections::{HashMap, HashSet};

use crate::models::{FolderKind, Message};
use crate::worker::{MailFlag, MailRequest, SeenMarks};

use super::model::AppModel;

impl AppModel {
    /// Whether mail moved into `dest` is marked read on the way: the
    /// setting is on and `dest` is the account's Trash.
    fn reads_on_move(&self, account_id: u32, dest: &str) -> bool {
        self.trash_mark_read
            && self
                .folder_path_for(account_id, FolderKind::Trash)
                .is_some_and(|trash| trash == dest)
    }

    /// `rows` unread where the list has them unread. The reader's own copy
    /// of the message it shows counts as read from the start, though with
    /// Mark as read set to wait, or off, the message is not: deleted while
    /// open, it reached Trash unread. For before the rows leave the caches.
    pub(super) fn as_listed(&self, mut rows: Vec<Message>) -> Vec<Message> {
        if !self.trash_mark_read {
            return rows;
        }
        let mut unread: HashMap<(u32, u32), HashSet<u32>> = HashMap::new();
        for m in rows.iter_mut().filter(|m| !m.unread) {
            let key = (m.account_id, m.folder_id);
            let listed = unread.entry(key).or_insert_with(|| {
                let cached = self.message_cache.get(&key).map(|c| &**c);
                cached
                    .into_iter()
                    .chain(self.unified_slices.get(&key))
                    .flatten()
                    .filter(|m| m.unread)
                    .map(|m| m.uid)
                    .collect()
            });
            m.unread = listed.contains(&m.uid);
        }
        rows
    }

    /// The UIDs among `rows` that a move into `dest` marks read. A draft
    /// is neither read nor unread, so it is left as it is.
    pub(super) fn read_on_move(&self, account_id: u32, dest: &str, rows: &[Message]) -> Vec<u32> {
        if !self.reads_on_move(account_id, dest) {
            return Vec::new();
        }
        rows.iter()
            .filter(|m| m.unread && !self.is_drafts_folder(m.account_id, m.folder_id))
            .map(|m| m.uid)
            .collect()
    }

    /// Whether a move into `dest` marks read a message known only by its
    /// folder and UID. Whether it is unread is not known, and marking read
    /// mail read changes nothing.
    pub(super) fn reads_unlisted(&self, account_id: u32, folder_id: u32, dest: &str) -> bool {
        self.reads_on_move(account_id, dest) && !self.is_drafts_folder(account_id, folder_id)
    }

    /// Mark the unread among `rows` read in `path`, ahead of a move into
    /// `dest` sent right after: the worker keeps the two in order, and past
    /// the move the messages have UIDs the app does not know.
    pub(super) fn mark_trashed(&self, account_id: u32, path: &str, dest: &str, rows: &[Message]) {
        self.mark_read_in(account_id, path, self.read_on_move(account_id, dest, rows));
    }

    /// Mark `uids` in `path` read on the server alone: their rows are
    /// leaving the list.
    pub(super) fn mark_read_in(&self, account_id: u32, path: &str, uids: Vec<u32>) {
        if uids.is_empty() {
            return;
        }
        self.send_to(
            account_id,
            MailRequest::SetFlags {
                path: path.to_string(),
                uids,
                flag: MailFlag::Seen,
                on: true,
            },
        );
    }

    /// What undoing a move of `rows` into `moved_to` marks unread again.
    pub(super) fn undo_marks(
        &self,
        account_id: u32,
        moved_to: &str,
        rows: &[Message],
    ) -> SeenMarks {
        let read = self.read_on_move(account_id, moved_to, rows);
        marks_for(rows, &read)
    }
}

/// The rows whose UIDs are in `read`, to be put back unread.
fn marks_for(rows: &[Message], read: &[u32]) -> SeenMarks {
    let read: HashSet<u32> = read.iter().copied().collect();
    SeenMarks::unread(
        rows.iter()
            .filter(|m| read.contains(&m.uid) && !m.message_id.is_empty())
            .map(|m| m.message_id.clone()),
    )
}

#[cfg(test)]
mod tests {
    use super::marks_for;
    use crate::app::test_support::labelled;

    /// Only the messages the move marked read come back unread, and one
    /// with no Message-ID, which no undo can find, is not among them.
    #[test]
    fn an_undo_marks_unread_only_what_the_move_marked_read() {
        let rows = [
            labelled(1, 7, "a@x"),
            labelled(1, 8, "b@x"),
            labelled(1, 9, ""),
        ];
        let marks = marks_for(&rows, &[7, 9]);
        assert!(marks.covers("a@x") && !marks.covers("b@x"));
        assert_eq!(marks.message_ids.len(), 1);
        assert!(!marks.seen && marks.inverse().seen);
    }
}
