//! A worker that outlives its account's place.

use std::sync::atomic::AtomicBool;

use super::at_rest::Protection;
use super::test_util::TempDb;
use super::Cache;

fn owners(list: &[(u32, &str)]) -> Vec<(u32, String)> {
    list.iter().map(|(id, e)| (*id, e.to_string())).collect()
}

/// Two accounts with a message at the same folder and UID. The first is
/// removed while its worker is still busy: the second takes its id, and the
/// write the first worker finishes afterwards must not replace the second
/// account's body.
#[test]
fn a_late_write_of_a_removed_account_is_refused() {
    let db = TempDb::new("late-write");
    let app = Cache::open_at(&db.0, Protection::Plain).unwrap();
    app.claim_accounts(&owners(&[(1, "a@x"), (2, "B@x")]))
        .unwrap();
    let a = Cache::open_at(&db.0, Protection::Plain).unwrap();
    a.serve_only(1, "a@x").unwrap();
    let b = Cache::open_at(&db.0, Protection::Plain).unwrap();
    b.serve_only(2, " b@X ").unwrap();
    a.save_body(1, "INBOX", 7, "a's mail");
    b.save_body(2, "INBOX", 7, "b's mail");
    assert_eq!(app.load_body(1, "INBOX", 7).as_deref(), Some("a's mail"));

    app.claim_accounts(&owners(&[(1, "b@x")])).unwrap();
    assert_eq!(app.load_body(1, "INBOX", 7).as_deref(), Some("b's mail"));

    // The removed account's worker finishes its write, and its others.
    a.save_body(1, "INBOX", 7, "a's late mail");
    a.upsert_messages(
        1,
        "INBOX",
        &[crate::models::Message {
            uid: 7,
            subject: "a's late subject".into(),
            ..crate::models::Message::blank()
        }],
    );
    assert_eq!(app.load_body(1, "INBOX", 7).as_deref(), Some("b's mail"));
    assert!(app.load_messages(1, "INBOX", 0).is_empty());
    // Nor does B's old worker write at the id it left.
    b.save_body(2, "INBOX", 8, "b's late mail");
    assert_eq!(app.load_body(2, "INBOX", 8), None);

    // The workers started for the new places: only B serves id 1.
    assert!(Cache::open_at(&db.0, Protection::Plain)
        .unwrap()
        .serve_only(1, "a@x")
        .is_err());
    let b_again = Cache::open_at(&db.0, Protection::Plain).unwrap();
    b_again.serve_only(1, "b@x").unwrap();
    b_again.save_body(1, "INBOX", 7, "b's mail, again");
    assert_eq!(
        app.load_body(1, "INBOX", 7).as_deref(),
        Some("b's mail, again")
    );
}

/// The search words go with the body: a refused write leaves the index as
/// it was.
#[test]
fn a_refused_write_leaves_search_alone() {
    let db = TempDb::new("late-words");
    let app = Cache::open_at(&db.0, Protection::Plain).unwrap();
    app.claim_accounts(&owners(&[(1, "a@x"), (2, "b@x")]))
        .unwrap();
    let a = Cache::open_at(&db.0, Protection::Plain).unwrap();
    a.serve_only(1, "a@x").unwrap();
    app.save_body(2, "INBOX", 7, "<p>blueberry</p>");
    app.claim_accounts(&owners(&[(1, "b@x")])).unwrap();
    a.save_body(1, "INBOX", 7, "<p>strawberry</p>");
    let words: i64 = app
        .conn
        .query_row(
            "SELECT COUNT(*) FROM body_text WHERE body_text MATCH 'strawberry'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(words, 0);
}

/// Rows that could not be moved keep every connection shut until a claim
/// goes through.
#[test]
fn a_failed_claim_shuts_the_cache_until_one_succeeds() {
    let unmatched = AtomicBool::new(false);
    let cache = Cache::in_memory().unwrap();
    cache
        .claim_flagging(&owners(&[(1, "a@x")]), &unmatched)
        .unwrap();
    assert!(Cache::matched_by(&unmatched).is_ok());

    cache.conn.execute_batch("PRAGMA query_only = ON").unwrap();
    assert!(cache
        .claim_flagging(&owners(&[(1, "b@x")]), &unmatched)
        .is_err());
    assert!(Cache::matched_by(&unmatched).is_err());

    cache.conn.execute_batch("PRAGMA query_only = OFF").unwrap();
    cache
        .claim_flagging(&owners(&[(1, "b@x")]), &unmatched)
        .unwrap();
    assert!(Cache::matched_by(&unmatched).is_ok());
}
