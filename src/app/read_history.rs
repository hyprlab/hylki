//! The messages read this session, for going back to one (#824): Alt+Left
//! and Alt+Right step through them as a browser does, Ctrl+Tab flips to the
//! one read before and back, and the Recently Read menu lists them.
//!
//! A visit is the row that was open and the list it was open in, so going
//! back puts both on screen again. This file is the bookkeeping alone; the
//! app's side (what is on screen now, opening a place) is in `go`.

use std::time::{Duration, Instant};

use crate::models::Message;

use super::types::UnifiedView;

mod go;
mod menu;

pub(super) use menu::history_button;


/// How many messages going back can reach.
const BACK_MAX: usize = 50;

/// How many the Recently Read menu lists.
const RECENT_MAX: usize = 12;

/// How long a step's selection may take to arrive: the list waits as long
/// for a row it does not hold yet (`late_select`).
const ARRIVAL: Duration = Duration::from_secs(30);

/// The list a message was read in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Place {
    Folder {
        account_id: u32,
        folder_id: u32,
    },
    /// A unified view; `account` and `own_row` are an account's Starred
    /// (#482).
    Unified {
        view: UnifiedView,
        account: Option<u32>,
        own_row: bool,
    },
    Tag {
        account: Option<u32>,
        keyword: Option<String>,
    },
    Smart(String),
}

/// One message read, and where.
#[derive(Clone, Debug)]
pub(super) struct Visit {
    pub(super) place: Place,
    pub(super) account_id: u32,
    /// The row's id in its account.
    pub(super) id: u32,
    pub(super) folder_id: u32,
    /// The Message-ID header, to find the message again once it moved.
    pub(super) message_id: String,
    pub(super) subject: String,
    pub(super) sender: String,
}

impl Visit {
    pub(super) fn new(place: Place, m: &Message) -> Visit {
        let sender = if m.from_name.trim().is_empty() {
            m.from_addr.clone()
        } else {
            m.from_name.clone()
        };
        Visit {
            place,
            account_id: m.account_id,
            id: m.id,
            folder_id: m.folder_id,
            message_id: m.message_id.clone(),
            subject: m.subject.clone(),
            sender,
        }
    }

    /// The row this visit opened.
    pub(super) fn key(&self) -> (u32, u32) {
        (self.account_id, self.id)
    }
}

/// Which way a step goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HistoryStep {
    Back,
    Forward,
    /// Ctrl+Tab: to the message read before, so a second press comes back.
    Flip,
    /// Alt+Left or the mouse's back button: the phone layout's way back to
    /// the list while it shows a message, a step back otherwise.
    BackKey,
    /// The Recently Read menu.
    Menu,
    /// The same, from the message list's own button.
    ListMenu,
    /// The Nth entry of the Recently Read menu, as `recent()` listed it.
    To(usize),
}

/// The session's reading history.
#[derive(Default)]
pub(super) struct ReadHistory {
    back: Vec<Visit>,
    forward: Vec<Visit>,
    current: Option<Visit>,
    /// Every message read, the latest first, each once.
    recent: Vec<Visit>,
    /// A step was taken: the selection it asked for is on its way, and
    /// takes the current visit's place rather than being one more.
    arriving: Option<Instant>,
    /// The list's search is open: a message read there is gone back to in
    /// its own folder, since a search is not opened again.
    pub(super) searching: bool,
    /// No message is open: the last one read is one to go back to as well.
    pub(super) closed: bool,
}

impl ReadHistory {
    /// A message was opened.
    pub(super) fn record(&mut self, visit: Visit) {
        self.remember(&visit);
        if self
            .arriving
            .take()
            .is_some_and(|at| at.elapsed() < ARRIVAL)
        {
            self.current = Some(visit);
            return;
        }
        match self.current.take() {
            // The same row again (a re-selection, a refresh): no step.
            Some(now) if now.key() == visit.key() => {}
            Some(now) => {
                self.back.retain(|v| v.key() != visit.key());
                self.back.push(now);
                if self.back.len() > BACK_MAX {
                    self.back.remove(0);
                }
                self.forward.clear();
            }
            None => {}
        }
        self.current = Some(visit);
    }

    fn remember(&mut self, visit: &Visit) {
        self.recent.retain(|v| v.key() != visit.key());
        self.recent.insert(0, visit.clone());
        self.recent.truncate(RECENT_MAX + 1);
    }

    pub(super) fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub(super) fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    /// The visit a step goes to, the stacks moved for it, or None when
    /// there is none that way. Back and Forward stay a browser's; Flip and
    /// a pick from the menu are a new visit, which clears Forward.
    pub(super) fn step(&mut self, step: HistoryStep) -> Option<Visit> {
        let target = match step {
            HistoryStep::Back | HistoryStep::BackKey => {
                let target = self.back.pop()?;
                if let Some(now) = self.current.take() {
                    self.forward.push(now);
                }
                target
            }
            HistoryStep::Forward => {
                let target = self.forward.pop()?;
                if let Some(now) = self.current.take() {
                    self.back.push(now);
                }
                target
            }
            HistoryStep::Flip => {
                let target = self.back.pop()?;
                self.leave_current();
                target
            }
            HistoryStep::To(n) => {
                let target = self.recent().get(n).cloned()?;
                // The target can be the current visit, closed since.
                self.leave_current();
                self.back.retain(|v| v.key() != target.key());
                target
            }
            HistoryStep::Menu | HistoryStep::ListMenu => return None,
        };
        self.current = Some(target.clone());
        self.arriving = Some(Instant::now());
        Some(target)
    }

    /// The current visit goes on the back stack, for a new one.
    fn leave_current(&mut self) {
        if let Some(now) = self.current.take() {
            self.back.retain(|v| v.key() != now.key());
            self.back.push(now);
        }
        self.forward.clear();
    }

    /// A step's message could not be found: forget it, wherever it is.
    pub(super) fn forget(&mut self, key: (u32, u32)) {
        self.arriving = None;
        self.back.retain(|v| v.key() != key);
        self.forward.retain(|v| v.key() != key);
        self.recent.retain(|v| v.key() != key);
        if self.current.as_ref().is_some_and(|v| v.key() == key) {
            self.current = None;
        }
    }

    /// The Recently Read menu's entries, the latest first, without the one
    /// open now.
    pub(super) fn recent(&self) -> Vec<Visit> {
        self.not_open().take(RECENT_MAX).cloned().collect()
    }

    pub(super) fn has_recent(&self) -> bool {
        self.not_open().next().is_some()
    }

    fn not_open(&self) -> impl Iterator<Item = &Visit> {
        let now = self.current.as_ref().filter(|_| !self.closed);
        let now = now.map(Visit::key);
        self.recent.iter().filter(move |v| Some(v.key()) != now)
    }

    /// An account went away. The accounts reconnect under new numbers,
    /// so no visit names the message it did: all of them go.
    pub(super) fn clear(&mut self) {
        *self = ReadHistory {
            searching: self.searching,
            closed: self.closed,
            ..Default::default()
        };
    }

    /// Every visit, mapped by `f` (a message that moved is found where it
    /// went); the ones it returns None for are gone and dropped.
    pub(super) fn refresh(&mut self, f: impl Fn(&Visit) -> Option<Visit>) {
        let map = |list: &mut Vec<Visit>| {
            *list = list.iter().filter_map(&f).collect();
        };
        map(&mut self.back);
        map(&mut self.forward);
        map(&mut self.recent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::FolderKind;

    fn visit(id: u32) -> Visit {
        Visit {
            place: Place::Folder {
                account_id: 1,
                folder_id: 10,
            },
            account_id: 1,
            id,
            folder_id: 10,
            message_id: format!("<{id}@x>"),
            subject: format!("s{id}"),
            sender: "a".into(),
        }
    }

    fn ids(v: &[Visit]) -> Vec<u32> {
        v.iter().map(|v| v.id).collect()
    }

    /// The selection a step asks for arrives as the next record.
    fn go(h: &mut ReadHistory, step: HistoryStep) -> Option<u32> {
        let target = h.step(step)?;
        h.record(target.clone());
        Some(target.id)
    }

    #[test]
    fn back_and_forward_walk_the_messages_read() {
        let mut h = ReadHistory::default();
        for id in [1, 2, 3] {
            h.record(visit(id));
        }
        assert_eq!(go(&mut h, HistoryStep::Back), Some(2));
        assert_eq!(go(&mut h, HistoryStep::Back), Some(1));
        assert_eq!(go(&mut h, HistoryStep::Back), None);
        assert_eq!(go(&mut h, HistoryStep::Forward), Some(2));
        assert_eq!(go(&mut h, HistoryStep::Forward), Some(3));
        assert_eq!(go(&mut h, HistoryStep::Forward), None);
        // Reading something else from the middle drops what was ahead.
        assert_eq!(go(&mut h, HistoryStep::Back), Some(2));
        h.record(visit(4));
        assert!(!h.can_go_forward());
        assert_eq!(go(&mut h, HistoryStep::Back), Some(2));
    }

    #[test]
    fn the_same_row_again_is_no_step() {
        let mut h = ReadHistory::default();
        h.record(visit(1));
        h.record(visit(1));
        assert!(!h.can_go_back());
        h.record(visit(2));
        h.record(visit(2));
        assert_eq!(ids(&h.back), vec![1]);
    }

    #[test]
    fn ctrl_tab_flips_between_the_last_two() {
        let mut h = ReadHistory::default();
        for id in [1, 2, 3] {
            h.record(visit(id));
        }
        // The notification's message (3) and the old one (2), and back.
        assert_eq!(go(&mut h, HistoryStep::Flip), Some(2));
        assert_eq!(go(&mut h, HistoryStep::Flip), Some(3));
        assert_eq!(go(&mut h, HistoryStep::Flip), Some(2));
        // Each message once on the way back, however often flipped.
        assert_eq!(ids(&h.back), vec![1, 3]);
    }

    #[test]
    fn the_menu_lists_the_latest_first_without_the_open_one() {
        let mut h = ReadHistory::default();
        for id in [1, 2, 3, 2] {
            h.record(visit(id));
        }
        assert_eq!(ids(&h.recent()), vec![3, 1]);
        // Picking one is a visit of its own.
        assert_eq!(go(&mut h, HistoryStep::To(1)), Some(1));
        assert_eq!(ids(&h.recent()), vec![2, 3]);
        assert!(!h.can_go_forward());
        assert_eq!(go(&mut h, HistoryStep::Back), Some(2));
        assert_eq!(go(&mut h, HistoryStep::To(9)), None);
    }

    #[test]
    fn the_menu_lists_the_last_message_once_it_is_closed() {
        let mut h = ReadHistory::default();
        assert!(!h.has_recent());
        h.record(visit(1));
        assert!(!h.has_recent());
        h.closed = true;
        assert!(h.has_recent());
        h.record(visit(2));
        assert_eq!(ids(&h.recent()), vec![2, 1]);
        // Reopening it leaves no step back to itself.
        assert_eq!(go(&mut h, HistoryStep::To(0)), Some(2));
        h.closed = false;
        assert_eq!(ids(&h.back), vec![1]);
        assert_eq!(ids(&h.recent()), vec![1]);
    }

    #[test]
    fn a_step_lands_without_becoming_a_step_of_its_own() {
        let mut h = ReadHistory::default();
        for id in [1, 2] {
            h.record(visit(id));
        }
        // The list may hand over the conversation's head, not the row
        // asked for: it takes the visit's place all the same.
        h.step(HistoryStep::Back);
        h.record(visit(7));
        assert_eq!(h.current.as_ref().map(|v| v.id), Some(7));
        assert_eq!(ids(&h.forward), vec![2]);
        assert!(!h.can_go_back());
    }

    #[test]
    fn a_message_gone_is_forgotten() {
        let mut h = ReadHistory::default();
        for id in [1, 2, 3] {
            h.record(visit(id));
        }
        h.forget((1, 2));
        assert_eq!(ids(&h.back), vec![1]);
        assert_eq!(ids(&h.recent()), vec![1]);
        // Moved: found again under its new folder and id.
        h.refresh(|v| {
            (v.id != 3).then(|| Visit {
                id: v.id + 100,
                ..v.clone()
            })
        });
        assert_eq!(ids(&h.back), vec![101]);
        h.searching = true;
        h.clear();
        assert!(!h.can_go_back());
        assert!(h.recent().is_empty());
        assert!(h.searching);
    }

    #[test]
    fn going_back_reaches_only_so_far() {
        let mut h = ReadHistory::default();
        for id in 0..(BACK_MAX as u32 + 10) {
            h.record(visit(id));
        }
        assert_eq!(h.back.len(), BACK_MAX);
        assert_eq!(h.back[0].id, 9);
        assert_eq!(h.recent().len(), RECENT_MAX);
        // A unified place compares as itself.
        let p = Place::Unified {
            view: UnifiedView::Kind(FolderKind::Inbox),
            account: None,
            own_row: false,
        };
        assert_eq!(p.clone(), p);
    }
}
