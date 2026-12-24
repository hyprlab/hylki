//! The task panel (#783): the task lists Evolution Data Server keeps in step
//! with Google Tasks, Microsoft 365, CalDAV servers and this computer, down
//! the right of the window in the day panel's place. Tasks are grouped by
//! when they are due; a tick completes one, a click opens it.
//!
//! The panel does its own reading and writing, off the UI thread (see
//! `data`). It hands the app the errors for the status bar, and the tasks
//! the calendar's views show with what they ask done to them (see `feed`).

use std::collections::{HashMap, HashSet};

use adw::prelude::*;
use chrono::{Duration, NaiveDate};
use relm4::prelude::*;

use crate::calendar::prefs::CalendarPrefs;
use crate::calendar::store::{Backend, CalInfo, Loaded};
use crate::calendar::tasks::{self, Task, TaskKey};
use crate::calendar::{AccountNames, Found, Item, ItemKind, When, Words};
use crate::i18n::{i18n, i18n_f, ni18n_f};
use crate::ui::calendar_item::{Editing, Start};
use crate::ui::context_menu::{show_context_menu, MenuEntry};

mod data;
mod feed;
mod lists;
mod rows;

pub(crate) use feed::Feed;

use rows::RowSpec;

/// How often the panel looks at the clock, in seconds: the sections move on
/// at midnight, and the servers are asked for changes now and then.
const TICK: u32 = 60;
/// Ticks between asking the servers while the panel is on screen.
const ASK_EVERY: u32 = 5;
/// How long a ticked task stays before it goes, so the tick is seen.
const LINGER_MS: u64 = 450;
/// The completed tasks listed, the latest.
const DONE_SHOWN: usize = 100;

#[derive(Debug)]
pub(crate) enum TaskInput {
    /// The panel came on screen.
    Shown(AccountNames),
    /// The calendar's views show the tasks, or stopped (#783).
    Feed(bool, AccountNames),
    /// Read the lists again (a task made elsewhere in the app, say).
    Reload,
    /// The Refresh button: ask the servers too, for new lists as well.
    Refresh,
    Tick,
    Redraw,
    Lists(Result<Vec<CalInfo>, String>),
    Loaded {
        list: String,
        epoch: u64,
        result: Result<Loaded, String>,
    },
    /// A list's revision moved: another app, or the server, changed it.
    Changed(String),
    Read(String),
    Written {
        lists: Vec<String>,
        result: Result<(), (String, String)>,
    },
    /// The list picked in the header: 0 for all of them.
    Pick(u32),
    /// Show or hide these lists, from the Task Lists popover.
    ShowLists(Vec<String>, bool),
    OnlyList(String),
    /// Ask for a name of the user's own for a list (#878).
    Alias(String),
    ShowAllLists,
    /// Settings showed or hid an account's lists, and has saved them.
    HiddenChanged,
    /// A line typed in the entry.
    Add(String),
    /// The header's +: the dialog.
    New,
    SetDone(TaskKey, bool),
    Open(TaskKey),
    Menu(TaskKey, gtk::Widget, f64, f64),
    Due(TaskKey, Option<NaiveDate>),
    /// Dragged to another day or time in the calendar.
    MoveTo(TaskKey, tasks::Due),
    /// The dialog for a new task, due on the day given.
    NewOn(Option<NaiveDate>),
    Delete(TaskKey),
    DeleteAll(TaskKey),
    /// The dialog was confirmed, for a task or a new one, with the list
    /// picked in it.
    Saved(Option<TaskKey>, Item, Option<String>),
    /// A row was clicked, or Enter pressed on it.
    Activated(usize),
    Undo,
}

/// What the background work answers with.
#[derive(Debug)]
pub(crate) enum Cmd {
    Lists(Result<Vec<CalInfo>, String>),
    Loaded(String, u64, Result<Loaded, String>),
    Written(Vec<String>, Result<(), (String, String)>),
    Changed(String),
}

#[derive(Debug)]
pub(crate) enum TaskOutput {
    Error(String),
    /// The tasks, for the calendar's views.
    Feed(std::sync::Arc<Feed>),
    /// What was done, said where the panel isn't on screen to say it: with
    /// `undo`, the toast's Undo sends `TaskInput::Undo`.
    Toast { text: String, undo: bool },
    /// A list was given another name here, which the calendar shows too.
    ListsRenamed,
}

struct Parts {
    header: adw::HeaderBar,
    picker: gtk::DropDown,
    lists: lists::ListsMenu,
    entry: gtk::Entry,
    add: gtk::Button,
    stack: gtk::Stack,
    scroller: gtk::ScrolledWindow,
    list: gtk::ListBox,
    empty: adw::StatusPage,
    /// The empty page's way back from every list hidden.
    show_all: gtk::Button,
    toasts: adw::ToastOverlay,
}

pub(crate) struct TaskPanel {
    backend: Backend,
    names: AccountNames,
    /// Every task list, the hidden ones too.
    lists: Vec<CalInfo>,
    /// The lists left out of the panel, by UID (`hidden_tasks`).
    hidden: HashSet<String>,
    loaded: HashMap<String, Loaded>,
    errors: HashSet<String>,
    /// The list shown, or every one.
    picked: Option<String>,
    show_done: bool,
    parts: Parts,
    /// What the rows on screen were made from, to leave them be when
    /// nothing in them changed.
    drawn: Vec<RowSpec>,
    drawn_on: Option<NaiveDate>,
    /// Filling the picker, not the user picking.
    filling: std::rc::Rc<std::cell::Cell<bool>>,
    watched: HashMap<String, gtk::gio::SignalSubscriptionId>,
    /// Reads waiting out a burst of changes.
    reading: HashSet<String>,
    /// Bumped by each change made here: a read begun before it is stale.
    epochs: HashMap<String, u64>,
    /// Changes on their way to each list.
    writing: HashMap<String, usize>,
    writer: std::sync::mpsc::Sender<data::Job>,
    /// Tasks made here and not yet read back. Google gives a new task an id
    /// of its own, so nothing can be done to it under this one.
    fresh: HashSet<TaskKey>,
    undo: Vec<(TaskKey, std::sync::Arc<crate::calendar::model::Comp>)>,
    toast: Option<adw::Toast>,
    listed_at: Option<std::time::Instant>,
    ticks: u32,
    /// The calendar's views show the tasks, so they are read and handed on
    /// whether or not the panel is on screen.
    feed: bool,
}

impl Component for TaskPanel {
    type Init = ();
    type Input = TaskInput;
    type Output = TaskOutput;
    type CommandOutput = Cmd;
    type Root = gtk::Box;
    type Widgets = ();

    fn init_root() -> gtk::Box {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.add_css_class("task-panel");
        root
    }

    fn init(_: (), root: gtk::Box, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        let filling = std::rc::Rc::new(std::cell::Cell::new(false));
        let parts = build(&root, &filling, &sender);
        let prefs = CalendarPrefs::load();
        let model = TaskPanel {
            backend: crate::calendar::store::backend(),
            names: AccountNames::default(),
            lists: Vec::new(),
            hidden: prefs.hidden_tasks.iter().cloned().collect(),
            loaded: HashMap::new(),
            errors: HashSet::new(),
            picked: Some(prefs.task_list).filter(|l| !l.is_empty()),
            show_done: false,
            parts,
            drawn: Vec::new(),
            drawn_on: None,
            filling,
            watched: HashMap::new(),
            reading: HashSet::new(),
            epochs: HashMap::new(),
            writing: HashMap::new(),
            writer: data::writer(sender.command_sender().clone()),
            fresh: HashSet::new(),
            undo: Vec::new(),
            toast: None,
            listed_at: None,
            ticks: 0,
            feed: false,
        };
        // Only while the panel is on screen: hidden, it catches up when it
        // comes back.
        let weak = root.downgrade();
        let s = sender.input_sender().clone();
        gtk::glib::timeout_add_seconds_local(TICK, move || match weak.upgrade() {
            Some(root) => {
                if root.is_mapped() {
                    let _ = s.send(TaskInput::Tick);
                }
                gtk::glib::ControlFlow::Continue
            }
            None => gtk::glib::ControlFlow::Break,
        });
        ComponentParts { model, widgets: () }
    }

    fn update_cmd(&mut self, cmd: Cmd, sender: ComponentSender<Self>, root: &gtk::Box) {
        let msg = match cmd {
            Cmd::Lists(r) => TaskInput::Lists(r),
            Cmd::Loaded(list, epoch, result) => TaskInput::Loaded { list, epoch, result },
            Cmd::Written(lists, result) => TaskInput::Written { lists, result },
            Cmd::Changed(list) => TaskInput::Changed(list),
        };
        self.update(msg, sender, root);
    }

    fn update(&mut self, msg: TaskInput, sender: ComponentSender<Self>, root: &gtk::Box) {
        match msg {
            TaskInput::Shown(names) => self.on_shown(names, &sender),
            TaskInput::Feed(on, names) => self.set_feed(on, names, &sender),
            TaskInput::Reload => {
                // Not asked for yet: the first showing reads everything.
                if self.listed_at.is_some() {
                    self.list(&sender);
                    for uid in self.shown_uids() {
                        self.on_changed(uid, &sender);
                    }
                }
            }
            TaskInput::Refresh => {
                self.ask_servers(true);
                sender.input(TaskInput::Reload);
            }
            TaskInput::Tick => {
                self.ticks += 1;
                if self.ticks.is_multiple_of(ASK_EVERY) {
                    self.ask_servers(false);
                }
                if self.drawn_on != Some(today()) {
                    self.redraw(&sender);
                }
            }
            TaskInput::Redraw => self.redraw(&sender),
            TaskInput::Lists(r) => self.on_lists(r, &sender),
            TaskInput::Loaded { list, epoch, result } => self.on_loaded(list, epoch, result, &sender),
            TaskInput::Changed(list) => self.on_changed(list, &sender),
            TaskInput::Read(list) => {
                self.reading.remove(&list);
                self.load(&list, &sender);
            }
            TaskInput::Written { lists, result } => self.on_written(lists, result, &sender),
            TaskInput::Pick(n) => {
                self.picked = (n as usize)
                    .checked_sub(1)
                    .and_then(|i| self.shown().nth(i))
                    .map(|l| l.uid.clone());
                let uid = self.picked.clone().unwrap_or_default();
                CalendarPrefs::update(|p| p.task_list = uid);
                self.sync_entry();
                self.redraw(&sender);
                self.parts.scroller.vadjustment().set_value(0.0);
            }
            TaskInput::ShowLists(uids, on) => {
                for uid in uids {
                    if on {
                        self.hidden.remove(&uid);
                    } else {
                        self.hidden.insert(uid);
                    }
                }
                self.save_hidden(&sender);
            }
            TaskInput::Alias(uid) => {
                if let Some(l) = self.info(&uid) {
                    let out = sender.output_sender().clone();
                    crate::ui::calendar_alias::ask(&self.parts.toasts, l, move || {
                        let _ = out.send(TaskOutput::ListsRenamed);
                    });
                }
            }
            TaskInput::OnlyList(uid) => {
                self.hidden = self.lists.iter().filter(|l| l.uid != uid).map(|l| l.uid.clone()).collect();
                self.save_hidden(&sender);
            }
            TaskInput::ShowAllLists => {
                self.hidden.clear();
                self.save_hidden(&sender);
            }
            TaskInput::HiddenChanged => {
                let prefs = CalendarPrefs::load();
                self.hidden = prefs.hidden_tasks.into_iter().collect();
                self.picked = Some(prefs.task_list).filter(|l| !l.is_empty());
                self.on_hidden(&sender);
            }
            TaskInput::Add(text) => {
                let (title, due) = tasks::typed(&text, &Words::system(), today());
                if let Some(list) = self.add_to().map(|l| l.uid.clone()) {
                    self.add(&list, &title, "", due, &sender);
                }
            }
            TaskInput::New => self.open_new(root, &sender),
            TaskInput::SetDone(key, done) => self.set_done(&key, done, &sender),
            TaskInput::Open(key) => self.open(&key, root, &sender),
            TaskInput::Menu(key, w, x, y) => self.menu(&key, &w, x, y, &sender),
            TaskInput::Due(key, due) => {
                if let Some(c) = self.comp(&key) {
                    self.save(&key, &c.summary.clone(), &c.description.clone(), due, &sender);
                }
            }
            TaskInput::MoveTo(key, to) => self.reschedule(&key, to, &sender),
            TaskInput::NewOn(day) => self.open_new_on(day, root, &sender),
            TaskInput::Delete(key) => self.ask_delete(&key, root, &sender),
            TaskInput::DeleteAll(key) => self.delete(&key, &sender),
            TaskInput::Saved(key, item, list) => self.on_saved(key, item, list, &sender),
            TaskInput::Activated(row) => match self.drawn.get(row) {
                Some(RowSpec::Done(..)) => {
                    self.show_done = !self.show_done;
                    self.redraw(&sender);
                }
                Some(spec) => {
                    if let Some(key) = spec.key().cloned() {
                        self.open(&key, root, &sender);
                    }
                }
                None => {}
            },
            TaskInput::Undo => self.undo_last(&sender),
        }
    }
}

fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

fn build(root: &gtk::Box, filling: &std::rc::Rc<std::cell::Cell<bool>>, sender: &ComponentSender<TaskPanel>) -> Parts {
    let header = adw::HeaderBar::new();
    header.add_css_class("flat");
    header.set_show_start_title_buttons(false);
    let picker = gtk::DropDown::from_strings(&[]);
    picker.add_css_class("flat");
    picker.add_css_class("task-panel-picker");
    picker.set_tooltip_text(Some(&i18n("Task list")));
    // Two lists of one account differ only at the end of their names.
    let factory = crate::ui::contacts_page::book_label_factory(true);
    // Never narrower than All Tasks: the panel is held wide enough for it
    // and every button beside it, and a longer name shortens instead.
    let all = i18n("All Tasks").chars().count() as i32 + 1;
    factory.connect_setup(move |_, item| {
        let label = item.downcast_ref::<gtk::ListItem>().and_then(|i| i.child()).and_downcast::<gtk::Label>();
        if let Some(label) = label {
            label.set_width_chars(all);
        }
    });
    picker.set_factory(Some(&factory));
    picker.set_list_factory(Some(&crate::ui::contacts_page::book_label_factory(false)));
    let (s, f) = (sender.input_sender().clone(), filling.clone());
    picker.connect_selected_notify(move |p| {
        if !f.get() {
            let _ = s.send(TaskInput::Pick(p.selected()));
        }
    });
    header.pack_start(&picker);
    header.set_title_widget(Some(&gtk::Label::new(None)));
    let lists = lists::ListsMenu::new(sender.input_sender());
    let button = |icon: &str, tip: String, msg: fn() -> TaskInput| {
        let b = gtk::Button::from_icon_name(icon);
        b.set_tooltip_text(Some(&tip));
        let s = sender.input_sender().clone();
        b.connect_clicked(move |_| {
            let _ = s.send(msg());
        });
        header.pack_end(&b);
        b
    };
    let add = button("list-add-symbolic", i18n("New Task"), || TaskInput::New);
    button("view-refresh-symbolic", i18n("Refresh"), || TaskInput::Refresh);
    header.pack_end(&lists.button);

    let entry = gtk::Entry::new();
    entry.add_css_class("task-panel-entry");
    let s = sender.input_sender().clone();
    entry.connect_activate(move |e| {
        let text = e.text().to_string();
        if !text.trim().is_empty() {
            e.set_text("");
            let _ = s.send(TaskInput::Add(text));
        }
    });

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("task-list");
    let s = sender.input_sender().clone();
    list.connect_row_activated(move |_, row| {
        let _ = s.send(TaskInput::Activated(row.index().max(0) as usize));
    });
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
    scroller.set_vexpand(true);
    scroller.set_child(Some(&list));
    let empty = adw::StatusPage::new();
    empty.set_icon_name(Some("hylki-tasks-symbolic"));
    empty.add_css_class("compact");
    let show_all = gtk::Button::with_label(&i18n("Show All"));
    show_all.add_css_class("pill");
    show_all.set_halign(gtk::Align::Center);
    let s = sender.input_sender().clone();
    show_all.connect_clicked(move |_| {
        let _ = s.send(TaskInput::ShowAllLists);
    });
    empty.set_child(Some(&show_all));
    let spinner = adw::Spinner::new();
    spinner.set_size_request(32, 32);
    spinner.set_halign(gtk::Align::Center);
    spinner.set_valign(gtk::Align::Center);
    let stack = gtk::Stack::new();
    stack.add_named(&spinner, Some("loading"));
    stack.add_named(&scroller, Some("list"));
    stack.add_named(&empty, Some("empty"));
    stack.set_vexpand(true);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.append(&entry);
    content.append(&stack);
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&content));
    root.append(&header);
    root.append(&toasts);
    Parts {
        header,
        picker,
        lists,
        entry,
        add,
        stack,
        scroller,
        list,
        empty,
        show_all,
        toasts,
    }
}

impl TaskPanel {
    /// Whether the panel's header carries the window's controls: it does
    /// while it is the rightmost pane.
    pub(crate) fn set_controls(&self, on: bool) {
        self.parts.header.set_show_end_title_buttons(on);
    }

    fn info(&self, list: &str) -> Option<&CalInfo> {
        self.lists.iter().find(|l| l.uid == list)
    }

    /// The lists not hidden, as the picker has them.
    fn shown(&self) -> impl Iterator<Item = &CalInfo> {
        self.lists.iter().filter(|l| !self.hidden.contains(&l.uid))
    }

    fn shown_uids(&self) -> Vec<String> {
        self.shown().map(|l| l.uid.clone()).collect()
    }

    /// Whether the list takes changes: by what it is, and by what it says
    /// of itself once open.
    fn writable(&self, list: &CalInfo) -> bool {
        list.writable && self.loaded.get(&list.uid).is_none_or(|l| l.writable != Some(false))
    }

    /// Where a new task goes: the list shown, else the last one a task went
    /// to, else the first on a server, which is the one a phone shows too.
    fn add_to(&self) -> Option<&CalInfo> {
        if let Some(p) = self.picked.as_deref().and_then(|p| self.info(p)) {
            return Some(p).filter(|p| self.writable(p));
        }
        let last = crate::config::load_calendar_choice(true);
        let can = || self.shown().filter(|l| self.writable(l));
        can()
            .find(|l| l.uid == last)
            .or_else(|| can().find(|l| l.kind == crate::calendar::store::CalKind::Remote))
            .or_else(|| can().next())
    }

    fn comp(&self, key: &TaskKey) -> Option<std::sync::Arc<crate::calendar::model::Comp>> {
        self.loaded
            .get(&key.list)?
            .book
            .series
            .get(&key.uid)
            .and_then(|s| s.master.clone().or_else(|| s.changed.last().cloned()))
    }

    /// The entry says where what is typed goes.
    fn sync_entry(&self) {
        let to = self.add_to().map(CalInfo::full_name);
        self.parts.entry.set_visible(to.is_some());
        self.parts.add.set_visible(to.is_some());
        if let Some(list) = to {
            let text = i18n_f("Add to {list}", &[("list", &list)]);
            self.parts.entry.set_placeholder_text(Some(&text));
            self.parts
                .entry
                .set_tooltip_text(Some(&i18n("A day in the text sets the due date: “Pay rent on Friday”.")));
        }
    }

    /// Fill the list from what is loaded.
    fn redraw(&mut self, sender: &ComponentSender<Self>) {
        let today = today();
        self.drawn_on = Some(today);
        let mut all: Vec<Task> = Vec::new();
        for l in self.lists.iter().filter(|l| !self.hidden.contains(&l.uid)) {
            if self.picked.as_ref().is_some_and(|p| *p != l.uid) {
                continue;
            }
            if let Some(loaded) = self.loaded.get_mut(&l.uid) {
                all.extend(tasks::read(&l.uid, &loaded.book, &mut loaded.zones));
            }
        }
        let arranged = tasks::arrange(all, today);
        // The lists' names only where there is more than one to tell apart.
        let named = self.picked.is_none() && self.shown().nth(1).is_some();
        let specs = rows::specs(&arranged, today, self.show_done, DONE_SHOWN, |t| rows::Look {
            list: self.info(&t.key.list).filter(|_| named).map(|l| (l.name.clone(), l.color.clone())),
            enabled: self.info(&t.key.list).is_some_and(|l| self.writable(l)) && !self.fresh.contains(&t.key),
        });
        let waiting = self
            .shown()
            .filter(|l| self.picked.as_ref().is_none_or(|p| *p == l.uid))
            .any(|l| !self.loaded.contains_key(&l.uid) && !self.errors.contains(&l.uid));
        let page = if !specs.is_empty() {
            "list"
        } else if waiting {
            "loading"
        } else {
            let all_hidden = !self.lists.is_empty() && self.shown().next().is_none();
            self.parts.show_all.set_visible(all_hidden);
            let (title, text) = if self.lists.is_empty() {
                (
                    i18n("No Task Lists"),
                    i18n("Sign in to Google, Microsoft 365 or Nextcloud in GNOME Online Accounts, with Calendar switched on."),
                )
            } else if all_hidden {
                (i18n("Every Task List Hidden"), String::new())
            } else {
                (i18n("No Tasks"), String::new())
            };
            self.parts.empty.set_title(&title);
            self.parts.empty.set_description(Some(&text).filter(|t| !t.is_empty()).map(|t| t.as_str()));
            "empty"
        };
        self.parts.stack.set_visible_child_name(page);
        if specs != self.drawn {
            rows::fill(&self.parts.list, &self.parts.scroller, &self.drawn, &specs, sender.input_sender());
            self.drawn = specs;
        }
        self.publish(sender);
    }

    fn menu(&self, key: &TaskKey, w: &gtk::Widget, x: f64, y: f64, sender: &ComponentSender<Self>) {
        let Some(comp) = self.comp(key) else {
            return;
        };
        let item = |label: String, msg: Box<dyn Fn() -> TaskInput>| {
            let s = sender.input_sender().clone();
            MenuEntry::new(label, move || {
                let _ = s.send(msg());
            })
        };
        let due = |label: String, day: Option<NaiveDate>| {
            let k = key.clone();
            item(label, Box::new(move || TaskInput::Due(k.clone(), day)))
        };
        let (k, k2) = (key.clone(), key.clone());
        let mut sections = vec![vec![
            item(i18n("Edit…"), Box::new(move || TaskInput::Open(k.clone()))).icon("document-edit-symbolic")
        ]];
        if comp.status != crate::calendar::model::Status::Completed {
            sections.push(vec![
                due(i18n("Due Today"), Some(today())),
                due(i18n("Due Tomorrow"), Some(today() + Duration::days(1))),
                due(i18n("Due in a Week"), Some(today() + Duration::days(7))),
                due(i18n("No Due Date"), None).enabled(comp.anchor().is_some()),
            ]);
        }
        sections.push(vec![
            item(i18n("Delete"), Box::new(move || TaskInput::Delete(k2.clone()))).icon("user-trash-symbolic")
        ]);
        // On the stack, not the row: a list read again meanwhile replaces
        // its rows. Asked from the calendar, on what was right-clicked there.
        let stack = &self.parts.stack;
        if !stack.is_mapped() {
            show_context_menu(w, x, y, sections);
            return;
        }
        let at = w.compute_point(stack, &gtk::graphene::Point::new(x as f32, y as f32));
        let (x, y) = at.map_or((x, y), |p| (f64::from(p.x()), f64::from(p.y())));
        show_context_menu(stack, x, y, sections);
    }

    /// The lists a task can go to, for the dialog.
    fn sources(&self) -> Vec<crate::calendar::Source> {
        self.shown()
            .filter(|l| self.writable(l))
            .map(|l| crate::calendar::Source {
                uid: l.uid.clone(),
                name: l.full_name(),
            })
            .collect()
    }

    fn open_new(&self, root: &gtk::Box, sender: &ComponentSender<Self>) {
        self.open_new_on(None, root, sender);
    }

    fn open_new_on(&self, due: Option<NaiveDate>, root: &gtk::Box, sender: &ComponentSender<Self>) {
        let start = Start {
            kind: ItemKind::Task,
            // What was begun in the entry goes on in the dialog.
            summary: self.parts.entry.text().to_string(),
            notes: String::new(),
            found: Found {
                date: due,
                ..Found::default()
            },
            last_source: self.add_to().map(|l| l.uid.clone()).unwrap_or_default(),
            last_alarms: Vec::new(),
            editing: None,
        };
        self.parts.entry.set_text("");
        self.dialog(None, start, self.sources(), root, sender);
    }

    fn open(&mut self, key: &TaskKey, root: &gtk::Box, sender: &ComponentSender<Self>) {
        let Some(comp) = self.comp(key) else {
            return;
        };
        let Some(loaded) = self.loaded.get_mut(&key.list) else {
            return;
        };
        let due = tasks::read(&key.list, &loaded.book, &mut loaded.zones)
            .into_iter()
            .find(|t| t.key == *key)
            .and_then(|t| t.due);
        // Its steps name it by an id the other list would not keep.
        let has_steps = !tasks::steps(&loaded.book, &key.uid).is_empty();
        let mut sources = self.sources();
        if has_steps {
            sources.retain(|s| s.uid == key.list);
        }
        let (s, k) = (sender.input_sender().clone(), key.clone());
        let start = Start {
            kind: ItemKind::Task,
            summary: comp.summary.clone(),
            notes: comp.description.clone(),
            found: Found {
                date: due,
                ..Found::default()
            },
            last_source: key.list.clone(),
            last_alarms: Vec::new(),
            editing: Some(Editing {
                delete: Box::new(move || {
                    let _ = s.send(TaskInput::Delete(k.clone()));
                }),
            }),
        };
        self.dialog(Some(key.clone()), start, sources, root, sender);
    }

    fn dialog(
        &self,
        key: Option<TaskKey>,
        start: Start,
        sources: Vec<crate::calendar::Source>,
        root: &gtk::Box,
        sender: &ComponentSender<Self>,
    ) {
        let Some(parent) = root.root().and_downcast::<gtk::Window>() else {
            return;
        };
        let s = sender.input_sender().clone();
        crate::ui::calendar_item::show(&parent, start, sources, move |item, list| {
            let _ = s.send(TaskInput::Saved(key.clone(), item, list));
        });
    }

    fn on_saved(&mut self, key: Option<TaskKey>, item: Item, list: Option<String>, sender: &ComponentSender<Self>) {
        let When::Due(due) = item.when else {
            return;
        };
        match (key, list) {
            (None, Some(list)) => {
                crate::config::save_calendar_choice(true, &list);
                self.sync_entry();
                self.add(&list, &item.summary, &item.notes, due, sender);
            }
            (Some(key), Some(list)) if list != key.list => {
                self.move_to(&key, &list, &item.summary, &item.notes, due, sender);
            }
            (Some(key), _) => self.save(&key, &item.summary, &item.notes, due, sender),
            (None, None) => {}
        }
    }

    /// Ask before deleting a task that takes others with it; one alone goes
    /// at once and can be put back.
    fn ask_delete(&mut self, key: &TaskKey, root: &gtk::Box, sender: &ComponentSender<Self>) {
        let Some(comp) = self.comp(key) else {
            return;
        };
        let steps = self
            .loaded
            .get(&key.list)
            .map_or(0, |l| tasks::steps(&l.book, &key.uid).len()) as u32;
        if steps == 0 {
            self.delete(key, sender);
            return;
        }
        let (s, k) = (sender.input_sender().clone(), key.clone());
        crate::ui::dialog::confirm_destructive(
            root.root().and_downcast::<gtk::Window>().as_ref(),
            &i18n_f("Delete “{task}”?", &[("task", &comp.summary)]),
            &ni18n_f(
                "Its subtask is deleted too.",
                "Its {n} subtasks are deleted too.",
                steps,
                &[("n", &steps.to_string())],
            ),
            "delete",
            &i18n("Delete"),
            move || {
                let _ = s.send(TaskInput::DeleteAll(k));
            },
        );
    }

    /// Say what was done, with Undo while it can be.
    fn say(&mut self, text: &str, sender: &ComponentSender<Self>) {
        if let Some(t) = self.toast.take() {
            t.dismiss();
        }
        if !self.parts.toasts.is_mapped() {
            let undo = !self.undo.is_empty();
            let _ = sender.output(TaskOutput::Toast {
                text: text.to_string(),
                undo,
            });
            return;
        }
        let t = adw::Toast::new(text);
        t.set_timeout(6);
        if !self.undo.is_empty() {
            t.set_button_label(Some(&i18n("Undo")));
            let s = sender.input_sender().clone();
            t.connect_button_clicked(move |_| {
                let _ = s.send(TaskInput::Undo);
            });
        }
        self.parts.toasts.add_toast(t.clone());
        self.toast = Some(t);
    }
}
