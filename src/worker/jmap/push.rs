//! New mail: the EventSource push channel and the poll that stands in for it.

use std::time::Duration;

use tokio::sync::mpsc;

use crate::cache::Cache;
use crate::config::AccountConfig;
use crate::worker::jmap::chores::emit_jmap_body_hits;
use crate::worker::jmap::folders::{jmap_refresh_unread, refresh_jmap_folders};
use crate::worker::jmap::index::{jmap_load_folder, JmapState};
use crate::worker::jmap::wire::{fill_template, jmap_err, jmap_wire, jmap_wired, JmapSession};
use crate::worker::WorkerEvent;

/// Keep the server's EventSource open on a thread of its own and tick the
/// channel whenever mail or mailboxes change. The stream is re-opened after
/// a pause when it drops; the thread ends once the worker has gone.
pub(super) fn spawn_jmap_push(s: JmapSession, tx: mpsc::UnboundedSender<()>) {
    let Some(template) = s.event_source_url.clone() else {
        return;
    };
    let url = fill_template(
        &template,
        &[
            ("types", "Email,Mailbox"),
            ("closeafter", "no"),
            ("ping", "30"),
        ],
    );
    std::thread::Builder::new()
        .name("jmap-push".into())
        .spawn(move || {
            use std::io::BufRead;
            loop {
                if tx.is_closed() {
                    return;
                }
                // Offline: wait for the network rather than redial into
                // nothing every 30 seconds (#442).
                if !crate::desktop::power::reaches_url(&url) {
                    std::thread::sleep(Duration::from_secs(5));
                    continue;
                }
                jmap_wire("GET events");
                let resp = ureq::AgentBuilder::new()
                    .timeout_connect(Duration::from_secs(20))
                    // The server pings every 30 s; well past that means the
                    // connection is dead.
                    .timeout_read(Duration::from_secs(120))
                    .build()
                    .get(&url)
                    .set("Authorization", &s.auth)
                    .set("Accept", "text/event-stream")
                    .call()
                    .map_err(jmap_err);
                jmap_wired("GET events", &resp);
                if let Ok(resp) = resp {
                    let reader = std::io::BufReader::new(resp.into_reader());
                    let mut event = String::new();
                    for line in reader.lines() {
                        let Ok(line) = line else { break };
                        if let Some(name) = line.strip_prefix("event:") {
                            event = name.trim().to_string();
                        } else if line.is_empty() {
                            if event == "state" && tx.send(()).is_err() {
                                return;
                            }
                            event.clear();
                        }
                    }
                }
                if tx.is_closed() {
                    return;
                }
                std::thread::sleep(Duration::from_secs(30));
            }
        })
        .ok();
}

/// One poll tick or push signal: refresh the Inbox and the folder counts.
pub(super) async fn jmap_poll_inbox(
    s: &JmapSession,
    account_id: u32,
    account: &AccountConfig,
    cache: Option<&Cache>,
    state: &mut JmapState,
    emit: &impl Fn(WorkerEvent),
) {
    if state.inbox.is_none() {
        refresh_jmap_folders(s, account_id, cache, state, emit).await;
    }
    let Some((folder_id, path)) = state.inbox.clone() else {
        return;
    };
    if let Ok(messages) = jmap_load_folder(s, account_id, folder_id, &path, cache, state).await {
        let unread = messages.iter().filter(|m| m.unread).count() as u32;
        emit_jmap_body_hits(s, account, folder_id, &path, &messages, state, emit).await;
        emit(WorkerEvent::Messages {
            folder_id,
            messages,
        });
        emit(WorkerEvent::FolderUnread {
            folder_id,
            unread,
            total: None,
        });
    }
    jmap_refresh_unread(s, account_id, cache, state, emit).await;
}
