//! Answers that come back by mail to meetings made here (#899): each is
//! put on the event, which then shows who is coming.
//!
//! Only for calendars nobody else does it for: a server that schedules
//! meetings itself keeps its own list, and Google reads the answers mailed
//! to the organizer.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use super::one_of;
use crate::calendar::edit::{set_partstat, Change};
use crate::calendar::model::{Book, Comp};
use crate::calendar::store::{self, Backend, CalInfo, CalKind};
use crate::calendar::time::{Stamp, Zones};
use crate::calendar::tree::Node;
use crate::calendar::AccountNames;
use crate::config::{self, GuestAnswer};
use crate::models::Rsvp;

/// The most occurrences one mail may answer.
const MOST: usize = 200;

/// A `METHOD:REPLY` that arrived.
#[derive(Debug, Clone)]
pub(crate) struct Received {
    pub(crate) ics: String,
    /// The address it came from: the only one it can answer for.
    pub(crate) from: String,
    /// The user's addresses.
    pub(crate) me: Vec<String>,
}

/// One answer in it.
#[derive(Debug, Clone, PartialEq)]
struct Said {
    uid: String,
    /// The occurrence it is about, by its moment (Unix seconds).
    rid: Option<i64>,
    /// The version of the event answered, where it says.
    sequence: Option<i64>,
    status: &'static str,
    /// When it was given (`DTSTAMP`).
    at: i64,
}

impl Said {
    fn key(&self) -> String {
        match self.rid {
            Some(r) => format!("{}#{r}", self.uid),
            None => self.uid.clone(),
        }
    }
}

/// Those waiting for [`take_in`], and every mail queued in this run.
static WAITING: Mutex<Vec<Received>> = Mutex::new(Vec::new());
static QUEUED: Mutex<Option<HashSet<(String, String)>>> = Mutex::new(None);
/// One at a time: each reads the event, changes it and writes it back.
static TAKING: Mutex<()> = Mutex::new(());

/// Let the mails of `waiting` be queued again: something could not be read
/// or written.
fn again(waiting: &[Received]) {
    if let Some(q) = QUEUED.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        for r in waiting {
            q.remove(&(r.from.to_lowercase(), r.ics.clone()));
        }
    }
}

/// Put `r` in line. False when this run has had it already: a message says
/// what it holds each time it is opened.
pub(crate) fn queue(r: Received) -> bool {
    let new = QUEUED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(HashSet::new)
        .insert((r.from.to_lowercase(), r.ics.clone()));
    if new {
        WAITING.lock().unwrap_or_else(|e| e.into_inner()).push(r);
    }
    new
}

/// What came of a batch: the calendars changed, and those that could not
/// be, by name, with why.
#[derive(Debug, Default)]
pub(crate) struct Taken {
    pub(crate) changed: Vec<String>,
    pub(crate) failed: Vec<(String, String)>,
}

/// Put every answer in line on its event. Blocks (D-Bus, disk).
pub(crate) fn take_in(names: AccountNames) -> Taken {
    let _one = TAKING.lock().unwrap_or_else(|e| e.into_inner());
    let waiting = std::mem::take(&mut *WAITING.lock().unwrap_or_else(|e| e.into_inner()));
    let mut out = Taken::default();
    let mut had = config::load_guest_answers();
    let mut said: Vec<(Said, &Received)> = waiting
        .iter()
        .flat_map(|r| read(&r.ics, &r.from).into_iter().map(move |s| (s, r)))
        .filter(|(s, r)| newer(&had, s, &r.from))
        .collect();
    if said.is_empty() {
        return out;
    }
    said.sort_by_key(|(s, _)| s.at);
    let backend = store::backend();
    let calendars = match store::calendars(backend, names) {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("no calendars to put an answer in: {e}");
            again(&waiting);
            return out;
        }
    };
    let mut kept = Vec::new();
    for cal in calendars.iter().filter(|c| ours_to_keep(c)) {
        let mut l = match store::load(backend, cal) {
            Ok(l) => l,
            Err(e) => {
                tracing::warn!(calendar = %cal.uid, "not read for an answer: {e}");
                again(&waiting);
                continue;
            }
        };
        // Known once it is open.
        if l.writable == Some(false) || (backend == Backend::Eds && crate::calendar::server_invites(&cal.uid)) {
            continue;
        }
        let mut changes = Vec::new();
        let mut here = Vec::new();
        for (s, r) in &said {
            let mut me = r.me.clone();
            me.extend(cal.address.clone());
            let Some(c) = put(s, &r.from, &me, &cal.uid, &l.book, &mut l.zones) else {
                continue;
            };
            store::apply_local(&mut l.book, &c);
            changes.extend(c);
            here.push((s, r));
        }
        if !changes.is_empty() {
            if let Err(e) = store::apply(backend, cal, &changes) {
                out.failed.push((cal.full_name(), e));
                again(&waiting);
                continue;
            }
            out.changed.push(cal.uid.clone());
        }
        kept.extend(here);
    }
    if !kept.is_empty() {
        for (s, r) in kept {
            note(&mut had, s, &r.from);
        }
        config::save_guest_answers(&had);
    }
    out
}

/// Whether answers to the meetings in `cal` are left to this app.
fn ours_to_keep(cal: &CalInfo) -> bool {
    cal.writable && !cal.tasks && matches!(cal.kind, CalKind::Local | CalKind::Remote) && !cal.on_google()
}

/// Whether `s` was given after the last answer of `who` put on the event:
/// an old mail opened again changes nothing.
fn newer(had: &[GuestAnswer], s: &Said, who: &str) -> bool {
    let key = s.key();
    // An answer for every occurrence is one for each of them too.
    !had.iter()
        .any(|a| (a.key == key || a.key == s.uid) && a.email.eq_ignore_ascii_case(who) && a.at >= s.at)
}

fn note(had: &mut Vec<GuestAnswer>, s: &Said, who: &str) {
    let key = s.key();
    if !newer(had, s, who) {
        return;
    }
    had.retain(|a| !(a.key == key && a.email.eq_ignore_ascii_case(who)));
    had.push(GuestAnswer {
        key,
        email: who.to_lowercase(),
        at: s.at,
    });
}

/// The answers in `ics` given by `from`, who can answer for nobody else.
fn read(ics: &str, from: &str) -> Vec<Said> {
    let mut zones = Zones::default();
    let mut events = Vec::new();
    for node in Node::parse_all(ics) {
        for child in node.children {
            match child.name.as_str() {
                "VTIMEZONE" => zones.learn(&child),
                "VEVENT" => events.push(child),
                _ => {}
            }
        }
    }
    let mut stamp = |e: &Node, name: &str| e.prop(name).and_then(|l| Stamp::read(&l)).map(|s| zones.unix(&s));
    events
        .iter()
        .take(MOST)
        .filter_map(|e| {
            let who = e
                .all("ATTENDEE")
                .iter()
                .filter_map(crate::mail::invite::person)
                .find(|p| p.email.eq_ignore_ascii_case(from.trim()))?;
            let rid = stamp(e, "RECURRENCE-ID");
            // One it names but that can't be read is not the whole series.
            if rid.is_none() && e.prop("RECURRENCE-ID").is_some() {
                return None;
            }
            Some(Said {
                uid: Some(e.text("UID")).filter(|u| !u.is_empty())?,
                rid,
                sequence: e.text("SEQUENCE").trim().parse().ok(),
                status: Rsvp::from_partstat(&who.status)?.partstat(),
                at: stamp(e, "DTSTAMP").unwrap_or_default(),
            })
        })
        .collect()
}

/// The changes that put `s` on its event in `book`. None when it is not
/// about a meeting there that `me` organizes and `who` is invited to, or is
/// about an older version of it.
fn put(s: &Said, who: &str, me: &[String], calendar: &str, book: &Book, zones: &mut Zones) -> Option<Vec<Change>> {
    let series = book.series.get(&s.uid)?;
    let theirs = |c: &Comp| {
        c.organizer
            .as_ref()
            .is_some_and(|o| me.iter().any(|m| m.eq_ignore_ascii_case(&o.email)))
            && s.sequence.is_none_or(|n| n >= c.sequence)
    };
    let standing = |c: &Comp| {
        c.attendees
            .iter()
            .find(|a| a.email.eq_ignore_ascii_case(who))
            .map(|a| a.status.clone())
    };
    let set = |c: &Comp, node: Node| {
        let same = standing(c).is_some_and(|x| x.eq_ignore_ascii_case(s.status));
        (!same).then(|| Change::Replace(answered(node, who, s.status)))
    };
    let Some(rid) = s.rid else {
        let m = series.master.as_deref().filter(|m| theirs(m) && standing(m).is_some())?;
        let mut out: Vec<Change> = set(m, m.node.clone()).into_iter().collect();
        // One changed on its own takes the answer too, unless it has one.
        for c in series.changed.iter().filter(|c| theirs(c)) {
            if standing(c).is_some_and(|x| Rsvp::from_partstat(&x).is_none()) {
                out.extend(set(c, c.node.clone()));
            }
        }
        return Some(out);
    };
    let own = series
        .changed
        .iter()
        .find(|c| c.rid.as_ref().is_some_and(|r| zones.unix(r) == rid));
    if let Some(c) = own {
        return (theirs(c) && standing(c).is_some()).then(|| set(c, c.node.clone()).into_iter().collect());
    }
    let m = series
        .master
        .as_deref()
        .filter(|m| m.repeats() && theirs(m) && standing(m).is_some())?;
    // Only a date the series has.
    let alone = Book {
        series: HashMap::from([(s.uid.clone(), series.clone())]),
    };
    let on = alone
        .occurrences(calendar, zones, rid - 1, rid + 1)
        .into_iter()
        .find_map(|o| o.rid.filter(|r| zones.unix(r) == rid))?;
    Some(set(m, one_of(m, &on, zones)).into_iter().collect())
}

/// `node` with `who` standing at `status`.
fn answered(mut node: Node, who: &str, status: &str) -> Node {
    for line in &mut node.lines {
        let Some(p) = crate::mail::invite::ics::split_line(line) else {
            continue;
        };
        if p.name.eq_ignore_ascii_case("ATTENDEE")
            && crate::mail::invite::person(&p).is_some_and(|a| a.email.eq_ignore_ascii_case(who))
        {
            *line = set_partstat(line, status);
        }
    }
    node
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::files::apply_to;

    const MEETING: &str = "BEGIN:VEVENT\nUID:m\nSEQUENCE:1\nSUMMARY:Sync\n\
        DTSTART;TZID=Europe/Paris:20261102T090000\nDTEND;TZID=Europe/Paris:20261102T093000\n\
        RRULE:FREQ=WEEKLY\nORGANIZER:mailto:me@x.org\nATTENDEE;PARTSTAT=ACCEPTED:mailto:me@x.org\n\
        ATTENDEE;CN=Sam;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:Sam@x.org\n\
        ATTENDEE;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:ada@x.org\nEND:VEVENT\n";

    fn reply(who: &str, status: &str, more: &str) -> String {
        format!(
            "BEGIN:VCALENDAR\r\nMETHOD:REPLY\r\nBEGIN:VEVENT\r\nUID:m\r\n{more}\
             DTSTAMP:20261101T100000Z\r\nORGANIZER:mailto:me@x.org\r\n\
             ATTENDEE;PARTSTAT={status}:mailto:{who}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        )
    }

    /// The calendar's components after a mail from `from`; None when it is
    /// about nothing there.
    fn after(events: &[&str], ics: &str, from: &str) -> Option<String> {
        let mut zones = Zones::default();
        let texts: Vec<String> = events.iter().map(|e| e.to_string()).collect();
        let book = Book::read(&texts, &mut zones);
        let mut nodes: Vec<Node> = events.iter().map(|e| Node::parse(e).unwrap()).collect();
        for s in read(ics, from) {
            apply_to(&mut nodes, &put(&s, from, &["ME@x.org".into()], "c", &book, &mut zones)?);
        }
        Some(nodes.iter().map(Node::write).collect())
    }

    fn unfolded(text: &str) -> String {
        text.replace("\r\n ", "")
    }

    #[test]
    fn an_answer_lands_on_the_one_who_gave_it() {
        let text = unfolded(&after(&[MEETING], &reply("sam@x.org", "ACCEPTED", "SEQUENCE:1\r\n"), "Sam@X.org").unwrap());
        assert!(text.contains("ATTENDEE;CN=Sam;PARTSTAT=ACCEPTED:mailto:Sam@x.org"), "{text}");
        assert!(text.contains("PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:ada@x.org"), "{text}");
        assert_eq!(text.matches("BEGIN:VEVENT").count(), 1);
    }

    #[test]
    fn nobody_answers_for_someone_else() {
        assert!(read(&reply("sam@x.org", "ACCEPTED", ""), "ada@x.org").is_empty());
    }

    #[test]
    fn an_answer_that_is_none_of_ours_is_left() {
        // Not invited, not organized here, an older version, another event.
        assert!(after(&[MEETING], &reply("eve@x.org", "ACCEPTED", ""), "eve@x.org").is_none());
        let others = MEETING.replace("ORGANIZER:mailto:me@x.org", "ORGANIZER:mailto:boss@x.org");
        assert!(after(&[&others], &reply("sam@x.org", "ACCEPTED", ""), "sam@x.org").is_none());
        assert!(after(&[MEETING], &reply("sam@x.org", "ACCEPTED", "SEQUENCE:0\r\n"), "sam@x.org").is_none());
        let another = MEETING.replace("UID:m", "UID:n");
        assert!(after(&[&another], &reply("sam@x.org", "ACCEPTED", ""), "sam@x.org").is_none());
        assert!(read(&reply("sam@x.org", "NEEDS-ACTION", ""), "sam@x.org").is_empty());
    }

    /// The occurrence is found in whatever zone the answer names it.
    #[test]
    fn an_answer_to_one_date_is_written_on_that_date() {
        let ics = reply("sam@x.org", "DECLINED", "SEQUENCE:1\r\nRECURRENCE-ID:20261116T080000Z\r\n");
        let text = unfolded(&after(&[MEETING], &ics, "sam@x.org").unwrap());
        assert_eq!(text.matches("BEGIN:VEVENT").count(), 2, "{text}");
        assert_eq!(text.matches("PARTSTAT=DECLINED").count(), 1, "{text}");
        assert!(text.contains("RECURRENCE-ID;TZID=Europe/Paris:20261116T090000"), "{text}");
        // A date the series does not have makes no event.
        let ics = reply("sam@x.org", "DECLINED", "RECURRENCE-ID:20261117T080000Z\r\n");
        assert!(after(&[MEETING], &ics, "sam@x.org").is_none());
    }

    #[test]
    fn a_changed_date_keeps_the_answer_it_has() {
        let one = |day: &str, status: &str| {
            format!(
                "BEGIN:VEVENT\nUID:m\nSEQUENCE:1\nRECURRENCE-ID;TZID=Europe/Paris:{day}T090000\n\
                 DTSTART;TZID=Europe/Paris:{day}T100000\nDTEND;TZID=Europe/Paris:{day}T103000\n\
                 ORGANIZER:mailto:me@x.org\nATTENDEE;PARTSTAT={status}:mailto:sam@x.org\nEND:VEVENT\n"
            )
        };
        let (no, open) = (one("20261109", "DECLINED"), one("20261116", "NEEDS-ACTION"));
        let text = after(&[MEETING, &no, &open], &reply("sam@x.org", "ACCEPTED", ""), "sam@x.org").unwrap();
        let text = unfolded(&text);
        assert_eq!(text.matches("PARTSTAT=DECLINED").count(), 1, "{text}");
        assert_eq!(text.matches("PARTSTAT=ACCEPTED:mailto:sam").count(), 1, "{text}");
        assert_eq!(text.matches("PARTSTAT=ACCEPTED:mailto:Sam").count(), 1, "{text}");
    }

    #[test]
    fn an_older_answer_opened_later_changes_nothing() {
        let said = |rid: Option<i64>, at: i64| Said {
            uid: "m".into(),
            rid,
            sequence: None,
            status: "ACCEPTED",
            at,
        };
        let mut had = Vec::new();
        assert!(newer(&had, &said(None, 0), "sam@x.org"));
        note(&mut had, &said(None, 20), "Sam@x.org");
        assert!(!newer(&had, &said(None, 10), "sam@x.org"));
        assert!(!newer(&had, &said(None, 20), "sam@x.org"));
        assert!(!newer(&had, &said(Some(5), 10), "sam@x.org"));
        assert!(newer(&had, &said(None, 30), "sam@x.org"));
        assert!(newer(&had, &said(Some(5), 30), "sam@x.org"));
        assert!(newer(&had, &said(None, 10), "ada@x.org"));
        note(&mut had, &said(None, 10), "sam@x.org");
        note(&mut had, &said(None, 30), "sam@x.org");
        assert_eq!(had.len(), 1);
    }
}
