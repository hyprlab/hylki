use super::*;
use crate::calendar::Words;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

/// Thursday 10 December 2026.
fn today() -> NaiveDate {
    d(2026, 12, 10)
}

fn todo(uid: &str, body: &str) -> String {
    format!("BEGIN:VTODO\nUID:{uid}\nSUMMARY:{uid}\n{body}END:VTODO\n")
}

fn comp(body: &str) -> Comp {
    Comp::read(&Node::parse(&todo("t", body)).unwrap()).unwrap()
}

fn arranged(objects: &[String]) -> Arranged {
    let mut zones = Zones::default();
    let book = Book::read(objects, &mut zones);
    arrange(read("list", &book, &mut zones), today())
}

fn shape(a: &Arranged) -> Vec<(Section, Vec<(String, usize)>)> {
    a.open
        .iter()
        .map(|(s, rows)| {
            (*s, rows.iter().map(|(t, depth)| (t.key.uid.clone(), *depth)).collect())
        })
        .collect()
}

fn row(uid: &str, depth: usize) -> (String, usize) {
    (uid.to_string(), depth)
}

#[test]
fn tasks_go_under_when_they_are_due() {
    let a = arranged(&[
        todo("later", "DUE;VALUE=DATE:20261217\n"),
        todo("none", ""),
        todo("week", "DUE;VALUE=DATE:20261216\n"),
        todo("today", "DUE;VALUE=DATE:20261210\n"),
        todo("late", "DUE;VALUE=DATE:20261209\n"),
        todo("tomorrow", "DUE;VALUE=DATE:20261211\n"),
        todo("old", "STATUS:COMPLETED\nCOMPLETED:20261201T090000Z\n"),
        todo("new", "STATUS:COMPLETED\nCOMPLETED:20261205T090000Z\n"),
    ]);
    assert_eq!(
        shape(&a),
        [
            (Section::Overdue, vec![row("late", 0)]),
            (Section::Today, vec![row("today", 0)]),
            (Section::Tomorrow, vec![row("tomorrow", 0)]),
            (Section::Week, vec![row("week", 0)]),
            (Section::Later, vec![row("later", 0)]),
            (Section::Undated, vec![row("none", 0)]),
        ]
    );
    let done: Vec<&str> = a.done.iter().map(|t| t.key.uid.as_str()).collect();
    assert_eq!(done, ["new", "old"]);
}

#[test]
fn googles_order_holds_within_a_day() {
    let a = arranged(&[
        todo("a", "X-EVOLUTION-GTASKS-POSITION:00000000000000000002\n"),
        todo("b", "X-EVOLUTION-GTASKS-POSITION:00000000000000000001\n"),
    ]);
    assert_eq!(shape(&a), [(Section::Undated, vec![row("b", 0), row("a", 0)])]);
}

#[test]
fn steps_stay_under_their_task_unless_due_another_time() {
    let a = arranged(&[
        todo("trip", "DUE;VALUE=DATE:20261211\n"),
        todo("pack", "RELATED-TO:trip\n"),
        todo("socks", "RELATED-TO;RELTYPE=PARENT:pack\n"),
        todo("tickets", "RELATED-TO:trip\nDUE;VALUE=DATE:20261210\n"),
        todo("sibling", "RELATED-TO;RELTYPE=SIBLING:trip\n"),
        todo("orphan", "RELATED-TO:gone\n"),
    ]);
    assert_eq!(
        shape(&a),
        [
            (Section::Today, vec![row("tickets", 0)]),
            (Section::Tomorrow, vec![row("trip", 0), row("pack", 1), row("socks", 2)]),
            (Section::Undated, vec![row("orphan", 0), row("sibling", 0)]),
        ]
    );
}

#[test]
fn tasks_that_are_each_others_steps_are_still_listed() {
    let a = arranged(&[todo("a", "RELATED-TO:b\n"), todo("b", "RELATED-TO:a\n")]);
    let n: usize = a.open.iter().map(|(_, rows)| rows.len()).sum();
    assert_eq!(n, 2);
}

#[test]
fn every_step_below_a_task_is_found() {
    let mut zones = Zones::default();
    let book = Book::read(
        &[
            todo("a", ""),
            todo("b", "RELATED-TO:a\n"),
            todo("c", "RELATED-TO:b\n"),
            todo("other", ""),
        ],
        &mut zones,
    );
    let mut uids: Vec<String> = steps(&book, "a").iter().map(|c| c.uid.clone()).collect();
    uids.sort();
    assert_eq!(uids, ["b", "c"]);
}

#[test]
fn completing_and_reopening_keep_the_rest() {
    let c = comp("DUE;VALUE=DATE:20261210\nX-EVOLUTION-GTASKS-POSITION:7\nSTATUS:NEEDS-ACTION\n");
    let mut zones = Zones::default();
    let done = complete(&c, false, today(), &mut zones);
    assert_eq!(done.text("STATUS"), "COMPLETED");
    assert!(!done.text("COMPLETED").is_empty());
    assert_eq!(done.text("X-EVOLUTION-GTASKS-POSITION"), "7");
    assert_eq!(done.text("SEQUENCE"), "1");
    let again = reopen(&Comp::read(&done).unwrap());
    assert_eq!(again.text("STATUS"), "NEEDS-ACTION");
    assert!(again.prop("COMPLETED").is_none());
    assert!(again.prop("PERCENT-COMPLETE").is_none());
    assert_eq!(again.text("DUE"), "20261210");
}

#[test]
fn a_repeating_task_moves_on() {
    let mut zones = Zones::default();
    let c = comp("DTSTART;VALUE=DATE:20261208\nDUE;VALUE=DATE:20261210\nRRULE:FREQ=WEEKLY;COUNT=3\n");
    let n = complete(&c, false, today(), &mut zones);
    assert_eq!(n.text("STATUS"), "NEEDS-ACTION");
    assert_eq!(n.text("DTSTART"), "20261215");
    assert_eq!(n.text("DUE"), "20261217");
    assert!(n.text("RRULE").contains("COUNT=2"), "{}", n.text("RRULE"));
    // The server that moves a repeating task on is left to it.
    assert_eq!(complete(&c, true, today(), &mut zones).text("STATUS"), "COMPLETED");
    // The last time is the end of it.
    let last = comp("DUE;VALUE=DATE:20261210\nRRULE:FREQ=WEEKLY;COUNT=1\n");
    assert_eq!(complete(&last, false, today(), &mut zones).text("STATUS"), "COMPLETED");
}

#[test]
fn a_repeating_task_long_overdue_skips_to_today() {
    let mut zones = Zones::default();
    let c = comp("DUE;VALUE=DATE:20261205\nRRULE:FREQ=DAILY\n");
    assert_eq!(complete(&c, false, today(), &mut zones).text("DUE"), "20261210");
    let c = comp("DUE;VALUE=DATE:20261205\nRRULE:FREQ=DAILY\nEXDATE;VALUE=DATE:20261210\n");
    assert_eq!(complete(&c, false, today(), &mut zones).text("DUE"), "20261211");
    let c = comp("DUE;VALUE=DATE:20240229\nRRULE:FREQ=YEARLY\n");
    assert_eq!(complete(&c, false, today(), &mut zones).text("DUE"), "20280229");
}

#[test]
fn a_daily_task_catches_up_to_today_in_the_panels_zone() {
    let mut zones = Zones::default();
    for hour in [0, 1, 16, 23] {
        let c = comp(&format!("DUE:20261205T{hour:02}3000Z\nRRULE:FREQ=DAILY\n"));
        let n = complete(&c, false, today(), &mut zones);
        let updated = Comp::read(&n).unwrap();
        let due = updated.due.as_ref().unwrap();
        assert_eq!(local_day(zones.unix(due)), today(), "{hour}:30 UTC");
        assert_eq!(due.wall().time(), c.due.as_ref().unwrap().wall().time());
    }
}

#[test]
fn an_edit_changes_only_what_was_edited() {
    let mut zones = Zones::default();
    let c = comp("DUE;TZID=Europe/Paris:20261210T170000\nDTSTART;TZID=Europe/Paris:20261209T090000\nPRIORITY:1\n");
    let was = local_day(zones.unix(c.due.as_ref().unwrap()));
    let n = edit(&c, "t", "", Some(was), &mut zones);
    assert_eq!(n.text("DUE"), "20261210T170000");
    let n = edit(&c, "New name", "A note", Some(was + Duration::days(2)), &mut zones);
    assert_eq!(n.text("SUMMARY"), "New name");
    assert_eq!(n.text("DESCRIPTION"), "A note");
    // Its time and its zone stay.
    assert_eq!(n.text("DUE"), "20261212T170000");
    assert_eq!(n.prop("DUE").unwrap().param("TZID"), Some("Europe/Paris"));
    assert_eq!(n.text("DTSTART"), "20261209T090000");
    assert_eq!(n.text("PRIORITY"), "1");
    // Due before it started, it starts when it is due.
    let n = edit(&c, "t", "", Some(was - Duration::days(3)), &mut zones);
    assert_eq!(n.text("DUE"), "20261207T170000");
    assert_eq!(n.text("DTSTART"), "20261207T090000");
    assert_eq!(n.prop("DTSTART").unwrap().param("TZID"), Some("Europe/Paris"));
}

#[test]
fn a_moved_deadline_limits_the_start_in_its_own_zone() {
    let mut zones = Zones::default();
    // The same UTC deadline falls on different days in these two start zones.
    for (zone, expected) in [
        ("Asia/Tokyo", "20261207T090000"),
        ("America/Los_Angeles", "20261206T090000"),
    ] {
        let c = comp(&format!(
            "DUE:20261210T030000Z\nDTSTART;TZID={zone}:20261209T090000\n"
        ));
        let was = local_day(zones.unix(c.due.as_ref().unwrap()));
        let n = edit(&c, "t", "", Some(was - Duration::days(3)), &mut zones);
        assert_eq!(n.text("DUE"), "20261207T030000Z");
        assert_eq!(n.text("DTSTART"), expected, "{zone}");
        assert_eq!(n.prop("DTSTART").unwrap().param("TZID"), Some(zone));
    }
}

#[test]
fn a_due_day_comes_and_goes() {
    let mut zones = Zones::default();
    let n = edit(&comp(""), "t", "", Some(today()), &mut zones);
    assert_eq!(n.prop("DUE").unwrap().param("VALUE"), Some("DATE"));
    assert_eq!(n.text("DUE"), "20261210");
    let c = comp("DTSTART;VALUE=DATE:20261210\nDUE;VALUE=DATE:20261210\nRRULE:FREQ=DAILY\n");
    let n = edit(&c, "t", "", None, &mut zones);
    for name in ["DUE", "DTSTART", "RRULE"] {
        assert!(n.prop(name).is_none(), "{name}");
    }
}

#[test]
fn a_task_for_another_list_leaves_the_old_one_behind() {
    let c = comp("RELATED-TO:p\nX-EVOLUTION-GTASKS-POSITION:7\nPRIORITY:1\n");
    let n = for_another_list(&c.node);
    assert_ne!(n.text("UID"), "t");
    assert!(n.prop("RELATED-TO").is_none());
    assert!(n.prop("X-EVOLUTION-GTASKS-POSITION").is_none());
    assert_eq!(n.text("PRIORITY"), "1");
}

#[test]
fn a_typed_line_gives_its_date() {
    let words = Words::english(false);
    let t = |s: &str| typed(s, &words, today());
    assert_eq!(t("Buy milk"), ("Buy milk".into(), None));
    assert_eq!(t("Pay rent on Friday"), ("Pay rent".into(), Some(d(2026, 12, 11))));
    // A time has no place in the due date, so the words stay.
    assert_eq!(
        t("Call Sam tomorrow at 3pm"),
        ("Call Sam tomorrow at 3pm".into(), Some(d(2026, 12, 11)))
    );
    assert_eq!(t("tomorrow").0, "tomorrow");
}

#[test]
fn a_task_does_not_start_after_an_early_deadline() {
    let mut zones = Zones::default();
    for start in ["20261209T090000", "20261207T090000"] {
        let c = comp(&format!(
            "DUE;TZID=Asia/Tokyo:20261210T030000\nDTSTART;TZID=Asia/Tokyo:{start}\n"
        ));
        let was = local_day(zones.unix(c.due.as_ref().unwrap()));
        let n = edit(&c, "t", "", Some(was - Duration::days(3)), &mut zones);
        assert_eq!(n.text("DUE"), "20261207T030000");
        assert_eq!(n.text("DTSTART"), "20261206T090000");
    }
}

#[test]
fn editing_the_due_day_keeps_the_selected_local_date() {
    let mut zones = Zones::default();
    for body in [
        "DUE;TZID=Europe/Paris:20260328T163000\n",
        "DTSTART;TZID=Europe/Paris:20260328T163000\nRRULE:FREQ=DAILY\n",
        "DTSTART;TZID=Europe/Paris:20260326T163000\n",
        "DUE;TZID=Europe/Paris:20261024T163000\n",
    ] {
        let c = comp(body);
        let source = shown_due(&c).or(c.start.as_ref()).unwrap();
        let day = local_day(zones.unix(source)) + Duration::days(1);
        let n = edit(&c, "t", "", Some(day), &mut zones);
        let edited = Comp::read(&n).unwrap();
        let due = shown_due(&edited).unwrap();
        assert_eq!(local_day(zones.unix(due)), day, "{body}");
        // At the end of summer time, 16:30 in Paris can skip a
        // whole local date. Keep the displayed time in that case.
        if due.wall().time() != source.wall().time() {
            assert_eq!(
                local_wall(zones.unix(due)).time(),
                local_wall(zones.unix(source)).time(),
                "{body}"
            );
        }
    }
}
