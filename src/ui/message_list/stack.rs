//! The list as Holo Mode stacks it: the open conversation, those
//! after it going back into the depth, and a few it has already passed.

use std::hash::{Hash, Hasher};
use std::rc::Rc;

use gtk::prelude::*;

use super::MessageList;
use crate::models::Message;
use crate::ui::holo::Marks;
use crate::ui::message_row::RowShared;

/// A conversation of the stack and what its row says about it.
pub(crate) struct Stacked {
    /// How far past the open one it is in the list, in conversations.
    pub(crate) place: i32,
    pub(crate) message: Rc<Message>,
    /// The conversation's newest message, where the row speaks for that.
    pub(crate) from: Option<(String, String)>,
    pub(crate) preview: Option<String>,
    pub(crate) date: Option<String>,
    pub(crate) short: String,
    pub(crate) marks: Marks,
}

/// Where the rows are in the window, for as long as the list lives.
#[derive(Clone)]
pub(crate) struct RowProbe {
    shared: Rc<RowShared>,
    scroller: Option<gtk::ScrolledWindow>,
}

impl RowProbe {
    /// The rows on screen and the part of each that shows, across `within`.
    pub(crate) fn rows(&self, within: &gtk::Widget) -> Vec<((u32, u32), gtk::graphene::Rect)> {
        let Some(view) = self.scroller.as_ref().filter(|s| s.is_mapped()) else {
            return Vec::new();
        };
        let Some(view) = view.compute_bounds(within) else {
            return Vec::new();
        };
        self.shared
            .bound_rows()
            .iter()
            .filter_map(|row| {
                let data = row.data()?;
                // A row the list keeps ready off screen has a stale place.
                let widget = row.widget().filter(|w| w.is_mapped())?;
                let shows = widget.compute_bounds(within)?.intersection(&view)?;
                Some(((data.msg.account_id, data.msg.id), shows))
            })
            .collect()
    }
}

impl MessageList {
    pub(crate) fn row_probe(&self) -> RowProbe {
        RowProbe {
            shared: self.shared.clone(),
            scroller: self.scroller.clone(),
        }
    }

    /// Whether the rows are those of the folder on show, with no rebuild
    /// still to come.
    pub(crate) fn settled(&self) -> bool {
        self.rebuild_queued.is_none()
    }

    /// Whether rows are still to come: a view that is being opened, or one
    /// whose mail is on its way.
    pub(crate) fn awaits_rows(&self) -> bool {
        !self.settled() || !self.loaded || (self.shown.is_empty() && !self.index_complete)
    }

    /// Whether the list has a message to open.
    pub(crate) fn has_rows(&self) -> bool {
        (0..self.shown.len()).any(|p| !self.is_stub_at(p))
    }

    /// What opening the row of `m` hands the reader: its conversation, and
    /// whether that is only a part picked out of one.
    pub(crate) fn conversation_at(&self, m: &Message) -> (Vec<Message>, bool) {
        self.reader_conversation_for(m)
    }

    /// The open conversation and those around it: up to `before` nearer the
    /// top of the list and `after` further down. Nothing with none open.
    pub(crate) fn stack(&self, before: i32, after: i32) -> Vec<Stacked> {
        let Some(open) = self.selected_positions().first().copied().filter(|p| !self.is_stub_at(*p)) else {
            return Vec::new();
        };
        let mut found = vec![(0, open)];
        for (step, most) in [(-1, before), (1, after)] {
            let mut at = open;
            for place in 1..=most {
                let next = self.conversation_step(Some(at), step);
                // Past the end it stays, or turns back to the last one.
                if (next as i64 - at as i64) * i64::from(step) <= 0 {
                    break;
                }
                at = next;
                found.push((place * step, at));
            }
        }
        found.into_iter().filter_map(|(place, at)| self.stacked_at(place, at)).collect()
    }

    /// The conversation whose row is at `at`.
    pub(crate) fn stacked_at(&self, place: i32, at: usize) -> Option<Stacked> {
        let message = self.shown.get(at)?.clone();
        let row = self.shared.model.row(at);
        let meta = row.as_ref().map(|r| &r.meta);
        let mut words = std::hash::DefaultHasher::new();
        (&message.subject, &message.preview, message.body.is_empty()).hash(&mut words);
        meta.map(|m| (&m.from, &m.preview, &m.latest)).hash(&mut words);
        let marks = Marks {
            unread: message.unread || meta.is_some_and(|m| m.unread),
            starred: message.starred || meta.is_some_and(|m| m.starred),
            files: message.has_attachment,
            count: meta.map_or(0, |m| m.count),
            words: words.finish(),
        };
        let (sent, date) = meta.and_then(|m| m.latest_at.as_ref()).map_or((message.timestamp, &message.date), |(t, d)| (*t, d));
        let short = crate::models::date_short(sent, date);
        Some(Stacked {
            place,
            message,
            marks,
            from: meta.and_then(|m| m.from.clone()),
            preview: meta.and_then(|m| m.preview.clone()),
            date: meta.and_then(|m| m.latest.clone()),
            short,
        })
    }

    /// The rows that begin a conversation, down the list.
    pub(crate) fn heads(&self) -> Vec<u32> {
        self.shared.model.places(|r| !r.meta.is_child && r.meta.folded.is_none())
    }

    /// Which of `heads` the open conversation is.
    pub(crate) fn open_head(&self, heads: &[u32]) -> Option<usize> {
        let open = *self.selected_positions().first()? as u32;
        heads.partition_point(|h| *h <= open).checked_sub(1)
    }

    pub(crate) fn key_at(&self, at: usize) -> Option<(u32, u32)> {
        self.shown.get(at).map(|m| (m.account_id, m.id))
    }
}
