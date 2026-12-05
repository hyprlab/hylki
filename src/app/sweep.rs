//! Sweeping changes: read, unread, a star set or taken off on thousands of
//! messages at once (every message in a folder of 20,000 marked read).
//!
//! The screen changes in one pass: the list, the counts and the reader see
//! the whole change at once. The server gets it in chunks, one request
//! of several hundred messages each, and only [`IN_FLIGHT`] of them sit in
//! an account's queue at a time, so a folder opened or a message clicked
//! meanwhile waits for one chunk at most, never for the whole change. The
//! refresh button spins and the status bar counts until the last chunk is
//! in. Until then a folder synced meanwhile keeps the change as made here.
//!
//! A change a message at a time sent one request, one list search and one
//! recount per message: at 20,000 the window stopped answering for minutes.

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Instant;

use relm4::prelude::*;

use crate::config::Protocol;
use crate::i18n::ni18n_f;
use crate::models::Message;
use crate::ui::message_list::{MessageListInput, RowFlag};
use crate::ui::message_view::MessageViewInput;
use crate::ui::message_window::MessageWindowInput;
use crate::ui::notifications::NotifyInput;
use crate::worker::{MailFlag, MailRequest};

use super::model::AppModel;
use super::undo::FlagKind;

/// A read or star change on this many messages or more is a sweep.
pub(super) const SWEEP_FROM: usize = 100;

/// Chunks of one account at its worker at once: one being stored, one
/// queued behind it so the worker never waits for the app.
const IN_FLIGHT: usize = 2;

/// Messages in one chunk. IMAP and JMAP store a chunk in one command; Graph
/// takes a request per message, so its chunks are small enough to let a
/// message clicked meanwhile through within seconds.
fn chunk_size(protocol: Option<Protocol>) -> usize {
    match protocol {
        Some(Protocol::Graph) => 20,
        _ => 500,
    }
}

/// One folder's part of a sweeping change.
pub(super) struct Sweep {
    account_id: u32,
    path: String,
    flag: MailFlag,
    on: bool,
    /// Chunks not yet sent.
    left: VecDeque<Vec<u32>>,
    /// Chunks at the worker, which a restarted worker never answers.
    flying: Vec<Vec<u32>>,
    done: usize,
    total: usize,
    failed: bool,
    /// Messages the server did not take the change for.
    unchanged: usize,
    /// The folder's own Mark All as Read, sent once the chunks are in, for
    /// the mail the cache does not hold.
    then_all_read: Option<u32>,
}

impl Sweep {
    fn chunks(&self) -> usize {
        self.left.len() + self.flying.len()
    }
}

impl AppModel {
    /// Read or starred on many messages. Those already so, and drafts for
    /// read (neither read nor unread), are left alone, as the setters for
    /// one message leave them, or the counts would move for nothing.
    pub(super) fn sweep_flags(&mut self, msgs: &[Message], kind: &FlagKind, on: bool) {
        let flag = match kind {
            FlagKind::Read => MailFlag::Seen,
            FlagKind::Star => MailFlag::Flagged,
            FlagKind::Tag(_) => return,
        };
        let mut by_folder: HashMap<(u32, String), Vec<&Message>> = HashMap::new();
        let mut seen: HashSet<(u32, u32, u32)> = HashSet::new();
        for m in msgs {
            let changes = match flag {
                MailFlag::Seen => {
                    m.unread == on && !self.is_drafts_folder(m.account_id, m.folder_id)
                }
                MailFlag::Flagged => m.starred != on,
            };
            if !changes || !seen.insert((m.account_id, m.folder_id, m.id)) {
                continue;
            }
            if let Some(path) = self.resolve_folder_path(m) {
                by_folder.entry((m.account_id, path)).or_default().push(m);
            }
        }
        match flag {
            MailFlag::Seen => self.show_read_many(&by_folder, on),
            MailFlag::Flagged => self.show_starred_many(&by_folder, on),
        }
        for ((account_id, path), msgs) in by_folder {
            let uids = msgs.iter().map(|m| m.uid).collect();
            self.start_sweep(account_id, path, uids, flag, on, None);
        }
    }

    /// Queue a folder's part of a sweep, whose change is on screen already.
    pub(super) fn start_sweep(
        &mut self,
        account_id: u32,
        path: String,
        mut uids: Vec<u32>,
        flag: MailFlag,
        on: bool,
        then_all_read: Option<u32>,
    ) {
        // Newest first: what the list shows at the top is stored first.
        uids.sort_unstable_by(|a, b| b.cmp(a));
        uids.dedup();
        if flag == MailFlag::Seen {
            let now = Instant::now();
            for uid in &uids {
                self.pending_seen
                    .insert((account_id, path.clone(), *uid), (on, now));
            }
        }
        let protocol = self.account_config(account_id).map(|c| c.protocol);
        let left: VecDeque<Vec<u32>> = uids
            .chunks(chunk_size(protocol))
            .map(<[u32]>::to_vec)
            .collect();
        self.bulk_pending += left.len();
        self.sweeps.push(Sweep {
            account_id,
            path,
            flag,
            on,
            left,
            flying: Vec::new(),
            done: 0,
            total: uids.len(),
            failed: false,
            unchanged: 0,
            then_all_read,
        });
        self.pump_sweeps();
        self.update_busy_indicator();
        self.show_sweep_status();
    }

    /// Hand each account's worker chunks until it holds [`IN_FLIGHT`].
    fn pump_sweeps(&mut self) {
        // An account whose worker is gone (disabled, removed, stopped for
        // good) never answers: its part is dropped.
        let orphaned: usize = self
            .sweeps
            .iter()
            .filter(|s| !self.workers.contains_key(&s.account_id))
            .map(Sweep::chunks)
            .sum();
        if orphaned > 0 {
            self.bulk_pending = self.bulk_pending.saturating_sub(orphaned);
            let workers = &self.workers;
            self.sweeps.retain(|s| workers.contains_key(&s.account_id));
        }
        let mut held: HashMap<u32, usize> = HashMap::new();
        for s in &self.sweeps {
            *held.entry(s.account_id).or_default() += s.flying.len();
        }
        let mut out = Vec::new();
        for s in &mut self.sweeps {
            let n = held.entry(s.account_id).or_default();
            while *n < IN_FLIGHT {
                let Some(uids) = s.left.pop_front() else {
                    break;
                };
                *n += 1;
                s.flying.push(uids.clone());
                out.push((
                    s.account_id,
                    MailRequest::SetFlags {
                        path: s.path.clone(),
                        uids,
                        flag: s.flag,
                        on: s.on,
                    },
                ));
            }
        }
        for (account_id, req) in out {
            self.send_to(account_id, req);
        }
    }

    /// An account's worker was started again: the chunks it held went
    /// with the old one, and go to the new one.
    pub(super) fn resend_sweeps(&mut self, account_id: u32) {
        for s in self
            .sweeps
            .iter_mut()
            .filter(|s| s.account_id == account_id)
        {
            for uids in s.flying.drain(..).rev() {
                s.left.push_front(uids);
            }
        }
        self.pump_sweeps();
        self.update_busy_indicator();
    }

    /// Every worker is being replaced: the sweeps stop where they are.
    pub(super) fn drop_sweeps(&mut self) {
        if self.sweeps.is_empty() {
            return;
        }
        let chunks: usize = self.sweeps.iter().map(Sweep::chunks).sum();
        tracing::info!("sweep: accounts changed, {chunks} chunks not sent");
        self.bulk_pending = self.bulk_pending.saturating_sub(chunks);
        self.sweeps.clear();
        self.update_busy_indicator();
        self.show_sweep_status();
    }

    /// A chunk is stored, or failed.
    pub(super) fn on_flags_settled(
        &mut self,
        account_id: u32,
        path: String,
        uids: Vec<u32>,
        flag: MailFlag,
        ok: bool,
        sender: &ComponentSender<Self>,
    ) {
        let first = uids.first().copied();
        let found = self.sweeps.iter().enumerate().find_map(|(i, s)| {
            if s.account_id != account_id || s.path != path || s.flag != flag {
                return None;
            }
            let at = s.flying.iter().position(|c| c.first().copied() == first)?;
            Some((i, at))
        });
        let Some((i, at)) = found else {
            return;
        };
        self.bulk_pending = self.bulk_pending.saturating_sub(1);
        let s = &mut self.sweeps[i];
        s.flying.remove(at);
        // A chunk refused, or the server out of reach: the rest is not sent,
        // and the folder shows what the server holds once the chunks out
        // now are answered. One notice, not one a chunk.
        let mut gone = Vec::new();
        if ok {
            s.done += uids.len();
        } else {
            if !s.failed {
                let chunks = s.left.len();
                gone = s.left.drain(..).flatten().collect();
                self.bulk_pending = self.bulk_pending.saturating_sub(chunks);
            }
            s.failed = true;
            s.unchanged += uids.len() + gone.len();
        }
        let s = &self.sweeps[i];
        let finished = s.chunks() == 0;
        if flag == MailFlag::Seen {
            for uid in uids.iter().chain(&gone) {
                self.pending_seen.remove(&(account_id, path.clone(), *uid));
            }
            // The rest of the sweep is on its way, however long the whole
            // takes: its marks keep standing over what a sync reads.
            let now = Instant::now();
            for ((a, p, _), (_, at)) in self.pending_seen.iter_mut() {
                if *a == account_id && *p == path {
                    *at = now;
                }
            }
        }
        if finished {
            let s = self.sweeps.remove(i);
            if s.failed {
                self.notice_error(ni18n_f(
                    "One message could not be changed on the server.",
                    "{n} messages could not be changed on the server.",
                    s.unchanged as u32,
                    &[("n", &s.unchanged.to_string())],
                ));
                if let Some(folder_id) = self.folder_by_path(account_id, &path).map(|f| f.id) {
                    self.sync_background_folder(account_id, folder_id);
                }
            } else if let Some(folder_id) = s.then_all_read {
                self.send_to(account_id, MailRequest::MarkAllRead { folder_id, path });
            }
            if flag == MailFlag::Seen && !self.pending_seen.keys().any(|(a, _, _)| *a == account_id)
            {
                self.resync_dropped_unread(account_id);
            }
            self.schedule_smart_counts(sender);
        }
        self.pump_sweeps();
        self.update_busy_indicator();
        self.show_sweep_status();
    }

    /// How far the sweep has gone, in the status bar; what was there before
    /// once it is done.
    pub(super) fn show_sweep_status(&self) {
        let Some(first) = self.sweeps.first() else {
            if self.bulk_pending == 0 && self.busy.is_empty() {
                self.notifications
                    .emit(NotifyInput::SetStatus(self.copy_status()));
            }
            return;
        };
        let (done, total) = self
            .sweeps
            .iter()
            .filter(|s| s.flag == first.flag && s.on == first.on)
            .fold((0, 0), |(d, t), s| (d + s.done, t + s.total));
        let (done, n) = (done.to_string(), total.to_string());
        let args = [("done", done.as_str()), ("n", n.as_str())];
        let total = total as u32;
        let text = match (first.flag, first.on) {
            (MailFlag::Seen, true) => ni18n_f(
                "Marking one message as read…",
                "Marking messages as read: {done} of {n}…",
                total,
                &args,
            ),
            (MailFlag::Seen, false) => ni18n_f(
                "Marking one message as unread…",
                "Marking messages as unread: {done} of {n}…",
                total,
                &args,
            ),
            (MailFlag::Flagged, true) => ni18n_f(
                "Starring one message…",
                "Starring messages: {done} of {n}…",
                total,
                &args,
            ),
            (MailFlag::Flagged, false) => ni18n_f(
                "Removing the star from one message…",
                "Removing the star from messages: {done} of {n}…",
                total,
                &args,
            ),
        };
        self.notifications.emit(NotifyInput::SetStatus(text));
    }

    /// [`set_read`](Self::set_read) for many messages, on screen only: one
    /// pass over each list, one recount.
    fn show_read_many(&mut self, by_folder: &HashMap<(u32, String), Vec<&Message>>, read: bool) {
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
    fn show_starred_many(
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
}
