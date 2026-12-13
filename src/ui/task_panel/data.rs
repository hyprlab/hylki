//! The task panel's reading and writing: the lists read off the UI thread
//! and again when EDS says one changed, and each change shown at once and
//! written in the background, in the order it was made.

use std::sync::mpsc;
use std::time::{Duration as StdDuration, Instant};

use chrono::NaiveDate;
use gtk::glib;
use relm4::prelude::*;

use super::{Cmd, TaskInput, TaskOutput, TaskPanel};
use crate::calendar::edit::Change;
use crate::calendar::prefs::CalendarPrefs;
use crate::calendar::store::{self, Backend, CalInfo, Loaded};
use crate::calendar::tasks::{self, TaskKey};
use crate::calendar::AccountNames;
use crate::i18n::{i18n, i18n_f};

/// How long what was read is trusted before a visit asks again.
const LIST_AGAIN: StdDuration = StdDuration::from_secs(20);

/// Changes to one or more lists, made in order; the first that fails stops
/// the rest, so a task moved is not removed when it could not be added.
pub(super) struct Job {
    backend: Backend,
    writes: Vec<(CalInfo, Vec<Change>)>,
}

/// The one thread that writes: a tick and its undo a moment later must not
/// overtake each other.
pub(super) fn writer(done: relm4::Sender<Cmd>) -> mpsc::Sender<Job> {
    let (tx, rx) = mpsc::channel::<Job>();
    std::thread::spawn(move || {
        for job in rx {
            let result = job.writes.iter().try_for_each(|(list, changes)| {
                store::apply(job.backend, list, changes).map_err(|e| (list.full_name(), e))
            });
            let lists = job.writes.into_iter().map(|(l, _)| l.uid).collect();
            let _ = done.send(Cmd::Written(lists, result));
        }
    });
    tx
}

impl TaskPanel {
    pub(super) fn on_shown(&mut self, names: AccountNames, sender: &ComponentSender<Self>) {
        self.names = names;
        let first = self.listed_at.is_none();
        if self.listed_at.is_none_or(|t| t.elapsed() >= LIST_AGAIN) {
            self.list(sender);
            // The first time there are no lists yet to ask for.
            if !first {
                self.ask_servers(false);
            }
        }
        self.redraw(sender);
    }

    /// List the task lists again.
    pub(super) fn list(&mut self, sender: &ComponentSender<Self>) {
        self.listed_at = Some(Instant::now());
        let (backend, names) = (self.backend, self.names.clone());
        let s = sender.command_sender().clone();
        std::thread::spawn(move || {
            let _ = s.send(Cmd::Lists(store::calendars(backend, names)));
        });
    }

    /// Ask the servers for what changed, and with `lists` for lists made
    /// since, which the account finds rather than any list in it.
    pub(super) fn ask_servers(&self, lists: bool) {
        let backend = self.backend;
        let all = self.lists.clone();
        let cals: Vec<CalInfo> = self.shown().cloned().collect();
        std::thread::spawn(move || {
            if lists {
                store::find_lists(backend, &all);
            }
            for c in &cals {
                store::refresh(backend, c);
            }
        });
    }

    pub(super) fn on_lists(&mut self, r: Result<Vec<CalInfo>, String>, sender: &ComponentSender<Self>) {
        let lists: Vec<CalInfo> = match r {
            Ok(l) => l.into_iter().filter(|c| c.tasks).collect(),
            Err(e) => {
                let _ = sender.output(TaskOutput::Error(i18n_f("Could not read the task lists: {e}", &[("e", &e)])));
                return;
            }
        };
        let first = self.lists.is_empty();
        let names = |l: &[CalInfo]| l.iter().map(|c| (c.uid.clone(), c.full_name())).collect::<Vec<_>>();
        let changed = names(&lists) != names(&self.lists);
        self.loaded.retain(|u, _| lists.iter().any(|l| l.uid == *u));
        self.errors.clear();
        self.lists = lists;
        // A list that is gone for now (an account signed out), or hidden,
        // is only not shown: the choice stays saved for when it is back.
        if self.picked.as_deref().is_some_and(|p| self.info(p).is_none() || self.hidden.contains(p)) {
            self.picked = None;
        }
        if changed || first {
            self.fill_picker();
            self.parts.lists.fill(&self.lists, &self.hidden);
        }
        self.load_shown(sender);
        if first {
            self.ask_servers(false);
        }
        self.sync_entry();
        self.redraw(sender);
    }

    fn fill_picker(&self) {
        let mut labels = vec![i18n("All Tasks")];
        labels.extend(self.shown().map(CalInfo::full_name));
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let at = self
            .picked
            .as_ref()
            .and_then(|p| self.shown().position(|l| l.uid == *p))
            .map_or(0, |i| i as u32 + 1);
        self.filling.set(true);
        self.parts.picker.set_model(Some(&gtk::StringList::new(&labels)));
        self.parts.picker.set_selected(at);
        self.filling.set(false);
    }

    /// Read the lists shown that are not read yet: a hidden one is read
    /// once it is shown.
    fn load_shown(&self, sender: &ComponentSender<Self>) {
        for uid in self.shown_uids() {
            if !self.loaded.contains_key(&uid) {
                self.load(&uid, sender);
            }
        }
    }

    /// Save the lists hidden in the popover, and show what that leaves.
    pub(super) fn save_hidden(&mut self, sender: &ComponentSender<Self>) {
        let mut list: Vec<String> = self.hidden.iter().cloned().collect();
        list.sort();
        CalendarPrefs::update(|p| p.hidden_tasks = list);
        self.on_hidden(sender);
    }

    /// Show the lists not hidden. The list picked goes to All Tasks once
    /// it is hidden, as the picker no longer has it.
    pub(super) fn on_hidden(&mut self, sender: &ComponentSender<Self>) {
        if self.picked.as_ref().is_some_and(|p| self.hidden.contains(p)) {
            self.picked = None;
            CalendarPrefs::update(|p| p.task_list = String::new());
        }
        self.fill_picker();
        self.parts.lists.fill(&self.lists, &self.hidden);
        self.load_shown(sender);
        self.sync_entry();
        self.redraw(sender);
    }

    pub(super) fn load(&self, uid: &str, sender: &ComponentSender<Self>) {
        let Some(list) = self.info(uid).cloned() else {
            return;
        };
        let backend = self.backend;
        let epoch = self.epochs.get(uid).copied().unwrap_or(0);
        let s = sender.command_sender().clone();
        std::thread::spawn(move || {
            let r = store::load(backend, &list);
            let _ = s.send(Cmd::Loaded(list.uid, epoch, r));
        });
    }

    pub(super) fn on_loaded(&mut self, uid: String, epoch: u64, r: Result<Loaded, String>, sender: &ComponentSender<Self>) {
        // Read before a change made here since: it would show the task as
        // it was. The write's own end reads the list again.
        if self.epochs.get(&uid).copied().unwrap_or(0) != epoch || self.info(&uid).is_none() {
            return;
        }
        match r {
            Ok(l) => {
                if let Some((bus, path)) = &l.watch {
                    if !self.watched.contains_key(&uid) {
                        let (s, id) = (sender.command_sender().clone(), uid.clone());
                        let sub = store::on_change(bus, path, move || {
                            let _ = s.send(Cmd::Changed(id.clone()));
                        });
                        if let Some(sub) = sub {
                            self.watched.insert(uid.clone(), sub);
                        }
                    }
                }
                self.errors.remove(&uid);
                self.fresh.retain(|k| k.list != uid);
                self.loaded.insert(uid, l);
            }
            Err(e) => {
                tracing::warn!(list = %uid, "task list did not load: {e}");
                self.errors.insert(uid);
            }
        }
        self.sync_entry();
        self.redraw(sender);
    }

    /// Read a changed list again, once a burst of changes is over.
    pub(super) fn on_changed(&mut self, uid: String, sender: &ComponentSender<Self>) {
        if !self.reading.insert(uid.clone()) {
            return;
        }
        let s = sender.input_sender().clone();
        glib::timeout_add_local_once(StdDuration::from_millis(400), move || {
            let _ = s.send(TaskInput::Read(uid));
        });
    }

    /// Make `writes`: in what is loaded now, and in the lists themselves in
    /// the background.
    fn write(&mut self, writes: Vec<(String, Vec<Change>)>) {
        let mut job = Job {
            backend: self.backend,
            writes: Vec::new(),
        };
        for (uid, changes) in writes {
            let Some(list) = self.info(&uid).cloned() else {
                continue;
            };
            if let Some(l) = self.loaded.get_mut(&uid) {
                store::apply_local(&mut l.book, &changes);
            }
            for c in &changes {
                if let Change::Create(node) = c {
                    self.fresh.insert(TaskKey {
                        list: uid.clone(),
                        uid: node.text("UID"),
                    });
                }
            }
            *self.epochs.entry(uid.clone()).or_default() += 1;
            *self.writing.entry(uid).or_default() += 1;
            job.writes.push((list, changes));
        }
        let _ = self.writer.send(job);
    }

    pub(super) fn on_written(&mut self, lists: Vec<String>, r: Result<(), (String, String)>, sender: &ComponentSender<Self>) {
        if let Err((list, e)) = r {
            tracing::warn!("tasks: a change to {list} failed: {e}");
            let _ = sender.output(TaskOutput::Error(i18n_f(
                "Could not save the change to {calendar}: {e}",
                &[("calendar", &list), ("e", &e)],
            )));
            self.undo.clear();
            if let Some(t) = self.toast.take() {
                t.dismiss();
            }
        }
        for uid in lists {
            let left = self.writing.entry(uid.clone()).or_default();
            *left = left.saturating_sub(1);
            // What the list holds now: the change as the server kept it, or
            // as it was before one that failed.
            if *left == 0 {
                self.on_changed(uid, sender);
            }
        }
    }

    pub(super) fn add(&mut self, list: &str, title: &str, notes: &str, due: Option<NaiveDate>, sender: &ComponentSender<Self>) {
        let node = tasks::create(title, notes, due);
        self.write(vec![(list.to_string(), vec![Change::Create(node)])]);
        self.redraw(sender);
    }

    /// Complete a task, and what is left of its steps with it, or take up a
    /// completed one again.
    pub(super) fn set_done(&mut self, key: &TaskKey, done: bool, sender: &ComponentSender<Self>) {
        let Some(comp) = self.comp(key) else {
            return;
        };
        let server_repeats = self.info(&key.list).is_some_and(|l| l.repeats_tasks);
        let Some(loaded) = self.loaded.get_mut(&key.list) else {
            return;
        };
        let mut was = vec![comp.clone()];
        let mut changes = Vec::new();
        let mut again = false;
        if done {
            let node = tasks::complete(&comp, server_repeats, super::today(), &mut loaded.zones);
            again = node.text("STATUS") != "COMPLETED";
            changes.push(Change::Replace(node));
            // A repeating task's steps are for next time too.
            if !again {
                for step in tasks::steps(&loaded.book, &key.uid) {
                    if matches!(
                        step.status,
                        crate::calendar::model::Status::Completed | crate::calendar::model::Status::Cancelled
                    ) {
                        continue;
                    }
                    changes.push(Change::Replace(tasks::complete(&step, true, super::today(), &mut loaded.zones)));
                    was.push(step);
                }
            }
        } else {
            changes.push(Change::Replace(tasks::reopen(&comp)));
        }
        self.write(vec![(key.list.clone(), changes)]);
        self.undo = was
            .into_iter()
            .map(|c| {
                let key = TaskKey {
                    list: key.list.clone(),
                    uid: c.uid.clone(),
                };
                (key, c)
            })
            .collect();
        if done {
            let text = match self.next_due(key).filter(|_| again) {
                Some(day) => i18n_f("Next due {date}", &[("date", &super::rows::day_text(day, super::today()))]),
                None => i18n("Task completed"),
            };
            self.say(&text, sender);
        }
        self.publish(sender);
        let s = sender.input_sender().clone();
        glib::timeout_add_local_once(StdDuration::from_millis(super::LINGER_MS), move || {
            let _ = s.send(TaskInput::Redraw);
        });
    }

    /// Move a task to another day or time, dragged there in the calendar.
    pub(super) fn reschedule(&mut self, key: &TaskKey, to: tasks::Due, sender: &ComponentSender<Self>) {
        let (Some(comp), Some(loaded)) = (self.comp(key), self.loaded.get_mut(&key.list)) else {
            return;
        };
        let node = tasks::reschedule(&comp, to, &mut loaded.zones);
        self.write(vec![(key.list.clone(), vec![Change::Replace(node)])]);
        self.undo = vec![(key.clone(), comp)];
        self.say(&i18n("Task moved"), sender);
        self.redraw(sender);
    }

    fn next_due(&mut self, key: &TaskKey) -> Option<NaiveDate> {
        let l = self.loaded.get_mut(&key.list)?;
        tasks::read(&key.list, &l.book, &mut l.zones)
            .into_iter()
            .find(|t| t.key == *key)?
            .due
    }

    pub(super) fn save(&mut self, key: &TaskKey, title: &str, notes: &str, due: Option<NaiveDate>, sender: &ComponentSender<Self>) {
        let (Some(comp), Some(loaded)) = (self.comp(key), self.loaded.get_mut(&key.list)) else {
            return;
        };
        let node = tasks::edit(&comp, title, notes, due, &mut loaded.zones);
        self.write(vec![(key.list.clone(), vec![Change::Replace(node)])]);
        self.redraw(sender);
    }

    /// Put a task in another list: added there first, so it is never in
    /// neither.
    pub(super) fn move_to(
        &mut self,
        key: &TaskKey,
        list: &str,
        title: &str,
        notes: &str,
        due: Option<NaiveDate>,
        sender: &ComponentSender<Self>,
    ) {
        let (Some(comp), Some(loaded)) = (self.comp(key), self.loaded.get_mut(&key.list)) else {
            return;
        };
        let node = tasks::for_another_list(&tasks::edit(&comp, title, notes, due, &mut loaded.zones));
        self.write(vec![
            (list.to_string(), vec![Change::Create(node)]),
            (key.list.clone(), vec![Change::Remove { uid: key.uid.clone() }]),
        ]);
        self.redraw(sender);
    }

    /// Delete a task and its steps, the steps first: Google takes them along
    /// with the task, and would then not find them.
    pub(super) fn delete(&mut self, key: &TaskKey, sender: &ComponentSender<Self>) {
        let (Some(comp), Some(loaded)) = (self.comp(key), self.loaded.get(&key.list)) else {
            return;
        };
        let steps = tasks::steps(&loaded.book, &key.uid);
        let remove = |uid: &str| Change::Remove { uid: uid.to_string() };
        let mut changes: Vec<Change> = steps.iter().rev().map(|s| remove(&s.uid)).collect();
        changes.push(remove(&key.uid));
        self.write(vec![(key.list.clone(), changes)]);
        self.redraw(sender);
        // Steps put back would not find their task again under the id
        // Google gives it, so those are asked about first instead.
        self.undo = if steps.is_empty() {
            vec![(key.clone(), comp)]
        } else {
            Vec::new()
        };
        self.say(&i18n("Task deleted"), sender);
    }

    /// Put the last change back: the task as it was, or made again.
    pub(super) fn undo_last(&mut self, sender: &ComponentSender<Self>) {
        let mut writes: Vec<(String, Vec<Change>)> = Vec::new();
        for (key, comp) in std::mem::take(&mut self.undo) {
            let node = comp.node.clone();
            let change = if self.comp(&key).is_some() {
                Change::Replace(node)
            } else {
                Change::Create(node)
            };
            match writes.iter_mut().find(|(l, _)| *l == key.list) {
                Some((_, c)) => c.push(change),
                None => writes.push((key.list, vec![change])),
            }
        }
        if !writes.is_empty() {
            self.write(writes);
            self.redraw(sender);
        }
    }
}
