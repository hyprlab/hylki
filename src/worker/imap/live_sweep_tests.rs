//! A sweeping change against a real server, ignored by default.

use std::time::Instant;

use crate::worker::imap::connect::connect;
use crate::worker::imap::mutate::store_flags;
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
