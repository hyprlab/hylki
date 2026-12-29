//! What the list is divided by: dates (#435), senders or the people of a
//! conversation (#900). Works out which heading each conversation goes under
//! and puts the ones under a heading together, in the order of the sort.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::activity::order_by_activity;
use super::rows::Group;
use super::sort::SortOrder;
use super::threading::compute_thread_keys;
use super::MessageList;
use crate::config::ListGrouping;
use crate::models::Message;
use crate::ui::message_row::{DaySection, PeopleHeading, Section};

/// The names each address goes by, and how often.
type Names = HashMap<String, HashMap<String, usize>>;

fn lower(addr: &str) -> String {
    addr.trim().to_lowercase()
}

/// The addresses the conversation `msgs` is grouped by, in order. Your own
/// never count: a conversation nobody else wrote in goes by who it was sent
/// to, and one sent to nobody else by you. The names met go into `names`.
///
/// Only the folder's own messages are asked: what a conversation has in
/// other folders is looked up as its row comes on screen, and a row that
/// changed group on the way past would move the list under the pointer.
fn people_of(
    msgs: &[Rc<Message>],
    grouping: ListGrouping,
    own: &HashSet<String>,
    names: &mut Names,
) -> Vec<String> {
    let mut met = |addr: &str, name: String| {
        *names
            .entry(addr.to_string())
            .or_default()
            .entry(name)
            .or_default() += 1;
    };
    // Whoever wrote, and when.
    let mut wrote: Vec<(i64, u32, String)> = Vec::new();
    for m in msgs {
        if own.contains(&lower(&m.from_addr)) {
            continue;
        }
        let addr = lower(m.shown_from_addr());
        met(&addr, m.shown_from_name_or_addr().into_owned());
        wrote.push((m.timestamp, m.uid, addr));
    }
    if grouping == ListGrouping::Sender {
        // Whoever started it, so a reply never moves it to another group.
        if let Some((_, _, first)) = wrote.into_iter().min() {
            return vec![first];
        }
    } else if !wrote.is_empty() {
        return in_order(wrote.into_iter().map(|(_, _, addr)| addr).collect());
    }
    let mut to = Vec::new();
    for m in msgs {
        for (name, addr) in crate::worker::parse_recipients(&m.to) {
            let key = lower(&addr);
            if key.is_empty() || own.contains(&key) {
                continue;
            }
            met(
                &key,
                crate::contacts::shown_name_or_addr(&name, &addr).into_owned(),
            );
            to.push(key);
        }
    }
    if to.is_empty() {
        for m in msgs {
            let addr = lower(&m.from_addr);
            met(&addr, m.shown_from_name_or_addr().into_owned());
            to.push(addr);
        }
        to.truncate(1);
    }
    in_order(to)
}

fn in_order(mut addrs: Vec<String>) -> Vec<String> {
    addrs.sort_unstable();
    addrs.dedup();
    addrs
}

/// What an address goes by: the name on most of its mail. One that writes
/// under many, as GitHub does for everyone there, goes by itself.
fn name_for(addr: &str, names: &Names) -> String {
    let Some(given) = names.get(addr) else {
        return addr.to_string();
    };
    let all: usize = given.values().sum();
    given
        .iter()
        .max_by(|(a, na), (b, nb)| na.cmp(nb).then(b.cmp(a)))
        .filter(|(_, n)| **n * 2 >= all)
        .map_or_else(|| addr.to_string(), |(name, _)| name.clone())
}

fn heading(people: &[String], names: &Names) -> PeopleHeading {
    let mut shown: Vec<(String, &String)> =
        people.iter().map(|a| (name_for(a, names), a)).collect();
    shown.sort_by_cached_key(|(name, _)| name.to_lowercase());
    let label: Vec<&str> = shown.iter().map(|(name, _)| name.as_str()).collect();
    let tip: Vec<String> = shown
        .iter()
        .map(|(name, addr)| {
            if name.eq_ignore_ascii_case(addr) {
                name.clone()
            } else {
                format!("{name} <{addr}>")
            }
        })
        .collect();
    PeopleHeading {
        key: people.join("\n"),
        label: label.join(", "),
        tip: tip.join("\n"),
    }
}

/// Put the conversations of each group together, the groups in the order of
/// their first conversation, each conversation with its heading.
pub(super) fn by_people(
    groups: Vec<Group>,
    grouping: ListGrouping,
    own: &HashSet<String>,
) -> Vec<(Group, Section)> {
    let mut names = Names::new();
    let mut at: HashMap<Vec<String>, usize> = HashMap::new();
    let mut runs: Vec<Vec<Group>> = Vec::new();
    for group in groups {
        let people = people_of(&group.1, grouping, own, &mut names);
        let i = *at.entry(people).or_insert_with(|| {
            runs.push(Vec::new());
            runs.len() - 1
        });
        runs[i].push(group);
    }
    let mut headings: Vec<Section> = vec![Section::None; runs.len()];
    for (people, i) in at {
        headings[i] = Section::People(std::sync::Arc::new(heading(&people, &names)));
    }
    runs.into_iter()
        .zip(headings)
        .flat_map(|(run, section)| run.into_iter().map(move |g| (g, section.clone())))
        .collect()
}

impl MessageList {
    /// Whether the list is divided under headings now: by date only in a
    /// date sort, by people in any.
    pub(super) fn grouped(&self) -> bool {
        match self.grouping {
            ListGrouping::None => false,
            ListGrouping::Date => self.sorted_by_date(),
            ListGrouping::Sender | ListGrouping::Participants => true,
        }
    }

    fn sorted_by_date(&self) -> bool {
        matches!(self.sort, SortOrder::DateNewest | SortOrder::DateOldest)
    }

    /// Whether the rows run by date from one end to the other, for the month
    /// named beside the scrollbar.
    pub(super) fn runs_by_date(&self) -> bool {
        self.sorted_by_date() && !self.grouping.by_people()
    }

    /// The sorted `matches` as conversations, each with its heading, in the
    /// order of the list. `preview`: a large list's first messages, while its
    /// conversations are still being worked out.
    pub(super) fn arrange(&self, matches: Vec<Rc<Message>>, preview: bool) -> Vec<(Group, Section)> {
        // Group into conversations by reply headers (Message-ID / In-Reply-To /
        // References) across the whole list, preserving the sort's order of
        // threads. With threading off, every message is its own group.
        // A search or a quick filter keeps the conversations of the list it
        // narrows: working them out again from the matches took a large
        // mailbox's search most of its time at every keystroke (#515).
        let kept_threads;
        let own_keys;
        let empty = HashMap::new();
        let keys = if !self.threading {
            &empty
        } else if !preview {
            kept_threads = self.source_threads();
            &kept_threads.keys
        } else {
            own_keys = compute_thread_keys(&matches, &self.thread_links);
            &own_keys
        };
        let mut grouped = super::rows::group_conversations(matches, keys);
        if self.sort == SortOrder::Correspondents {
            grouped = self.sort_by_correspondents(grouped);
        }
        // Your replies from Sent move a conversation up (#809).
        let placed = self
            .by_activity()
            .then(|| order_by_activity(&mut grouped, &self.reply_times));
        if self.grouping.by_people() {
            return by_people(grouped, self.grouping, &self.own_addresses);
        }
        // Under which date heading each conversation goes (#435): by the
        // message that put it where it is in the sort, the newest for
        // Newest First and the oldest for Oldest First, so a heading's rows
        // always run together.
        let starts = self
            .grouped()
            .then(|| crate::datefmt::day_starts(crate::datefmt::now()));
        grouped
            .into_iter()
            .enumerate()
            .map(|(i, group)| {
                let at = placed.as_ref().map_or(group.1[0].timestamp, |p| p[i]);
                let section = starts
                    .as_ref()
                    .map_or(Section::None, |s| Section::Day(DaySection::of(at, s)));
                (group, section)
            })
            .collect()
    }

    /// The heading the conversation `members` goes under when the list is
    /// grouped by people.
    pub(super) fn people_section(&self, members: &[Rc<Message>]) -> Section {
        let mut names = Names::new();
        let people = people_of(members, self.grouping, &self.own_addresses, &mut names);
        Section::People(std::sync::Arc::new(heading(&people, &names)))
    }

    /// Every message under `section`: its conversations whole, as their rows
    /// stand for them, wherever they are in the list and folded or not. Empty
    /// while a large list's conversations are still being worked out.
    pub(super) fn messages_under(&self, section: &Section) -> Vec<Message> {
        if self.threading && self.threads_pending() {
            return Vec::new();
        }
        let mut matches = self.source_matches();
        self.sort_matches(&mut matches);
        let threads = self.threading.then(|| self.source_threads());
        let source = self.active_source();
        let mut out = Vec::new();
        for ((key, msgs), _) in self
            .arrange(matches, false)
            .into_iter()
            .filter(|(_, s)| s == section)
        {
            match threads.as_ref().and_then(|t| t.members.get(&key)) {
                Some(members) => out.extend(
                    members
                        .iter()
                        .filter_map(|&i| source.get(i))
                        .map(|m| Message::clone(m)),
                ),
                None => out.extend(msgs.iter().map(|m| Message::clone(m))),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: &str = "me@home.test";

    fn mail(uid: u32, at: i64, name: &str, addr: &str, to: &str) -> Rc<Message> {
        Rc::new(Message {
            id: uid,
            uid,
            account_id: 1,
            folder_id: 1,
            timestamp: at,
            from_name: name.into(),
            from_addr: addr.into(),
            to: to.into(),
            ..crate::ui::message_list::tests::msg(uid, "", "")
        })
    }

    fn convo(key: &str, msgs: Vec<Rc<Message>>) -> Group {
        ((1, key.to_string()), msgs)
    }

    /// Each heading once, with the conversations under it, in list order.
    fn laid_out(groups: Vec<Group>, by: ListGrouping) -> Vec<(String, Vec<String>)> {
        let own = [ME.to_string()].into_iter().collect();
        let mut out: Vec<(String, Vec<String>)> = Vec::new();
        for (((_, key), _), section) in by_people(groups, by, &own) {
            let label = section.label();
            match out.last_mut().filter(|(l, _)| *l == label) {
                Some((_, keys)) => keys.push(key),
                None => out.push((label, vec![key])),
            }
        }
        out
    }

    fn line(label: &str, keys: &[&str]) -> (String, Vec<String>) {
        (
            label.to_string(),
            keys.iter().map(|k| k.to_string()).collect(),
        )
    }

    #[test]
    fn a_sender_is_one_group_where_their_first_mail_is() {
        let groups = vec![
            convo("a", vec![mail(4, 40, "Ann", "Ann@x.test", ME)]),
            convo("b", vec![mail(3, 30, "Bob", "bob@x.test", ME)]),
            convo("c", vec![mail(2, 20, "Ann", "ann@X.test", ME)]),
        ];
        assert_eq!(
            laid_out(groups, ListGrouping::Sender),
            [line("Ann", &["a", "c"]), line("Bob", &["b"])]
        );
    }

    #[test]
    fn a_conversation_goes_by_who_started_it_or_by_everyone_but_you() {
        let groups = || {
            vec![
                convo(
                    "ab",
                    vec![
                        mail(3, 30, "Bob", "bob@x.test", ME),
                        mail(2, 20, "Me", "ME@home.test", "ann@x.test"),
                        mail(1, 10, "Ann", "ann@x.test", ME),
                    ],
                ),
                convo("a", vec![mail(4, 5, "Ann", "ann@x.test", ME)]),
                convo(
                    "ba",
                    vec![
                        mail(6, 4, "Ann", "ann@x.test", ME),
                        mail(5, 3, "Bob", "bob@x.test", ME),
                    ],
                ),
            ]
        };
        assert_eq!(
            laid_out(groups(), ListGrouping::Sender),
            [line("Ann", &["ab", "a"]), line("Bob", &["ba"])]
        );
        assert_eq!(
            laid_out(groups(), ListGrouping::Participants),
            [line("Ann, Bob", &["ab", "ba"]), line("Ann", &["a"])]
        );
    }

    #[test]
    fn mail_only_you_wrote_goes_by_who_it_went_to() {
        let groups = vec![
            convo(
                "sent",
                vec![mail(1, 9, "Me", ME, "Bob <bob@x.test>, me@home.test")],
            ),
            convo("note", vec![mail(2, 8, "Me", ME, ME)]),
            convo("draft", vec![mail(3, 7, "Me", ME, "")]),
        ];
        for by in [ListGrouping::Sender, ListGrouping::Participants] {
            assert_eq!(
                laid_out(groups.clone(), by),
                [line("Bob", &["sent"]), line("Me", &["note", "draft"])]
            );
        }
    }

    #[test]
    fn an_address_with_many_names_goes_by_itself() {
        let groups = vec![
            convo("1", vec![mail(1, 9, "Ann", "bot@hub.test", ME)]),
            convo("2", vec![mail(2, 8, "Bob", "bot@hub.test", ME)]),
            convo("3", vec![mail(3, 7, "Cy", "bot@hub.test", ME)]),
            convo("4", vec![mail(4, 6, "Shop", "shop@x.test", ME)]),
            convo("5", vec![mail(5, 5, "Shop", "shop@x.test", ME)]),
            convo("6", vec![mail(6, 4, "Shop Sale", "shop@x.test", ME)]),
        ];
        assert_eq!(
            laid_out(groups, ListGrouping::Sender),
            [
                line("bot@hub.test", &["1", "2", "3"]),
                line("Shop", &["4", "5", "6"])
            ]
        );
    }
}
