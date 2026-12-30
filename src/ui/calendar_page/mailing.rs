//! The mail a change to a meeting made here sends: the invitation to the
//! people on it, and the news to those taken off it, or to everyone when it
//! is off. A calendar whose server mails them itself is left to (#814).

use relm4::prelude::*;

use super::organizer::is_guest;
use super::{CalendarOutput, CalendarPage};
use crate::calendar::edit::{self, Change, Draft, Scope, Span};
use crate::calendar::model::{Comp, Occ};
use crate::calendar::store::Backend;
use crate::calendar::time::{Stamp, Zones};
use crate::calendar::tree::Node;
use crate::models::InvitePerson;

/// One mail: the event as `node` has it, to `to`.
#[derive(Debug)]
pub(super) struct Mailing {
    node: Node,
    to: Vec<InvitePerson>,
    organizer: Option<InvitePerson>,
    /// They are no longer invited, or the event is off.
    cancel: bool,
    /// The event in words, for a client that can't read the invitation.
    summary: String,
    body: String,
}

fn is_in(p: &InvitePerson, list: &[InvitePerson]) -> bool {
    list.iter().any(|x| x.email.eq_ignore_ascii_case(&p.email))
}

/// The span a component begins with.
fn span_of(c: &Comp, zones: &mut Zones) -> Option<Span> {
    let start = c.anchor()?;
    let from = zones.unix(start);
    let to = from + c.length(zones);
    Some(if matches!(start, Stamp::Date(_)) {
        Span::AllDay {
            first: start.date(),
            last: crate::calendar::time::local_day((to - 1).max(from)),
        }
    } else {
        Span::Timed {
            start: crate::calendar::time::local_wall(from),
            end: crate::calendar::time::local_wall(to),
            tzid: None,
        }
    })
}

/// What `changes`, the edit of `occ` to `draft`, has to tell people, with
/// `words` putting a draft in words.
fn mailings(
    occ: &Occ,
    master: Option<&Comp>,
    draft: &Draft,
    changes: &[Change],
    words: impl Fn(&Draft) -> String,
) -> Vec<Mailing> {
    let mail = |node: Node, to: Vec<InvitePerson>, organizer: Option<InvitePerson>, cancel: bool, about: &Draft| Mailing {
        node,
        to,
        organizer,
        cancel,
        summary: about.summary.clone(),
        body: words(about),
    };
    let mut nodes = changes.iter().filter_map(|c| match c {
        Change::Replace(n) | Change::Create(n) => Some((n, matches!(c, Change::Create(_)))),
        _ => None,
    });
    let Some((first, _)) = nodes.next() else {
        return Vec::new();
    };
    // "This and following" ends the series and begins another: those on the
    // old one hear that it ends, and those on the new one are invited to it.
    if let (Some((fresh, true)), Some(m)) = (nodes.next(), master) {
        let mut old = draft.clone();
        old.summary = m.summary.clone();
        old.location = m.location.clone();
        old.description = m.description.clone();
        if let Some(span) = span_of(m, &mut Zones::default()) {
            old.span = span;
        }
        return vec![
            mail(first.clone(), m.attendees.clone(), m.organizer.clone(), false, &old),
            mail(fresh.clone(), draft.attendees.clone(), draft.organizer.clone(), false, draft),
        ];
    }
    let mut out = vec![mail(first.clone(), draft.attendees.clone(), draft.organizer.clone(), false, draft)];
    let mut before = occ.comp.attendees.clone();
    if first.prop("RECURRENCE-ID").is_none() {
        let more: Vec<InvitePerson> = master
            .iter()
            .flat_map(|m| m.attendees.iter())
            .filter(|p| !is_in(p, &before))
            .cloned()
            .collect();
        before.extend(more);
    }
    let gone: Vec<InvitePerson> = before.into_iter().filter(|p| !is_in(p, &draft.attendees)).collect();
    if let (false, Some(org)) = (gone.is_empty(), occ.comp.organizer.clone()) {
        out.push(mail(edit::uninvited(first, &org, &gone), gone, Some(org), true, draft));
    }
    out
}

/// The document `event` is mailed as, with the time zones it names.
fn document(event: Node, cancel: bool) -> Node {
    let mut cal = Node::new("VCALENDAR");
    cal.push(format!("PRODID:-//Hyprlab//{}//EN", crate::APP_NAME));
    cal.push("VERSION:2.0".into());
    cal.push(format!("METHOD:{}", if cancel { "CANCEL" } else { "REQUEST" }));
    for line in event.props() {
        if let Some(tz) = line.param("TZID") {
            if !cal.children.iter().any(|c| c.text("TZID") == tz) {
                if let Some(z) = crate::calendar::time::vtimezone(tz) {
                    cal.children.push(z);
                }
            }
        }
    }
    cal.children.push(event);
    cal
}

impl CalendarPage {
    /// Whether people can be invited to `occ` from here: an event the user
    /// can change and organizes, with an address to invite them from.
    pub(super) fn can_invite(&self, occ: &Occ) -> bool {
        let cal = &occ.key.calendar;
        let ctx = self.ctx.borrow();
        ctx.can_change(occ) && !is_guest(&occ.comp, self.cal(cal), &ctx.me) && self.organizer(cal).is_some()
    }

    /// An event in words: its name, when, where and the notes.
    fn in_words(&self, draft: &Draft) -> String {
        let when = super::inspect::when_text(&self.preview(&draft.span));
        let mut body = format!("{}\n{when}", draft.summary);
        if !draft.location.is_empty() {
            body.push_str(&format!("\n{}", draft.location));
        }
        if !draft.description.is_empty() {
            body.push_str(&format!("\n\n{}", draft.description));
        }
        body
    }

    /// `draft`, the edit of `occ`, with everyone asked again when it moves a
    /// meeting organized here (#899), and whether it moves it.
    pub(super) fn asking_again(&mut self, occ: &Occ, master: Option<&Comp>, draft: &Draft, scope: Scope) -> (Draft, bool) {
        let mut draft = draft.clone();
        let cal = &occ.key.calendar;
        if is_guest(&occ.comp, self.cal(cal), &self.ctx.borrow().me) {
            return (draft, false);
        }
        let moved = self
            .loaded
            .get_mut(cal)
            .is_some_and(|l| edit::moves(occ, master, &draft, scope, &mut l.zones));
        if moved {
            draft.ask_again();
        }
        (draft, moved)
    }

    /// The mails `changes` to `occ`, in `calendar`, call for: none for a
    /// meeting someone else organizes.
    pub(super) fn mails_for(&self, calendar: &str, occ: &Occ, master: Option<&Comp>, draft: &Draft, changes: &[Change]) -> Vec<Mailing> {
        if is_guest(&occ.comp, self.cal(calendar), &self.ctx.borrow().me) {
            return Vec::new();
        }
        mailings(occ, master, draft, changes, |d| self.in_words(d))
    }

    /// Invite the people on a new event.
    pub(super) fn mail_new(&self, calendar: &str, node: &Node, draft: &Draft, sender: &ComponentSender<Self>) {
        self.mail(calendar, self.about(node.clone(), draft, false), sender);
    }

    /// Tell the people on an event that it is off.
    pub(super) fn mail_called_off(&self, calendar: &str, node: &Node, draft: &Draft, sender: &ComponentSender<Self>) {
        let mut event = node.clone();
        event.replace("STATUS:CANCELLED".into());
        let seq: i64 = event.text("SEQUENCE").parse().unwrap_or(0);
        event.replace(format!("SEQUENCE:{}", seq + 1));
        self.mail(calendar, self.about(event, draft, true), sender);
    }

    fn about(&self, node: Node, draft: &Draft, cancel: bool) -> Mailing {
        Mailing {
            node,
            to: draft.attendees.clone(),
            organizer: draft.organizer.clone(),
            cancel,
            summary: draft.summary.clone(),
            body: self.in_words(draft),
        }
    }

    pub(super) fn mail_all(&self, calendar: &str, mails: Vec<Mailing>, sender: &ComponentSender<Self>) {
        for m in mails {
            self.mail(calendar, m, sender);
        }
    }

    /// Send `m`, about an event in `calendar`, unless its server does.
    fn mail(&self, calendar: &str, m: Mailing, sender: &ComponentSender<Self>) {
        if self.backend == Backend::Eds && crate::calendar::server_invites(calendar) {
            return;
        }
        let Some(org) = m.organizer.or_else(|| self.organizer(calendar)) else {
            return;
        };
        let to: Vec<String> = m
            .to
            .iter()
            .filter(|a| !a.email.eq_ignore_ascii_case(&org.email))
            .map(|a| a.email.clone())
            .collect();
        if to.is_empty() {
            return;
        }
        let _ = sender.output(CalendarOutput::Invite {
            ics: document(m.node, m.cancel).write(),
            to,
            summary: m.summary,
            body: m.body,
            from: org.email,
            cancel: m.cancel,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::model::Book;

    const SERIES: &str = "BEGIN:VEVENT\nUID:m\nSUMMARY:Sync\nSEQUENCE:2\nSTATUS:CONFIRMED\n\
        DTSTART:20261102T090000Z\nDTEND:20261102T093000Z\nRRULE:FREQ=WEEKLY\n\
        ORGANIZER:mailto:me@x.org\nATTENDEE;PARTSTAT=ACCEPTED:mailto:me@x.org\n\
        ATTENDEE;PARTSTAT=ACCEPTED:mailto:sam@x.org\nATTENDEE:mailto:ada@x.org\nEND:VEVENT\n";

    fn person(email: &str) -> InvitePerson {
        InvitePerson {
            email: email.into(),
            status: "NEEDS-ACTION".into(),
            ..Default::default()
        }
    }

    /// Edit the third occurrence of `event` (or a single event) over
    /// `scope`: who is mailed what.
    fn mailed(event: &str, scope: Scope, change: impl Fn(&mut Draft)) -> Vec<(bool, Vec<String>, Node)> {
        let mut zones = Zones::default();
        let book = Book::read(&[event.to_string()], &mut zones);
        let mut occs = book.occurrences("c", &mut zones, 1_793_500_000, 1_797_000_000);
        occs.sort_by_key(|o| o.start);
        let occ = occs.get(2).unwrap_or(&occs[0]).clone();
        let master = book.comp("m", "");
        let mut draft = Draft::from_occ(&occ, master.as_deref(), &mut zones);
        change(&mut draft);
        let changes = edit::edit(&occ, master.as_deref(), &draft, scope, &mut zones);
        mailings(&occ, master.as_deref(), &draft, &changes, |d| d.summary.clone())
            .into_iter()
            .map(|m| (m.cancel, m.to.into_iter().map(|p| p.email).collect(), m.node))
            .collect()
    }

    #[test]
    fn someone_taken_off_is_told_and_the_event_stands() {
        let sent = mailed(SERIES, Scope::All, |d| d.attendees.retain(|p| p.email != "sam@x.org"));
        assert_eq!(sent.len(), 2);
        assert_eq!((sent[0].0, sent[0].1.as_slice()), (false, &["me@x.org".to_string(), "ada@x.org".into()][..]));
        let (cancel, to, node) = &sent[1];
        assert!(cancel);
        assert_eq!(to, &["sam@x.org"]);
        let text = node.write();
        assert_eq!(text.matches("ATTENDEE").count(), 1, "{text}");
        assert!(text.contains("ORGANIZER") && !text.contains("STATUS:"), "{text}");
        assert!(text.contains("SEQUENCE:2") && !text.contains("RECURRENCE-ID"), "{text}");
    }

    /// The third occurrence changed over `scope`: whether it moved, and the
    /// first node written.
    fn moved(scope: Scope, change: impl Fn(&mut Draft)) -> (bool, String) {
        let mut zones = Zones::default();
        let book = Book::read(&[SERIES.to_string()], &mut zones);
        let mut occs = book.occurrences("c", &mut zones, 1_793_500_000, 1_797_000_000);
        occs.sort_by_key(|o| o.start);
        let (occ, master) = (occs[2].clone(), book.comp("m", ""));
        let mut draft = Draft::from_occ(&occ, master.as_deref(), &mut zones);
        change(&mut draft);
        let moved = edit::moves(&occ, master.as_deref(), &draft, scope, &mut zones);
        if moved {
            draft.ask_again();
        }
        let Change::Replace(node) = edit::edit(&occ, master.as_deref(), &draft, scope, &mut zones).remove(0) else {
            panic!()
        };
        (moved, node.write().replace("\r\n ", ""))
    }

    fn an_hour_later(d: &mut Draft) {
        if let Span::Timed { start, end, .. } = &mut d.span {
            *start += chrono::Duration::hours(1);
            *end += chrono::Duration::hours(1);
        }
    }

    #[test]
    fn a_meeting_that_moves_asks_everyone_again() {
        for scope in [Scope::All, Scope::This] {
            let (yes, text) = moved(scope, an_hour_later);
            assert!(yes);
            assert!(text.contains("PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:sam@x.org"), "{text}");
            assert!(text.contains("PARTSTAT=ACCEPTED:mailto:me@x.org"), "{text}");
            assert!(text.contains("SEQUENCE:3"), "{text}");
        }
        let (yes, text) = moved(Scope::All, |d| d.repeat.as_mut().unwrap().interval = 2);
        assert!(yes && text.contains("SEQUENCE:3") && !text.contains("ACCEPTED:mailto:sam"), "{text}");
    }

    #[test]
    fn a_meeting_that_stays_keeps_its_answers() {
        let (yes, text) = moved(Scope::All, |d| {
            d.summary = "Weekly sync".into();
            d.location = "Room 2".into();
            d.repeat.as_mut().unwrap().count = Some(8);
        });
        assert!(!yes);
        assert!(text.contains("PARTSTAT=ACCEPTED:mailto:sam@x.org") && text.contains("SEQUENCE:2"), "{text}");
        assert!(!moved(Scope::This, |d| d.repeat = None).0);
    }

    #[test]
    fn everyone_taken_off_still_hears_from_the_organizer() {
        let sent = mailed(SERIES, Scope::All, |d| d.attendees.clear());
        assert_eq!(sent[1].1, ["me@x.org", "sam@x.org", "ada@x.org"]);
        assert!(sent[1].2.write().contains("ORGANIZER"));
    }

    #[test]
    fn taken_off_one_occurrence_names_that_one() {
        let sent = mailed(SERIES, Scope::This, |d| d.attendees.retain(|p| p.email != "sam@x.org"));
        assert_eq!(sent[1].1, ["sam@x.org"]);
        assert!(sent[1].2.write().contains("RECURRENCE-ID:20261116T090000Z"));
    }

    /// Someone invited from one occurrence on gets the series that begins
    /// there, not the one that ends.
    #[test]
    fn from_one_on_each_series_goes_to_its_own_people() {
        let sent = mailed(SERIES, Scope::ThisAndFuture, |d| d.attendees.push(person("new@x.org")));
        assert_eq!(sent.len(), 2);
        assert_eq!(sent[0].1, ["me@x.org", "sam@x.org", "ada@x.org"]);
        assert!(sent[0].2.write().contains("UNTIL="));
        assert_eq!(sent[1].1.last().unwrap(), "new@x.org");
        assert_ne!(sent[1].2.text("UID"), "m");
        assert!(!sent[0].0 && !sent[1].0);
    }

    #[test]
    fn a_first_invitation_goes_to_everyone_added() {
        let alone = "BEGIN:VEVENT\nUID:m\nSUMMARY:Lunch\nDTSTART:20261116T120000Z\nDTEND:20261116T130000Z\nEND:VEVENT\n";
        let sent = mailed(alone, Scope::All, |d| {
            d.organizer = Some(person("me@x.org"));
            d.attendees = vec![person("sam@x.org")];
        });
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].1, ["sam@x.org"]);
        assert!(sent[0].2.write().contains("ORGANIZER:mailto:me@x.org"));
    }
}
