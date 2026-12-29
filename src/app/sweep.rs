//! Sweeping changes: thousands of messages read, unread, starred, moved,
//! deleted, marked as spam or erased at once (every message in a folder of
//! 20,000 marked read, or deleted).
//!
//! The screen changes in one pass: the list, the counts and the reader see
//! the whole change at once. The server gets it in chunks, one request
//! of several hundred messages each (on Yahoo as many as it takes in a few
//! seconds, see [`Pace`]), and only [`IN_FLIGHT`] of them sit in an
//! account's queue at a time, so a folder opened or a message clicked
//! meanwhile waits for a chunk or two, never for the whole change. The
//! refresh button spins and the status bar counts until the last chunk is
//! in. Until then a folder synced meanwhile keeps the change as made here.
//!
//! A change a message at a time sent one request, one list search and one
//! recount per message: at 20,000 the window stopped answering for minutes.
//! A move sent as one request held the account for as long as the server
//! took over all of it, with nothing to say how far it had got.

use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::time::Instant;

use relm4::prelude::*;

use crate::config::Protocol;
use crate::i18n::ni18n_f;
use crate::models::Message;
use crate::ui::notifications::NotifyInput;
use crate::worker::pace::Pace;
use crate::worker::{MailFlag, MailRequest};

use super::model::AppModel;
use super::pending::{PENDING_TAG_MAX, PENDING_TAG_SETTLED};
use super::undo::FlagKind;

/// A read or star change on this many messages or more is a sweep.
pub(super) const SWEEP_FROM: usize = 100;

/// Chunks of one account at its worker at once: one being stored, one
/// queued behind it so the worker never waits for the app.
const IN_FLIGHT: usize = 2;

/// The most messages in one chunk. IMAP and JMAP store a chunk in one
/// command; Graph takes a request per message, so its chunks are small
/// enough to let a message clicked meanwhile through within seconds.
fn most_at_once(protocol: Option<Protocol>) -> usize {
    match protocol {
        Some(Protocol::Graph) => 20,
        _ => 500,
    }
}

/// What a sweep does to its messages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum SweepOp {
    /// Read or starred, set or cleared.
    Flag { flag: MailFlag, on: bool },
    /// Out of the folder into `dest`; with `ham`, reported as not spam on
    /// the way (#168). The UIDs in `read` are marked read just ahead of
    /// their own chunk (#850), so mail that stays put stays unread.
    Move {
        dest: String,
        ham: bool,
        read: Rc<HashSet<u32>>,
    },
    /// Erased for good.
    Purge,
    /// A tag put on (`add`) or taken off.
    Tag { keyword: String, add: bool },
}

impl SweepOp {
    /// Whether the worker answers this with `BulkSettled`.
    fn takes_mail(&self) -> bool {
        matches!(self, Self::Move { .. } | Self::Purge)
    }
}

/// One folder's part of a sweeping change.
pub(super) struct Sweep {
    account_id: u32,
    path: String,
    op: SweepOp,
    /// What the status bar calls the destination of a move, or the tag.
    to: String,
    /// Each message's Message-ID, for a tag kept in Hylki where the
    /// server keeps none.
    message_ids: HashMap<u32, String>,
    /// Messages not yet sent.
    left: VecDeque<u32>,
    /// Chunks at the worker, which a restarted worker never answers.
    flying: Vec<Vec<u32>>,
    /// How many messages the next chunk takes.
    pace: Pace,
    /// When the worker could start on the oldest chunk it holds.
    since: Instant,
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
    fn finished(&self) -> bool {
        self.left.is_empty() && self.flying.is_empty()
    }

    /// Every message the server has not answered for.
    fn unsettled(&self) -> impl Iterator<Item = &u32> {
        self.left.iter().chain(self.flying.iter().flatten())
    }

    /// The next chunk, for the worker.
    fn next_chunk(&mut self) -> Option<Vec<u32>> {
        let n = self.pace.size().min(self.left.len());
        if n == 0 {
            return None;
        }
        if self.flying.is_empty() {
            self.since = Instant::now();
        }
        let uids: Vec<u32> = self.left.drain(..n).collect();
        self.flying.push(uids.clone());
        Some(uids)
    }

    /// The chunk at `at` is answered: the next one is sized by the time it
    /// took.
    fn land(&mut self, at: usize) {
        let uids = self.flying.remove(at);
        let now = Instant::now();
        self.pace.took(uids.len(), now - self.since);
        self.since = now;
    }

    /// Whether two sweeps count on the same status line.
    fn same_line(&self, other: &Sweep) -> bool {
        match (&self.op, &other.op) {
            (SweepOp::Flag { .. }, SweepOp::Flag { .. }) => self.op == other.op,
            (SweepOp::Move { .. }, SweepOp::Move { .. }) => self.to == other.to,
            (SweepOp::Purge, SweepOp::Purge) => true,
            (SweepOp::Tag { .. }, SweepOp::Tag { .. }) => self.op == other.op,
            _ => false,
        }
    }

    /// The read marks to store before a chunk moves, if it has any.
    fn marks(&self, uids: &[u32]) -> Option<MailRequest> {
        let SweepOp::Move { read, .. } = &self.op else {
            return None;
        };
        let uids: Vec<u32> = uids.iter().copied().filter(|u| read.contains(u)).collect();
        (!uids.is_empty()).then(|| MailRequest::SetFlags {
            path: self.path.clone(),
            uids,
            flag: MailFlag::Seen,
            on: true,
        })
    }

    fn request(&self, uids: Vec<u32>) -> MailRequest {
        let path = self.path.clone();
        match &self.op {
            SweepOp::Flag { flag, on } => MailRequest::SetFlags {
                path,
                uids,
                flag: *flag,
                on: *on,
            },
            SweepOp::Move {
                dest, ham: false, ..
            } => MailRequest::MoveMessages {
                path,
                uids,
                dest: dest.clone(),
            },
            SweepOp::Move {
                dest, ham: true, ..
            } => MailRequest::MarkHamMany {
                path,
                uids,
                dest: dest.clone(),
            },
            SweepOp::Purge => MailRequest::PurgeMessages { path, uids },
            SweepOp::Tag { keyword, add } => MailRequest::SetKeywordMany {
                path,
                message_ids: uids
                    .iter()
                    .map(|uid| self.message_ids.get(uid).cloned().unwrap_or_default())
                    .collect(),
                uids,
                keyword: keyword.clone(),
                add: *add,
            },
        }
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

    /// Queue a folder's part of a read or star sweep, whose change is on
    /// screen already.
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
        self.queue_sweep(
            account_id,
            path,
            uids,
            SweepOp::Flag { flag, on },
            then_all_read,
            HashMap::new(),
        );
    }

    /// Queue a folder's part of a move or erase, whose rows have left the
    /// screen already: into `dest`, or erased when there is none. Every
    /// message is kept off the folder's list from now on, not from when its
    /// chunk goes, or a sync before then would show it again. The ones in
    /// `read` are marked read on the way.
    pub(super) fn start_move_sweep(
        &mut self,
        account_id: u32,
        path: String,
        mut uids: Vec<u32>,
        dest: Option<String>,
        ham: bool,
        read: Vec<u32>,
    ) {
        uids.sort_unstable_by(|a, b| b.cmp(a));
        uids.dedup();
        if uids.is_empty() {
            return;
        }
        {
            let now = Instant::now();
            let mut pending = self.pending_moves.borrow_mut();
            let mut into = self.pending_into.borrow_mut();
            for uid in &uids {
                pending.insert((account_id, path.clone(), *uid), now);
                if let Some(dest) = &dest {
                    into.insert((account_id, path.clone(), *uid), dest.clone());
                }
            }
        }
        let op = match dest {
            Some(dest) => SweepOp::Move {
                dest,
                ham,
                read: Rc::new(read.into_iter().collect()),
            },
            None => SweepOp::Purge,
        };
        self.queue_sweep(account_id, path, uids, op, None, HashMap::new());
    }

    /// Queue a folder's part of a tag sweep, on screen already: `items` are
    /// each message's UID and Message-ID.
    pub(super) fn start_tag_sweep(
        &mut self,
        account_id: u32,
        path: String,
        mut items: Vec<(u32, String)>,
        keyword: String,
        add: bool,
    ) {
        items.sort_unstable_by_key(|i| std::cmp::Reverse(i.0));
        items.dedup_by_key(|i| i.0);
        let uids = items.iter().map(|i| i.0).collect();
        let message_ids = items.into_iter().collect();
        let op = SweepOp::Tag { keyword, add };
        self.queue_sweep(account_id, path, uids, op, None, message_ids);
    }

    fn queue_sweep(
        &mut self,
        account_id: u32,
        path: String,
        uids: Vec<u32>,
        op: SweepOp,
        then_all_read: Option<u32>,
        message_ids: HashMap<u32, String>,
    ) {
        let account = self.account_config(account_id);
        let most = most_at_once(account.map(|c| c.protocol));
        let pace = if account.is_some_and(|c| c.is_yahoo()) {
            Pace::up_to(most)
        } else {
            Pace::steady(most)
        };
        let to = match &op {
            SweepOp::Move { dest, .. } => self
                .folder_by_path(account_id, dest)
                .map(|f| f.name.clone())
                .unwrap_or_else(|| dest.clone()),
            SweepOp::Tag { keyword, .. } => self
                .tags
                .iter()
                .find(|t| t.keyword.eq_ignore_ascii_case(keyword))
                .map(|t| t.name.clone())
                .unwrap_or_else(|| keyword.clone()),
            _ => String::new(),
        };
        self.bulk_pending += 1;
        self.sweeps.push(Sweep {
            account_id,
            path,
            op,
            to,
            message_ids,
            total: uids.len(),
            left: uids.into(),
            flying: Vec::new(),
            pace,
            since: Instant::now(),
            done: 0,
            failed: false,
            unchanged: 0,
            then_all_read,
        });
        self.pump_sweeps();
        self.update_busy_indicator();
        self.show_sweep_status();
    }

    /// Hand each account's worker chunks until it holds [`IN_FLIGHT`]. The
    /// sweep with the least left goes first, so a few messages moved while
    /// thousands are under way wait for one chunk, not for the thousands.
    fn pump_sweeps(&mut self) {
        // An account whose worker is gone (disabled, removed, stopped for
        // good) never answers: its part is dropped.
        let orphaned: Vec<usize> = (0..self.sweeps.len())
            .filter(|&i| !self.workers.contains_key(&self.sweeps[i].account_id))
            .collect();
        for i in orphaned.into_iter().rev() {
            let s = self.sweeps.remove(i);
            self.bulk_pending = self.bulk_pending.saturating_sub(1);
            self.release_moves(&s, s.unsettled());
        }
        let mut held: HashMap<u32, usize> = HashMap::new();
        for s in &self.sweeps {
            *held.entry(s.account_id).or_default() += s.flying.len();
        }
        let mut order: Vec<usize> = (0..self.sweeps.len()).collect();
        order.sort_by_key(|&i| self.sweeps[i].left.len());
        let mut out = Vec::new();
        for i in order {
            let s = &mut self.sweeps[i];
            let n = held.entry(s.account_id).or_default();
            while *n < IN_FLIGHT {
                let Some(uids) = s.next_chunk() else {
                    break;
                };
                *n += 1;
                out.extend(s.marks(&uids).map(|req| (s.account_id, req)));
                out.push((s.account_id, s.request(uids)));
            }
        }
        for (account_id, req) in out {
            self.send_to(account_id, req);
        }
    }

    /// A move's messages that will not be sent after all: they no longer
    /// wait to leave their folder, so its next sync shows them again.
    fn release_moves<'a>(&self, s: &Sweep, uids: impl Iterator<Item = &'a u32>) {
        if !s.op.takes_mail() {
            return;
        }
        let mut pending = self.pending_moves.borrow_mut();
        let mut into = self.pending_into.borrow_mut();
        for uid in uids {
            let key = (s.account_id, s.path.clone(), *uid);
            pending.remove(&key);
            into.remove(&key);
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
            for uid in s.flying.drain(..).flatten().rev() {
                s.left.push_front(uid);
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
        let left: usize = self.sweeps.iter().map(|s| s.unsettled().count()).sum();
        tracing::info!("sweep: accounts changed, {left} messages not sent");
        self.bulk_pending = self.bulk_pending.saturating_sub(self.sweeps.len());
        for s in std::mem::take(&mut self.sweeps) {
            self.release_moves(&s, s.unsettled());
        }
        self.update_busy_indicator();
        self.show_sweep_status();
    }

    /// A chunk of a read or star sweep is stored, or failed.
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
            let same = matches!(s.op, SweepOp::Flag { flag: f, .. } if f == flag);
            if s.account_id != account_id || s.path != path || !same {
                return None;
            }
            let at = s.flying.iter().position(|c| c.first().copied() == first)?;
            Some((i, at))
        });
        if let Some((i, at)) = found {
            self.settle_chunk(i, at, uids, ok, sender);
        }
    }

    /// A chunk of a move or erase has run, or failed. One the app sent
    /// outside a sweep (a filter's erase, a snooze) only ends its share
    /// of the spinner.
    pub(super) fn on_bulk_settled(
        &mut self,
        account_id: u32,
        path: String,
        uids: Vec<u32>,
        ok: bool,
        sender: &ComponentSender<Self>,
    ) {
        let found = self.sweeps.iter().enumerate().find_map(|(i, s)| {
            if s.account_id != account_id || s.path != path || !s.op.takes_mail() {
                return None;
            }
            let at = s.flying.iter().position(|c| *c == uids)?;
            Some((i, at))
        });
        match found {
            Some((i, at)) => self.settle_chunk(i, at, uids, ok, sender),
            None => sender.input(super::msg::AppMsg::BulkComplete),
        }
    }

    /// A chunk of a tag sweep is stored, or failed.
    pub(super) fn on_tags_settled(
        &mut self,
        account_id: u32,
        path: String,
        uids: Vec<u32>,
        keyword: String,
        ok: bool,
        sender: &ComponentSender<Self>,
    ) {
        let found = self.sweeps.iter().enumerate().find_map(|(i, s)| {
            let same = matches!(&s.op, SweepOp::Tag { keyword: k, .. } if *k == keyword);
            if s.account_id != account_id || s.path != path || !same {
                return None;
            }
            let at = s.flying.iter().position(|c| *c == uids)?;
            Some((i, at))
        });
        if let Some((i, at)) = found {
            self.settle_chunk(i, at, uids, ok, sender);
        }
    }

    fn settle_chunk(
        &mut self,
        i: usize,
        at: usize,
        uids: Vec<u32>,
        ok: bool,
        sender: &ComponentSender<Self>,
    ) {
        let s = &mut self.sweeps[i];
        s.land(at);
        let (account_id, path, op) = (s.account_id, s.path.clone(), s.op.clone());
        // A chunk refused, or the server out of reach: the rest is not sent,
        // and the folder shows what the server holds once the chunks out
        // now are answered. One notice, not one a chunk.
        let mut gone = Vec::new();
        if ok {
            s.done += uids.len();
        } else {
            if !s.failed {
                gone = s.left.drain(..).collect();
            }
            s.failed = true;
            s.unchanged += uids.len() + gone.len();
        }
        let finished = self.sweeps[i].finished();
        let now = Instant::now();
        match &op {
            SweepOp::Flag {
                flag: MailFlag::Seen,
                ..
            } => {
                for uid in uids.iter().chain(&gone) {
                    self.pending_seen.remove(&(account_id, path.clone(), *uid));
                }
                // The rest of the sweep is on its way, however long the
                // whole takes: its marks keep standing over what a sync
                // reads.
                for ((a, p, _), (_, at)) in self.pending_seen.iter_mut() {
                    if *a == account_id && *p == path {
                        *at = now;
                    }
                }
            }
            SweepOp::Flag { .. } => {}
            SweepOp::Tag { keyword, .. } => {
                // As for one message: the server's answer stands a few
                // seconds over a list fetched before it, the mail never
                // sent from now, and the rest for as long as the queue takes.
                let lower = keyword.to_lowercase();
                let soon = now + PENDING_TAG_SETTLED;
                for uid in &uids {
                    self.tag_write_settled(account_id, &path, *uid, keyword);
                    let key = (account_id, path.clone(), *uid, lower.clone());
                    if let Some((_, until, _)) = self.pending_tags.get_mut(&key) {
                        *until = (*until).min(soon);
                    }
                }
                for uid in &gone {
                    self.tag_write_settled(account_id, &path, *uid, keyword);
                    self.pending_tags
                        .remove(&(account_id, path.clone(), *uid, lower.clone()));
                }
                let held = now + PENDING_TAG_MAX;
                for uid in &self.sweeps[i].left {
                    let key = (account_id, path.clone(), *uid, lower.clone());
                    if let Some((_, until, _)) = self.pending_tags.get_mut(&key) {
                        *until = held;
                    }
                }
            }
            SweepOp::Move { .. } | SweepOp::Purge => {
                self.release_moves(&self.sweeps[i], gone.iter());
                // The same for the mail still to leave the folder.
                for ((a, p, _), at) in self.pending_moves.borrow_mut().iter_mut() {
                    if *a == account_id && *p == path {
                        *at = now;
                    }
                }
            }
        }
        if finished {
            let s = self.sweeps.remove(i);
            self.bulk_pending = self.bulk_pending.saturating_sub(1);
            if s.failed {
                self.notice_error(not_done_text(&s.op, s.unchanged));
                if let Some(folder_id) = self.folder_by_path(account_id, &path).map(|f| f.id) {
                    self.sync_background_folder(account_id, folder_id);
                }
            } else if let Some(folder_id) = s.then_all_read {
                self.send_to(account_id, MailRequest::MarkAllRead { folder_id, path });
            } else if let SweepOp::Move { dest, .. } = &op {
                // Opened while the mail was still on its way to it, a folder
                // on Yahoo shows only what had arrived by then (#896).
                let yahoo = self
                    .account_config(account_id)
                    .is_some_and(|c| c.is_yahoo());
                let open = self
                    .selected
                    .as_ref()
                    .filter(|s| yahoo && s.account_id == account_id && s.path == *dest);
                if let Some(folder_id) = open.map(|s| s.folder_id) {
                    self.sync_background_folder(account_id, folder_id);
                }
            }
            if matches!(
                op,
                SweepOp::Flag {
                    flag: MailFlag::Seen,
                    ..
                }
            ) && !self.pending_seen.keys().any(|(a, _, _)| *a == account_id)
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
            .filter(|s| s.same_line(first))
            .fold((0, 0), |(d, t), s| (d + s.done, t + s.total));
        let (done, n) = (done.to_string(), total.to_string());
        let args = [
            ("done", done.as_str()),
            ("n", n.as_str()),
            ("folder", first.to.as_str()),
            ("tag", first.to.as_str()),
        ];
        let total = total as u32;
        let text = match &first.op {
            SweepOp::Flag {
                flag: MailFlag::Seen,
                on: true,
            } => ni18n_f(
                "Marking one message as read…",
                "Marking messages as read: {done} of {n}…",
                total,
                &args,
            ),
            SweepOp::Flag {
                flag: MailFlag::Seen,
                on: false,
            } => ni18n_f(
                "Marking one message as unread…",
                "Marking messages as unread: {done} of {n}…",
                total,
                &args,
            ),
            SweepOp::Flag {
                flag: MailFlag::Flagged,
                on: true,
            } => ni18n_f(
                "Starring one message…",
                "Starring messages: {done} of {n}…",
                total,
                &args,
            ),
            SweepOp::Flag {
                flag: MailFlag::Flagged,
                on: false,
            } => ni18n_f(
                "Removing the star from one message…",
                "Removing the star from messages: {done} of {n}…",
                total,
                &args,
            ),
            SweepOp::Move { .. } => ni18n_f(
                "Moving one message to {folder}…",
                "Moving messages to {folder}: {done} of {n}…",
                total,
                &args,
            ),
            SweepOp::Purge => ni18n_f(
                "Erasing one message…",
                "Erasing messages: {done} of {n}…",
                total,
                &args,
            ),
            SweepOp::Tag { add: true, .. } => ni18n_f(
                "Adding the tag {tag} to one message…",
                "Adding the tag {tag} to messages: {done} of {n}…",
                total,
                &args,
            ),
            SweepOp::Tag { add: false, .. } => ni18n_f(
                "Removing the tag {tag} from one message…",
                "Removing the tag {tag} from messages: {done} of {n}…",
                total,
                &args,
            ),
        };
        self.notifications.emit(NotifyInput::SetStatus(text));
    }
}

/// What a failed sweep says it left undone.
fn not_done_text(op: &SweepOp, n: usize) -> String {
    let (count, n) = (n as u32, n.to_string());
    let args = [("n", n.as_str())];
    match op {
        SweepOp::Flag { .. } | SweepOp::Tag { .. } => ni18n_f(
            "One message could not be changed on the server.",
            "{n} messages could not be changed on the server.",
            count,
            &args,
        ),
        SweepOp::Move { .. } => ni18n_f(
            "One message could not be moved on the server.",
            "{n} messages could not be moved on the server.",
            count,
            &args,
        ),
        SweepOp::Purge => ni18n_f(
            "One message could not be erased on the server.",
            "{n} messages could not be erased on the server.",
            count,
            &args,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each chunk of a move marks its own messages read and no others, so
    /// what a failed chunk leaves behind is as it was (#850).
    #[test]
    fn a_chunk_marks_only_its_own_messages() {
        let sweep = |read: &[u32]| Sweep {
            account_id: 1,
            path: "INBOX".into(),
            op: SweepOp::Move {
                dest: "Trash".into(),
                ham: false,
                read: Rc::new(read.iter().copied().collect()),
            },
            to: "Trash".into(),
            message_ids: HashMap::new(),
            left: VecDeque::new(),
            flying: Vec::new(),
            pace: Pace::steady(500),
            since: Instant::now(),
            done: 0,
            total: 4,
            failed: false,
            unchanged: 0,
            then_all_read: None,
        };
        let Some(MailRequest::SetFlags { uids, flag, on, .. }) =
            sweep(&[9, 7, 3]).marks(&[9, 8, 7])
        else {
            panic!("a chunk with unread mail is marked");
        };
        assert_eq!((uids, flag, on), (vec![9, 7], MailFlag::Seen, true));
        assert!(sweep(&[3]).marks(&[9, 8, 7]).is_none());
        assert!(sweep(&[]).marks(&[9]).is_none());
    }
}
