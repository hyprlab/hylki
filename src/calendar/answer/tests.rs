use super::*;
use crate::calendar::files::apply_to;
use crate::calendar::model::Book;
use crate::calendar::time::day_start;
use chrono::NaiveDate;

const MASTER: &str = "BEGIN:VEVENT\nUID:m\nSEQUENCE:2\nSUMMARY:Sync\n\
    DTSTART;TZID=Europe/Paris:20261102T090000\nDTEND;TZID=Europe/Paris:20261102T093000\n\
    RRULE:FREQ=WEEKLY\nORGANIZER:mailto:ada@x.org\nATTENDEE;PARTSTAT=ACCEPTED:mailto:ada@x.org\n\
    ATTENDEE;PARTSTAT=ACCEPTED;RSVP=TRUE:mailto:Me@x.org\nEND:VEVENT\n";
/// 23 November, moved to the 24th.
const MOVED: &str = "BEGIN:VEVENT\nUID:m\nSEQUENCE:3\nSUMMARY:Sync\n\
    RECURRENCE-ID;TZID=Europe/Paris:20261123T090000\n\
    DTSTART;TZID=Europe/Paris:20261124T090000\nDTEND;TZID=Europe/Paris:20261124T093000\n\
    ORGANIZER:mailto:ada@x.org\nATTENDEE;PARTSTAT=TENTATIVE:mailto:me@x.org\nEND:VEVENT\n";

fn me() -> Vec<String> {
    vec!["me@x.org".into()]
}

fn day(m: u32, d: u32) -> i64 {
    day_start(NaiveDate::from_ymd_opt(2026, m, d).unwrap())
}

/// Each day of the series up to 15 December with the user's standing.
fn standings(nodes: &[Node]) -> Vec<(String, String)> {
    let mut zones = Zones::default();
    let book = Book::read(&nodes.iter().map(Node::write).collect::<Vec<_>>(), &mut zones);
    let mut occ = book.occurrences("c", &mut zones, day(11, 1), day(12, 15));
    occ.sort_by_key(|o| o.start);
    occ.iter()
        .map(|o| {
            (
                o.first_day.format("%m%d").to_string(),
                o.comp.my_status(&me()).unwrap_or_default().to_string(),
            )
        })
        .collect()
}

/// Answer the occurrence on `on`, today being 10 November: what the
/// calendar then holds, and the answer.
fn given(events: &[&str], on: (u32, u32), status: &str, scope: Scope) -> (Vec<Node>, Answer) {
    let mut zones = Zones::default();
    let book = Book::read(&events.iter().map(|e| e.to_string()).collect::<Vec<_>>(), &mut zones);
    let occ = book
        .occurrences("c", &mut zones, day(on.0, on.1), day(on.0, on.1) + 86_400)
        .remove(0);
    let a = answer(&occ, &book.series["m"], &me(), status, scope, day(11, 10), &mut zones);
    let mut nodes: Vec<Node> = events.iter().map(|e| Node::parse(e).unwrap()).collect();
    apply_to(&mut nodes, &a.changes);
    (nodes, a)
}

fn told(a: &Answer) -> Vec<(&str, &str)> {
    a.reply
        .events
        .iter()
        .map(|e| (e.occurrence.rsplit(':').next().unwrap_or_default(), e.status.as_str()))
        .collect()
}

fn with(changed: &[(&str, &str)], rest: &str) -> Vec<(String, String)> {
    ["1102", "1109", "1116", "1123", "1130", "1207", "1214"]
        .iter()
        .map(|d| {
            let s = changed.iter().find(|(c, _)| c == d).map_or(rest, |(_, s)| s);
            (d.to_string(), s.to_string())
        })
        .collect()
}

#[test]
fn one_occurrence_is_answered_alone() {
    let (nodes, a) = given(&[MASTER], (11, 16), "DECLINED", Scope::This);
    assert_eq!(standings(&nodes), with(&[("1116", "DECLINED")], "ACCEPTED"));
    assert_eq!(a.address, "Me@x.org");
    assert_eq!(a.changes.len(), 1);
    // At its own time, not the first one's.
    let text = nodes[1].write();
    assert!(text.contains("DTSTART;TZID=Europe/Paris:20261116T090000"), "{text}");
    assert!(text.contains("DTEND;TZID=Europe/Paris:20261116T093000"), "{text}");
    assert!(!text.contains("RRULE"), "{text}");
    // The organizer is told which one, in its zone.
    assert_eq!(
        a.reply.events,
        vec![Answered {
            occurrence: "RECURRENCE-ID;TZID=Europe/Paris:20261116T090000".into(),
            sequence: 2,
            status: "DECLINED".into(),
        }]
    );
    assert_eq!(a.reply.zones.len(), 1);
}

#[test]
fn a_changed_occurrence_keeps_its_change() {
    let (nodes, a) = given(&[MASTER, MOVED], (11, 24), "DECLINED", Scope::This);
    assert_eq!(nodes.len(), 2);
    assert_eq!(nodes[0], Node::parse(MASTER).unwrap());
    assert!(nodes[1].write().contains("DTSTART;TZID=Europe/Paris:20261124T090000"));
    assert_eq!(told(&a), [("20261123T090000", "DECLINED")]);
    assert_eq!(a.reply.events[0].sequence, 3);
}

#[test]
fn every_occurrence_takes_the_answer_the_changed_ones_too() {
    let (nodes, a) = given(&[MASTER, MOVED], (11, 16), "DECLINED", Scope::All);
    assert!(standings(&nodes).iter().all(|(_, s)| s == "DECLINED"));
    assert_eq!(nodes.len(), 2);
    assert_eq!(told(&a), [("", "DECLINED"), ("20261123T090000", "DECLINED")]);
}

#[test]
fn from_one_on_leaves_those_before_as_they_were() {
    let (nodes, a) = given(&[MASTER], (11, 30), "DECLINED", Scope::ThisAndFuture);
    let kept = [("1102", "ACCEPTED"), ("1109", "ACCEPTED"), ("1116", "ACCEPTED"), ("1123", "ACCEPTED")];
    assert_eq!(standings(&nodes), with(&kept, "DECLINED"));
    // Still the organizer's one meeting.
    assert!(nodes.iter().all(|n| n.text("UID") == "m"));
    assert!(!nodes[0].text("RRULE").contains("UNTIL"));
    // The series last, so a server sees no change in those before it.
    assert!(matches!(a.changes.last(), Some(Change::Replace(n)) if n.prop("RECURRENCE-ID").is_none()));
    // Of those kept, the two still to come are named to the organizer.
    assert_eq!(
        told(&a),
        [("", "DECLINED"), ("20261116T090000", "ACCEPTED"), ("20261123T090000", "ACCEPTED")]
    );
}

#[test]
fn from_one_on_with_changed_occurrences_on_either_side() {
    let (nodes, a) = given(&[MASTER, MOVED], (11, 30), "DECLINED", Scope::ThisAndFuture);
    let before = standings(&nodes);
    assert!(before.contains(&("1124".into(), "TENTATIVE".into())), "{before:?}");
    assert!(told(&a).contains(&("20261123T090000", "TENTATIVE")));
    let (nodes, a) = given(&[MASTER, MOVED], (11, 16), "DECLINED", Scope::ThisAndFuture);
    let after = standings(&nodes);
    assert!(after.contains(&("1124".into(), "DECLINED".into())), "{after:?}");
    assert!(after.contains(&("1109".into(), "ACCEPTED".into())), "{after:?}");
    assert_eq!(told(&a), [("", "DECLINED"), ("20261123T090000", "DECLINED")]);
}

#[test]
fn from_the_first_on_is_all_of_them() {
    let (nodes, a) = given(&[MASTER], (11, 2), "TENTATIVE", Scope::ThisAndFuture);
    assert_eq!(nodes.len(), 1);
    assert_eq!(told(&a), [("", "TENTATIVE")]);
}

#[test]
fn a_long_past_is_not_written_out_whole() {
    let daily = MASTER
        .replace("FREQ=WEEKLY", "FREQ=DAILY")
        .replace("20261102", "20200102");
    let (_, a) = given(&[&daily], (11, 30), "DECLINED", Scope::ThisAndFuture);
    assert_eq!(a.changes.len(), KEPT + 1);
    assert!(matches!(&a.changes[KEPT - 1], Change::Replace(n) if n.text("RECURRENCE-ID") == "20261129T090000"));
}

#[test]
fn an_occurrence_invited_to_without_its_series_is_named() {
    let (nodes, a) = given(&[MOVED], (11, 24), "ACCEPTED", Scope::All);
    assert_eq!(nodes.len(), 1);
    assert_eq!(told(&a), [("20261123T090000", "ACCEPTED")]);
}

#[test]
fn the_reply_names_each_occurrence_once_with_one_attendee() {
    let (_, a) = given(&[MASTER], (11, 23), "DECLINED", Scope::ThisAndFuture);
    let invite = crate::models::Invite {
        uid: "m".into(),
        ..Default::default()
    };
    let text = crate::mail::invite::reply_to(&invite, &a.reply, "", &a.address);
    let doc = Node::parse(&text).unwrap();
    assert_eq!(doc.text("METHOD"), "REPLY");
    let names: Vec<&str> = doc.children.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["VTIMEZONE", "VEVENT", "VEVENT"]);
    assert!(doc.children[1..].iter().all(|e| e.all("ATTENDEE").len() == 1));
}

/// Answer those from `on` on one by one, as on Google.
fn one_by_one(events: &[&str], on: (u32, u32), status: &str, now: i64) -> (Vec<Node>, Answer, Following) {
    let mut zones = Zones::default();
    let book = Book::read(&events.iter().map(|e| e.to_string()).collect::<Vec<_>>(), &mut zones);
    let occ = book
        .occurrences("c", &mut zones, day(on.0, on.1), day(on.0, on.1) + 86_400)
        .remove(0);
    let f = following(&occ, &book, &me(), status, now, &mut zones);
    let a = each(&f.occs, &book.series["m"], &me(), status, now, &mut zones);
    let mut nodes: Vec<Node> = events.iter().map(|e| Node::parse(e).unwrap()).collect();
    apply_to(&mut nodes, &a.changes);
    (nodes, a, f)
}

#[test]
fn one_by_one_the_series_keeps_its_answer() {
    let ends = MASTER.replace("FREQ=WEEKLY", "FREQ=WEEKLY;COUNT=7");
    let (nodes, a, f) = one_by_one(&[&ends], (11, 30), "DECLINED", day(11, 10));
    let late = [("1130", "DECLINED"), ("1207", "DECLINED"), ("1214", "DECLINED")];
    assert_eq!(standings(&nodes), with(&late, "ACCEPTED"));
    assert_eq!(nodes[0], Node::parse(&ends).unwrap());
    // Google drops an occurrence written with the series' own answer.
    assert!(a.changes.iter().all(
        |c| matches!(c, Change::Replace(n) if n.prop("RECURRENCE-ID").is_some() && n.write().contains("PARTSTAT=DECLINED"))
    ));
    assert_eq!(told(&a).len(), 3);
    assert_eq!(f.until, None);
}

#[test]
fn one_by_one_leaves_out_those_with_the_answer_already() {
    let ends = MASTER.replace("FREQ=WEEKLY", "FREQ=WEEKLY;COUNT=7");
    // Only the moved one, on the 24th, stood apart.
    let (nodes, a, f) = one_by_one(&[&ends, MOVED], (11, 16), "ACCEPTED", day(11, 10));
    assert!(standings(&nodes).iter().all(|(_, s)| s == "ACCEPTED"));
    assert_eq!(told(&a), [("20261116T090000", "ACCEPTED"), ("20261123T090000", "ACCEPTED")]);
    assert_eq!(f.until, None);
}

#[test]
fn one_by_one_says_where_it_stops() {
    let daily = MASTER.replace("FREQ=WEEKLY", "FREQ=DAILY");
    let (_, a, f) = one_by_one(&[&daily], (11, 30), "DECLINED", day(11, 10));
    assert_eq!(a.changes.len(), FOLLOWING);
    assert_eq!(f.until, Some(f.occs[FOLLOWING - 1].start));
    // Few enough, but it goes on for longer than is looked ahead.
    let monthly = MASTER.replace("FREQ=WEEKLY", "FREQ=MONTHLY");
    let (_, a, f) = one_by_one(&[&monthly], (12, 2), "DECLINED", day(11, 10));
    assert!(a.changes.len() < FOLLOWING);
    assert!(f.until.is_some());
}

#[test]
fn one_by_one_from_a_past_one_answers_those_since_too() {
    let daily = MASTER.replace("FREQ=WEEKLY", "FREQ=DAILY");
    let now = day(12, 15);
    let (_, a, f) = one_by_one(&[&daily], (11, 3), "DECLINED", now);
    let (over, coming): (Vec<&Occ>, Vec<&Occ>) = f.occs.iter().partition(|o| o.end <= now);
    // 3 November to 14 December, none left out.
    assert_eq!((over.len(), coming.len()), (42, FOLLOWING - 1));
    assert!(f.occs.windows(2).all(|w| w[1].start - w[0].start == 86_400));
    // Of those over, the organizer hears only of the one that was picked.
    assert_eq!(told(&a).len(), FOLLOWING);
    assert_eq!(told(&a)[0].0, "20261103T090000");
}
