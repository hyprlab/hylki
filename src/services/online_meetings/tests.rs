use super::*;
use crate::calendar::edit::Span;
use crate::calendar::tree::Node;

const LINK: &str = "https://us02web.zoom.us/j/85012345678?pwd=a&from=b";

fn made() -> Made {
    Made {
        id: "85012345678".into(),
        shown_id: "850 1234 5678".into(),
        link: LINK.into(),
        passcode: "q1".into(),
    }
}

fn draft(location: &str, notes: &str) -> Draft {
    let day = chrono::NaiveDate::from_ymd_opt(2026, 11, 2).unwrap();
    let mut d = Draft::new(Span::AllDay { first: day, last: day });
    d.location = location.into();
    d.description = notes.into();
    d
}

fn put(d: &mut Draft) -> KeptMeeting {
    put_in(d, "Zoom", &MeetingAccount::default(), &made())
}

#[test]
fn a_meeting_goes_in_and_comes_out_leaving_the_text() {
    for (place, notes) in [
        ("", ""),
        ("Room 2", ""),
        ("", "Bring the plan.\nAnd coffee."),
        ("Room 2", "<b>Bring</b> the plan.<br>And coffee."),
    ] {
        let mut d = draft(place, notes);
        let kept = put(&mut d);
        assert_eq!(d.location, if place.is_empty() { LINK } else { place });
        assert!(d.description.contains("850 1234 5678") && d.description.starts_with(notes), "{}", d.description);
        assert_eq!(of_draft(&d, std::slice::from_ref(&kept)), Some(&kept));
        take_out(&mut d, &kept);
        assert_eq!((d.location.as_str(), d.description.as_str()), (place, notes));
        assert_eq!(of_draft(&d, &[kept]), None);
    }
}

#[test]
fn a_meeting_comes_out_of_notes_a_server_rewrote() {
    let mut d = draft("Room 2", "Plan");
    let kept = put(&mut d);
    d.description = format!(
        "<p>Plan</p><p>Join Zoom Meeting: <a href=\"{0}\">{0}</a></p>",
        LINK.replace('&', "&amp;")
    );
    take_out(&mut d, &kept);
    assert!(!mentions(&d.description, &kept) && d.description.contains("Plan"), "{}", d.description);
}

#[test]
fn another_meeting_is_not_taken_for_it() {
    let kept = put(&mut draft("", ""));
    assert!(!mentions("https://us02web.zoom.us/j/850123456789", &kept));
    assert!(mentions("(https://us02web.zoom.us/j/85012345678)", &kept));
    assert!(!mentions("anything", &KeptMeeting::default()));
}

#[test]
fn only_a_single_event_within_a_day_has_a_time() {
    let plan = |lines: &str| {
        let node = Node::parse(&format!("BEGIN:VEVENT\nUID:1\nSUMMARY: Sync \n{lines}END:VEVENT\n")).unwrap();
        Plan::of(&Comp::read(&node).unwrap(), &mut Zones::default())
    };
    let single = plan("DTSTART:20261101T090000Z\nDTEND:20261101T094500Z\n");
    assert_eq!((single.topic.as_str(), single.time), ("Sync", Some((1_793_523_600, 45))));
    assert_eq!(plan("DTSTART:20261101T090000Z\nDTEND:20261101T090000Z\n").time, Some((1_793_523_600, 1)));
    assert_eq!(plan("DTSTART:20261101T090000Z\nDTEND:20261101T094500Z\nRRULE:FREQ=DAILY\n").time, None);
    assert_eq!(plan("DTSTART:20261101T090000Z\nDTEND:20261103T094500Z\n").time, None);
    assert_eq!(plan("DTSTART;VALUE=DATE:20261101\nDTEND;VALUE=DATE:20261102\n").time, None);
    let mut kept = KeptMeeting::default();
    single.note_in(&mut kept);
    assert_eq!(Plan::last(&kept), single);
}
