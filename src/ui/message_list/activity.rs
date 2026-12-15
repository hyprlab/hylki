//! Placing a conversation by its last activity, the replies you sent
//! included (#809).
//!
//! The list sorts the messages it holds, and a conversation sits where its
//! newest one does. Your answer is filed in Sent, so a conversation you
//! replied to today stayed among last week's mail, though its row (with
//! "Show your own replies in the message list" on) already said today.

use super::rows::Group;
use super::sort::SortOrder;
use super::MessageList;
use crate::models::Message;
use std::collections::HashMap;
use std::rc::Rc;

/// Per account, every Message-ID your sent mail answers, with the time of
/// the newest reply naming it (see `Cache::reply_times`).
pub(crate) type ReplyTimes = HashMap<u32, HashMap<String, i64>>;

/// Whether the order puts the newest mail first, as only then does a reply
/// move its conversation up.
fn newest_first(sort: SortOrder, reversed: bool) -> bool {
    matches!(
        (sort, reversed),
        (SortOrder::DateNewest, false) | (SortOrder::DateOldest, true)
    )
}

/// When a conversation last moved: the newest of its messages here, or a
/// later reply you sent that answers one of them.
pub(super) fn last_activity(msgs: &[Rc<Message>], replies: Option<&HashMap<String, i64>>) -> i64 {
    let newest = msgs.iter().map(|m| m.timestamp).max().unwrap_or(0);
    let Some(replies) = replies.filter(|r| !r.is_empty()) else {
        return newest;
    };
    msgs.iter()
        .flat_map(|m| std::iter::once(m.message_id.as_str()).chain(m.references.split_whitespace()))
        .filter_map(|id| replies.get(id))
        .fold(newest, |at, &t| at.max(t))
}

/// Put `grouped` in the order of each conversation's last activity, newest
/// first, and say when that was for each, in the new order. Conversations
/// that moved at the same moment keep the order they had.
pub(super) fn order_by_activity(grouped: &mut Vec<Group>, replies: &ReplyTimes) -> Vec<i64> {
    let mut placed: Vec<(i64, Group)> = std::mem::take(grouped)
        .into_iter()
        .map(|g| {
            let account = g.1.first().map(|m| m.account_id);
            (
                last_activity(&g.1, account.and_then(|a| replies.get(&a))),
                g,
            )
        })
        .collect();
    placed.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    let mut times = Vec::with_capacity(placed.len());
    grouped.reserve(placed.len());
    for (at, g) in placed {
        times.push(at);
        grouped.push(g);
    }
    times
}

impl MessageList {
    /// Whether conversations are placed by their last activity: asked for,
    /// with the rows speaking for your replies too (the switch is greyed
    /// otherwise), in a newest-first date order.
    pub(super) fn by_activity(&self) -> bool {
        self.threading
            && self.thread_row_newest
            && self.thread_sort_replies
            && newest_first(self.sort, self.sort_reversed)
    }

    /// When the conversation `msgs` last moved, by the list's rules.
    pub(super) fn activity_of(&self, msgs: &[Rc<Message>]) -> i64 {
        let replies = self
            .by_activity()
            .then(|| {
                msgs.first()
                    .and_then(|m| self.reply_times.get(&m.account_id))
            })
            .flatten();
        last_activity(msgs, replies)
    }

    pub(super) fn on_set_thread_sort_replies(&mut self, on: bool) {
        if self.thread_sort_replies != on {
            self.thread_sort_replies = on;
            if self.threading && self.thread_row_newest {
                self.queue_rebuild(true);
            }
        }
    }

    pub(super) fn on_set_reply_times(&mut self, times: ReplyTimes) {
        if *self.reply_times != times {
            self.reply_times = Rc::new(times);
            self.reply_times_gen += 1;
            if self.by_activity() {
                self.queue_rebuild(true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(account_id: u32, id: u32, ts: i64, mid: &str, refs: &str) -> Rc<Message> {
        let mut m = super::super::tests::msg(id, mid, refs);
        m.account_id = account_id;
        m.timestamp = ts;
        Rc::new(m)
    }

    fn replies(pairs: &[(&str, i64)]) -> ReplyTimes {
        let mut by_id = HashMap::new();
        for (id, at) in pairs {
            by_id.insert(id.to_string(), *at);
        }
        HashMap::from([(1, by_id)])
    }

    #[test]
    fn a_reply_moves_its_conversation_up() {
        let mut grouped: Vec<Group> = vec![
            ((1, "new".into()), vec![msg(1, 1, 500, "<new@x>", "")]),
            ((1, "old".into()), vec![msg(1, 2, 100, "<old@x>", "")]),
        ];
        let times = order_by_activity(&mut grouped, &replies(&[("<old@x>", 900)]));
        assert_eq!(
            grouped[0].0 .1, "old",
            "answered after the newer mail arrived"
        );
        assert_eq!(times, vec![900, 500]);
    }

    #[test]
    fn an_older_reply_leaves_the_order_alone() {
        let mut grouped: Vec<Group> = vec![
            ((1, "a".into()), vec![msg(1, 1, 500, "<a@x>", "")]),
            ((1, "b".into()), vec![msg(1, 2, 400, "<b2@x>", "<b@x>")]),
        ];
        let times = order_by_activity(&mut grouped, &replies(&[("<b@x>", 300)]));
        assert_eq!(grouped[0].0 .1, "a");
        assert_eq!(times, vec![500, 400], "their answer came before");
    }

    #[test]
    fn replies_count_only_in_their_own_account() {
        let mut grouped: Vec<Group> = vec![
            ((1, "a".into()), vec![msg(1, 1, 500, "<a@x>", "")]),
            ((2, "b".into()), vec![msg(2, 2, 100, "<b@x>", "")]),
        ];
        order_by_activity(&mut grouped, &replies(&[("<b@x>", 900)]));
        assert_eq!(grouped[0].0 .1, "a", "account 2 sent nothing");
    }

    #[test]
    fn only_newest_first_orders_move() {
        assert!(newest_first(SortOrder::DateNewest, false));
        assert!(newest_first(SortOrder::DateOldest, true));
        assert!(!newest_first(SortOrder::DateNewest, true));
        assert!(!newest_first(SortOrder::Subject, false));
    }
}
