//! Tasks in the calendar's views (#783): the task panel's tasks, placed on
//! the days they are due and on the hour grid where they are due at a time.
//! A click on a task's check completes it, a drag moves it, a click shows
//! it and a double click opens it.
//!
//! What is done to a task the task panel does: it reads and writes the task
//! lists for both, so the two never disagree and Undo works in either.

use std::sync::Arc;

use adw::prelude::*;
use chrono::{Duration, NaiveDate};
use relm4::prelude::*;

use super::ctx::{long_day, Act, Anchor, TaskMark};
use super::inspect::{line, Ask};
use super::paint::Rgba;
use super::{CalendarOutput, CalendarPage};
use crate::calendar::model::{Comp, Occ, OccKey};
use crate::calendar::tasks::{self, Due, Task, TaskKey};
use crate::i18n::{i18n, i18n_f};
use crate::ui::task_panel::Feed;

/// What the calendar asks of the task panel.
#[derive(Debug, Clone)]
pub(crate) enum TaskAct {
    /// Read the tasks for the views, or stop.
    Want(bool),
    Done(TaskKey, bool),
    Open(TaskKey),
    Move(TaskKey, Due),
    /// A new due day, or none.
    Due(TaskKey, Option<NaiveDate>),
    Delete(TaskKey),
    /// The dialog for a new task, due on the day given.
    New(Option<NaiveDate>),
    Undo,
}

fn key_of(task: &TaskKey) -> OccKey {
    OccKey {
        calendar: task.list.clone(),
        uid: task.uid.clone(),
        rid: String::new(),
    }
}

impl CalendarPage {
    /// Ask the task panel for the tasks while the views show them.
    pub(super) fn want_tasks(&self, sender: &ComponentSender<Self>) {
        if self.prefs.calendar_tasks {
            let _ = sender.output(CalendarOutput::Task(TaskAct::Want(true)));
        }
    }

    /// The task panel's tasks, read again or changed.
    pub(super) fn on_tasks(&mut self, feed: Arc<Feed>) {
        self.tasks = feed;
        self.ctx.borrow_mut().tasks.clear();
        self.refresh();
    }

    /// The tasks in `[from, to)` as the views place them, each marked in
    /// the views' context.
    pub(super) fn task_occs(&self, from: i64, to: i64) -> Vec<Occ> {
        if !self.prefs.calendar_tasks {
            return Vec::new();
        }
        let today = chrono::Local::now().date_naive();
        let mut ctx = self.ctx.borrow_mut();
        let mut out = Vec::new();
        for t in &self.tasks.tasks {
            if t.done && !self.prefs.calendar_done_tasks {
                continue;
            }
            let Some(o) = tasks::occ(t, today, self.prefs.overdue_today) else {
                continue;
            };
            if o.end <= from || o.start >= to {
                continue;
            }
            let list = self.tasks.lists.get(&t.key.list);
            let mark = TaskMark {
                done: t.done,
                late: tasks::late(t, today),
                color: list.map_or(Rgba::new(0.21, 0.52, 0.89, 1.0), |l| Rgba::hex(&l.color)),
                writable: list.is_some_and(|l| l.writable) && !self.tasks.locked.contains(&t.key),
            };
            ctx.tasks.insert(o.key.clone(), mark);
            out.push(o);
        }
        out
    }

    /// The tasks a search's words are all in, any day they are due.
    pub(super) fn task_results(&self, wanted: &dyn Fn(&Comp) -> bool) -> Vec<Occ> {
        let mut found = self.task_occs(i64::MIN, i64::MAX);
        found.retain(|o| wanted(&o.comp));
        found
    }

    /// The task an occurrence on screen is, if it is one.
    fn task_of(&self, key: &OccKey) -> Option<Task> {
        if !self.ctx.borrow().tasks.contains_key(key) {
            return None;
        }
        self.tasks
            .tasks
            .iter()
            .find(|t| t.key.list == key.calendar && t.key.uid == key.uid)
            .cloned()
    }

    /// Do `act` if it is about a task: answers whether it was.
    pub(super) fn task_act(&mut self, act: &Act, sender: &ComponentSender<Self>) -> bool {
        let key = match act {
            Act::Select(Some(k), _) | Act::Open(k) | Act::Tick(k) => k,
            Act::Move { key, .. } => key,
            Act::Menu { key: Some(k), .. } => k,
            _ => return false,
        };
        let Some(task) = self.task_of(key) else {
            return false;
        };
        let ask = |a: TaskAct| {
            let _ = sender.output(CalendarOutput::Task(a));
        };
        match act {
            Act::Select(_, anchor) => {
                self.select_task(key);
                if let Some(anchor) = anchor {
                    self.task_popover(&task, anchor, sender);
                }
            }
            Act::Open(_) => {
                self.select_task(key);
                ask(TaskAct::Open(task.key));
            }
            Act::Tick(_) => ask(TaskAct::Done(task.key, !task.done)),
            Act::Move { start, .. } => {
                let all_day = super::find_occ(&self.shown, key)
                    .or_else(|| super::find_occ(&self.panel_shown, key))
                    .is_none_or(|o| o.all_day);
                let to = if all_day {
                    Due::Day(crate::calendar::time::local_day(*start))
                } else {
                    Due::At(*start)
                };
                ask(TaskAct::Move(task.key, to));
            }
            Act::Menu { anchor, .. } => {
                self.select_task(key);
                self.task_menu(&task, anchor, sender);
            }
            _ => {}
        }
        true
    }

    /// Do what the popover or a key asked if the selection is a task:
    /// answers whether it was.
    pub(super) fn task_ask(&mut self, ask: &Ask, sender: &ComponentSender<Self>) -> bool {
        let Some(key) = self.ctx.borrow().selected.clone() else {
            return false;
        };
        let Some(task) = self.task_of(&key) else {
            return false;
        };
        let act = match ask {
            Ask::Edit => TaskAct::Open(task.key),
            Ask::Delete => TaskAct::Delete(task.key),
            _ => return true,
        };
        if let Some(p) = self.popover.take() {
            crate::ui::context_menu::popdown(&p);
        }
        let _ = sender.output(CalendarOutput::Task(act));
        true
    }

    fn select_task(&mut self, key: &OccKey) {
        if let Some(p) = self.popover.take() {
            crate::ui::context_menu::popdown(&p);
        }
        self.ctx.borrow_mut().selected = Some(key.clone());
        self.parts.grid.redraw();
        self.parts.month.redraw();
        self.parts.panel.grid.redraw();
    }

    /// What the task panel said was done, with Undo while it can be.
    pub(super) fn task_toast(&self, text: &str, undo: bool, sender: &ComponentSender<Self>) {
        let t = adw::Toast::new(text);
        t.set_timeout(6);
        if undo {
            t.set_button_label(Some(&i18n("Undo")));
            let s = sender.output_sender().clone();
            t.connect_button_clicked(move |_| {
                let _ = s.send(CalendarOutput::Task(TaskAct::Undo));
            });
        }
        self.parts.toasts.add_toast(t);
    }

    /// A task's details where it was clicked: its list, when it is due and
    /// its notes, with Delete, its check and Edit.
    fn task_popover(&mut self, task: &Task, anchor: &Anchor, sender: &ComponentSender<Self>) {
        let list = self.tasks.lists.get(&task.key.list);
        let writable = self
            .ctx
            .borrow()
            .tasks
            .get(&key_of(&task.key))
            .is_some_and(|m| m.writable);
        let bx = gtk::Box::new(gtk::Orientation::Vertical, 10);
        bx.add_css_class("calendar-inspector");
        bx.set_width_request(320);
        let title = gtk::Label::new(Some(
            &Some(task.comp.summary.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| i18n("Untitled")),
        ));
        title.add_css_class("title-3");
        title.set_wrap(true);
        title.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        title.set_xalign(0.0);
        title.set_max_width_chars(36);
        if task.done {
            let attrs = gtk::pango::AttrList::new();
            attrs.insert(gtk::pango::AttrInt::new_strikethrough(true));
            title.set_attributes(Some(&attrs));
        }
        bx.append(&title);
        if let Some(l) = list {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            row.append(&crate::ui::context_menu::swatch_widget(&l.color, true));
            let name = gtk::Label::new(Some(&l.name));
            name.add_css_class("dim-label");
            name.set_ellipsize(gtk::pango::EllipsizeMode::End);
            row.append(&name);
            bx.append(&row);
        }
        if let Some(day) = task.due {
            let when = match task.due_at {
                Some(at) => format!("{} · {}", long_day(day), crate::datefmt::time(at)),
                None => long_day(day),
            };
            let today = chrono::Local::now().date_naive();
            let text = if tasks::late(task, today) {
                i18n_f("Overdue since {date}", &[("date", &when)])
            } else {
                i18n_f("Due {date}", &[("date", &when)])
            };
            let due = line("x-office-calendar-symbolic", &text);
            // Not selectable: the first label to take the focus would come
            // up selected, looking open for typing (#761).
            if let Some(label) = due.last_child().and_downcast::<gtk::Label>() {
                label.set_selectable(false);
            }
            if tasks::late(task, today) {
                due.add_css_class("error");
            }
            bx.append(&due);
        }
        if task.repeats() {
            if let (Some(rule), Some(start)) = (task.comp.rrule.as_ref(), task.due) {
                bx.append(&line(
                    "media-playlist-repeat-symbolic",
                    &super::repeat::describe(rule, start),
                ));
            }
        }
        if !task.comp.description.trim().is_empty() {
            let notes = gtk::Label::new(Some(task.comp.description.trim()));
            notes.set_wrap(true);
            notes.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            notes.set_xalign(0.0);
            notes.set_selectable(true);
            notes.set_max_width_chars(40);
            let scroller = gtk::ScrolledWindow::new();
            scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
            scroller.set_propagate_natural_height(true);
            scroller.set_max_content_height(180);
            scroller.set_child(Some(&notes));
            scroller.add_css_class("calendar-notes");
            bx.append(&scroller);
        }

        let pop = gtk::Popover::new();
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        actions.set_halign(gtk::Align::End);
        let button = |label: String, act: fn(TaskKey, bool) -> TaskAct| {
            let b = gtk::Button::with_label(&label);
            let (s, p, k, done) = (
                sender.output_sender().clone(),
                pop.clone(),
                task.key.clone(),
                task.done,
            );
            b.connect_clicked(move |_| {
                crate::ui::context_menu::popdown(&p);
                let _ = s.send(CalendarOutput::Task(act(k.clone(), done)));
            });
            b
        };
        if writable {
            let delete = button(i18n("Delete"), |k, _| TaskAct::Delete(k));
            delete.add_css_class("destructive-action");
            actions.append(&delete);
            let label = if task.done {
                i18n("Mark as Not Completed")
            } else {
                i18n("Mark as Completed")
            };
            actions.append(&button(label, |k, done| TaskAct::Done(k, !done)));
        }
        let edit = button(
            if writable {
                i18n("Edit")
            } else {
                i18n("Details")
            },
            |k, _| TaskAct::Open(k),
        );
        edit.add_css_class("suggested-action");
        actions.append(&edit);
        bx.append(&actions);

        pop.set_child(Some(&bx));
        pop.set_parent(&anchor.widget);
        pop.set_pointing_to(Some(&anchor.rect));
        pop.set_position(gtk::PositionType::Right);
        pop.connect_closed(|p| {
            let p = p.clone();
            gtk::glib::idle_add_local_once(move || {
                if p.parent().is_some() {
                    p.unparent();
                }
            });
        });
        crate::ui::context_menu::popup(&pop);
        edit.grab_focus();
        self.popover = Some(pop);
    }

    /// A task's right-click menu, as the task panel's.
    fn task_menu(&self, task: &Task, anchor: &Anchor, sender: &ComponentSender<Self>) {
        use crate::ui::context_menu::{show_context_menu, MenuEntry};
        let writable = self
            .ctx
            .borrow()
            .tasks
            .get(&key_of(&task.key))
            .is_some_and(|m| m.writable);
        let item = |label: String, act: TaskAct| {
            let s = sender.output_sender().clone();
            MenuEntry::new(label, move || {
                let _ = s.send(CalendarOutput::Task(act.clone()));
            })
        };
        let key = &task.key;
        let edit = if writable {
            i18n("Edit…")
        } else {
            i18n("Details…")
        };
        let mut groups = vec![vec![
            item(edit, TaskAct::Open(key.clone())).icon("document-edit-symbolic")
        ]];
        if writable {
            let done = if task.done {
                i18n("Mark as Not Completed")
            } else {
                i18n("Mark as Completed")
            };
            groups[0].push(item(done, TaskAct::Done(key.clone(), !task.done)));
            if !task.done {
                let today = chrono::Local::now().date_naive();
                let due = |label: String, day: Option<NaiveDate>| {
                    item(label, TaskAct::Due(key.clone(), day))
                };
                groups.push(vec![
                    due(i18n("Due Today"), Some(today)),
                    due(i18n("Due Tomorrow"), Some(today + Duration::days(1))),
                    due(i18n("Due in a Week"), Some(today + Duration::days(7))),
                    due(i18n("No Due Date"), None),
                ]);
            }
            groups.push(vec![
                item(i18n("Delete"), TaskAct::Delete(key.clone())).icon("user-trash-symbolic")
            ]);
        }
        let r = anchor.rect;
        show_context_menu(&anchor.widget, f64::from(r.x()), f64::from(r.y()), groups);
    }

    /// "New Task Here" for the menu on a day, with the tasks shown.
    pub(super) fn new_task_entry(
        &self,
        at: i64,
        sender: &ComponentSender<Self>,
    ) -> Option<crate::ui::context_menu::MenuEntry> {
        if !self.prefs.calendar_tasks {
            return None;
        }
        let day = crate::calendar::time::local_day(at);
        let s = sender.output_sender().clone();
        Some(
            crate::ui::context_menu::MenuEntry::new(i18n("New Task Here"), move || {
                let _ = s.send(CalendarOutput::Task(TaskAct::New(Some(day))));
            })
            .icon("hylki-tasks-symbolic"),
        )
    }
}
