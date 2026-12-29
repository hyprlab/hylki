//! Reply trees in the list (#820): an opened-out conversation on one line
//! per message puts each reply under the message it answers, a message with
//! replies folds them away under it, and a reply picked out of the list
//! opens in the reader with the replies under it.
//!
//! A message's replies always follow it as one run of deeper rows, so a
//! branch folds and opens by cutting or putting back that run alone, the
//! way a whole conversation does under its row.

use super::reply_tree::{branch, reply_tree};
use super::types::MessageListInput;
use super::MessageList;
use crate::models::Message;
use crate::ui::message_row::{RowData, RowMeta, Section};
use relm4::prelude::*;
use std::rc::Rc;

/// One reply's row under its conversation: the message, how deep it sits,
/// how many answer it, and whether those are folded away.
pub(super) struct ReplyRow {
    pub(super) msg: Rc<Message>,
    depth: u16,
    replies: u16,
    folded: bool,
}

impl ReplyRow {
    /// Its row: `last` ends the conversation's rail; `revealed` false is a
    /// reply sliding shut, `appear` one sliding open.
    fn row(self, section: Section, last: bool, revealed: bool, appear: bool) -> Rc<RowData> {
        Rc::new(RowData {
            msg: self.msg,
            meta: RowMeta {
                is_child: true,
                is_last: last,
                revealed,
                appear,
                depth: self.depth,
                replies: self.replies,
                branch_folded: self.folded,
                ..Default::default()
            },
            section,
        })
    }
}

/// `replies` as rows under one conversation's row.
pub(super) fn reply_row_data(
    replies: Vec<ReplyRow>,
    section: Section,
    revealed: bool,
    appearing: impl Fn(&Message) -> bool,
) -> Vec<Rc<RowData>> {
    let n = replies.len();
    replies
        .into_iter()
        .enumerate()
        .map(|(j, r)| {
            let appear = appearing(&r.msg);
            r.row(section.clone(), j + 1 == n, revealed, appear)
        })
        .collect()
}

/// What Right (`open`) or Left does on the reply at `pos` in a reply tree
/// (#820), as in any tree: Right opens its folded replies and Left folds
/// open ones; Left on a reply with none open folds the branch it is in,
/// the selection going up to the message it answers. `None` leaves the key
/// to the conversation: Left on a reply to its row folds the whole of it.
pub(super) fn branch_key(
    shared: &crate::ui::message_row::RowShared,
    pos: usize,
    open: bool,
) -> Option<MessageListInput> {
    if !shared.look.borrow().tree {
        return None;
    }
    let here = shared.model.row(pos).filter(|r| r.meta.is_child)?;
    let key = |r: &RowData| (r.msg.account_id, r.msg.id);
    if here.meta.replies > 0 && here.meta.branch_folded == open {
        return Some(MessageListInput::ToggleBranch {
            key: key(&here),
            focus: false,
        });
    }
    if open {
        return None;
    }
    (0..pos)
        .rev()
        .map_while(|p| shared.model.row(p).filter(|r| r.meta.is_child))
        .find(|r| r.meta.depth < here.meta.depth)
        .map(|r| MessageListInput::ToggleBranch {
            key: key(&r),
            focus: true,
        })
}

impl MessageList {
    /// Whether opened-out conversations are reply trees now: only on one
    /// line per message, cards keeping time order.
    pub(super) fn tree_active(&self) -> bool {
        self.threading && self.thread_expansion && self.thread_tree && self.single_line
    }

    /// The replies of a conversation, `members` head first, as they go
    /// under its row: in time order, or as a tree with the replies of
    /// folded branches left out.
    pub(super) fn reply_rows(&self, members: &[Rc<Message>]) -> Vec<ReplyRow> {
        if !self.tree_active() {
            return members
                .iter()
                .skip(1)
                .map(|m| ReplyRow {
                    msg: m.clone(),
                    depth: 1,
                    replies: 0,
                    folded: false,
                })
                .collect();
        }
        let mut out = Vec::with_capacity(members.len().saturating_sub(1));
        let mut hidden_below: Option<u16> = None;
        for t in reply_tree(members).into_iter().skip(1) {
            if hidden_below.is_some_and(|d| t.depth > d) {
                continue;
            }
            hidden_below = None;
            let m = &members[t.at];
            let folded = t.replies > 0 && self.folded_branches.contains(&(m.account_id, m.id));
            if folded {
                hidden_below = Some(t.depth);
            }
            out.push(ReplyRow {
                msg: m.clone(),
                depth: t.depth,
                replies: t.replies,
                folded,
            });
        }
        out
    }

    /// The members of the conversation `key` belongs to, head first, as the
    /// rebuild recorded them: this folder's and the parts filed elsewhere.
    fn members_of(&self, key: (u32, u32)) -> Vec<Rc<Message>> {
        let Some(members) = self
            .msg_thread
            .get(&key)
            .and_then(|t| self.thread_members.get(t))
        else {
            return Vec::new();
        };
        let source = self.active_source();
        members
            .iter()
            .filter_map(|k| {
                source
                    .iter()
                    .find(|m| (m.account_id, m.id) == *k)
                    .or_else(|| self.nested.get(k))
                    .cloned()
            })
            .collect()
    }

    /// The rows under the one at `pos` that are its replies, and theirs:
    /// the run of deeper replies right after it.
    fn branch_rows(&self, pos: usize) -> std::ops::Range<usize> {
        let depth = self.shared.model.row(pos).map_or(0, |r| r.meta.depth);
        let mut end = pos + 1;
        while self
            .shared
            .model
            .row(end)
            .is_some_and(|r| r.meta.is_child && r.meta.depth > depth)
        {
            end += 1;
        }
        pos + 1..end
    }

    /// Fold away, or open again, the replies under the message `key` (#820).
    /// `focus` puts the selection on it first, as a key pressed on one of
    /// its replies does.
    pub(super) fn on_toggle_branch(
        &mut self,
        key: (u32, u32),
        focus: bool,
        sender: &ComponentSender<Self>,
    ) {
        if !self.tree_active() {
            return;
        }
        let Some(pos) = self.shown.iter().position(|m| (m.account_id, m.id) == key) else {
            return;
        };
        if !self
            .shared
            .model
            .row(pos)
            .is_some_and(|r| r.meta.is_child && r.meta.replies > 0)
        {
            return;
        }
        if focus {
            self.select_positions(&[pos]);
            self.focus_row(pos);
        }
        if self.folded_branches.remove(&key) {
            self.open_branch(key, pos);
        } else {
            self.folded_branches.insert(key);
            self.shared
                .model
                .update_row(pos, |d| d.meta.branch_folded = true);
            for p in self.branch_rows(pos) {
                self.shared.model.update_row(p, |d| d.meta.revealed = false);
            }
            if let Some(old) = self.folding_branches.remove(&key) {
                old.remove();
            }
            // As a conversation closes: the replies slide shut, then go.
            let s = sender.clone();
            let timer =
                gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(200), move || {
                    s.input(MessageListInput::FinishFoldBranch(key));
                });
            self.folding_branches.insert(key, timer);
        }
    }

    /// Put back the replies under `key`, at `pos`: or, still sliding shut,
    /// slide them open again where they are.
    fn open_branch(&mut self, key: (u32, u32), pos: usize) {
        self.shared
            .model
            .update_row(pos, |d| d.meta.branch_folded = false);
        if let Some(timer) = self.folding_branches.remove(&key) {
            timer.remove();
            for p in self.branch_rows(pos) {
                self.shared.model.update_row(p, |d| d.meta.revealed = true);
            }
            return;
        }
        let members = self.members_of(key);
        let rows = self.reply_rows(&members);
        let Some(at) = rows.iter().position(|r| (r.msg.account_id, r.msg.id) == key) else {
            return;
        };
        let depth = rows[at].depth;
        let under: Vec<ReplyRow> = rows
            .into_iter()
            .skip(at + 1)
            .take_while(|r| r.depth > depth)
            .collect();
        let section = self.shared.model.row(pos).map(|r| r.section.clone()).unwrap_or_default();
        let shown: Vec<Rc<Message>> = under.iter().map(|r| r.msg.clone()).collect();
        let added = reply_row_data(under, section, true, |_| true);
        self.shared.model.splice(pos + 1, 0, added);
        self.shown.splice(pos + 1..pos + 1, shown);
        self.mark_last_reply(pos);
    }

    /// Drop the replies of a folded branch once they have slid shut.
    pub(super) fn on_finish_fold_branch(&mut self, key: (u32, u32)) {
        if self.folding_branches.remove(&key).is_none() {
            return;
        }
        let Some(pos) = self.shown.iter().position(|m| (m.account_id, m.id) == key) else {
            return;
        };
        let range = self.branch_rows(pos);
        if range.is_empty() {
            return;
        }
        let selected_gone = self
            .selected_id
            .is_some_and(|k| self.shown[range.clone()].iter().any(|m| (m.account_id, m.id) == k));
        self.shared.model.splice(range.start, range.len(), Vec::new());
        self.shown.drain(range);
        self.mark_last_reply(pos);
        // The selection folded away goes to the message it was under.
        if selected_gone {
            self.select_positions(&[pos]);
        }
    }

    /// Have only the conversation's last reply row on screen end its rail:
    /// folding a branch can change which one that is.
    fn mark_last_reply(&self, pos: usize) {
        let mut head = pos;
        while head > 0 && self.shared.model.row(head).is_some_and(|r| r.meta.is_child) {
            head -= 1;
        }
        let mut end = head + 1;
        while self.shared.model.row(end).is_some_and(|r| r.meta.is_child) {
            end += 1;
        }
        for p in head + 1..end {
            let last = p + 1 == end;
            if self.shared.model.row(p).is_some_and(|r| r.meta.is_last != last) {
                self.shared.model.update_row(p, |d| d.meta.is_last = last);
            }
        }
    }

    /// Open every conversation in the list out, every branch with it, or
    /// fold them all (#820).
    pub(super) fn on_open_all_conversations(&mut self, open: bool) {
        if !self.threading || !self.thread_expansion {
            return;
        }
        // `expanded_threads` holds the conversations away from the default.
        self.expanded_threads = if open == self.default_expanded {
            Default::default()
        } else {
            self.thread_members.keys().cloned().collect()
        };
        if open {
            self.folded_branches.clear();
        }
        for (_, timer) in self.folding_branches.drain() {
            timer.remove();
        }
        for (_, timer) in self.collapsing_threads.drain() {
            timer.remove();
        }
        self.queue_rebuild(true);
    }

    pub(super) fn on_set_thread_tree(&mut self, on: bool) {
        if self.thread_tree != on {
            self.thread_tree = on;
            self.sync_look();
            if self.threading && self.thread_expansion && self.single_line {
                self.queue_rebuild(true);
            }
        }
    }

    /// What the reader opens for a picked message (#820): a reply picked out
    /// of a reply tree brings the replies under it, the rest of the
    /// conversation left out; anything else is `conversation_for`'s.
    pub(super) fn reader_conversation_for(&self, m: &Message) -> (Vec<Message>, bool) {
        let (thread, solo) = self.conversation_for(m);
        if !solo || !self.tree_active() {
            return (thread, solo);
        }
        let key = (m.account_id, m.id);
        let members = self.members_of(key);
        let Some(at) = members.iter().position(|x| (x.account_id, x.id) == key) else {
            return (thread, solo);
        };
        let tree = reply_tree(&members);
        let under = branch(&tree, at);
        if under.len() <= 1 {
            return (thread, solo);
        }
        let mut out: Vec<Message> = under.iter().map(|&i| Message::clone(&members[i])).collect();
        out.sort_by(|a, b| a.timestamp.cmp(&b.timestamp).then(a.uid.cmp(&b.uid)));
        (out, true)
    }
}
