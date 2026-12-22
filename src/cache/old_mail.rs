//! A folder's old mail: which messages have passed an age (#842) and their
//! rows, and which have been in a folder kept only here for so long.

use std::collections::HashSet;

use rusqlite::params;

use super::Cache;
use crate::models::Message;

impl Cache {
    /// The messages of a folder dated before `before` (a Unix time), but for
    /// the starred. One with no date is not old. `None` when the cache
    /// cannot be read.
    pub(crate) fn older_than(
        &self,
        account_id: u32,
        folder_path: &str,
        before: i64,
    ) -> Option<Vec<u32>> {
        let run = || -> rusqlite::Result<Vec<u32>> {
            let mut stmt = self.conn.prepare(
                "SELECT uid FROM messages WHERE account_id = ?1 AND folder_path = ?2 \
                 AND ts > 0 AND ts < ?3 AND starred = 0",
            )?;
            let rows = stmt.query_map(params![account_id, folder_path, before], |r| r.get(0))?;
            rows.collect()
        };
        run()
            .map_err(|e| tracing::warn!("cache older_than failed: {e}"))
            .ok()
    }

    /// The messages that have been in a folder since before `cutoff`, as far
    /// as was noticed: one not seen there at an earlier call counts from
    /// `now`, so a message may go late but never early.
    pub(crate) fn filed_before(
        &self,
        account_id: u32,
        folder_path: &str,
        cutoff: i64,
        now: i64,
    ) -> rusqlite::Result<Vec<u32>> {
        let folder = params![account_id, folder_path];
        self.conn.execute(
            "DELETE FROM filed_mail WHERE account_id = ?1 AND folder_path = ?2 \
             AND uid NOT IN (SELECT uid FROM messages \
                             WHERE account_id = ?1 AND folder_path = ?2)",
            folder,
        )?;
        self.conn.execute(
            "INSERT OR IGNORE INTO filed_mail (account_id, folder_path, uid, seen_at) \
             SELECT account_id, folder_path, uid, ?3 FROM messages \
             WHERE account_id = ?1 AND folder_path = ?2",
            params![account_id, folder_path, now],
        )?;
        let mut stmt = self.conn.prepare(
            "SELECT uid FROM filed_mail \
             WHERE account_id = ?1 AND folder_path = ?2 AND seen_at < ?3",
        )?;
        let rows = stmt.query_map(params![account_id, folder_path, cutoff], |r| r.get(0))?;
        rows.collect()
    }

    /// The rows of `uids` in a folder, as far as the cache holds them.
    pub(crate) fn messages_by_uid(
        &self,
        account_id: u32,
        folder_path: &str,
        folder_id: u32,
        uids: &HashSet<u32>,
    ) -> Vec<Message> {
        if uids.is_empty() {
            return Vec::new();
        }
        let mut rows = self.load_messages(account_id, folder_path, folder_id);
        rows.retain(|m| uids.contains(&m.uid));
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::test_util::msg;

    #[test]
    fn only_dated_unstarred_mail_of_the_folder_is_old() {
        let cache = Cache::in_memory().unwrap();
        let row = |uid, timestamp, starred| Message {
            timestamp,
            starred,
            ..msg(1, 1, uid)
        };
        cache.save_messages(
            1,
            "Lists",
            &[
                row(1, 100, false),
                row(2, 100, true),
                row(3, 500, false),
                row(4, 0, false),
                row(5, 499, false),
            ],
        );
        cache.save_messages(1, "Other", &[row(6, 100, false)]);
        let mut old = cache.older_than(1, "Lists", 500).unwrap();
        old.sort_unstable();
        assert_eq!(old, [1, 5]);
        assert_eq!(cache.older_than(2, "Lists", 500), Some(Vec::new()));

        let wanted = HashSet::from([5, 6, 9]);
        let rows = cache.messages_by_uid(1, "Lists", 1, &wanted);
        assert_eq!(rows.iter().map(|m| m.uid).collect::<Vec<_>>(), [5]);
    }

    #[test]
    fn mail_filed_counts_from_when_it_was_first_seen_in_the_folder() {
        let cache = Cache::in_memory().unwrap();
        // Long past by their own date, which does not matter here.
        cache.save_messages(1, "Trash", &[msg(1, 4, 1), msg(1, 4, 2)]);
        let before = |cutoff, now| {
            let mut uids = cache.filed_before(1, "Trash", cutoff, now).unwrap();
            uids.sort_unstable();
            uids
        };
        assert_eq!(before(900, 1000), [0u32; 0], "seen for the first time");
        cache.save_messages(1, "Junk", &[msg(1, 3, 3)]);
        cache.relocate_message(1, "Junk", 3, "Trash", 3);
        assert_eq!(before(1500, 2000), [1, 2]);
        assert_eq!(before(2500, 3000), [1, 2, 3]);
        // Taken out and put back: a fresh count.
        cache.relocate_message(1, "Trash", 1, "INBOX", 1);
        cache.relocate_message(1, "INBOX", 1, "Trash", 1);
        assert_eq!(before(3500, 4000), [2, 3]);
        cache.delete_message(1, "Trash", 2);
        assert_eq!(before(3500, 4000), [3]);
    }
}
