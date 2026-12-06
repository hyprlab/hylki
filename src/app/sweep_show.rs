//! Read and star changes for many messages, shown on screen in one pass
//! (see `sweep.rs`).

use std::collections::{HashMap, HashSet};


use relm4::prelude::*;

use crate::models::Message;
use crate::ui::message_list::{MessageListInput, RowFlag};
use crate::ui::message_view::MessageViewInput;
use crate::ui::message_window::MessageWindowInput;

use super::model::AppModel;
use super::pending::PENDING_TAG_MAX;

impl AppModel {
    /// [`set_read`](Self::set_read) for many messages, on screen only: one
    /// pass over each list, one recount.
    pub(super) fn show_read_many(&mut self, by_folder: &HashMap<(u32, String), Vec<&Message>>, read: bool) {
        let mut slots = Vec::new();
        let mut keys: HashSet<(u32, u32)> = HashSet::new();
        let mut accounts: HashSet<u32> = HashSet::new();
        for ((account_id, path), msgs) in by_folder {
            accounts.insert(*account_id);
            for m in msgs {
                let mut after = Message::clone(m);
                after.unread = !read;
                self.nudge_view_counts(path, m, &after);
                slots.push((m.account_id, m.folder_id, m.id));
                keys.insert((m.account_id, m.id));
            }
            // Per folder: a UID names a different message in each (#333).
            let Some(folder_id) = msgs.first().map(|m| m.folder_id) else {
                continue;
            };
            let ids: HashSet<u32> = msgs.iter().map(|m| m.id).collect();
            let lists = [
                self.message_cache
                    .get_mut(&(*account_id, folder_id))
                    .map(|c| &mut **c),
                self.unified_slices.get_mut(&(*account_id, folder_id)),
            ];
            for list in lists.into_iter().flatten() {
                for m in list.iter_mut().filter(|m| ids.contains(&m.id)) {
                    m.unread = !read;
                }
            }
            if let Some(rows) = self.unified_starred_rows.get_mut(account_id) {
                for (_, m) in rows
                    .iter_mut()
                    .filter(|(p, m)| p == path && ids.contains(&m.id))
                {
                    m.unread = !read;
                }
            }
            if let Some(n) = self.folder_unread.get_mut(&(*account_id, folder_id)) {
                let count = ids.len() as u32;
                *n = if read {
                    n.saturating_sub(count)
                } else {
                    n.saturating_add(count)
                };
            }
        }
        if read {
            // Answered, as one message read is (#41).
            for account_id in &accounts {
                crate::desktop::notify::withdraw_mail(*account_id);
            }
        }
        self.message_list.emit(MessageListInput::SetFlagMany {
            slots,
            flag: RowFlag::Read,
            on: read,
        });
        for (key, p) in &self.popouts {
            if keys.contains(key) {
                p.controller.emit(MessageWindowInput::SetUnread(!read));
            }
        }
        if let Some(cur) = self
            .current
            .as_mut()
            .filter(|c| keys.contains(&(c.account_id, c.id)))
        {
            cur.unread = !read;
        }
        let mut cards = Vec::new();
        for tm in self
            .current_thread
            .iter_mut()
            .filter(|tm| keys.contains(&(tm.account_id, tm.id)))
        {
            tm.unread = !read;
            cards.push((tm.account_id, tm.id));
        }
        if !cards.is_empty() {
            self.remember_thread();
        }
        if self.current_thread.len() > 1 {
            for (account_id, id) in cards {
                // As for one message: the dot goes, or the mark is kept
                // from being read straight away again.
                self.message_view.emit(if read {
                    MessageViewInput::ClearDot { account_id, id }
                } else {
                    MessageViewInput::SuppressAutoRead { account_id, id }
                });
            }
        }
        self.push_unread_counts();
    }

    /// [`set_star`](Self::set_star) for many messages, on screen only.
    pub(super) fn show_starred_many(
        &mut self,
        by_folder: &HashMap<(u32, String), Vec<&Message>>,
        starred: bool,
    ) {
        let mut slots = Vec::new();
        let mut keys: HashSet<(u32, u32)> = HashSet::new();
        for ((account_id, path), msgs) in by_folder {
            for m in msgs {
                slots.push((m.account_id, m.folder_id, m.id));
                keys.insert((m.account_id, m.id));
            }
            let Some(folder_id) = msgs.first().map(|m| m.folder_id) else {
                continue;
            };
            let ids: HashSet<u32> = msgs.iter().map(|m| m.id).collect();
            let lists = [
                self.message_cache
                    .get_mut(&(*account_id, folder_id))
                    .map(|c| &mut **c),
                self.unified_slices.get_mut(&(*account_id, folder_id)),
            ];
            for list in lists.into_iter().flatten() {
                for m in list.iter_mut().filter(|m| ids.contains(&m.id)) {
                    m.starred = starred;
                }
            }
            // The unified Starred view's rows, as `note_flag_star` keeps them.
            if let Some(rows) = self.unified_starred_rows.get_mut(account_id) {
                let mut held: HashSet<u32> = HashSet::new();
                for (_, r) in rows
                    .iter_mut()
                    .filter(|(p, r)| p == path && ids.contains(&r.id))
                {
                    r.starred = starred;
                    held.insert(r.id);
                }
                if starred {
                    for m in msgs.iter().filter(|m| !held.contains(&m.id)) {
                        let mut r = Message::clone(m);
                        r.starred = true;
                        rows.push((path.clone(), r));
                    }
                }
            }
        }
        self.message_list.emit(MessageListInput::SetFlagMany {
            slots,
            flag: RowFlag::Starred,
            on: starred,
        });
        for (key, p) in &self.popouts {
            if keys.contains(key) {
                p.controller.emit(MessageWindowInput::SetStarred(starred));
            }
        }
        let mut cards = Vec::new();
        for tm in self
            .current_thread
            .iter_mut()
            .filter(|tm| keys.contains(&(tm.account_id, tm.id)))
        {
            tm.starred = starred;
            cards.push((tm.account_id, tm.id));
        }
        let current_changed = match self.current.as_mut() {
            Some(cur) if keys.contains(&(cur.account_id, cur.id)) => {
                cur.starred = starred;
                true
            }
            _ => false,
        };
        if self.current_thread.len() > 1 {
            for (account_id, id) in cards {
                self.message_view.emit(MessageViewInput::SetCardStar {
                    account_id,
                    id,
                    starred,
                });
            }
        } else if current_changed {
            let current = self.current.clone();
            self.show_message(current, false);
        }
    }

    /// [`set_tag`](Self::set_tag) for many messages: the caches, the list and
    /// the reader in one pass each, then a sweep a folder to the server.
    pub(super) fn sweep_tags(&mut self, msgs: &[Message], keyword: &str, add: bool) {
        let tag = self
            .tags
            .iter()
            .find(|t| t.keyword.eq_ignore_ascii_case(keyword))
            .cloned();
        let lower = keyword.to_lowercase();
        let until = std::time::Instant::now() + PENDING_TAG_MAX;
        let mut by_folder: HashMap<(u32, String), Vec<(u32, String)>> = HashMap::new();
        let mut changes: HashMap<(u32, u32), (Vec<String>, Vec<String>)> = HashMap::new();
        let mut rows = Vec::new();
        for m in msgs {
            if self.outbox_item(m.account_id, m.id).is_some() {
                continue;
            }
            let Some(path) = self.resolve_folder_path(m) else {
                continue;
            };
            self.pending_tags.insert(
                (m.account_id, path.clone(), m.uid, lower.clone()),
                (add, until, keyword.to_string()),
            );
            self.note_tag_write(m.account_id, &path, m.uid, keyword);
            let mut patched = m.clone();
            // Taking a tag off takes the Gmail labels that stand for it too
            // (#374), or its pill would stay.
            match &tag {
                Some(t) if !add => patched.drop_tag(t),
                _ => patched.set_keyword(keyword, add),
            }
            self.nudge_view_counts(&path, m, &patched);
            rows.push((
                (m.account_id, m.folder_id, m.id),
                patched.keywords.clone(),
                patched.labels.clone(),
            ));
            changes.insert((m.account_id, m.id), (patched.keywords, patched.labels));
            by_folder
                .entry((m.account_id, path))
                .or_default()
                .push((m.uid, m.message_id.clone()));
        }
        let folders: HashSet<(u32, u32)> = rows.iter().map(|((a, f, _), _, _)| (*a, *f)).collect();
        let patch = |c: &mut Message| {
            if let Some((keywords, labels)) = changes.get(&(c.account_id, c.id)) {
                c.keywords = keywords.clone();
                c.labels = labels.clone();
            }
        };
        for key in &folders {
            if let Some(list) = self.message_cache.get_mut(key) {
                list.iter_mut().for_each(patch);
            }
            if let Some(list) = self.unified_slices.get_mut(key) {
                list.iter_mut().for_each(patch);
            }
        }
        self.current_thread.iter_mut().for_each(patch);
        if let Some(cur) = self.current.as_mut() {
            patch(cur);
        }
        for tm in &self.current_thread {
            if let Some((keywords, labels)) = changes.get(&(tm.account_id, tm.id)) {
                self.message_view.emit(MessageViewInput::SetCardKeywords {
                    account_id: tm.account_id,
                    id: tm.id,
                    keywords: keywords.clone(),
                    labels: labels.clone(),
                });
            }
        }
        for (key, p) in &self.popouts {
            if let Some((keywords, labels)) = changes.get(key) {
                p.controller.emit(MessageWindowInput::SetKeywords(
                    keywords.clone(),
                    labels.clone(),
                ));
            }
        }
        self.message_list
            .emit(MessageListInput::SetKeywordsMany(rows));
        // In this tag's own view an untagged message has no row to keep.
        if !add
            && self.tag_view.as_ref().is_some_and(|(_, v)| {
                v.as_deref()
                    .is_some_and(|v| v.eq_ignore_ascii_case(keyword))
            })
        {
            let ids = changes.keys().map(|(_, id)| *id).collect();
            self.message_list.emit(MessageListInput::RemoveMany(ids));
        }
        for ((account_id, path), items) in by_folder {
            self.start_tag_sweep(account_id, path, items, keyword.to_string(), add);
        }
    }
}
