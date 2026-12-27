//! Deleting occurrences of a meeting the user was invited to (#815).
//!
//! Google lets a guest change nothing in a meeting but their own answer:
//! the date taken out of the series is dropped without an error, and the
//! occurrence comes back. So deleting one occurrence, or those from one
//! on, declines them with the organizer, as Google's own Delete does, and
//! Hylki stops showing them. Deleting the whole series works as it is.
//! A server that schedules meetings itself (iCloud, Microsoft 365) makes a
//! guest's deletion a decline on its own, and is left to.

use std::sync::Arc;

use relm4::prelude::*;

use super::data::Undo;
use super::organizer::is_guest;
use super::{CalendarOutput, CalendarPage};
use crate::calendar::answer::{self, Answer};
use crate::calendar::edit::{Change, Scope};
use crate::calendar::model::{Comp, Occ};
use crate::calendar::prefs::{CalendarPrefs, Dropped};
use crate::calendar::store::{self, Backend, CalInfo, CalKind};
use crate::calendar::time::Stamp;
use crate::i18n::{i18n, i18n_f};

/// Whether those from `rid` on are the whole of `master`'s series.
fn from_the_first(master: &Comp, rid: &Stamp) -> bool {
    master.anchor().is_none_or(|f| rid.wall() <= f.wall())
}

impl CalendarPage {
    /// Whether deleting `occ` over `scope` has to be a decline instead.
    pub(super) fn declines_instead(&self, occ: &Occ, master: Option<&Comp>, scope: Scope) -> bool {
        let Some(m) = master.filter(|m| m.repeats()) else {
            return false;
        };
        let Some(rid) = occ.rid.as_ref().or(occ.comp.rid.as_ref()) else {
            return false;
        };
        let whole = match scope {
            Scope::All => true,
            Scope::This => false,
            Scope::ThisAndFuture => from_the_first(m, rid),
        };
        let Some(cal) = self.cal(&occ.key.calendar) else {
            return false;
        };
        !whole
            && self.backend == Backend::Eds
            && cal.kind == CalKind::Remote
            && !crate::calendar::server_invites(&cal.uid)
            && is_guest(m, Some(cal), &self.ctx.borrow().me)
    }

    /// Whether an answer for `occ` over `scope` has to be given to each
    /// occurrence by itself. Google drops the earlier ones written out with
    /// the answer they had, and the new one would be theirs too.
    pub(super) fn answers_each(&self, occ: &Occ, scope: Scope) -> bool {
        let Some(rid) = occ.rid.as_ref().or(occ.comp.rid.as_ref()) else {
            return false;
        };
        scope == Scope::ThisAndFuture
            && self.backend == Backend::Eds
            && self.cal(&occ.key.calendar).is_some_and(CalInfo::on_google)
            && self
                .master(&occ.key)
                .is_some_and(|m| m.repeats() && !from_the_first(&m, rid))
    }

    /// Decline `occ` over `scope`, and hide what that covers.
    pub(super) fn decline_removed(&mut self, occ: &Occ, scope: Scope, sender: &ComponentSender<Self>) {
        let cal = occ.key.calendar.clone();
        let uid = occ.key.uid.clone();
        // The calendar's own address answers: the user's others may be the
        // ones that invited it.
        let me = match self.cal(&cal).and_then(|c| c.address.clone()) {
            Some(a) => vec![a.to_lowercase()],
            None => self.ctx.borrow().me.clone(),
        };
        let Some(l) = self.loaded.get_mut(&cal) else {
            return;
        };
        let Some(series) = l.book.series.get(&uid) else {
            return;
        };
        // One by one: Google drops a guest's occurrences written as the
        // series has them, so declining the series from one on declines
        // those before it too.
        let now = crate::datefmt::now();
        let occs = if scope == Scope::This {
            vec![occ.clone()]
        } else {
            answer::following(occ, &l.book, &me, "DECLINED", now, &mut l.zones).occs
        };
        let mut given = answer::each(&occs, series, &me, "DECLINED", now, &mut l.zones);
        let before = store::whole(&l.book, &uid);
        let mark = Dropped {
            calendar: cal.clone(),
            uid: uid.clone(),
            rid: occ.key.rid.clone(),
            following: scope == Scope::ThisAndFuture,
            from: occ.start,
        };
        self.set_dropped(|d| d.push(mark.clone()));
        let mut undo = vec![Change::Remove { uid }];
        undo.extend(before.into_iter().map(Change::Create));
        self.ctx.borrow_mut().selected = None;
        let changes = std::mem::take(&mut given.changes);
        self.write(&cal, changes, Some(Undo { calendar: cal.clone(), changes: undo, dropped: Some(mark) }), sender);
        let title = if occ.comp.summary.is_empty() { i18n("Untitled") } else { occ.comp.summary.clone() };
        self.done_toast(&i18n_f("Deleted “{title}”", &[("title", &title)]), sender);
        self.mail_answer(occ, given, "DECLINED", sender);
    }

    /// Change the occurrences deleted as a guest, here and on disk.
    pub(super) fn set_dropped(&mut self, f: impl Fn(&mut Vec<Dropped>)) {
        f(&mut self.prefs.dropped);
        CalendarPrefs::update(|p| f(&mut p.dropped));
    }

    /// Forget the occurrences deleted as a guest from meetings `uid` no
    /// longer has.
    pub(super) fn prune_dropped(&mut self, uid: &str) {
        let Some(l) = self.loaded.get(uid) else {
            return;
        };
        let gone = |d: &Dropped| d.calendar == uid && !l.book.series.contains_key(&d.uid);
        if self.prefs.dropped.iter().any(gone) {
            let kept: Vec<Dropped> = self.prefs.dropped.iter().filter(|d| !gone(d)).cloned().collect();
            self.set_dropped(|d| d.retain(|x| kept.contains(x)));
        }
    }

    /// Mail the organizer of `occ` the answer worked out in `given`.
    pub(super) fn mail_answer(&self, occ: &Occ, given: Answer, status: &str, sender: &ComponentSender<Self>) {
        let c: &Arc<Comp> = &occ.comp;
        let Some(org) = &c.organizer else {
            return;
        };
        let invite = crate::models::Invite {
            uid: c.uid.clone(),
            summary: c.summary.clone(),
            organizer: Some(org.clone()),
            ..Default::default()
        };
        let name = c
            .attendees
            .iter()
            .find(|a| a.email.eq_ignore_ascii_case(&given.address))
            .map(|a| a.name.clone())
            .unwrap_or_default();
        let ics = crate::mail::invite::reply_to(&invite, &given.reply, &name, &given.address);
        let _ = sender.output(CalendarOutput::Answer {
            ics,
            organizer: org.email.clone(),
            summary: c.summary.clone(),
            status: status.to_string(),
            from: given.address,
        });
    }
}
