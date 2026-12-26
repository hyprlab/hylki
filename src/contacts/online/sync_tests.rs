//! The sync against a server made up here: what each side changed, and
//! where every change ends up.

use super::*;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

/// A server that keeps cards by address, each with a number for an ETag.
#[derive(Default)]
struct Server {
    cards: RefCell<BTreeMap<String, (u32, String)>>,
    count: Cell<u32>,
    /// What the next writes are answered with, in place of doing them.
    fail: RefCell<Vec<Failure>>,
    /// It picks UIDs itself, as Google does.
    names: bool,
    apart: bool,
    /// Done once, while a write is on its way.
    meanwhile: RefCell<Option<Box<dyn FnOnce()>>>,
}

fn card(uid: &str, name: &str, more: &str) -> String {
    format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{uid}\r\nFN:{name}\r\n{more}END:VCARD\r\n")
}

impl Server {
    fn put(&self, href: &str, text: &str) -> Fetched {
        self.count.set(self.count.get() + 1);
        let n = self.count.get();
        self.cards
            .borrow_mut()
            .insert(href.to_string(), (n, text.to_string()));
        self.at(href).unwrap()
    }

    fn at(&self, href: &str) -> Option<Fetched> {
        self.cards.borrow().get(href).map(|(n, text)| Fetched {
            href: href.to_string(),
            etag: format!("\"{n}\""),
            text: text.clone(),
        })
    }

    fn drop(&self, href: &str) {
        self.cards.borrow_mut().remove(href);
    }

    fn write(&self) -> Result<(), Failure> {
        if let Some(f) = self.meanwhile.borrow_mut().take() {
            f();
        }
        self.fail.borrow_mut().pop().map_or(Ok(()), Err)
    }

    fn check(&self, href: &str, etag: &str) -> Result<(), Failure> {
        match self.at(href) {
            None => Err(Failure::Gone),
            Some(c) if c.etag != etag => Err(Failure::Conflict),
            Some(_) => Ok(()),
        }
    }
}

impl Remote for Server {
    fn changes(&self, store: &Store) -> Result<Changes, Failure> {
        let have = store.etags().unwrap();
        let cards = self.cards.borrow();
        Ok(Changes {
            fetch: cards
                .iter()
                .filter(|(h, (n, _))| have.get(*h) != Some(&format!("\"{n}\"")))
                .map(|(h, _)| h.clone())
                .collect(),
            left: Left::AllBut(cards.keys().cloned().collect()),
            ..Changes::none()
        })
    }
    fn fetch(&self, hrefs: &[String]) -> Result<Vec<Fetched>, Failure> {
        Ok(hrefs.iter().filter_map(|h| self.at(h)).collect())
    }
    fn create(&self, uid: &str, text: &str) -> Result<Fetched, Failure> {
        self.write()?;
        if self.names {
            let uid = format!("server-{}", self.count.get());
            return Ok(self.put(&format!("/{uid}"), &cards::renamed(text, &uid)));
        }
        Ok(self.put(&format!("/{uid}"), text))
    }
    fn update(&self, href: &str, etag: &str, text: &str, _: &str) -> Result<Fetched, Failure> {
        self.write()?;
        self.check(href, etag)?;
        Ok(self.put(href, text))
    }
    fn delete(&self, href: &str, etag: &str) -> Result<(), Failure> {
        self.write()?;
        self.check(href, etag)?;
        self.drop(href);
        Ok(())
    }
    fn photos(&self, cards: &[Kept]) -> Result<Vec<Option<Photo>>, Failure> {
        Ok(cards
            .iter()
            .map(|_| Some((b"\xff\xd8\xffphoto".to_vec(), "from".to_string())))
            .collect())
    }
    fn may_have_photo(&self, _: &str) -> bool {
        self.apart
    }
    fn photos_apart(&self) -> bool {
        self.apart
    }
}

struct Dir(std::path::PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn book() -> (Dir, Store) {
    let dir = std::env::temp_dir().join(format!("hylki-sync-{}", super::super::new_uid()));
    let store = Store::open(&dir).unwrap();
    (Dir(dir), store)
}

fn edit(store: &Store, uid: &str, from: &str, to: &str) {
    let c = store.by_uid(uid).unwrap().unwrap();
    store.change(&c, &c.vcard.replace(from, to)).unwrap();
}

fn offline() -> Failure {
    Failure::Offline("no server".into())
}

/// One card on both sides.
fn agreed(server: &Server, store: &Store) {
    server.put("/a", &card("a", "Ann", "TEL:1\r\nNOTE:x\r\n"));
    assert!(pull(store, server).unwrap());
    assert!(!pull(store, server).unwrap(), "nothing new the second time");
}

#[test]
fn changes_there_come_here() {
    let (_d, store) = book();
    let server = Server::default();
    agreed(&server, &store);
    server.put("/a", &card("a", "Anna", ""));
    server.put("/b", &card("b", "Bob", ""));
    pull(&store, &server).unwrap();
    assert!(store.by_uid("a").unwrap().unwrap().vcard.contains("Anna"));
    server.drop("/a");
    assert!(pull(&store, &server).unwrap());
    assert!(store.by_uid("a").unwrap().is_none());
    assert_eq!(store.count(), 1);
}

#[test]
fn changes_here_go_there_once_there_is_a_server() {
    let (_d, store) = book();
    let server = Server::default();
    agreed(&server, &store);
    server.put("/z", &card("z", "Zoe", ""));
    pull(&store, &server).unwrap();
    edit(&store, "a", "TEL:1", "TEL:2");
    store.add_new("n", &card("n", "New", "")).unwrap();
    store.delete(&store.by_uid("z").unwrap().unwrap()).unwrap();
    server.fail.borrow_mut().push(offline());
    let sent = push(&store, &server).unwrap();
    assert!(sent.stopped.is_some() && sent.problems.is_empty());
    // A look at the server meanwhile undoes none of it.
    pull(&store, &server).unwrap();
    assert!(store.by_uid("z").unwrap().is_none());
    assert!(store.by_uid("a").unwrap().unwrap().vcard.contains("TEL:2"));
    let sent = push(&store, &server).unwrap();
    assert!(sent.stopped.is_none() && sent.problems.is_empty());
    assert!(server.at("/a").unwrap().text.contains("TEL:2"));
    assert!(server.at("/n").is_some() && server.at("/z").is_none());
    assert!(store.unsent().unwrap().is_empty() && store.deleted().unwrap().is_empty());
}

#[test]
fn the_server_may_name_a_new_card() {
    let (_d, store) = book();
    let server = Server {
        names: true,
        ..Server::default()
    };
    store.add_new("n", &card("n", "New", "")).unwrap();
    let sent = push(&store, &server).unwrap();
    assert_eq!(sent.uids["n"], "server-0");
    assert_eq!(store.count(), 1);
    assert!(!pull(&store, &server).unwrap());
}

#[test]
fn changes_on_both_sides_are_put_together() {
    let (_d, store) = book();
    let server = Server::default();
    agreed(&server, &store);
    edit(&store, "a", "TEL:1", "TEL:2");
    server.put("/a", &card("a", "Ann", "TEL:1\r\nNOTE:y\r\n"));
    assert!(push(&store, &server).unwrap().problems.is_empty());
    for text in [
        server.at("/a").unwrap().text,
        store.by_uid("a").unwrap().unwrap().vcard,
    ] {
        assert!(text.contains("TEL:2") && text.contains("NOTE:y"), "{text}");
    }
}

#[test]
fn a_disagreement_keeps_both() {
    let (_d, store) = book();
    let server = Server::default();
    agreed(&server, &store);
    edit(&store, "a", "TEL:1", "TEL:2");
    server.put("/a", &card("a", "Ann", "TEL:3\r\n"));
    let sent = push(&store, &server).unwrap();
    assert_eq!(sent.problems.len(), 1);
    assert!(!sent.problems[0].failed && sent.problems[0].lost.is_none());
    let all: Vec<String> = server
        .cards
        .borrow()
        .values()
        .map(|(_, t)| t.clone())
        .collect();
    assert_eq!(all.len(), 2);
    assert!(all.iter().any(|t| t.contains("TEL:2")) && all.iter().any(|t| t.contains("TEL:3")));
    assert_eq!(store.count(), 2);
    assert!(store.unsent().unwrap().is_empty());
}

#[test]
fn a_change_to_a_card_deleted_there_makes_it_again() {
    let (_d, store) = book();
    let server = Server::default();
    agreed(&server, &store);
    edit(&store, "a", "TEL:1", "TEL:2");
    server.drop("/a");
    assert!(push(&store, &server).unwrap().problems.is_empty());
    assert!(server.at("/a").unwrap().text.contains("TEL:2"));
    // The same, when the sync finds it gone first.
    edit(&store, "a", "TEL:2", "TEL:4");
    server.drop("/a");
    pull(&store, &server).unwrap();
    push(&store, &server).unwrap();
    assert!(server.at("/a").unwrap().text.contains("TEL:4"));
    assert_eq!(store.count(), 1);
}

#[test]
fn a_card_deleted_here_but_changed_there_stays() {
    let (_d, store) = book();
    let server = Server::default();
    agreed(&server, &store);
    store.delete(&store.by_uid("a").unwrap().unwrap()).unwrap();
    server.put("/a", &card("a", "Ann", "TEL:9\r\n"));
    let sent = push(&store, &server).unwrap();
    assert_eq!(sent.problems.len(), 1);
    assert!(store.by_uid("a").unwrap().unwrap().vcard.contains("TEL:9"));
    assert!(store.deleted().unwrap().is_empty());
    // With only its stamp moved, it goes.
    let same = server.at("/a").unwrap().text;
    store.delete(&store.by_uid("a").unwrap().unwrap()).unwrap();
    server.put("/a", &same);
    assert!(push(&store, &server).unwrap().problems.is_empty());
    assert!(server.at("/a").is_none());
}

#[test]
fn a_refused_change_is_undone_and_given_back() {
    let (_d, store) = book();
    let server = Server::default();
    agreed(&server, &store);
    edit(&store, "a", "TEL:1", "TEL:2");
    store.add_new("n", &card("n", "New", "")).unwrap();
    let no = || Failure::Refused("too long".into());
    server.fail.borrow_mut().extend([no(), no()]);
    let sent = push(&store, &server).unwrap();
    assert_eq!(sent.problems.len(), 2);
    let lost: Vec<&str> = sent
        .problems
        .iter()
        .filter_map(|p| p.lost.as_deref())
        .collect();
    assert!(lost[0].contains("TEL:2") && lost[1].contains("FN:New"));
    assert!(store.by_uid("a").unwrap().unwrap().vcard.contains("TEL:1"));
    assert!(store.by_uid("n").unwrap().is_none());
    assert!(store.unsent().unwrap().is_empty());
}

/// The user saves again while the last save is on its way.
#[test]
fn a_change_made_while_one_is_sent_is_sent_next() {
    let (d, store) = book();
    let server = Server::default();
    agreed(&server, &store);
    edit(&store, "a", "TEL:1", "TEL:2");
    let dir = d.0.clone();
    *server.meanwhile.borrow_mut() = Some(Box::new(move || {
        edit(&Store::open(&dir).unwrap(), "a", "TEL:2", "TEL:3");
    }));
    push(&store, &server).unwrap();
    assert!(store.by_uid("a").unwrap().unwrap().vcard.contains("TEL:3"));
    assert_eq!(store.unsent().unwrap().len(), 1);
    push(&store, &server).unwrap();
    assert!(server.at("/a").unwrap().text.contains("TEL:3"));
    // A new card deleted while it is being made does not stay there.
    store.add_new("n", &card("n", "New", "")).unwrap();
    let dir = d.0.clone();
    *server.meanwhile.borrow_mut() = Some(Box::new(move || {
        let s = Store::open(&dir).unwrap();
        s.delete(&s.by_uid("n").unwrap().unwrap()).unwrap();
    }));
    push(&store, &server).unwrap();
    assert!(server.at("/n").is_some());
    push(&store, &server).unwrap();
    assert!(server.at("/n").is_none());
    assert_eq!(store.count(), 1);
}

#[test]
fn a_photo_kept_apart_stays_while_the_card_changes() {
    let (_d, store) = book();
    let server = Server {
        apart: true,
        ..Server::default()
    };
    server.put("/a", &card("a", "Ann", "TEL:1\r\n"));
    pull(&store, &server).unwrap();
    assert!(photos(&store, &server).unwrap());
    let shown = || store.by_uid("a").unwrap().unwrap().vcard;
    assert!(shown().contains("PHOTO"));
    assert!(!photos(&store, &server).unwrap());
    edit(&store, "a", "TEL:1", "TEL:2");
    push(&store, &server).unwrap();
    assert!(shown().contains("PHOTO") && shown().contains("TEL:2"));
    assert!(!server.at("/a").unwrap().text.contains("PHOTO"));
}

#[test]
fn the_tables_are_the_ones_the_readers_ask() {
    let (d, store) = book();
    store
        .add_new("n", &card("n", "New", "EMAIL:New@x.org\r\n"))
        .unwrap();
    let conn = rusqlite::Connection::open(d.0.join(super::super::store::FILE)).unwrap();
    let l = &crate::contacts::read::OWN_BOOKS;
    let got: (String, String) = conn
        .query_row(
            &format!(
                "SELECT c.{}, e.value FROM {} c JOIN {} e ON c.{} = e.uid",
                l.uid, l.cards, l.emails, l.uid
            ),
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(got, ("n".to_string(), "New@x.org".to_string()));
}
