//! Many rows read, unread, starred or unstarred at once: a sweeping change
//! (every message of a folder of 20,000 marked read). One pass over each
//! list. Changed a row at a time, each row searched the whole list, its
//! conversation and the rows on screen, and the window stopped answering
//! for minutes.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::threading::thread_slot;
use super::MessageList;
use crate::models::Message;
use crate::ui::message_row::RowData;

/// The flag a sweeping change sets on the rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowFlag {
    Read,
    Starred,
}

impl RowFlag {
    /// Whether `m` already says `on`.
    fn holds(self, m: &Message, on: bool) -> bool {
        match self {
            Self::Read => m.unread != on,
            Self::Starred => m.starred == on,
        }
    }

    fn set(self, m: &mut Message, on: bool) {
        match self {
            Self::Read => m.unread = !on,
            Self::Starred => m.starred = on,
        }
    }
}

type Slot = (u32, u32, u32);

impl MessageList {
    pub(super) fn on_set_flag_many(&mut self, slots: Vec<Slot>, flag: RowFlag, on: bool) {
        let set: HashSet<Slot> = slots.into_iter().collect();
        if set.is_empty() {
            return;
        }
        // The index's own copies, which the rows then share, as a change
        // to one row does.
        let mut fresh: HashMap<Slot, Rc<Message>> = HashMap::new();
        for list in [&mut self.all, &mut self.search_pool] {
            for m in list.iter_mut() {
                let slot = thread_slot(m);
                if !set.contains(&slot) {
                    continue;
                }
                if !flag.holds(m, on) {
                    flag.set(Rc::make_mut(m), on);
                }
                fresh.entry(slot).or_insert_with(|| m.clone());
            }
        }
        let now = |m: &Rc<Message>| -> Rc<Message> {
            fresh.get(&thread_slot(m)).cloned().unwrap_or_else(|| {
                let mut m = Message::clone(m);
                flag.set(&mut m, on);
                Rc::new(m)
            })
        };
        for idx in 0..self.shown.len() {
            if !set.contains(&thread_slot(&self.shown[idx])) || flag.holds(&self.shown[idx], on) {
                continue;
            }
            let m = now(&self.shown[idx]);
            self.shown[idx] = m.clone();
            self.shared.model.update_row(idx, |d| d.msg = m);
        }
        for row in self.tail.iter_mut() {
            if !set.contains(&thread_slot(&row.msg)) || flag.holds(&row.msg, on) {
                continue;
            }
            let mut data = RowData::clone(row);
            data.msg = now(&data.msg);
            *row = Rc::new(data);
        }
        self.refresh_thread_heads(&set);
        if flag == RowFlag::Read {
            self.queue_unread_recount();
        }
    }

    /// Many rows' keywords and labels at once (a tag put on thousands), in
    /// one pass over each list, as [`on_set_flag_many`](Self::on_set_flag_many).
    pub(super) fn on_set_keywords_many(&mut self, changes: Vec<(Slot, Vec<String>, Vec<String>)>) {
        let changes: HashMap<Slot, (Vec<String>, Vec<String>)> = changes
            .into_iter()
            .map(|(slot, keywords, labels)| (slot, (keywords, labels)))
            .collect();
        if changes.is_empty() {
            return;
        }
        let set = |m: &mut Message, (keywords, labels): &(Vec<String>, Vec<String>)| {
            m.keywords = keywords.clone();
            m.labels = labels.clone();
        };
        let mut fresh: HashMap<Slot, Rc<Message>> = HashMap::new();
        for list in [&mut self.all, &mut self.search_pool] {
            for m in list.iter_mut() {
                let slot = thread_slot(m);
                let Some(change) = changes.get(&slot) else {
                    continue;
                };
                set(Rc::make_mut(m), change);
                fresh.entry(slot).or_insert_with(|| m.clone());
            }
        }
        let now = |m: &Rc<Message>, change: &(Vec<String>, Vec<String>)| -> Rc<Message> {
            fresh.get(&thread_slot(m)).cloned().unwrap_or_else(|| {
                let mut m = Message::clone(m);
                set(&mut m, change);
                Rc::new(m)
            })
        };
        for idx in 0..self.shown.len() {
            let Some(change) = changes.get(&thread_slot(&self.shown[idx])) else {
                continue;
            };
            let m = now(&self.shown[idx], change);
            self.shown[idx] = m.clone();
            self.shared.model.update_row(idx, |d| d.msg = m);
        }
        for row in self.tail.iter_mut() {
            let Some(change) = changes.get(&thread_slot(&row.msg)) else {
                continue;
            };
            let mut data = RowData::clone(row);
            data.msg = now(&data.msg, change);
            *row = Rc::new(data);
        }
    }

    /// [`refresh_thread_head`](Self::refresh_thread_head) for every
    /// conversation with a member in `set`, with the rows and the index
    /// looked up once rather than searched for each member.
    fn refresh_thread_heads(&mut self, set: &HashSet<Slot>) {
        let touched: Vec<Vec<Rc<Message>>> = self
            .groups
            .values()
            .filter(|g| !g.is_empty() && g.iter().any(|m| set.contains(&thread_slot(m))))
            .cloned()
            .collect();
        if touched.is_empty() {
            return;
        }
        let updates: Vec<(usize, bool, bool, bool, bool)> = {
            let index: HashMap<Slot, &Rc<Message>> =
                self.all.iter().map(|m| (thread_slot(m), m)).collect();
            let at: HashMap<Slot, usize> = self
                .shown
                .iter()
                .enumerate()
                .map(|(i, m)| (thread_slot(m), i))
                .collect();
            let now = |m: &Rc<Message>| -> Rc<Message> {
                index
                    .get(&thread_slot(m))
                    .map(|a| Rc::clone(a))
                    .unwrap_or_else(|| m.clone())
            };
            touched
                .iter()
                .filter_map(|own| {
                    let idx = *at.get(&thread_slot(&own[0]))?;
                    // A row that stands for one message shows its own state.
                    let key = self.shared.model.row(idx)?.meta.key.clone();
                    key.as_ref()?;
                    let unread = own.iter().any(|m| now(m).unread);
                    let starred = own.iter().any(|m| now(m).starred);
                    let (answered, forwarded) = own
                        .last()
                        .map(|m| {
                            let m = now(m);
                            (m.answered, m.forwarded)
                        })
                        .unwrap_or_default();
                    Some((idx, unread, starred, answered, forwarded))
                })
                .collect()
        };
        for (idx, unread, starred, answered, forwarded) in updates {
            self.shared.model.update_row(idx, |d| {
                d.meta.unread = unread;
                d.meta.starred = starred;
                d.meta.answered = answered;
                d.meta.forwarded = forwarded;
            });
        }
    }
}
