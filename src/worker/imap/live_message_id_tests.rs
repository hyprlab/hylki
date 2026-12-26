//! Finding mail by Message-ID against a real server, ignored by default.

use crate::worker::imap::connect::connect;
use crate::worker::imap::snooze::{find_by_message_ids, search_message_ids};
use crate::worker::imap::wire::{append_msg, box_status, create_box, delete_box, search_uids, sel};
use crate::worker::imap::ImapSession;
use crate::worker::test_support::sample_account;

/// Which of the test's messages, counted from 1 in the order they were
/// appended, are at `uids`.
async fn numbers(sess: &mut ImapSession, uids: &[u32]) -> Vec<usize> {
    let mut all: Vec<u32> = search_uids(sess, "ALL")
        .await
        .expect("all")
        .into_iter()
        .collect();
    all.sort_unstable();
    let place = |uid: &u32| all.iter().position(|u| u == uid).expect("listed") + 1;
    uids.iter().map(place).collect()
}

/// With `IMAP_LIVE=host,port,user,password`: an id finds the message that
/// has it and no other whose id only contains it, whatever characters it
/// holds, and an id with a line break never becomes a command of its own.
#[test]
#[ignore]
fn live_an_id_finds_its_own_message_only() {
    let Ok(spec) = std::env::var("IMAP_LIVE") else {
        return;
    };
    let p: Vec<&str> = spec.splitn(4, ',').collect();
    let account = crate::config::AccountConfig {
        email: p[2].into(),
        imap_host: p[0].into(),
        imap_port: p[1].parse().expect("port"),
        username: p[2].into(),
        password: p[3].into(),
        security: Some(crate::config::ServerSecurity {
            imap_starttls: false,
            imap_accept_invalid_certs: true,
            ..Default::default()
        }),
        ..sample_account()
    };
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let mut sess = connect(&account).await.expect("connect");
        // A quote and a backslash in the name go through APPEND too.
        let folder = format!("Ids \"q\" \\ {}", std::process::id());
        create_box(&mut sess, &folder).await.expect("create");
        let ids = [
            "Message-ID: <a@x>",
            "Message-ID: <longer-a@x.example>",
            "Message-ID: <q\"uo\\te@x>",
            "Message-ID: <two@x>\r\nMessage-ID: <lines@x>",
            "Message-ID: <note@x> (made by hand)",
            "Message-ID:\r\n <Folded@x>",
            "X-Nothing: here",
        ];
        for (n, id) in ids.iter().enumerate() {
            let raw = format!(
                "From: a@example.test\r\nSubject: note-{}-\r\n{id}\r\n\r\nhi\r\n",
                n + 1
            );
            append_msg(&mut sess, &folder, None, raw.as_bytes())
                .await
                .expect("append");
        }
        // Stalwart answers a search by header with nothing; the headers read
        // after it still find the mail.
        sel(&mut sess, &folder).await.expect("select");
        let by_header = search_uids(&mut sess, "HEADER Message-ID \"a@x\"")
            .await
            .is_ok_and(|hits| !hits.is_empty());
        println!("searches by header: {by_header}");
        let evil = "x\"\r\na1 uid store 1:* +flags (\\flagged)\r\n@b";
        for (id, want) in [
            ("a@x", vec![1]),
            ("q\"uo\\te@x", vec![3]),
            ("two@x", vec![4]),
            ("lines@x", vec![4]),
            // As the cache can hold what one server or another names.
            ("two@x>\r\nmessage-id: <lines@x", vec![4]),
            ("note@x> (made by hand)", vec![5]),
            ("folded@x", vec![6]),
            ("x", vec![]),
            ("x\" OR ALL \"@b", vec![]),
            (evil, vec![]),
        ] {
            let id = [id.to_string()];
            let uids = find_by_message_ids(&mut sess, &folder, &id)
                .await
                .expect("find");
            assert_eq!(numbers(&mut sess, &uids).await, want, "{id:?}");
            if !by_header {
                continue;
            }
            let uids = search_message_ids(&mut sess, &id).await.expect("search");
            assert_eq!(numbers(&mut sess, &uids).await, want, "{id:?}");
        }
        // One that cannot be asked for does not lose the others.
        let mixed = ["a@x".to_string(), evil.into(), "folded@x".into()];
        let uids = find_by_message_ids(&mut sess, &folder, &mixed)
            .await
            .expect("find");
        assert_eq!(numbers(&mut sess, &uids).await, [1, 6]);

        // Past the checks above, no command goes out with a line break in
        // it, and the session is still good for the next one.
        let bad = format!("HEADER Message-ID \"{evil}\"");
        assert!(search_uids(&mut sess, bad).await.is_err());
        let bad = format!("{folder}\r\na1 noop");
        assert!(append_msg(&mut sess, &bad, None, b"x").await.is_err());
        assert!(create_box(&mut sess, &bad).await.is_err());
        assert!(box_status(&mut sess, &bad, "(MESSAGES)").await.is_err());
        sel(&mut sess, &folder).await.expect("still in step");
        let starred = search_uids(&mut sess, "FLAGGED").await.expect("search");
        assert!(starred.is_empty(), "a command got through");
        sel(&mut sess, "INBOX").await.expect("select");
        delete_box(&mut sess, &folder).await.expect("clean up");
    });
}
