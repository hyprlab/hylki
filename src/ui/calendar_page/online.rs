//! The online meetings of events (#898): made when an event is saved with
//! the editor's switch on, kept in step with the event's name and time, and
//! deleted once no event has them. The service is only asked about meetings
//! made here (`crate::services::online_meetings`), and only for a change
//! made here.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration as StdDuration;

use gtk::glib;
use relm4::prelude::*;

use super::{CalendarInput, CalendarOutput, CalendarPage, Cmd};
use crate::calendar::edit::{self, Change, Draft, Online, Scope};
use crate::calendar::model::{Book, Comp, Occ};
use crate::calendar::time::Zones;
use crate::config::{KeptMeeting, MeetingAccount};
use crate::i18n::{i18n, i18n_f};
use crate::services::online_meetings::{self as meetings, Fault, Made, Plan};

/// How long a meeting no event has any more is kept, for Undo to bring its
/// event back with a link that still works.
const KEEP_UNUSED: i64 = 30;

/// A save waiting for its meeting.
#[derive(Debug, Clone)]
pub(crate) enum Saving {
    New {
        draft: Draft,
        calendar: String,
    },
    Edit {
        occ: Occ,
        master: Option<Arc<Comp>>,
        draft: Draft,
        scope: Scope,
    },
    /// To another calendar, `to`.
    Move {
        occ: Occ,
        draft: Draft,
        to: String,
    },
}

impl Saving {
    fn draft_mut(&mut self) -> &mut Draft {
        match self {
            Saving::New { draft, .. } | Saving::Edit { draft, .. } | Saving::Move { draft, .. } => draft,
        }
    }

    /// What the service is told: one occurrence changed alone is an event
    /// with a time of its own.
    fn plan(&self) -> Plan {
        let mut draft = match self {
            Saving::New { draft, .. } | Saving::Edit { draft, .. } | Saving::Move { draft, .. } => draft.clone(),
        };
        if matches!(self, Saving::Edit { scope: Scope::This, .. }) {
            draft.repeat = None;
        }
        match Comp::read(&edit::create(&draft)) {
            Some(comp) => Plan::of(&comp, &mut Zones::default()),
            None => Plan {
                topic: draft.summary,
                time: None,
            },
        }
    }
}

/// What the background work on meetings answers with.
#[derive(Debug)]
pub(crate) enum Answer {
    /// The save that waited, the account, and what it made.
    Made(Box<Saving>, MeetingAccount, Result<Made, Fault>),
    /// A meeting was told of a change to its event.
    Told(KeptMeeting, Plan, Result<(), Fault>),
    Deleted(KeptMeeting, Result<(), Fault>),
}

/// The events of `book` that have `kept`: their masters and changed
/// occurrences.
fn users<'a>(book: &'a Book, kept: &KeptMeeting) -> Vec<&'a Arc<Comp>> {
    book.series
        .values()
        .flat_map(|s| s.master.iter().chain(s.changed.iter()))
        .filter(|c| meetings::has(c, kept))
        .collect()
}

/// The one event `kept` belongs to, of those that have it: a series counts
/// as one, by its master. `None` where two events share the meeting, or
/// several changed occurrences do, and no single name or time is right.
fn owner<'a>(users: &[&'a Arc<Comp>]) -> Option<&'a Arc<Comp>> {
    let first = users.first()?;
    if users.iter().any(|c| c.uid != first.uid) {
        return None;
    }
    match users.iter().find(|c| c.rid.is_none()) {
        Some(master) => Some(master),
        None if users.len() == 1 => Some(first),
        None => None,
    }
}

fn name_of(service: &str) -> &'static str {
    meetings::service(service).map_or("", |s| s.name())
}

/// Look for unused meetings once those marked now may go.
fn look_later(sender: &ComponentSender<CalendarPage>) {
    let s = sender.input_sender().clone();
    glib::timeout_add_local_once(StdDuration::from_secs(KEEP_UNUSED as u64 + 1), move || {
        let _ = s.send(CalendarInput::UnusedMeetings);
    });
}

impl CalendarPage {
    /// The editor's switch for `draft`: the service's name, and whether the
    /// event has a meeting made here. `None` leaves the switch out.
    pub(super) fn online_choice(&self, draft: &Draft, existing: Option<&Occ>) -> Option<(&'static str, bool)> {
        let guest = existing.is_some_and(|o| {
            super::organizer::is_guest(&o.comp, self.cal(&o.key.calendar), &self.ctx.borrow().me)
        });
        if guest {
            return None;
        }
        let file = crate::config::load_online_meetings();
        if let Some(kept) = meetings::of_draft(draft, &file.meetings) {
            return meetings::service(&kept.service).map(|s| (s.name(), true));
        }
        meetings::connected().map(|(s, _)| (s.name(), false))
    }

    /// A copy of an event gets a meeting of its own, or the first one's
    /// time would follow the copy.
    pub(super) fn own_meeting(draft: &mut Draft) {
        let file = crate::config::load_online_meetings();
        let Some(kept) = meetings::of_draft(draft, &file.meetings) else {
            return;
        };
        if meetings::connected().is_some() {
            meetings::take_out(draft, kept);
            draft.online = Online::Make;
        }
    }

    /// Whether the save waits: `saving` asks for a meeting, which is made
    /// first, so that the event and its invitations have the link. One it
    /// asks to be rid of is taken out of the text here.
    pub(super) fn meeting_first(&mut self, mut saving: Saving, sender: &ComponentSender<Self>) -> Option<Saving> {
        let draft = saving.draft_mut();
        match std::mem::take(&mut draft.online) {
            Online::Leave => return Some(saving),
            Online::Drop => {
                let file = crate::config::load_online_meetings();
                if let Some(kept) = meetings::of_draft(draft, &file.meetings) {
                    meetings::take_out(draft, kept);
                }
                return Some(saving);
            }
            Online::Make => {}
        }
        let Some((service, account)) = meetings::connected() else {
            return Some(saving);
        };
        let toast = adw::Toast::new(&i18n_f("Creating the {service} meeting…", &[("service", service.name())]));
        toast.set_timeout(0);
        self.parts.toasts.add_toast(toast.clone());
        if let Some(old) = self.making.replace(toast) {
            old.dismiss();
        }
        let s = sender.command_sender().clone();
        std::thread::spawn(move || {
            let r = service.create(&account, &saving.plan());
            let _ = s.send(Cmd::Meeting(Answer::Made(Box::new(saving), account, r)));
        });
        None
    }

    pub(super) fn on_meeting(&mut self, answer: Answer, sender: &ComponentSender<Self>) {
        match answer {
            Answer::Made(saving, account, r) => {
                if let Some(t) = self.making.take() {
                    t.dismiss();
                }
                match r {
                    Ok(made) => self.meeting_made(*saving, &account, &made, sender),
                    Err(e) => self.meeting_failed(*saving, &account, &e, sender),
                }
            }
            Answer::Told(kept, plan, Ok(())) => crate::config::update_online_meetings(|f| {
                if let Some(k) = f.meetings.iter_mut().find(|k| k.link == kept.link) {
                    plan.note_in(k);
                }
            }),
            Answer::Told(kept, plan, Err(e)) => self.meeting_notice(
                &kept,
                |service| {
                    i18n_f(
                        "Could not update the {service} meeting of “{title}”: {e}",
                        &[("service", service), ("title", &plan.topic), ("e", &e.to_string())],
                    )
                },
                sender,
            ),
            // Tried again when the calendars are next read.
            Answer::Deleted(kept, Err(Fault::Later(e))) => {
                tracing::warn!("could not delete meeting {} yet: {e}", kept.id);
            }
            Answer::Deleted(kept, r) => {
                crate::config::update_online_meetings(|f| f.meetings.retain(|k| k.link != kept.link));
                if let Err(e) = r {
                    self.meeting_notice(
                        &kept,
                        |service| {
                            i18n_f(
                                "Could not delete the {service} meeting of “{title}”: {e}",
                                &[("service", service), ("title", &kept.topic), ("e", &e.to_string())],
                            )
                        },
                        sender,
                    );
                }
            }
        }
    }

    fn meeting_notice(&self, kept: &KeptMeeting, text: impl Fn(&str) -> String, sender: &ComponentSender<Self>) {
        let name = name_of(&kept.service);
        let _ = sender.output(CalendarOutput::Notice {
            text: text(name),
            error: true,
        });
    }

    fn meeting_made(&mut self, mut saving: Saving, account: &MeetingAccount, made: &Made, sender: &ComponentSender<Self>) {
        let plan = saving.plan();
        let mut kept = meetings::put_in(saving.draft_mut(), name_of(&account.service), account, made);
        plan.note_in(&mut kept);
        // Unused until its event is seen: a calendar that refuses the event
        // leaves no meeting behind.
        kept.unused_since = Some(crate::datefmt::now());
        crate::config::update_online_meetings(|f| f.meetings.push(kept));
        look_later(sender);
        match saving {
            Saving::New { draft, calendar } => self.save_new(draft, &calendar, sender),
            Saving::Edit { occ, master, draft, scope } => self.apply_edit(&occ, master, &draft, scope, sender),
            Saving::Move { occ, draft, to } => {
                let from = occ.key.calendar.clone();
                self.move_calendar(&occ, &draft, &from, &to, sender);
            }
        }
    }

    /// No meeting: nothing was saved, and the editor opens again with
    /// everything typed in it.
    fn meeting_failed(&mut self, mut saving: Saving, account: &MeetingAccount, e: &Fault, sender: &ComponentSender<Self>) {
        let name = name_of(&account.service);
        let _ = sender.output(CalendarOutput::Notice {
            text: i18n_f(
                "The event was not saved. Could not create the {service} meeting: {e}",
                &[("service", name), ("e", &e.to_string())],
            ),
            error: true,
        });
        saving.draft_mut().online = Online::Make;
        match saving {
            Saving::New { draft, calendar } => self.open_editor(draft, &calendar, None, false, sender),
            Saving::Edit { occ, master, draft, .. } => {
                let calendar = occ.key.calendar.clone();
                self.open_editor(draft, &calendar, Some((occ, master)), false, sender);
            }
            Saving::Move { occ, draft, to } => {
                let master = self.master(&occ.key);
                self.open_editor(draft, &to, Some((occ, master)), false, sender);
            }
        }
    }

    fn meeting_in_use(&self, kept: &KeptMeeting) -> bool {
        self.loaded.values().any(|l| !users(&l.book, kept).is_empty())
    }

    /// The meetings of the events `changes` are about, in `calendar`, to
    /// hand to [`Self::meetings_left`] once the changes are made.
    pub(super) fn meetings_before(&self, calendar: &str, changes: &[Change]) -> Vec<KeptMeeting> {
        let Some(l) = self.loaded.get(calendar) else {
            return Vec::new();
        };
        let uids: HashSet<String> = changes
            .iter()
            .map(|c| match c {
                Change::Create(n) | Change::Replace(n) => n.text("UID"),
                Change::Remove { uid } | Change::RemoveOne { uid, .. } => uid.clone(),
            })
            .collect();
        let mut list = crate::config::load_online_meetings().meetings;
        list.retain(|k| users(&l.book, k).iter().any(|c| uids.contains(&c.uid)));
        list
    }

    /// Mark those of `had` that no event has now, to be deleted when Undo
    /// is past.
    pub(super) fn meetings_left(&self, had: Vec<KeptMeeting>, sender: &ComponentSender<Self>) {
        let gone: Vec<String> = had
            .into_iter()
            .filter(|k| !self.meeting_in_use(k))
            .map(|k| k.link)
            .collect();
        if gone.is_empty() {
            return;
        }
        let now = crate::datefmt::now();
        crate::config::update_online_meetings(|f| {
            for k in f.meetings.iter_mut().filter(|k| gone.contains(&k.link)) {
                k.unused_since = Some(now);
            }
        });
        look_later(sender);
    }

    /// Delete the meetings marked long enough ago, unless an event has them
    /// again. Only with every calendar read: the event may be in another.
    pub(super) fn delete_unused_meetings(&mut self, sender: &ComponentSender<Self>) {
        if self.calendars.is_empty() || self.calendars.iter().any(|c| !self.loaded.contains_key(&c.uid)) {
            return;
        }
        let now = crate::datefmt::now();
        let marked: Vec<KeptMeeting> = crate::config::load_online_meetings()
            .meetings
            .into_iter()
            .filter(|k| k.unused_since.is_some_and(|t| now - t >= KEEP_UNUSED))
            .collect();
        for kept in marked {
            if self.meeting_in_use(&kept) {
                crate::config::update_online_meetings(|f| {
                    for k in f.meetings.iter_mut().filter(|k| k.link == kept.link) {
                        k.unused_since = None;
                    }
                });
                continue;
            }
            // Undone now, the event would come back with a dead link.
            let undoes = |u: &super::data::Undo| {
                u.changes.iter().any(|c| match c {
                    Change::Create(n) | Change::Replace(n) => Comp::read(n).is_some_and(|c| meetings::has(&c, &kept)),
                    _ => false,
                })
            };
            if self.undo.as_ref().is_some_and(undoes) {
                self.undo = None;
            }
            let s = sender.command_sender().clone();
            std::thread::spawn(move || {
                let r = match meetings::account_of(&kept) {
                    Some((service, account)) => service.delete(&account, &kept.id),
                    None => Err(Fault::Refused(i18n("its account is no longer connected"))),
                };
                let _ = s.send(Cmd::Meeting(Answer::Deleted(kept, r)));
            });
        }
    }

    /// Tell the service what changed here about the meetings of the events
    /// in `calendar`, now that the change is written.
    pub(super) fn tell_meetings(&mut self, calendar: &str, sender: &ComponentSender<Self>) {
        let me = self.ctx.borrow().me.clone();
        for kept in crate::config::load_online_meetings().meetings {
            let all: Vec<&Arc<Comp>> = self.loaded.values().flat_map(|l| users(&l.book, &kept)).collect();
            let Some(uid) = owner(&all).map(|c| c.uid.clone()) else {
                continue;
            };
            let cal = self.calendars.iter().find(|c| c.uid == calendar).cloned();
            let Some(l) = self.loaded.get_mut(calendar) else {
                return;
            };
            let here = users(&l.book, &kept);
            let Some(comp) = owner(&here).filter(|c| c.uid == uid).cloned() else {
                continue;
            };
            if super::organizer::is_guest(&comp, cal.as_ref(), &me) {
                continue;
            }
            let plan = Plan::of(&comp, &mut l.zones);
            if plan == Plan::last(&kept) {
                continue;
            }
            // Signed out, the link stays as it is and still works.
            let Some((service, account)) = meetings::account_of(&kept) else {
                continue;
            };
            let s = sender.command_sender().clone();
            std::thread::spawn(move || {
                let r = service.update(&account, &kept.id, &plan);
                let _ = s.send(Cmd::Meeting(Answer::Told(kept, plan, r)));
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINK: &str = "https://zoom.us/j/85012345678?pwd=a";

    fn kept() -> KeptMeeting {
        KeptMeeting {
            link: LINK.into(),
            ..Default::default()
        }
    }

    fn book(events: &[&str]) -> Book {
        let list: Vec<String> = events
            .iter()
            .map(|e| format!("BEGIN:VEVENT\nDTSTART:20261102T090000Z\nDTEND:20261102T093000Z\n{e}\nEND:VEVENT\n"))
            .collect();
        Book::read(&list, &mut Zones::default())
    }

    #[test]
    fn a_meeting_belongs_to_one_event_or_none() {
        let with = format!("LOCATION:{LINK}");
        let owner_of = |events: &[&str]| {
            let b = book(events);
            let found = users(&b, &kept());
            owner(&found).map(|c| (c.uid.clone(), c.rid.is_some()))
        };
        let one = format!("UID:a\n{with}");
        assert_eq!(owner_of(&[&one, "UID:b\nLOCATION:Room 2"]), Some(("a".into(), false)));
        // Two events on one link.
        assert_eq!(owner_of(&[&one, &format!("UID:b\n{with}")]), None);
        // A series goes by its master, a lone changed occurrence by itself.
        let series = format!("UID:a\nRRULE:FREQ=WEEKLY\n{with}");
        let plain = "UID:a\nRRULE:FREQ=WEEKLY";
        let changed = |day: u32| format!("UID:a\nRECURRENCE-ID:202611{day:02}T090000Z\n{with}");
        assert_eq!(owner_of(&[&series, &changed(9)]), Some(("a".into(), false)));
        assert_eq!(owner_of(&[plain, &changed(9)]), Some(("a".into(), true)));
        assert_eq!(owner_of(&[plain, &changed(9), &changed(16)]), None);
        assert_eq!(owner_of(&[plain]), None);
    }

    #[test]
    fn one_occurrence_alone_has_a_time_of_its_own() {
        let mut zones = Zones::default();
        let b = book(&["UID:a\nSUMMARY:Sync\nRRULE:FREQ=WEEKLY"]);
        let occ = b.occurrences("c", &mut zones, 1_793_500_000, 1_794_000_000).remove(0);
        let master = b.comp("a", "");
        let draft = Draft::from_occ(&occ, master.as_deref(), &mut zones);
        let plan = |scope| {
            Saving::Edit {
                occ: occ.clone(),
                master: master.clone(),
                draft: draft.clone(),
                scope,
            }
            .plan()
        };
        assert_eq!(plan(Scope::This).time, Some((occ.start, 30)));
        assert_eq!(plan(Scope::All).time, None);
        assert_eq!(plan(Scope::ThisAndFuture).topic, "Sync");
    }
}
