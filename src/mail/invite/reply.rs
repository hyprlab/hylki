//! The `METHOD:REPLY` document an answer to an invitation is sent as.

use gtk::glib;

use crate::calendar::time::vtimezone;
use crate::calendar::tree::Node;
use crate::models::Invite;

use super::ics::{escape, fold};

/// What a reply answers: the event or the whole series, one occurrence of
/// it, or several of those at once.
#[derive(Debug, Default)]
pub(crate) struct ReplyTo {
    pub(crate) events: Vec<Answered>,
    /// The `VTIMEZONE`s the occurrences name.
    pub(crate) zones: Vec<Node>,
}

/// One `VEVENT` of a reply.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Answered {
    /// The whole `RECURRENCE-ID` line, or empty for the event itself.
    pub(crate) occurrence: String,
    pub(crate) sequence: i64,
    /// The `PARTSTAT`.
    pub(crate) status: String,
}

/// The iCalendar document that answers an invitation as it was mailed.
///
/// `SEQUENCE` and `RECURRENCE-ID` are carried over unchanged: they are how
/// the organizer's calendar knows which version of which occurrence is being
/// answered. Without them a reply to an updated meeting is applied to the
/// original, or to every occurrence of a series. The occurrence keeps its
/// time zone too: a 9:00 with no zone is another moment to an organizer
/// elsewhere, and matches nothing.
pub(crate) fn reply_ics(invite: &Invite, name: &str, email: &str, status: &str) -> String {
    let mut to = ReplyTo::default();
    let mut occurrence = String::new();
    if !invite.recurrence_id.is_empty() {
        occurrence = format!("RECURRENCE-ID:{}", invite.recurrence_id);
        let document = Node::parse(&invite.ics).unwrap_or_default();
        let written = document.children.iter().filter(|c| c.name == "VEVENT").find_map(|e| {
            let text = e.lines.iter().find(|l| {
                super::ics::split_line(l).is_some_and(|p| {
                    p.name.eq_ignore_ascii_case("RECURRENCE-ID") && p.raw.trim() == invite.recurrence_id
                })
            })?;
            Some((text.clone(), e.prop("RECURRENCE-ID")?))
        });
        if let Some((text, line)) = written {
            occurrence = text;
            if let Some(tz) = line.param("TZID") {
                let theirs = document
                    .children
                    .iter()
                    .find(|c| c.name == "VTIMEZONE" && c.text("TZID") == tz);
                to.zones.extend(theirs.cloned().or_else(|| vtimezone(tz)));
            }
        }
    }
    to.events.push(Answered {
        occurrence,
        sequence: invite.sequence,
        status: status.to_string(),
    });
    reply_to(invite, &to, name, email)
}

/// The iCalendar document an answer is sent as (RFC 5546 §3.2.3): the same
/// event, `METHOD:REPLY`, with the organizer and exactly one attendee, the
/// person answering, with their new `PARTSTAT`. One `VEVENT` for the event
/// or series, and one for each occurrence answered on its own.
pub(crate) fn reply_to(invite: &Invite, to: &ReplyTo, name: &str, email: &str) -> String {
    let mut out = String::new();
    let line = |out: &mut String, text: String| {
        out.push_str(&fold(&text));
        out.push_str("\r\n");
    };
    line(&mut out, "BEGIN:VCALENDAR".into());
    line(&mut out, "PRODID:-//Hyprlab//Hylki//EN".into());
    line(&mut out, "VERSION:2.0".into());
    line(&mut out, "METHOD:REPLY".into());
    for zone in &to.zones {
        out.push_str(&zone.write());
    }
    for event in &to.events {
        line(&mut out, "BEGIN:VEVENT".into());
        line(&mut out, format!("UID:{}", escape(&invite.uid)));
        line(&mut out, format!("SEQUENCE:{}", event.sequence));
        line(&mut out, format!("DTSTAMP:{}", stamp_utc(crate::datefmt::now())));
        if !event.occurrence.is_empty() {
            line(&mut out, event.occurrence.clone());
        }
        if !invite.summary.is_empty() {
            line(&mut out, format!("SUMMARY:{}", escape(&invite.summary)));
        }
        // The organizer's calendar matches the reply on UID, but a reply with
        // no ORGANIZER is rejected outright by Exchange.
        if let Some(o) = &invite.organizer {
            line(&mut out, format!("ORGANIZER{}:mailto:{}", cn(&o.name), o.email));
        }
        line(
            &mut out,
            format!("ATTENDEE{};PARTSTAT={}:mailto:{email}", cn(name), event.status),
        );
        line(&mut out, "END:VEVENT".into());
    }
    line(&mut out, "END:VCALENDAR".into());
    out
}

/// `;CN="Ada Lovelace"`, or nothing for someone with no name on file.
fn cn(name: &str) -> String {
    let name = name.trim();
    if name.is_empty() {
        return String::new();
    }
    format!(";CN=\"{}\"", name.replace(['"', '\\'], ""))
}

/// A unix time as iCalendar UTC: `20261102T080000Z`.
fn stamp_utc(ts: i64) -> String {
    glib::DateTime::from_unix_utc(ts)
        .ok()
        .and_then(|d| d.format("%Y%m%dT%H%M%SZ").ok())
        .map(|s| s.to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::invite::parse;
    use crate::mail::invite::tests::ZIMBRA;

    #[test]
    fn the_reply_carries_the_events_identity_and_one_attendee() {
        let inv = parse(ZIMBRA).expect("an invitation");
        let ics = reply_ics(&inv, "Emmanuel P", "me@example.com", "ACCEPTED");
        assert!(ics.contains("METHOD:REPLY"));
        assert!(ics.contains("UID:26a4ff0c-1b6f"));
        assert!(ics.contains("SEQUENCE:0"));
        assert!(ics.contains("ORGANIZER;CN=\"Chloé Mercier\":mailto:chloe@example.org"));
        assert!(ics.contains("ATTENDEE;CN=\"Emmanuel P\";PARTSTAT=ACCEPTED:mailto:me@example.com"));
        // Exactly one attendee: the room and the other guests are not
        // answering.
        assert_eq!(ics.matches("ATTENDEE").count(), 1);
        assert!(ics.ends_with("END:VCALENDAR\r\n"));
    }

    #[test]
    fn a_reply_to_one_occurrence_says_which() {
        let ics = "BEGIN:VCALENDAR\r\nMETHOD:REQUEST\r\nBEGIN:VEVENT\r\nUID:u\r\nSEQUENCE:3\r\n\
            RECURRENCE-ID;TZID=Europe/Paris:20261102T090000\r\nSUMMARY:Standup\r\n\
            DTSTART:20261102T080000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let inv = parse(ics).expect("an invitation");
        let reply = reply_ics(&inv, "", "me@example.com", "DECLINED");
        assert!(reply.contains("SEQUENCE:3"));
        // In the zone it was written in, which comes along.
        assert!(reply.contains("RECURRENCE-ID;TZID=Europe/Paris:20261102T090000\r\n"), "{reply}");
        assert!(reply.contains("BEGIN:VTIMEZONE\r\nTZID:Europe/Paris"), "{reply}");
        assert!(reply.contains("ATTENDEE;PARTSTAT=DECLINED:mailto:me@example.com"));
    }

    #[test]
    fn long_lines_are_folded_on_the_way_out() {
        let ics = format!(
            "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:{}\r\nDTSTART:20261102T080000Z\r\n\
             END:VEVENT\r\nEND:VCALENDAR\r\n",
            "x".repeat(200)
        );
        let inv = parse(&ics).expect("an event");
        let reply = reply_ics(&inv, "", "me@example.com", "TENTATIVE");
        assert!(reply.lines().all(|l| l.len() <= 75));
        // And folds back to the same value.
        assert_eq!(parse(&reply).unwrap().uid.len(), 200);
    }
}
