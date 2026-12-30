//! Folding the list's sections, dates (#659) and people (#900): which ones
//! the view keeps folded, folding and opening them, and keeping the rows that
//! stand in for folded sections out of the selection.

use super::rows::Group;
use super::sort::SortOrder;
use super::types::{MessageListInput, MessageListOutput};
use super::MessageList;
use crate::models::Message;
use crate::ui::message_row::{fold_stub, is_fold_stub, DaySection, RowData, RowMeta, Section};
use gtk::glib;
use gtk::prelude::SelectionModelExt;
use relm4::prelude::*;
use std::collections::BTreeSet;
use std::rc::Rc;

/// The sections a view keeps folded: some of the dates, and some of the
/// people.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ListFolds {
    days: Vec<DaySection>,
    people: PeopleFolds,
}

/// Which people's groups are folded: none but `except`, or all but `except`,
/// so mail from somebody new comes in folded after Fold All.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PeopleFolds {
    all: bool,
    except: BTreeSet<String>,
}

impl ListFolds {
    /// The dates named by `keys`, as the settings keep them, and `people`.
    pub(crate) fn new(keys: &[String], people: PeopleFolds) -> Self {
        ListFolds {
            days: keys
                .iter()
                .filter_map(|k| DaySection::from_key(k))
                .collect(),
            people,
        }
    }

    /// The folded dates as the settings keep them, and the people.
    pub(crate) fn into_parts(self) -> (Vec<String>, PeopleFolds) {
        let days = self.days.iter().map(|s| s.key().to_string()).collect();
        (days, self.people)
    }

    pub(super) fn folded(&self, section: &Section) -> bool {
        match section {
            Section::None => false,
            Section::Day(day) => self.days.contains(day),
            Section::People(p) => self.people.all != self.people.except.contains(&p.key),
        }
    }

    /// Record `section` as folded or open, and say whether that changed.
    fn set(&mut self, section: &Section, fold: bool) -> bool {
        if section.is_none() || self.folded(section) == fold {
            return false;
        }
        match section {
            Section::None => {}
            Section::Day(day) if fold => self.days.push(*day),
            Section::Day(day) => self.days.retain(|s| s != day),
            Section::People(p) => {
                if !self.people.except.remove(&p.key) {
                    self.people.except.insert(p.key.clone());
                }
            }
        }
        true
    }

    /// Fold or open every section of the kind `section` is.
    fn set_all(&mut self, section: &Section, fold: bool) {
        match section {
            Section::None => {}
            Section::Day(_) if fold => self.days = DaySection::ALL.to_vec(),
            Section::Day(_) => self.days.clear(),
            Section::People(_) => {
                self.people = PeopleFolds {
                    all: fold,
                    except: BTreeSet::new(),
                }
            }
        }
    }
}

impl MessageList {
    /// A conversation in a folded section (#659): no row of its own,
    /// only a count on the row standing in for the section, made by the
    /// first. The conversation maps still learn it, so the reader and a
    /// later opening of the section find it as before.
    pub(super) fn fold_group(
        &mut self,
        (key, mut msgs): Group,
        section: Section,
        passes: &impl Fn(&Message) -> bool,
        shown: &mut Vec<Rc<Message>>,
        rows: &mut Vec<Rc<RowData>>,
    ) {
        msgs.sort_by(|a, b| a.timestamp.cmp(&b.timestamp).then(a.uid.cmp(&b.uid)));
        let unread = msgs.iter().any(|m| m.unread);
        let (_, members) = self.describe_group(&key, &msgs, passes, false);
        drop(members);
        if self.threading {
            self.groups.insert(key, msgs.clone());
        }
        let stub = rows
            .last_mut()
            .filter(|r| r.section == section && r.meta.folded.is_some())
            .and_then(Rc::get_mut);
        match stub {
            Some(stub) => {
                let (count, unread_count) = stub.meta.folded.unwrap_or_default();
                stub.meta.folded = Some((count + 1, unread_count + usize::from(unread)));
            }
            None => {
                let m = Rc::new(fold_stub(&msgs[0], &section));
                shown.push(m.clone());
                rows.push(Rc::new(RowData {
                    msg: m,
                    meta: RowMeta {
                        folded: Some((1, usize::from(unread))),
                        revealed: true,
                        ..Default::default()
                    },
                    section,
                }));
            }
        }
    }

    /// Whether the row at `pos` is a folded section's heading.
    pub(super) fn is_stub_at(&self, pos: usize) -> bool {
        self.shown.get(pos).is_some_and(|m| is_fold_stub(m))
    }

    /// The first row at or past `pos` in the direction of `step`, a folded
    /// heading stepped over; `None` past the end.
    pub(super) fn mail_row_from(&self, pos: usize, step: i32) -> Option<usize> {
        let mut p = pos;
        while self.is_stub_at(p) {
            p = p.checked_add_signed(step.signum() as isize)?;
        }
        (p < self.shown.len()).then_some(p)
    }

    /// The view on show changed: the sections it keeps folded.
    pub(super) fn on_set_folds(&mut self, folds: ListFolds) {
        if folds != self.folds {
            self.folds = folds;
            self.queue_rebuild(true);
        }
    }

    /// Fold `section`, or open it, and tell the app so the view keeps it.
    /// The keyboard goes to the section's heading when it folds, and to its
    /// first row when it opens.
    pub(super) fn on_fold_section(
        &mut self,
        section: Section,
        fold: bool,
        sender: &ComponentSender<Self>,
    ) {
        if self.set_folded(&section, fold, sender) {
            self.rebuild();
            self.focus_section(&section);
        }
    }

    /// Fold every section, or open them all, from `section`'s heading.
    pub(super) fn on_fold_all(
        &mut self,
        section: Section,
        fold: bool,
        sender: &ComponentSender<Self>,
    ) {
        self.folds.set_all(&section, fold);
        let _ = sender.output(MessageListOutput::Folded(self.folds.clone()));
        self.rebuild();
        self.focus_section(&section);
    }

    /// Put the keyboard on `section`'s first row, growing the window to it.
    fn focus_section(&mut self, section: &Section) {
        if let Some(at) = self.tail.iter().position(|r| r.section == *section) {
            if self.section_start(section).is_none() {
                self.grow_window(at + 1);
            }
        }
        if let Some(at) = self.section_start(section) {
            self.focus_row(at);
        }
    }

    fn section_start(&self, section: &Section) -> Option<usize> {
        self.shared
            .model
            .find(|r| r.section == *section)
            .first()
            .map(|(at, _)| *at)
    }

    /// Select every conversation under `section` (#900), opening it first:
    /// checked, as Select All checks them, so nothing opens in the reader.
    pub(super) fn on_select_section(&mut self, section: Section, sender: &ComponentSender<Self>) {
        if self.set_folded(&section, false, sender) {
            self.rebuild();
        }
        self.show_whole_list();
        let picked = gtk::Bitset::new_empty();
        for (at, _) in self
            .shared
            .model
            .find(|r| r.section == section && !r.meta.is_child && r.meta.folded.is_none())
        {
            picked.add(at as u32);
        }
        if picked.is_empty() {
            return;
        }
        let first = picked.minimum();
        self.checking = true;
        self.selected_id = None;
        let all = gtk::Bitset::new_range(0, self.shown.len() as u32);
        self.shared.selection.set_selection(&picked, &all);
        self.focus_row(first as usize);
        sender.input(MessageListInput::SelectionChanged);
    }

    /// Record `section` as folded or open, and say whether that changed.
    fn set_folded(&mut self, section: &Section, fold: bool, sender: &ComponentSender<Self>) -> bool {
        let changed = self.folds.set(section, fold);
        if changed {
            let _ = sender.output(MessageListOutput::Folded(self.folds.clone()));
        }
        changed
    }

    /// Mail was read or unread without a rebuild: the folded headings' dots
    /// are brought up to date in place, once for all the changes at hand. A
    /// rebuild would move the rows on screen in a sort by unread.
    pub(super) fn queue_unread_recount(&mut self) {
        let folded = self.shown.iter().any(|m| is_fold_stub(m))
            || self.tail.iter().any(|r| r.meta.folded.is_some());
        if self.recount_queued || !folded {
            return;
        }
        self.recount_queued = true;
        let input = self.input.clone();
        glib::idle_add_local_once(move || {
            let _ = input.send(MessageListInput::RecountUnread);
        });
    }

    pub(super) fn on_recount_unread(&mut self) {
        self.recount_queued = false;
        // The rebuild coming counts them itself.
        if self.rebuild_queued.is_some() || (self.threading && self.threads_pending()) {
            return;
        }
        let mut matches = self.source_matches();
        self.sort_matches(&mut matches);
        let unread: Vec<Section> = self
            .arrange(matches, false)
            .into_iter()
            .filter(|((_, msgs), _)| msgs.iter().any(|m| m.unread))
            .map(|(_, section)| section)
            .collect();
        let recount = |d: &mut RowData| {
            if let Some((count, now)) = d.meta.folded.as_mut() {
                *now = unread.iter().filter(|s| **s == d.section).count().min(*count);
            }
        };
        for i in 0..self.shown.len() {
            if self.is_stub_at(i) {
                self.shared.model.update_row(i, recount);
            }
        }
        for row in self.tail.iter_mut().filter(|r| r.meta.folded.is_some()) {
            let mut data = RowData::clone(row);
            recount(&mut data);
            *row = Rc::new(data);
        }
    }

    /// Mail left the list without a rebuild: a folded heading counts what it
    /// hides, and goes with the last of it, so it needs one.
    pub(super) fn recount_stubs(&mut self) {
        if self.shown.iter().any(|m| is_fold_stub(m)) {
            self.queue_rebuild(true);
        }
    }

    /// The folded section `key`'s message is hidden in, if it is: the one
    /// its conversation's row would go under, by the message that places
    /// the row in a date sort.
    fn folded_section_of(&self, key: (u32, u32)) -> Option<Section> {
        if !self.headed || self.folds == ListFolds::default() {
            return None;
        }
        let m = self
            .active_source()
            .iter()
            .find(|m| (m.account_id, m.id) == key)?
            .clone();
        let members = self.msg_thread.get(&key).and_then(|k| self.groups.get(k));
        if self.grouping.by_people() {
            let alone = [m];
            let section = self.people_section(members.map_or(&alone[..], |ms| ms));
            return Some(section).filter(|s| self.folds.folded(s));
        }
        let ts = match members {
            Some(ms) if self.sort == SortOrder::DateOldest => {
                ms.iter().map(|m| m.timestamp).min()
            }
            Some(ms) => Some(self.activity_of(ms)),
            None => None,
        }
        .unwrap_or(m.timestamp);
        let starts = crate::datefmt::day_starts(crate::datefmt::now());
        let section = Section::Day(DaySection::of(ts, &starts));
        Some(section).filter(|s| self.folds.folded(s))
    }

    /// Open whichever folded sections hide the messages `keys`, which are
    /// being opened from elsewhere, such as a notification. True when any
    /// was, and the rows are rebuilt.
    pub(super) fn unfold_for(&mut self, keys: &[(u32, u32)], sender: &ComponentSender<Self>) -> bool {
        let sections: Vec<Section> = keys
            .iter()
            .filter_map(|k| self.folded_section_of(*k))
            .collect();
        let mut changed = false;
        for section in sections {
            changed |= self.set_folded(&section, false, sender);
        }
        if changed {
            self.rebuild();
        }
        changed
    }

    /// A folded heading in the selection is taken out of it: the arrow keys
    /// select as they move, and a heading is no message. The selection left
    /// is what it was before, so the reader stays on the message it shows.
    /// True when the selection was put right, which GTK reports again.
    pub(super) fn drop_stubs_from_selection(&mut self, positions: &[usize]) -> bool {
        // GTK clears the selection when an arrow key reaches a row it may
        // not select: the message open stays selected.
        if positions.is_empty()
            && !self.selected_ids.is_empty()
            && self.cursor_position().is_some_and(|p| self.is_stub_at(p))
        {
            self.select_current();
            return true;
        }
        if !positions.iter().any(|&p| self.is_stub_at(p)) {
            return false;
        }
        let rest: Vec<usize> = positions
            .iter()
            .copied()
            .filter(|&p| !self.is_stub_at(p))
            .collect();
        if rest.is_empty() {
            let keep: Vec<usize> = self
                .selected_ids
                .iter()
                .filter_map(|k| self.shown.iter().position(|m| (m.account_id, m.id) == *k))
                .collect();
            self.select_positions(&keep);
        } else {
            self.select_positions(&rest);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::ui::message_row::PeopleHeading;

    #[test]
    fn folded_dates_are_kept_by_key_and_unknown_keys_dropped() {
        let keys: Vec<String> = DaySection::ALL
            .iter()
            .map(|s| s.key().to_string())
            .collect();
        let folds = ListFolds::new(&keys, PeopleFolds::default());
        assert_eq!(folds.days, DaySection::ALL);
        assert_eq!(folds.into_parts().0, keys);
        let some = ["older".into(), "someday".into(), String::new()];
        assert_eq!(
            ListFolds::new(&some, PeopleFolds::default()).days,
            [DaySection::Older]
        );
    }

    #[test]
    fn fold_all_folds_people_not_met_yet() {
        let person = |key: &str| {
            Section::People(std::sync::Arc::new(PeopleHeading {
                key: key.into(),
                label: String::new(),
                tip: String::new(),
            }))
        };
        let (ann, bob) = (person("ann@x"), person("bob@x"));
        let mut folds = ListFolds::default();
        assert!(folds.set(&ann, true));
        assert!(!folds.set(&ann, true));
        assert!(folds.folded(&ann) && !folds.folded(&bob));
        folds.set_all(&ann, true);
        assert!(folds.folded(&bob));
        assert!(folds.set(&bob, false));
        assert!(folds.folded(&ann) && !folds.folded(&bob));
        // Dates are another matter.
        assert!(!folds.folded(&Section::Day(DaySection::Today)));
        folds.set_all(&ann, false);
        assert_eq!(folds, ListFolds::default());
    }
}
