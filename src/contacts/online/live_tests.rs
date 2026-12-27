//! The sync against servers that run, each a test to be asked for by name.
//! Two copies of an address book stand for Hylki and another app.
//!
//! `DAV_LIVE='https://dav.example.org/|user|password'` for a CardDAV server
//! with an address book that may be written to: only cards made here are
//! touched, and they are deleted again. `GRAPH_LIVE=http://127.0.0.1:18082/v1.0`
//! for a stand-in for Microsoft Graph.

use super::sync::{photos, pull, push};
use super::*;
use http::SignIn;
use std::path::Path;

const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

struct Copy<'a> {
    store: Store,
    remote: &'a dyn Remote,
}

impl Copy<'_> {
    fn sync(&self) -> Sent {
        let sent = push(&self.store, self.remote).unwrap();
        assert!(sent.stopped.is_none(), "{:?}", sent.stopped);
        pull(&self.store, self.remote).unwrap();
        photos(&self.store, self.remote).unwrap();
        sent
    }

    fn named(&self, name: &str) -> Vec<Kept> {
        self.store
            .all()
            .unwrap()
            .into_iter()
            .filter(|c| sync::name_of(&c.vcard) == name)
            .collect()
    }

    fn one(&self, name: &str) -> Kept {
        let mut all = self.named(name);
        assert_eq!(all.len(), 1, "{name}: {}", all.len());
        all.remove(0)
    }

    fn edit(&self, name: &str, change: impl Fn(&mut crate::contacts::ContactEdit)) {
        let c = self.one(name);
        let d = crate::contacts::parse_vcard_fields(&c.vcard).unwrap();
        let mut e = crate::contacts::ContactEdit {
            name: d.name,
            nickname: d.nickname,
            org: d.org,
            title: d.title,
            note: d.note,
            emails: d.emails,
            phones: d.phones,
            urls: d.urls,
            addresses: d.postal,
            birthday: d.birthday_raw,
            ..Default::default()
        };
        change(&mut e);
        self.store
            .change(&c, &crate::contacts::patched_vcard(&c.vcard, &e))
            .unwrap();
    }
}

fn label(label: &str, value: &str) -> crate::contacts::Labeled {
    crate::contacts::Labeled {
        label: label.into(),
        value: value.into(),
    }
}

fn scratch(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("hylki-live-{name}-{}", new_uid()))
}

/// What both kinds of server have to get through.
fn round(remote: &dyn Remote, dirs: [&Path; 2]) {
    let mut all = dirs.iter().map(|d| Copy {
        store: Store::open(d).unwrap(),
        remote,
    });
    let (a, b) = (all.next().unwrap(), all.next().unwrap());
    a.sync();
    b.sync();
    let there = a.store.count();
    println!("{there} cards to start with");
    assert_eq!(there, b.store.count());

    // Made here, seen there, with all the form can hold.
    let uid = new_uid();
    let made = crate::contacts::new_vcard(&crate::contacts::ContactEdit {
        name: "Ænne Prøve, Test".into(),
        nickname: "Änn; y".into(),
        org: "Acme; Sons".into(),
        title: "Lead".into(),
        note: "Two\nlines, and a \\ backslash".repeat(5),
        emails: vec![
            label("Home", "ann@example.org"),
            label("Work", "a@example.com"),
        ],
        phones: vec![label("Mobile", "+45 1"), label("Work", "+45 2")],
        urls: vec!["https://example.org/a?b=c,d".into()],
        addresses: vec![crate::contacts::Postal {
            label: "Home".into(),
            street: "1 Road".into(),
            locality: "Town".into(),
            code: "123".into(),
            country: "Denmark".into(),
            ..Default::default()
        }],
        birthday: "1985-04-12".into(),
        photo: crate::contacts::PhotoEdit::Set(crate::encoding::base64_decode(PNG).unwrap()),
    });
    a.store
        .add_new(&uid, &cards::with_uid(&made, &uid))
        .unwrap();
    let sent = a.sync();
    assert!(sent.problems.is_empty(), "{:?}", sent.problems);
    b.sync();
    let name = "Ænne Prøve, Test";
    let seen = crate::contacts::parse_vcard_fields(&b.one(name).vcard).unwrap();
    assert_eq!(
        (seen.org.as_str(), seen.nickname.as_str()),
        ("Acme; Sons", "Änn; y")
    );
    assert_eq!(seen.note, "Two\nlines, and a \\ backslash".repeat(5));
    assert_eq!((seen.emails.len(), seen.phones.len()), (2, 2));
    assert_eq!(seen.postal[0].locality, "Town");
    assert_eq!(seen.birthday_raw.replace('-', ""), "19850412");
    assert!(has_photo(&b.one(name).vcard), "the photo came along");
    assert!(!pull(&a.store, remote).unwrap(), "nothing more to fetch");

    // Different things changed on each side come together.
    a.edit(name, |e| e.phones.push(label("Home", "+45 3")));
    b.edit(name, |e| e.title = "Boss".into());
    a.sync();
    let sent = b.sync();
    assert!(sent.problems.is_empty(), "{:?}", sent.problems);
    a.sync();
    for c in [&a, &b] {
        let d = crate::contacts::parse_vcard_fields(&c.one(name).vcard).unwrap();
        assert_eq!((d.phones.len(), d.title.as_str()), (3, "Boss"));
        assert!(has_photo(&c.one(name).vcard), "the photo is still there");
    }

    // The same thing changed on both keeps both.
    a.edit(name, |e| e.title = "Mine".into());
    b.edit(name, |e| e.title = "Yours".into());
    a.sync();
    let sent = b.sync();
    assert_eq!(sent.problems.len(), 1, "{:?}", sent.problems);
    a.sync();
    let mut titles: Vec<String> = a
        .named(name)
        .iter()
        .map(|c| crate::contacts::parse_vcard_fields(&c.vcard).unwrap().title)
        .collect();
    titles.sort();
    assert_eq!(titles, ["Mine", "Yours"]);

    // Deleted here while changed there: it stays. Then both go for good.
    let c = a.named(name).remove(0);
    let other = b
        .store
        .all()
        .unwrap()
        .into_iter()
        .find(|o| o.href == c.href);
    let other = other.unwrap();
    b.store
        .change(
            &other,
            &crate::contacts::patched_vcard(
                &other.vcard,
                &crate::contacts::ContactEdit {
                    name: "Changed Meanwhile".into(),
                    ..Default::default()
                },
            ),
        )
        .unwrap();
    b.sync();
    a.store.delete(&c).unwrap();
    let sent = a.sync();
    assert_eq!(sent.problems.len(), 1, "{:?}", sent.problems);
    a.one("Changed Meanwhile");
    for c in a.store.all().unwrap() {
        if [name, "Changed Meanwhile"].contains(&sync::name_of(&c.vcard).as_str()) {
            a.store.delete(&c).unwrap();
        }
    }
    assert!(a.sync().problems.is_empty());
    b.sync();
    assert_eq!((a.store.count(), b.store.count()), (there, there));
}

#[test]
#[ignore]
fn dav() {
    let Ok(spec) = std::env::var("DAV_LIVE") else {
        return;
    };
    let mut f = spec.splitn(3, '|').map(str::to_string);
    let (url, user, password) = (f.next().unwrap(), f.next().unwrap(), f.next().unwrap());
    let sign_in = |password: &str| SignIn::Password {
        user: user.clone(),
        password: password.to_string(),
    };
    let start = Url::parse(&url).unwrap();
    let wrong = Http::new(sign_in("not it"), false).unwrap();
    let refused = dav::find_books(&wrong, &start);
    assert_eq!(refused, Err(Failure::rejected()));
    let http = Http::new(sign_in(&password), false).unwrap();
    let books = dav::find_books(&http, &start).unwrap();
    println!("{books:#?}");
    let book = books.iter().find(|b| !b.read_only).unwrap();
    let remote = dav::DavBook {
        http: &http,
        url: Url::parse(&book.url).unwrap(),
    };
    let (a, b) = (scratch("a"), scratch("b"));
    round(&remote, [&a, &b]);

    // A UID no file name can hold, one that is taken, and a group.
    let store = Store::open(&a).unwrap();
    let uid = "a/b c?d#é@x";
    let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:a/b c?d#é@x\r\nFN:Odd One\r\nN:One;Odd;;;\r\nEND:VCARD\r\n";
    store.add_new(uid, card).unwrap();
    let group = new_uid();
    store
        .add_new(
            &group,
            &format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{group}\r\nFN:Friends\r\nN:Friends;;;;\r\n\
                      X-ADDRESSBOOKSERVER-KIND:group\r\nX-ADDRESSBOOKSERVER-MEMBER:urn:uuid:{uid}\r\nEND:VCARD\r\n"),
        )
        .unwrap();
    let sent = push(&store, &remote).unwrap();
    assert!(
        sent.problems.is_empty() && sent.stopped.is_none(),
        "{sent:?}"
    );
    let other = Copy {
        store: Store::open(&b).unwrap(),
        remote: &remote,
    };
    other.sync();
    other.one("Odd One");
    assert!(other
        .one("Friends")
        .vcard
        .contains("X-ADDRESSBOOKSERVER-MEMBER"));
    // The answer to a write is lost: sent again, it is not made twice.
    let c = store.by_uid(&group).unwrap().unwrap();
    let again = Store::open(&scratch("c")).unwrap();
    again.add_new(&group, &c.server).unwrap();
    assert!(push(&again, &remote).unwrap().problems.is_empty());
    other.sync();
    other.one("Friends");
    for name in ["Odd One", "Friends"] {
        other.store.delete(&other.one(name)).unwrap();
    }
    assert!(other.sync().problems.is_empty());
    pull(&store, &remote).unwrap();
    assert_eq!(store.count(), other.store.count());
    for d in [a, b] {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
#[ignore]
fn graph() {
    let Ok(base) = std::env::var("GRAPH_LIVE") else {
        return;
    };
    let http = Http::new(SignIn::Token("token".into()), false).unwrap();
    let books = graph::find_books_at(&http, &base).unwrap();
    println!("{books:#?}");
    assert_eq!(books.len(), 2);
    for book in &books {
        let remote = graph::GraphBook::at(&http, &book.url, &base);
        let (a, b) = (scratch("a"), scratch("b"));
        round(&remote, [&a, &b]);
        for d in [a, b] {
            let _ = std::fs::remove_dir_all(d);
        }
    }
}
