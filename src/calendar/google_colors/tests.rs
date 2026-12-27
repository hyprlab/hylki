use super::*;
use crate::calendar::store::CalKind;

fn cal(uid: &str) -> CalInfo {
    CalInfo {
        uid: uid.into(),
        name: "Ann".into(),
        own_name: "Ann".into(),
        account: None,
        address: None,
        color: "#3584e4".into(),
        writable: true,
        tasks: false,
        kind: CalKind::Remote,
        parent: String::new(),
        drops_event_color: Some("Google".into()),
        repeats_tasks: false,
    }
}

const SERIES: &str = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:s@google.com\r\nDTSTART:20261201T100000Z\r\n\
    DTEND:20261201T110000Z\r\nRRULE:FREQ=DAILY\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:s@google.com\r\n\
    RECURRENCE-ID:20261203T100000Z\r\nDTSTART:20261203T120000Z\r\nDTEND:20261203T130000Z\r\n\
    COLOR:tomato\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

fn node(extra: &str) -> super::super::tree::Node {
    super::super::tree::Node::parse(&format!(
        "BEGIN:VEVENT\r\nUID:s@google.com\r\nDTSTART:20261201T100000Z\r\n{extra}END:VEVENT\r\n"
    ))
    .unwrap()
}

/// `cal` as Google answers for it, with the series in Tomato.
fn known(uid: &str) -> CalInfo {
    let mut colors = Colors::default();
    colors.read(&json!({"id": "s", "iCalUID": "s@google.com", "colorId": "11"}));
    state().calendars.insert(uid.into(), colors);
    cal(uid)
}

#[test]
fn a_color_goes_to_googles_closest() {
    for (i, c) in PALETTE.iter().enumerate() {
        assert_eq!(nearest_id(c), Some((i + 1).to_string()));
    }
    assert_eq!(nearest("tomato"), Some("#f4511e"));
    assert_eq!(nearest("no color"), None);
    assert_eq!((hex("11"), hex("0"), hex("12")), (Some("#d50000"), None, None));
}

#[test]
fn a_calendars_id_is_read_from_its_address() {
    assert_eq!(calendar_id("/caldav/v2/ann%40gmail.com/events/").as_deref(), Some("ann@gmail.com"));
    assert_eq!(calendar_id("/caldav/v2/ann@gmail.com/events").as_deref(), Some("ann@gmail.com"));
    assert_eq!(calendar_id("/dav/ann/"), None);
}

#[test]
fn an_answer_is_taken_in_event_by_event() {
    let mut c = Colors::default();
    c.read(&json!({"id": "a", "iCalUID": "a@google.com", "colorId": "3"}));
    c.read(&json!({"id": "b_1", "iCalUID": "b@google.com", "colorId": "5", "recurringEventId": "b",
        "originalStartTime": {"dateTime": "2026-12-03T11:00:00+01:00"}}));
    c.read(&json!({"id": "d_1", "iCalUID": "d@google.com", "colorId": "7", "recurringEventId": "d",
        "originalStartTime": {"date": "2026-12-03"}}));
    let moment = chrono::DateTime::parse_from_rfc3339("2026-12-03T10:00:00Z").unwrap().timestamp();
    assert_eq!(c.of("a@google.com", ""), Some("3"));
    assert_eq!(c.of("b@google.com", &moment.to_string()), Some("5"));
    assert_eq!(c.of("b@google.com", ""), None);
    assert_eq!(c.of("d@google.com", "20261203"), Some("7"));
    // Its color taken off, and an event deleted, which comes as its id.
    c.read(&json!({"id": "a", "iCalUID": "a@google.com"}));
    c.read(&json!({"id": "d_1", "status": "cancelled"}));
    assert_eq!(c.events.len(), 1);
}

#[test]
fn events_are_painted_as_google_has_them() {
    let cal = known("paint");
    let mut zones = Zones::default();
    let mut book = Book::read(&[SERIES.to_string()], &mut zones);
    paint(&cal, &mut book, &mut zones);
    let s = &book.series["s@google.com"];
    let master = s.master.as_ref().unwrap();
    assert_eq!(master.color.as_deref(), Some("#d50000"));
    assert_eq!(master.node.text("COLOR"), "#d50000", "written back with the event");
    // A color only this computer has is not Google's.
    assert_eq!(s.changed[0].color, None);
    assert_eq!(s.changed[0].node.text("COLOR"), "");
}

#[test]
fn a_calendar_google_did_not_answer_for_stays_as_it_is() {
    let mut zones = Zones::default();
    let mut book = Book::read(&[SERIES.to_string()], &mut zones);
    paint(&cal("unknown"), &mut book, &mut zones);
    assert_eq!(book.series["s@google.com"].changed[0].color.as_deref(), Some("tomato"));
    assert!(plan(&cal("unknown"), &[Change::Create(node("COLOR:#d50000\r\n"))]).0.is_empty());
}

#[test]
fn only_a_color_that_changes_is_set() {
    let cal = known("plan");
    let asks = |change: Change| {
        let p = plan(&cal, &[change]);
        p.drop_pending();
        p.0.into_iter().next().map(|w| (w.key.2, w.color))
    };
    let one = "RECURRENCE-ID;VALUE=DATE:20261203\r\n";
    assert_eq!(asks(Change::Replace(node("COLOR:#d50000\r\n"))), None);
    assert_eq!(asks(Change::Replace(node("COLOR:#7986cb\r\n"))), Some((String::new(), Some("1".into()))));
    assert_eq!(asks(Change::Replace(node(""))), Some((String::new(), None)));
    assert_eq!(asks(Change::Create(node(""))), None);
    assert_eq!(asks(Change::Create(node("COLOR:#d50000\r\n"))), Some((String::new(), Some("11".into()))));
    // One date of a red series back in the calendar's color.
    assert_eq!(asks(Change::Replace(node(one))), Some(("20261203".into(), None)));
    assert_eq!(asks(Change::Remove { uid: "s@google.com".into() }), None);
}

#[test]
fn a_color_being_set_shows_until_google_has_it() {
    let cal = known("pending");
    let p = plan(&cal, &[Change::Replace(node("COLOR:#7986cb\r\n"))]);
    let color = || {
        let mut zones = Zones::default();
        let mut book = Book::read(&[SERIES.to_string()], &mut zones);
        paint(&cal, &mut book, &mut zones);
        book.series["s@google.com"].master.as_ref().unwrap().color.clone()
    };
    assert_eq!(color().as_deref(), Some("#7986cb"));
    p.drop_pending();
    assert_eq!(color().as_deref(), Some("#d50000"));
}

#[test]
fn a_busy_google_is_not_a_refusal() {
    let body = |reason: &str| json!({"error": {"message": "no", "errors": [{"reason": reason}]}}).to_string();
    assert!(matches!(status_failure(403, &body("rateLimitExceeded")), Failure::Failed(_)));
    assert!(matches!(status_failure(403, &body("accessNotConfigured")), Failure::Refused(_)));
    assert!(matches!(status_failure(404, ""), Failure::Refused(_)));
    assert!(matches!(status_failure(401, ""), Failure::Failed(_)));
    assert!(matches!(status_failure(410, ""), Failure::Expired));
}

/// A stand-in for Google: gives `answers` one by one, and the requests it
/// got (the request line, then the body).
fn google(answers: Vec<(u16, Value)>) -> (Calendar, std::thread::JoinHandle<Vec<(String, String)>>) {
    use std::io::{BufRead, BufReader, Read, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/cal/events", server.local_addr().unwrap());
    let got = std::thread::spawn(move || {
        let mut got = Vec::new();
        for (code, answer) in answers {
            let (stream, _) = server.accept().unwrap();
            let mut from = BufReader::new(&stream);
            let (mut first, mut long) = (String::new(), 0);
            from.read_line(&mut first).unwrap();
            loop {
                let mut line = String::new();
                from.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    long = n.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; long];
            from.read_exact(&mut body).unwrap();
            let text = answer.to_string();
            write!(
                &stream,
                "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            )
            .unwrap();
            got.push((first, String::from_utf8(body).unwrap()));
        }
        got
    });
    (Calendar { url, token: "t".into() }, got)
}

#[test]
fn a_color_is_set_on_the_event_and_kept() {
    let cal = known("set");
    let (google, got) = google(vec![
        (200, json!({"items": [{"id": "s", "iCalUID": "s@google.com", "colorId": "11"}]})),
        (200, json!({"id": "s", "iCalUID": "s@google.com", "colorId": "1"})),
    ]);
    let p = plan(&cal, &[Change::Replace(node("COLOR:#7986cb\r\n"))]);
    google.set(&cal.uid, &p.0[0]).unwrap();
    p.drop_pending();
    let got = got.join().unwrap();
    assert!(got[0].0.starts_with("GET /cal/events?iCalUID=s%40google.com&"), "{}", got[0].0);
    assert!(got[1].0.starts_with("PATCH /cal/events/s?sendUpdates=none&"), "{}", got[1].0);
    assert_eq!(got[1].1, r#"{"colorId":"1"}"#);
    assert_eq!(state().calendars["set"].of("s@google.com", ""), Some("1"));
}

/// One date of a series that differs from it in nothing yet is looked up by
/// its start, and loses the series' color with a null.
#[test]
fn a_color_is_taken_off_one_date() {
    let cal = known("one-date");
    let (google, got) = google(vec![
        (200, json!({"items": [{"id": "s", "iCalUID": "s@google.com", "colorId": "11"}]})),
        (200, json!({"items": [{"id": "s_3", "iCalUID": "s@google.com", "colorId": "11", "recurringEventId": "s",
            "originalStartTime": {"dateTime": "2026-12-03T10:00:00Z"}}]})),
        (200, json!({"id": "s_3", "iCalUID": "s@google.com", "recurringEventId": "s",
            "originalStartTime": {"dateTime": "2026-12-03T10:00:00Z"}})),
    ]);
    let p = plan(&cal, &[Change::Replace(node("RECURRENCE-ID:20261203T100000Z\r\n"))]);
    google.set(&cal.uid, &p.0[0]).unwrap();
    p.drop_pending();
    let got = got.join().unwrap();
    assert!(
        got[1].0.starts_with("GET /cal/events/s/instances?originalStart=2026-12-03T10%3A00%3A00%2B00%3A00&"),
        "{}",
        got[1].0
    );
    assert!(got[2].0.starts_with("PATCH /cal/events/s_3?"), "{}", got[2].0);
    assert_eq!(got[2].1, r#"{"colorId":null}"#);
}

#[test]
fn changes_are_read_page_by_page_and_afresh_once_too_old() {
    let old = Colors {
        token: "old".into(),
        events: HashMap::from([(
            "gone".to_string(),
            Colored {
                uid: "gone@google.com".into(),
                rid: String::new(),
                color: "2".into(),
            },
        )]),
    };
    let (google, got) = google(vec![
        (410, json!({})),
        (200, json!({"items": [{"id": "a", "iCalUID": "a@google.com", "colorId": "3"}], "nextPageToken": "p 2"})),
        (200, json!({"items": [{"id": "b", "iCalUID": "b@google.com"}], "nextSyncToken": "new"})),
    ]);
    let now = google.changes(old).unwrap();
    let got = got.join().unwrap();
    assert!(got[0].0.contains("&syncToken=old "), "{}", got[0].0);
    assert!(!got[1].0.contains("syncToken="), "{}", got[1].0);
    assert!(got[2].0.contains("&pageToken=p%202 "), "{}", got[2].0);
    assert_eq!(now.token, "new");
    assert_eq!((now.events.len(), now.of("a@google.com", "")), (1, Some("3")));
}

/// Against a real Google calendar: `HYLKI_GOOGLE_COLORS=1` takes the first
/// that answers. Two events are made in it, colored, and deleted.
#[test]
#[ignore = "writes to a real Google calendar"]
fn live_google_colors() {
    use crate::calendar::store::{self, Backend};
    if std::env::var_os("HYLKI_GOOGLE_COLORS").is_none() {
        return;
    }
    struct Cleanup(CalInfo, [String; 2]);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            for uid in &self.1 {
                let r = store::apply(Backend::Eds, &self.0, &[Change::Remove { uid: uid.clone() }]);
                println!("deleted: {r:?}");
            }
        }
    }
    let cal = store::calendars(Backend::Eds, Default::default())
        .unwrap()
        .into_iter()
        .filter(|c| c.on_google() && c.writable && !c.tasks)
        .find(|c| {
            sync(c);
            ready(&c.uid)
        })
        .expect("a Google calendar that answers");
    let uids = ["one", "series"].map(|n| format!("hylki-{n}-{}", crate::calendar::edit::new_uid()));
    let made = Cleanup(cal.clone(), uids.clone());
    let at_google = |uid: &str| -> Vec<Value> {
        let g = Calendar::find(&cal.uid).unwrap();
        let v = g
            .ask("GET", &format!("{}?iCalUID={}", g.url, percent::encode(uid)), None)
            .unwrap();
        v["items"].as_array().cloned().unwrap_or_default()
    };
    let loaded = |uid: &str| {
        let l = store::load(Backend::Eds, &cal).unwrap();
        l.book.series[uid].clone()
    };
    let write = |change: Change| store::apply(Backend::Eds, &cal, &[change]).unwrap();
    let event = |uid: &str, extra: &str| {
        super::super::tree::Node::parse(&format!(
            "BEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261226T000000Z\r\nSUMMARY:Hylki color test\r\n\
             DTSTART:20270115T100000Z\r\nDTEND:20270115T110000Z\r\n{extra}END:VEVENT\r\n"
        ))
        .unwrap()
    };

    // Made in a color, changed, then edited straight after, then plain.
    let uid = &uids[0];
    write(Change::Create(event(uid, "COLOR:#d50000\r\n")));
    assert_eq!(at_google(uid)[0]["colorId"], "11");
    let mut node = loaded(uid).master.unwrap().node.clone();
    assert_eq!(node.text("COLOR"), "#d50000");
    node.replace("COLOR:#039be5".into());
    write(Change::Replace(node));
    assert_eq!(at_google(uid)[0]["colorId"], "7");
    println!("made and changed");
    let mut node = loaded(uid).master.unwrap().node.clone();
    node.set_text("SUMMARY", "Hylki color test, renamed");
    write(Change::Replace(node));
    let now = at_google(uid);
    assert_eq!((&now[0]["summary"], &now[0]["colorId"]), (&json!("Hylki color test, renamed"), &json!("7")));
    println!("renamed right after, color kept");
    let mut node = loaded(uid).master.unwrap().node.clone();
    node.remove("COLOR");
    write(Change::Replace(node));
    assert!(at_google(uid)[0]["colorId"].is_null());
    println!("cleared");

    // One date of a series.
    let uid = &uids[1];
    write(Change::Create(event(uid, "RRULE:FREQ=DAILY;COUNT=3\r\nCOLOR:#0b8043\r\n")));
    let mut one = loaded(uid).master.unwrap().node.clone();
    one.remove("RRULE");
    one.replace("DTSTART:20270116T100000Z".into());
    one.replace("DTEND:20270116T110000Z".into());
    one.push("RECURRENCE-ID:20270116T100000Z".into());
    one.replace("COLOR:#8e24aa".into());
    write(Change::Replace(one));
    let now = at_google(uid);
    let color = |one: bool| {
        now.iter()
            .find(|i| i["recurringEventId"].is_null() != one)
            .map(|i| i["colorId"].clone())
    };
    assert_eq!((color(false), color(true)), (Some(json!("10")), Some(json!("3"))));
    println!("one date of a series colored");

    // Google's own word for it all, read as another start of the app would.
    state().calendars.remove(&cal.uid);
    sync(&cal);
    let s = loaded(uid);
    assert_eq!(s.master.unwrap().color.as_deref(), Some("#0b8043"));
    assert_eq!(s.changed[0].color.as_deref(), Some("#8e24aa"));
    println!("read back");

    drop(made);
    for uid in &uids {
        assert!(at_google(uid).iter().all(|i| i["status"] == "cancelled"));
    }
    println!("nothing left behind");
}
