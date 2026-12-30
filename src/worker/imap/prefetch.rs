//! Background downloads while the connection is idle: new mail's bodies,
//! so it opens with no wait, and attachments, so the paperclip and the
//! gallery are right.

use std::collections::{HashSet, VecDeque};

use crate::cache::Cache;
use crate::config::{AccountConfig, OfflineContent};
use crate::i18n::ni18n_f;
use crate::models::Message;
use crate::worker::imap::connect::connect_and_list;
use crate::worker::imap::retry::load_raw_retry;
use crate::worker::imap::{ImapSession, PREFETCH_BODY_LIMIT, PREFETCH_LIMIT};
use crate::worker::lane::CachedBody;
use crate::worker::offline::Offline;
use crate::worker::render::render_with_attachments;
use crate::worker::WorkerEvent;

type Key = (String, u32);

/// Each worker owns its attempts. An account replacing another at the same
/// position must not inherit its skipped messages.
#[derive(Default)]
pub(super) struct Prefetch {
    pub bodies: VecDeque<Key>,
    pub files: VecDeque<Key>,
    emitted: HashSet<Key>,
    tried: HashSet<Key>,
}

impl Prefetch {
    /// Backfill only populates the gallery. A fresh listing also warms the
    /// reader. Both limits count the newest messages before exclusions.
    pub(super) fn queue(
        &mut self,
        account: &AccountConfig,
        id: u32,
        path: &str,
        messages: &[Message],
        cache: Option<&Cache>,
        backfill: bool,
    ) {
        let bodies = !backfill && account.offline_content != Some(OfflineContent::List);
        let files = account.offline_content.is_none() || account.offline_attachments;
        if !bodies && !files {
            return;
        }
        let since = prefetch_since(account);
        let mut recent: Vec<_> = messages.iter().collect();
        recent.sort_by_key(|m| std::cmp::Reverse(m.uid));
        for (i, m) in recent
            .into_iter()
            .take(PREFETCH_BODY_LIMIT.max(PREFETCH_LIMIT))
            .enumerate()
        {
            if m.timestamp < since {
                continue;
            }
            let key = (path.to_string(), m.uid);
            if bodies
                && i < PREFETCH_BODY_LIMIT
                && !self.emitted.contains(&key)
                && !self.bodies.contains(&key)
            {
                self.bodies.push_back(key.clone());
            }
            if files
                && i < PREFETCH_LIMIT
                && m.has_attachment
                && !self.tried.contains(&key)
                && !self.files.contains(&key)
                && !cache.is_some_and(|c| c.attachments_checked(id, path, m.uid))
            {
                self.files.push_back(key);
            }
        }
    }

    /// A single full fetch can satisfy both queues. Leave the item at the
    /// front until the last await so a reader interruption loses no work.
    pub(super) async fn run_one(
        &mut self,
        session: &mut Option<ImapSession>,
        account: &AccountConfig,
        id: u32,
        cache: Option<&Cache>,
        offline: &mut Offline,
        emit: &impl Fn(WorkerEvent),
    ) {
        let body = !self.bodies.is_empty();
        let Some(key) = self.bodies.front().or_else(|| self.files.front()).cloned() else {
            return;
        };
        let (path, uid) = (&key.0, key.1);
        let content = account.offline_content.unwrap_or_default();
        if body
            && match content {
                OfflineContent::Search => cache.is_some_and(|c| c.has_body_index(id, path, uid)),
                _ => CachedBody::Current.serve(cache, id, path, (uid, uid), emit),
            }
        {
            self.bodies.pop_front();
            self.emitted.insert(key);
            return;
        }
        let files = self.files.contains(&key)
            && !cache.is_some_and(|c| c.attachments_checked(id, path, uid));
        if !body && !files {
            self.files.pop_front();
            return;
        }
        if session.is_none() {
            *session = connect_and_list(id, account, cache, emit).await;
        }
        if session.is_none() {
            self.bodies.clear();
            self.files.clear();
            return;
        }
        let raw = load_raw_retry(session, account, path, uid).await;
        if body {
            self.bodies.pop_front();
            self.emitted.insert(key.clone());
        }
        if files {
            self.files.retain(|k| k != &key);
            if body && self.files.is_empty() {
                emit(WorkerEvent::Status(String::new()));
            }
            self.tried.insert(key.clone());
        }
        let Ok(raw) = raw else { return };
        // Skip protected mail without prompting. Copy to On This Computer
        // can still save its raw bytes.
        let rendered = (!crate::mail::protected::waits_for_open(&raw))
            .then(|| render_with_attachments(&raw, Some(&account.email)))
            .filter(|(_, check, _)| crate::worker::render::body_cacheable(check));
        let Some((html, check, items)) = rendered else {
            self.tried.insert(key.clone());
            if !account.copy_to_local {
                offline.not_kept(path, uid);
            }
            return;
        };
        let has = !items.is_empty();
        if let Some(c) = cache {
            c.save_body(id, path, uid, &html);
            c.save_sender_check(id, path, uid, &check);
            c.set_has_attachment(id, path, uid, has);
            if files {
                c.save_attachments(id, path, uid, &items);
            }
        }
        if body && content != OfflineContent::Search {
            emit(WorkerEvent::Body {
                message_id: uid,
                path: path.clone(),
                body: html,
            });
        }
        emit(WorkerEvent::SenderChecked {
            message_id: uid,
            path: path.clone(),
            check,
        });
        if has && body {
            emit(WorkerEvent::HasAttachments {
                found: Some(items),
                message_id: uid,
                path: path.clone(),
            });
        } else if !has && files {
            emit(WorkerEvent::NoAttachments {
                message_id: uid,
                path: path.clone(),
            });
        }
    }
}

/// Match the age cleanup in `prune_downloads`: a quiet folder's newest
/// messages can be older than both the global and the account's period.
fn prefetch_since(account: &AccountConfig) -> i64 {
    let days = crate::config::load_privacy().keep_downloads_days;
    if days == 0 {
        return i64::MIN;
    }
    let now = crate::datefmt::now();
    let before = now - i64::from(days) * 86_400;
    account
        .offline_mail
        .since(now)
        .map_or(before, |since| since.min(before))
}

/// Whether a folder's attachments feed the gallery (so its mail is worth
/// prefetching): everything except Trash, Junk and Drafts.
pub(super) fn gallery_folder(kind: crate::models::FolderKind) -> bool {
    use crate::models::FolderKind::*;
    !matches!(kind, Trash | Junk | Drafts)
}

/// Gallery eligibility of a folder by path, looked up from the cached folder list.
/// Unknown folders default to eligible.
pub(super) fn folder_is_gallery(cache: Option<&Cache>, account_id: u32, path: &str) -> bool {
    cache
        .map(|c| {
            c.load_folders(account_id)
                .iter()
                .find(|f| f.path == path)
                .map(|f| gallery_folder(f.kind))
                .unwrap_or(true)
        })
        .unwrap_or(true)
}

/// Status text for the attachment pre-download queue (empty = idle).
pub(super) fn prefetch_status(remaining: usize) -> String {
    if remaining == 0 {
        String::new()
    } else {
        ni18n_f(
            "Downloading attachments… {n} remaining",
            "Downloading attachments… {n} remaining",
            remaining as u32,
            &[("n", &remaining.to_string())],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::worker::test_support::flagged_message;

    /// The loop behind the 2.6 GB report: a message the attachment prefetch
    /// popped but could not finish (OpenPGP, or a read that would not parse)
    /// was queued again by the resync the prefetch triggers, and fetched
    /// again, forever. One attempt per session is all it gets now.
    #[test]
    fn attachment_prefetch_never_requeues_a_message_it_already_tried() {
        let msgs = vec![flagged_message(2383), flagged_message(2372)];
        let mut account = crate::worker::test_support::sample_account();
        account.offline_mail = crate::config::OfflineMail::All;
        let mut jobs = Prefetch::default();
        jobs.queue(&account, 7, "INBOX", &msgs, None, true);
        assert_eq!(jobs.files.len(), 2);
        let first = jobs.files.pop_front().unwrap();
        jobs.tried.insert(first);
        jobs.queue(&account, 7, "INBOX", &msgs, None, true);
        assert_eq!(jobs.files.len(), 1);
        assert_eq!(jobs.files[0].1, 2372);
        // A new account worker, even one reusing the id, gets its own attempts.
        let mut other = Prefetch::default();
        other.queue(&account, 7, "INBOX", &msgs, None, false);
        assert_eq!(other.files.len(), 2);
        assert_eq!(other.bodies.len(), 2);
    }
}
