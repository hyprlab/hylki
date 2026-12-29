//! A sweeping change against a real server, ignored by default.

use std::time::Instant;

use crate::worker::imap::connect::connect;
use crate::worker::imap::mutate::{delete_folder, move_messages, purge_messages, store_flags};
use crate::worker::imap::wire::{search_uids, sel};
use crate::worker::test_support::sample_account;

/// With `IMAP_LIVE=host,port,user,password` and `IMAP_LIVE_FOLDER` holding
/// thousands of unread messages: chunks of 500 mark every one of them read
/// and back, each chunk in one silent STORE.
#[test]
#[ignore]
fn live_a_sweep_marks_a_big_folder_in_chunks() {
    let (Ok(spec), Ok(folder)) = (
        std::env::var("IMAP_LIVE"),
        std::env::var("IMAP_LIVE_FOLDER"),
    ) else {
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
        sel(&mut sess, &folder).await.expect("select");
        let mut unread: Vec<u32> = search_uids(&mut sess, "UNSEEN")
            .await
            .expect("search")
            .into_iter()
            .collect();
        unread.sort_unstable_by(|a, b| b.cmp(a));
        assert!(unread.len() >= 1000, "{} unread", unread.len());
        for on in [true, false] {
            let started = Instant::now();
            let mut slowest = 0u128;
            for chunk in unread.chunks(500) {
                let t = Instant::now();
                store_flags(&mut sess, &folder, chunk, "\\Seen", on)
                    .await
                    .expect("store");
                slowest = slowest.max(t.elapsed().as_millis());
            }
            eprintln!(
                "seen={on}: {} messages in {} ms, slowest chunk {slowest} ms",
                unread.len(),
                started.elapsed().as_millis()
            );
            let left = search_uids(&mut sess, "UNSEEN").await.expect("search");
            assert_eq!(left.len(), if on { 0 } else { unread.len() });
        }
    });
}

/// With `IMAP_LIVE` as above and two folders of your own that hold a few hundred
/// messages between them, `IMAP_LIVE_FOLDER` and `IMAP_LIVE_TRASH`: all of it
/// is moved to the first, moved back by deleting that folder, and then
/// deleted for good. On Yahoo a move stopped after 200 and said OK (#896).
/// BOTH ARE EMPTIED.
#[test]
#[ignore]
fn live_nothing_is_left_behind_in_a_big_folder() {
    let var = |name: &str| std::env::var(name).expect(name);
    let (spec, folder, trash) = (
        var("IMAP_LIVE"),
        var("IMAP_LIVE_FOLDER"),
        var("IMAP_LIVE_TRASH"),
    );
    let p: Vec<&str> = spec.splitn(4, ',').collect();
    let account = crate::config::AccountConfig {
        email: p[2].into(),
        imap_host: p[0].into(),
        imap_port: p[1].parse().expect("port"),
        username: p[2].into(),
        password: p[3].into(),
        security: Some(crate::config::ServerSecurity {
            imap_starttls: false,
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
        // A move shows in the folder a few seconds after its OK on Yahoo.
        let settle = || tokio::time::sleep(std::time::Duration::from_secs(8));
        let total = sel(&mut sess, &folder).await.expect("folder").exists
            + sel(&mut sess, &trash).await.expect("trash").exists;
        let start = Instant::now();
        let mut uids: Vec<u32> = search_uids(&mut sess, "ALL")
            .await
            .expect("search")
            .into_iter()
            .collect();
        uids.sort_unstable();
        move_messages(&mut sess, &trash, &uids, &folder)
            .await
            .expect("moved");
        eprintln!("moved {} in {:?}", uids.len(), start.elapsed());
        settle().await;
        assert_eq!(sel(&mut sess, &trash).await.expect("trash").exists, 0);
        assert_eq!(sel(&mut sess, &folder).await.expect("folder").exists, total);

        let start = Instant::now();
        delete_folder(&mut sess, &folder, Some(&trash))
            .await
            .expect("deleted");
        eprintln!("folder deleted in {:?}", start.elapsed());
        settle().await;
        assert!(sel(&mut sess, &folder).await.is_err());
        assert_eq!(sel(&mut sess, &trash).await.expect("trash").exists, total);

        let start = Instant::now();
        let mut uids: Vec<u32> = search_uids(&mut sess, "ALL")
            .await
            .expect("search")
            .into_iter()
            .collect();
        uids.sort_unstable();
        purge_messages(&mut sess, &trash, &uids)
            .await
            .expect("purged");
        eprintln!("purged {} in {:?}", uids.len(), start.elapsed());
        settle().await;
        assert_eq!(sel(&mut sess, &trash).await.expect("trash").exists, 0);
    });
}

/// With `IMAP_LIVE` as above, `SMTP_LIVE` (a host with implicit TLS that
/// takes the same sign-in) and two folders of your own, `IMAP_LIVE_FOLDER`
/// and `IMAP_LIVE_DEST`: everything in the first is moved to the second, no
/// command running into the connection's timeout, and a message to someone
/// in both To and Cc is taken by the server (#896).
#[test]
#[ignore]
fn live_a_slow_server_moves_a_big_folder() {
    let var = |name: &str| std::env::var(name).expect(name);
    let (spec, folder, dest) = (
        var("IMAP_LIVE"),
        var("IMAP_LIVE_FOLDER"),
        var("IMAP_LIVE_DEST"),
    );
    let p: Vec<&str> = spec.splitn(4, ',').collect();
    let account = crate::config::AccountConfig {
        email: p[2].into(),
        imap_host: p[0].into(),
        imap_port: p[1].parse().expect("port"),
        username: p[2].into(),
        password: p[3].into(),
        smtp_host: var("SMTP_LIVE"),
        smtp_port: 465,
        ..sample_account()
    };
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let msg = crate::worker::OutgoingMessage {
            to: account.email.clone(),
            cc: account.email.to_uppercase(),
            subject: format!("Named twice {}", std::process::id()),
            body: "In To and in Cc.".into(),
            ..crate::worker::test_support::sample_outgoing()
        };
        crate::worker::smtp::send_smtp(&account, &msg)
            .await
            .expect("sent");
        let mut sess = connect(&account).await.expect("connect");
        sel(&mut sess, &folder).await.expect("select");
        let all: Vec<u32> = search_uids(&mut sess, "ALL")
            .await
            .expect("search")
            .into_iter()
            .collect();
        let started = Instant::now();
        move_messages(&mut sess, &folder, &all, &dest)
            .await
            .expect("moved");
        eprintln!(
            "{} messages moved in {} ms",
            all.len(),
            started.elapsed().as_millis()
        );
    });
}
