//! Reading what your sent mail answers, so a reply moves its conversation
//! up the list (#809).

use std::collections::HashMap;

use relm4::prelude::*;

use super::model::AppModel;
use super::msg::AppMsg;
use crate::ui::message_list::MessageListInput;

/// Whether a read of the cache is under way, and whether another was asked
/// for meanwhile: a sync touches many folders at once, and one read after
/// the last of them is enough.
#[derive(Debug, Default)]
pub(super) struct ReplyTimesLoad {
    loading: bool,
    due: bool,
}

impl AppModel {
    /// Read again, off the main thread, what each account's sent mail
    /// answers and when, for the list. Nothing is read while the setting is
    /// off.
    pub(super) fn load_reply_times(&mut self, sender: &ComponentSender<Self>) {
        if !self.thread_sort_replies {
            return;
        }
        if self.reply_times_load.loading {
            self.reply_times_load.due = true;
            return;
        }
        self.reply_times_load.loading = true;
        let accounts: Vec<u32> = self.folders.keys().copied().collect();
        // The demo's mail is in a cache of its own, in memory, and small.
        if super::demo::demo_mode() {
            let times = accounts
                .into_iter()
                .filter_map(|a| Some((a, self.cache.as_ref()?.reply_times(a))))
                .filter(|(_, t)| !t.is_empty())
                .collect();
            sender.input(AppMsg::ReplyTimesLoaded(times));
            return;
        }
        let s = sender.input_sender().clone();
        std::thread::spawn(move || {
            let t = std::time::Instant::now();
            let mut times = HashMap::new();
            if let Ok(cache) = crate::cache::Cache::open() {
                for account_id in accounts {
                    let answered = cache.reply_times(account_id);
                    if !answered.is_empty() {
                        times.insert(account_id, answered);
                    }
                }
            }
            tracing::debug!("reply times: read the index in {:?}", t.elapsed());
            let _ = s.send(AppMsg::ReplyTimesLoaded(times));
        });
    }

    pub(super) fn set_thread_sort_replies(&mut self, on: bool, sender: &ComponentSender<Self>) {
        if pref!(self.thread_sort_replies = on) {
            self.message_list
                .emit(MessageListInput::SetThreadSortReplies(on));
            self.load_reply_times(sender);
        }
    }

    pub(super) fn on_reply_times_loaded(
        &mut self,
        times: crate::ui::message_list::ReplyTimes,
        sender: &ComponentSender<Self>,
    ) {
        self.reply_times_load.loading = false;
        self.message_list
            .emit(MessageListInput::SetReplyTimes(times));
        if std::mem::take(&mut self.reply_times_load.due) {
            self.load_reply_times(sender);
        }
    }
}
