//! When you last wrote in each conversation, read from Sent (#809).

use std::collections::HashMap;

use rusqlite::params;

use crate::models::FolderKind;

use super::Cache;

/// Most sent messages one account's lookup reads, newest first. Years of
/// replies for most people; a conversation answered further back than this
/// has long since sunk past anything recent anyway.
const REPLY_TIME_LIMIT: i64 = 5_000;

impl Cache {
    /// Every Message-ID the account's sent mail answers, with the time of the
    /// newest reply that names it in its References (#809).
    ///
    /// A conversation in the Inbox holds the messages you answered, so its
    /// own ids are the ones your replies reference: looking them up here
    /// says when you last wrote in it, for every conversation in the folder
    /// at once. The thread summaries answer the same question only for the
    /// rows on screen, which is too late to put a conversation in its place.
    pub(crate) fn reply_times(&self, account_id: u32) -> HashMap<String, i64> {
        let mut times: HashMap<String, i64> = HashMap::new();
        let sent = self
            .load_folders(account_id)
            .into_iter()
            .filter(|f| matches!(f.kind, FolderKind::Sent));
        for folder in sent {
            let mut run = || -> rusqlite::Result<()> {
                let mut stmt = self.conn.prepare_cached(
                    "SELECT references_, ts FROM messages \
                     WHERE account_id = ?1 AND folder_path = ?2 AND references_ <> '' \
                     ORDER BY ts DESC LIMIT ?3",
                )?;
                let mut rows = stmt.query(params![account_id, folder.path, REPLY_TIME_LIMIT])?;
                while let Some(row) = rows.next()? {
                    let refs = row.get_ref(0)?.as_str().unwrap_or("");
                    let ts: i64 = row.get(1)?;
                    for id in refs.split_whitespace() {
                        match times.get_mut(id) {
                            Some(at) => *at = (*at).max(ts),
                            None => {
                                times.insert(id.to_string(), ts);
                            }
                        }
                    }
                }
                Ok(())
            };
            if let Err(e) = run() {
                tracing::warn!("cache reply_times failed: {e}");
            }
        }
        times
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_util::add_folder;
    use super::*;

    fn add(c: &Cache, folder: &str, uid: u32, ts: i64, msgid: &str, refs: &str) {
        c.conn
            .execute(
                "INSERT INTO messages (account_id, folder_path, uid, from_name, from_addr, subject, date, ts, unread, starred, has_attachment, message_id, references_) \
                 VALUES (1, ?1, ?2, 'X', '', 'S', '', ?3, 0, 0, 0, ?4, ?5)",
                params![folder, uid, ts, msgid, refs],
            )
            .unwrap();
    }

    #[test]
    fn each_answered_id_takes_the_newest_reply() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_folder(&c, "Sent", FolderKind::Sent);
        add(&c, "INBOX", 1, 100, "<a@x>", "");
        add(&c, "Sent", 1, 200, "<r1@me>", "<a@x>");
        add(&c, "Sent", 2, 300, "<r2@me>", "<a@x> <b@x>");
        let times = c.reply_times(1);
        assert_eq!(times.get("<a@x>"), Some(&300));
        assert_eq!(times.get("<b@x>"), Some(&300));
        assert_eq!(times.len(), 2, "only what the replies answer");
    }

    #[test]
    fn only_sent_mail_counts() {
        let c = Cache::in_memory().unwrap();
        add_folder(&c, "INBOX", FolderKind::Inbox);
        add_folder(&c, "Archive", FolderKind::Archive);
        add_folder(&c, "Drafts", FolderKind::Drafts);
        add(&c, "Archive", 1, 500, "<c@x>", "<a@x>");
        add(&c, "Drafts", 1, 600, "<d@me>", "<a@x>");
        assert!(c.reply_times(1).is_empty());
    }
}
