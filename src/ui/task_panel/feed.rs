//! The tasks the calendar's views show (#783), from the panel's own reading:
//! one reading and one writer, so a task ticked, moved or edited in either
//! shows so in both at once, and Undo puts it back in both.
//!
//! The panel reads for the calendar whether or not it is on screen itself.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use relm4::prelude::*;

use super::{TaskOutput, TaskPanel};
use crate::calendar::tasks::{self, Task, TaskKey};
use crate::calendar::AccountNames;

/// A task list, as the calendar draws its tasks.
#[derive(Debug, Clone)]
pub(crate) struct FeedList {
    /// "Account · List".
    pub(crate) name: String,
    /// `#rrggbb`.
    pub(crate) color: String,
    pub(crate) writable: bool,
}

/// What the calendar is handed: every task of the lists not hidden.
#[derive(Debug, Default)]
pub(crate) struct Feed {
    pub(crate) tasks: Vec<Task>,
    pub(crate) lists: HashMap<String, FeedList>,
    /// Tasks made and not yet read back, which nothing can be done to yet.
    pub(crate) locked: HashSet<TaskKey>,
}

impl TaskPanel {
    /// The calendar wants the tasks, or no longer does.
    pub(super) fn set_feed(
        &mut self,
        on: bool,
        names: AccountNames,
        sender: &ComponentSender<Self>,
    ) {
        self.feed = on;
        if !on {
            return;
        }
        if self.listed_at.is_none() {
            // Read for the first time: each list read hands the tasks on.
            self.names = names;
            self.list(sender);
        } else {
            self.publish(sender);
        }
    }

    /// Hand the calendar what is loaded now.
    pub(super) fn publish(&mut self, sender: &ComponentSender<Self>) {
        if !self.feed {
            return;
        }
        let mut all: Vec<Task> = Vec::new();
        for l in self.lists.iter().filter(|l| !self.hidden.contains(&l.uid)) {
            if let Some(loaded) = self.loaded.get_mut(&l.uid) {
                all.extend(tasks::read(&l.uid, &loaded.book, &mut loaded.zones));
            }
        }
        let lists = self
            .lists
            .iter()
            .map(|l| {
                let list = FeedList {
                    name: l.full_name(),
                    color: l.color.clone(),
                    writable: self.writable(l),
                };
                (l.uid.clone(), list)
            })
            .collect();
        let feed = Feed {
            tasks: all,
            lists,
            locked: self.fresh.clone(),
        };
        let _ = sender.output(TaskOutput::Feed(Arc::new(feed)));
    }
}
