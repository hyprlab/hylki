//! Who organizes a meeting made here: the account of the calendar it is
//! made in (#814). A server's calendar knows its owner by an address, and
//! a meeting there organized by anyone else is one its owner was invited
//! to: Google adds the owner as an attendee, and the invitation would go
//! out from the wrong account.

use std::collections::HashMap;

use crate::calendar::copy;
use crate::calendar::model::Comp;
use crate::calendar::store::{CalInfo, Loaded};
use crate::models::InvitePerson;

use super::CalendarPage;

/// The organizer of a meeting made in `cal`: the mail identity with the
/// calendar's address, or that address alone when no mail account here
/// sends as it. A calendar on this computer has no owner to follow, so
/// its meetings are organized by the first account that sends.
pub(super) fn organizer_for(senders: &[InvitePerson], cal: Option<&CalInfo>) -> Option<InvitePerson> {
    let Some(address) = cal.and_then(|c| c.address.as_deref()) else {
        return senders.first().cloned();
    };
    Some(
        senders
            .iter()
            .find(|s| s.email.eq_ignore_ascii_case(address))
            .cloned()
            .unwrap_or_else(|| InvitePerson {
                email: address.to_string(),
                status: "ACCEPTED".into(),
                ..Default::default()
            }),
    )
}

/// Whether `comp`, kept in `cal`, is a meeting someone else organizes:
/// its organizer is not the calendar's own address, or, in a calendar
/// that has none, not one of the user's, unless it is a copy. The calendar's
/// address counts most: the user's other addresses may well invite this one.
fn is_guest(comp: &Comp, cal: Option<&CalInfo>, me: &[String]) -> bool {
    match cal.and_then(|c| c.address.as_deref()) {
        Some(address) => {
            !comp.attendees.is_empty()
                && comp
                    .organizer
                    .as_ref()
                    .is_some_and(|o| !o.email.eq_ignore_ascii_case(address))
        }
        None => comp.invited(me) || copy::is_copy(comp),
    }
}

/// Whether the calendar its organizer's address belongs to, one of `cals`,
/// has `comp` too: one in a calendar without an address is then a copy,
/// whether or not it says so (#933).
fn kept_by_organizer(comp: &Comp, cals: &[CalInfo], loaded: &HashMap<String, Loaded>) -> bool {
    let Some(org) = comp.organizer.as_ref().filter(|_| !comp.attendees.is_empty()) else {
        return false;
    };
    cals.iter()
        .filter(|c| c.address.as_deref().is_some_and(|a| a.eq_ignore_ascii_case(&org.email)))
        .any(|c| loaded.get(&c.uid).is_some_and(|l| l.book.series.contains_key(&comp.uid)))
}

/// The user's addresses: their mail identities and the addresses their
/// calendars schedule as, which a calendar account may have apart from
/// any mail account here.
pub(super) fn with_calendars(mut me: Vec<String>, cals: &[CalInfo]) -> Vec<String> {
    for a in cals.iter().filter_map(|c| c.address.as_deref()) {
        let a = a.trim().to_lowercase();
        if !me.contains(&a) {
            me.push(a);
        }
    }
    me
}

impl CalendarPage {
    /// Whether `comp`, in the calendar `uid`, is a meeting kept by someone
    /// else, or by another of the user's calendars: nobody is mailed about
    /// a change to it.
    pub(super) fn is_guest(&self, comp: &Comp, uid: &str) -> bool {
        let cal = self.cal(uid);
        is_guest(comp, cal, &self.ctx.borrow().me)
            || cal.is_none_or(|c| c.address.is_none()) && kept_by_organizer(comp, &self.calendars, &self.loaded)
    }

    /// The organizer of a meeting made in the calendar `uid`.
    pub(super) fn organizer(&self, uid: &str) -> Option<InvitePerson> {
        organizer_for(&self.senders, self.calendars.iter().find(|c| c.uid == uid))
    }

    /// The organizer for each of `cals`, for the editor, where the
    /// calendar can be changed before the meeting is saved.
    pub(super) fn organizers(&self, cals: &[CalInfo]) -> HashMap<String, InvitePerson> {
        cals.iter()
            .filter_map(|c| Some((c.uid.clone(), organizer_for(&self.senders, Some(c))?)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::store::CalKind;

    fn person(name: &str, email: &str) -> InvitePerson {
        InvitePerson {
            name: name.into(),
            email: email.into(),
            status: "ACCEPTED".into(),
            ..Default::default()
        }
    }

    fn cal(address: Option<&str>) -> CalInfo {
        CalInfo {
            uid: "c".into(),
            name: "Calendar".into(),
            own_name: "Calendar".into(),
            account: None,
            address: address.map(Into::into),
            color: "#3584e4".into(),
            writable: true,
            tasks: false,
            kind: if address.is_some() { CalKind::Remote } else { CalKind::Local },
            parent: String::new(),
            drops_event_color: None,
            repeats_tasks: false,
        }
    }

    /// The reporter's setup: a Proton account first, the meeting made in
    /// a Google Workspace account's calendar.
    #[test]
    fn the_calendars_account_organizes_not_the_first() {
        let senders = [person("A", "a@proton.me"), person("B", "b@work.example"), person("C", "c@work.example")];
        let org = organizer_for(&senders, Some(&cal(Some("B@work.example")))).unwrap();
        assert_eq!(org, person("B", "b@work.example"));
    }

    #[test]
    fn a_calendar_on_this_computer_takes_the_first_sender() {
        let senders = [person("A", "a@proton.me"), person("B", "b@work.example")];
        assert_eq!(organizer_for(&senders, Some(&cal(None))).unwrap().email, "a@proton.me");
        assert_eq!(organizer_for(&senders, None).unwrap().email, "a@proton.me");
        assert_eq!(organizer_for(&[], None), None);
    }

    #[test]
    fn a_calendar_address_no_mail_account_sends_as_still_organizes() {
        let senders = [person("A", "a@proton.me")];
        let org = organizer_for(&senders, Some(&cal(Some("ada@icloud.com")))).unwrap();
        assert_eq!(org.email, "ada@icloud.com");
        assert_eq!(org.status, "ACCEPTED");
    }

    #[test]
    fn a_calendars_address_is_one_of_the_users() {
        let me = with_calendars(vec!["a@proton.me".into()], &[cal(Some("Ada@iCloud.com")), cal(None)]);
        assert_eq!(me, ["a@proton.me", "ada@icloud.com"]);
    }

    fn meeting(organizer: &str) -> Comp {
        let text = format!(
            "BEGIN:VEVENT\nUID:m\nDTSTART:20261218T150000Z\nORGANIZER:mailto:{organizer}\n\
             ATTENDEE:mailto:{organizer}\nATTENDEE:mailto:b@gmail.com\nEND:VEVENT\n"
        );
        Comp::read(&crate::calendar::tree::Node::parse_all(&text)[0]).unwrap()
    }

    /// #815: the user's own iCloud address invites their Google one. In the
    /// Google calendar that is a meeting its owner was invited to.
    #[test]
    fn a_guest_is_known_by_the_calendars_address() {
        let me = ["a@icloud.com".to_string(), "b@gmail.com".to_string()];
        assert!(is_guest(&meeting("a@icloud.com"), Some(&cal(Some("B@gmail.com"))), &me));
        assert!(!is_guest(&meeting("b@gmail.com"), Some(&cal(Some("b@gmail.com"))), &me));
        assert!(!is_guest(&meeting("a@icloud.com"), Some(&cal(None)), &me));
        assert!(is_guest(&meeting("x@example.com"), Some(&cal(None)), &me));
    }

    /// #933: a copy of the user's own meeting, in a calendar on this
    /// computer.
    #[test]
    fn a_copy_of_ones_own_meeting_is_a_guests() {
        let me = ["a@icloud.com".to_string(), "b@gmail.com".to_string()];
        let mut node = meeting("a@icloud.com").node;
        copy::mark(&mut node, true);
        let marked = Comp::read(&node).unwrap();
        assert!(is_guest(&marked, Some(&cal(None)), &me));
        // Where the organizer's own calendar has it, it is the meeting.
        assert!(!is_guest(&marked, Some(&cal(Some("a@icloud.com"))), &me));
    }

    /// One accepted before copies were marked is known by the meeting in
    /// the organizer's calendar.
    #[test]
    fn a_meeting_the_organizers_calendar_has_is_kept_there() {
        let m = meeting("a@icloud.com");
        let held = |address: Option<&str>, uid: &str| {
            let text = format!("BEGIN:VEVENT\nUID:{uid}\nDTSTART:20261218T150000Z\nEND:VEVENT\n");
            let l = Loaded {
                book: crate::calendar::model::Book::read(&[text], &mut Default::default()),
                ..Default::default()
            };
            kept_by_organizer(&m, &[cal(address)], &HashMap::from([("c".to_string(), l)]))
        };
        assert!(held(Some("A@iCloud.com"), "m"));
        assert!(!held(Some("A@iCloud.com"), "other"));
        assert!(!held(Some("b@gmail.com"), "m"));
        assert!(!held(None, "m"));
    }
}
