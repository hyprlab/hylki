//! A folder's old mail (#842): which messages have passed an age, and their
//! rows.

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
}
