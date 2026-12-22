//! An account set up in two places in the list (#845): the one whose
//! calendars are left out says where they show from, and its switch brings
//! them back beside the others.

use std::collections::HashSet;

use super::{detail, Accounts, Row};
use crate::calendar::prefs::CalendarPrefs;
use crate::calendar::twins::{self, Answer, Twins};
use crate::i18n::i18n_f;
use crate::ui::calendar_twins::place_name;

impl Accounts {
    fn twins_of(&self, account: &str) -> Option<Twins> {
        self.0.twins.borrow().iter().find(|t| t.has(account)).cloned()
    }

    /// The calendars and task lists left out for a copy elsewhere, (UID,
    /// whether a task list).
    pub(super) fn dropped(&self) -> HashSet<(String, bool)> {
        twins::dropped(&self.0.twins.borrow(), &CalendarPrefs::load().duplicates)
    }

    /// The place the copies of `account`'s calendars show from instead,
    /// when another was chosen.
    pub(super) fn shown_from(&self, account: &str) -> Option<String> {
        let t = self.twins_of(account)?;
        let choices = CalendarPrefs::load().duplicates;
        let Answer::Only(keep) = t.answer(&choices) else {
            return None;
        };
        let (_, place) = t.accounts.iter().find(|(a, _)| a == keep && a != account)?;
        Some(place_name(*place))
    }

    /// Row `r`'s line under its name, and whether it says what went wrong.
    pub(super) fn line(&self, r: &Row, dropped: &HashSet<(String, bool)>) -> (String, bool) {
        let (text, problem) = detail(r, dropped);
        if problem || !all_dropped(r, dropped) {
            return (text, problem);
        }
        match self.shown_from(r.uid()) {
            Some(place) => (i18n_f("Shown from {place}", &[("place", &place)]), false),
            None => (text, problem),
        }
    }

    /// Show the one calendar or task list `uid` of `account` beside its
    /// copy: the others left out with it are listed again too, hidden.
    /// Answers whether it was left out.
    pub(super) fn bring_back(&self, account: &str, uid: &str, tasks: bool) -> bool {
        let Some(t) = self.twins_of(account) else {
            return false;
        };
        let mut p = CalendarPrefs::load();
        let mut dropped = twins::dropped(std::slice::from_ref(&t), &p.duplicates);
        if !dropped.remove(&(uid.to_string(), tasks)) {
            return false;
        }
        p.choose(&t, None);
        for (list, of) in [(&mut p.hidden, false), (&mut p.hidden_tasks, true)] {
            if of == tasks {
                list.retain(|h| h != uid);
            }
            list.extend(dropped.iter().filter(|(_, k)| *k == of).map(|(u, _)| u.clone()));
            list.sort();
            list.dedup();
        }
        p.save();
        (self.0.calls.changed)();
        true
    }

    /// Row `r`'s switch went on: its calendars show, whether or not they do
    /// from elsewhere. Answers whether they were left out.
    pub(super) fn show_copies(&self, r: &Row) -> bool {
        let Some(t) = self.twins_of(r.uid()) else {
            return false;
        };
        if self.shown_from(r.uid()).is_none() {
            return false;
        }
        CalendarPrefs::update(|p| p.choose(&t, None));
        true
    }

    /// Row `r`'s switch went off: what shows from the one other place it is
    /// set up in too is left out here, and need not be hidden. Answers
    /// whether that is new.
    pub(super) fn leave_copies(&self, r: &Row) -> bool {
        let Some(t) = self.twins_of(r.uid()) else {
            return false;
        };
        let [(a, _), (b, _)] = t.accounts.as_slice() else {
            return false;
        };
        let other = if a == r.uid() { b } else { a };
        let choices = CalendarPrefs::load().duplicates;
        if matches!(t.answer(&choices), Answer::Only(_)) {
            return false;
        }
        CalendarPrefs::update(|p| p.choose(&t, Some(other)));
        true
    }
}

/// Whether nothing of `r` is shown, all of it left out for copies.
pub(super) fn all_dropped(r: &Row, dropped: &HashSet<(String, bool)>) -> bool {
    let mut any = false;
    let mut listed = r
        .calendars()
        .iter()
        .map(|(u, _)| (u.clone(), false))
        .chain(r.task_lists().iter().map(|(u, _)| (u.clone(), true)));
    listed.all(|c| {
        any = true;
        dropped.contains(&c)
    }) && any
}
