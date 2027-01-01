//! Settings → Calendars' accounts (#715): every account calendars come
//! from, laid out as Settings → Contacts is. A row per account, with where
//! it was set up and a switch that shows or hides its calendars; a page of
//! its own for its calendars and its sign-in; and an add page for a CalDAV
//! server, which knows the big services' servers. Hylki's mail accounts
//! whose service keeps calendars nobody has added yet are suggested under
//! the list. EDS keeps a CalDAV account set up here as a WebDAV collection
//! with its address books off (see `contacts::carddav`).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};
use std::time::Duration;

use adw::prelude::*;
use gtk::glib;

use crate::calendar::accounts::{CalAccount, Origin, Service, Suggestion};
use crate::calendar::prefs::CalendarPrefs;
use crate::calendar::twins::Twins;
use crate::contacts::carddav::{self, Account, Status};
use crate::i18n::{i18n, i18n_noop, ni18n_f};
use crate::ui::preferences::CALENDAR_EDITOR as EDITOR;

mod pages;
mod twins;

/// What can be added from **Add Account…**.
#[derive(Debug, Clone, Copy)]
enum AddWhat {
    /// A CalDAV server; `server` is filled in for a known service.
    CalDav {
        server: Option<&'static str>,
        hint: &'static str,
    },
    /// Signed in to through GNOME Online Accounts, not here.
    Online,
}

struct AddKind {
    label: &'static str,
    mark: &'static str,
    what: AddWhat,
}

const APP_PW: &str = i18n_noop("Needs an app password, not your login password.");

const ADD_KINDS: &[AddKind] = &[
    AddKind {
        label: i18n_noop("CalDAV Server"),
        mark: "dav",
        what: AddWhat::CalDav {
            server: None,
            hint: i18n_noop("The server’s address is usually enough. Two-step verification needs an app password."),
        },
    },
    AddKind { label: "iCloud", mark: "icloud", what: AddWhat::CalDav { server: Some("https://caldav.icloud.com"), hint: APP_PW } },
    AddKind {
        label: "Nextcloud",
        mark: "nextcloud",
        what: AddWhat::CalDav {
            server: None,
            hint: i18n_noop("Such as cloud.example.org. With two-step verification, make an app password in Nextcloud under Settings → Security."),
        },
    },
    AddKind {
        label: "Fastmail",
        mark: "fastmail",
        what: AddWhat::CalDav {
            server: Some("https://caldav.fastmail.com"),
            hint: i18n_noop("Use an app password with access to contacts and calendars, made in Fastmail under Settings → Privacy & Security."),
        },
    },
    AddKind { label: "Yahoo", mark: "yahoo", what: AddWhat::CalDav { server: Some("https://caldav.calendar.yahoo.com"), hint: APP_PW } },
    AddKind { label: "Google", mark: "gmail", what: AddWhat::Online },
    AddKind { label: "Microsoft 365 / Outlook", mark: "outlook", what: AddWhat::Online },
];

/// A service's place in [`ADD_KINDS`].
fn add_kind(service: Service) -> u32 {
    match service {
        Service::ICloud => 1,
        Service::Fastmail => 3,
        Service::Yahoo => 4,
        Service::Google => 5,
        Service::Microsoft => 6,
    }
}

/// How long a save waits for EDS to find the calendars.
const LOOK_LIMIT: Duration = Duration::from_secs(30);

fn mark(id: &str, px: i32) -> gtk::Widget {
    crate::desktop::brand::mark(id, px, id)
}

/// What Save on the open page does: reads the form and sends the save;
/// answers whether it took the form.
type SaveAction = Rc<dyn Fn() -> bool>;

/// The UID the row of calendars on this computer goes by.
const LOCAL: &str = "on-this-computer";

/// One row of the list.
#[derive(Debug, Clone)]
enum Row {
    /// A CalDAV account of Settings → Calendars' own, with its calendars,
    /// (UID, name), once EDS lists them.
    CalDav {
        account: Account,
        /// Its name, as the calendar's own list has it (#878).
        label: String,
        status: Status,
        calendars: Vec<(String, String)>,
        /// Its task lists, the same way (#783).
        task_lists: Vec<(String, String)>,
    },
    /// An account set up elsewhere.
    Other(CalAccount),
    /// The calendars and task lists kept on this computer, which its
    /// switches leave out altogether: EDS's own can't be deleted (#800).
    Local {
        calendars: Vec<(String, String)>,
        task_lists: Vec<(String, String)>,
    },
}

impl Row {
    fn uid(&self) -> &str {
        match self {
            Row::CalDav { account, .. } => &account.uid,
            Row::Other(a) => &a.uid,
            Row::Local { .. } => LOCAL,
        }
    }

    fn title(&self) -> String {
        match self {
            Row::CalDav { label, .. } => label.clone(),
            Row::Other(a) => a.name.clone(),
            Row::Local { .. } => i18n("On This Computer"),
        }
    }

    fn mark(&self) -> &'static str {
        match self {
            Row::CalDav { account, .. } => {
                crate::contacts::contact_sources::carddav_mark(&account.url)
            }
            Row::Other(a) => a.mark,
            Row::Local { .. } => "computer-symbolic",
        }
    }

    fn calendars(&self) -> &[(String, String)] {
        match self {
            Row::CalDav { calendars, .. } => calendars,
            Row::Other(a) => &a.calendars,
            Row::Local { calendars, .. } => calendars,
        }
    }

    fn task_lists(&self) -> &[(String, String)] {
        match self {
            Row::CalDav { task_lists, .. } => task_lists,
            Row::Other(a) => &a.task_lists,
            Row::Local { task_lists, .. } => task_lists,
        }
    }
}

/// What the list is read from.
struct Found {
    rows: Vec<Row>,
    suggestions: Vec<Suggestion>,
    /// The accounts among them set up in more than one place (#845).
    twins: Vec<Twins>,
    /// Whether EDS answered.
    eds: bool,
    /// Whether EDS is installed, be it that it did not answer.
    installed: bool,
}

/// A page asked for from outside Settings.
#[derive(Clone, Copy)]
enum Wanted {
    /// The add page, on a CalDAV server (#830).
    Add,
    /// The calendars on this computer (#800), once the list is read.
    Local,
}

/// What Settings gets told by the accounts.
pub(crate) struct Calls {
    /// An account's page is up (or gone), holding a form or not.
    pub(crate) page_open: Box<dyn Fn(bool, bool)>,
    /// A CalDAV account was added, changed or removed.
    pub(crate) changed: Box<dyn Fn()>,
    /// The calendars hidden now, saved.
    pub(crate) hidden: Box<dyn Fn(Vec<String>)>,
}

struct Inner {
    /// The navigation its pages open over, and the overlay its notes show
    /// in: Settings → Calendars' own, until Settings → Accounts takes the
    /// list (see `rehome`).
    nav: RefCell<adw::NavigationView>,
    list: gtk::ListBox,
    /// The accounts group itself.
    group: adw::PreferencesGroup,
    add_btn: gtk::Button,
    no_eds: gtk::Label,
    suggested: adw::PreferencesGroup,
    toasts: RefCell<adw::ToastOverlay>,
    editor: adw::NavigationPage,
    slot: adw::Bin,
    save_btn: gtk::Button,
    remove_btn: gtk::Button,
    rows: RefCell<Vec<Row>>,
    twins: RefCell<Vec<Twins>>,
    /// The rows in the suggestions group, to take out when it is rebuilt.
    suggestion_rows: RefCell<Vec<gtk::Widget>>,
    /// The UID of the account whose page is open.
    editing: RefCell<String>,
    save: RefCell<Option<SaveAction>>,
    /// The page asked for from outside, until it can be opened.
    wanted: std::cell::Cell<Option<Wanted>>,
    /// Settings → Accounts holds the list (see `rehome`): a page opened
    /// before then would be left behind on Settings → Calendars.
    homed: std::cell::Cell<bool>,
    calls: Calls,
}

/// The accounts' part of the page, for Settings to save or close its open
/// page from outside.
#[derive(Clone)]
pub(crate) struct Accounts(Rc<Inner>);

impl Accounts {
    /// The accounts group and the suggestions group, to go on `page`; and
    /// the navigation the page sits in, which Settings shows.
    pub(crate) fn new(
        page: &adw::PreferencesPage,
        calls: Calls,
    ) -> (Accounts, [adw::PreferencesGroup; 2], adw::NavigationView) {
        let group = adw::PreferencesGroup::new();
        group.set_title(&i18n("Calendars"));
        let suffix = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        suffix.set_valign(gtk::Align::Start);
        suffix.set_margin_start(24);
        let refresh = gtk::Button::from_icon_name("view-refresh-symbolic");
        refresh.set_tooltip_text(Some(&i18n("Look again for calendars")));
        let add_btn = gtk::Button::with_label(&i18n("Add Account…"));
        add_btn.set_tooltip_text(Some(&i18n("Add a CalDAV server")));
        suffix.append(&refresh);
        suffix.append(&add_btn);
        group.set_header_suffix(Some(&suffix));
        crate::ui::tight::stack_heading(&group);
        let list = gtk::ListBox::new();
        list.add_css_class("boxed-list");
        list.set_selection_mode(gtk::SelectionMode::None);
        let none = gtk::Label::new(Some(&i18n("No accounts with calendars")));
        none.add_css_class("dim-label");
        none.set_wrap(true);
        none.set_justify(gtk::Justification::Center);
        none.set_margin_top(12);
        none.set_margin_bottom(12);
        list.set_placeholder(Some(&none));
        group.add(&list);
        let no_eds = gtk::Label::new(None);
        no_eds.add_css_class("dim-label");
        no_eds.set_wrap(true);
        no_eds.set_xalign(0.0);
        no_eds.set_margin_top(12);
        no_eds.set_visible(false);
        group.add(&no_eds);

        let suggested = adw::PreferencesGroup::new();
        suggested.set_title(&i18n("From Your Mail Accounts"));
        suggested.set_description(Some(&i18n("Their calendars are not added yet.")));
        suggested.set_visible(false);

        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(page));
        let list_page = adw::NavigationPage::with_tag(&toasts, &i18n("Calendars"), "list");

        let header = adw::HeaderBar::new();
        let save_btn = gtk::Button::with_label(&i18n("Save"));
        save_btn.add_css_class("suggested-action");
        let remove_btn = gtk::Button::with_label(&i18n("Remove"));
        remove_btn.add_css_class("destructive-action");
        header.pack_end(&save_btn);
        header.pack_end(&remove_btn);
        crate::ui::tight::spare_header(&header, &save_btn, &remove_btn);
        let slot = adw::Bin::new();
        crate::ui::tight::fit_slot(&slot);
        let clamp = adw::Clamp::new();
        clamp.set_maximum_size(640);
        clamp.set_tightening_threshold(480);
        clamp.set_margin_top(24);
        clamp.set_margin_bottom(24);
        clamp.set_margin_start(24);
        clamp.set_margin_end(24);
        clamp.set_child(Some(&slot));
        let scroll = gtk::ScrolledWindow::new();
        scroll.set_hscrollbar_policy(gtk::PolicyType::Never);
        scroll.set_child(Some(&clamp));
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&scroll));
        let editor = adw::NavigationPage::with_tag(&view, &i18n("Account"), EDITOR);

        let nav = adw::NavigationView::new();
        nav.add(&list_page);
        nav.add(&editor);

        let this = Accounts(Rc::new(Inner {
            nav: RefCell::new(nav.clone()),
            list,
            group: group.clone(),
            add_btn: add_btn.clone(),
            no_eds,
            suggested: suggested.clone(),
            toasts: RefCell::new(toasts),
            editor,
            slot,
            save_btn: save_btn.clone(),
            remove_btn: remove_btn.clone(),
            rows: RefCell::new(Vec::new()),
            twins: RefCell::default(),
            suggestion_rows: RefCell::new(Vec::new()),
            editing: RefCell::new(String::new()),
            save: RefCell::new(None),
            wanted: std::cell::Cell::new(None),
            homed: std::cell::Cell::new(false),
            calls,
        }));
        let w = this.weak();
        refresh.connect_clicked(move |_| with(&w, |a| a.load()));
        let w = this.weak();
        add_btn.connect_clicked(move |_| with(&w, |a| a.open_add(0, String::new())));
        let w = this.weak();
        save_btn.connect_clicked(move |_| with(&w, |a| a.save_clicked()));
        let w = this.weak();
        remove_btn.connect_clicked(move |_| with(&w, |a| a.confirm_remove()));
        let w = this.weak();
        this.0.list.connect_row_activated(move |_, row| {
            let i = row.index() as usize;
            with(&w, |a| a.open(i));
        });
        this.watch_editor(&nav);
        // Read each time the page is shown: a sign-in may have gone
        // through since, or a calendar been hidden in the calendar.
        let w = this.weak();
        nav.connect_map(move |_| with(&w, |a| a.load()));
        // And on Settings → Accounts, where the list itself is.
        let w = this.weak();
        group.connect_map(move |_| with(&w, |a| a.load()));
        // HYLKI_SHOWCASE_EDIT_CALENDARS=<index>|add<kind> opens that page,
        // for a capture (demo only).
        if let (Ok(what), Some(_)) = (
            std::env::var("HYLKI_SHOWCASE_EDIT_CALENDARS"),
            std::env::var_os("HYLKI_DEMO"),
        ) {
            let w = this.weak();
            glib::timeout_add_seconds_local_once(4, move || {
                with(&w, |a| match what.strip_prefix("add") {
                    Some(k) => a.open_add(k.parse().unwrap_or(0), String::new()),
                    None => a.open(what.parse().unwrap_or(0)),
                });
            });
        }
        (this, [group, suggested], nav)
    }

    fn weak(&self) -> Weak<Inner> {
        Rc::downgrade(&self.0)
    }

    /// Tell Settings when an account's page is up and whether it holds a
    /// form, every way in or out (Save, back, swipe) landing here. Only its
    /// own page coming or going is told: Settings → Accounts' navigation
    /// shows the mail accounts' and the address books' pages too.
    fn watch_editor(&self, nav: &adw::NavigationView) {
        let w = self.weak();
        let was = std::cell::Cell::new(false);
        nav.connect_visible_page_notify(move |nav| {
            let open = nav
                .visible_page()
                .and_then(|p| p.tag())
                .is_some_and(|t| t == EDITOR);
            if was.replace(open) == open {
                return;
            }
            with(&w, |a| {
                if !open {
                    *a.0.save.borrow_mut() = None;
                    a.0.slot.set_child(None::<&gtk::Widget>);
                }
                let form = open && a.0.save.borrow().is_some();
                (a.0.calls.page_open)(open, form);
            });
        });
    }

    /// Move the accounts to Settings → Accounts (`nav`, with `toasts`
    /// around it): their pages open over its navigation and the notes about
    /// them show there. Returns the accounts group and the suggestions,
    /// taken off the page they were on, for that page to show. Settings
    /// calls it again when it makes a fresh accounts panel.
    pub(crate) fn rehome(
        &self,
        nav: &adw::NavigationView,
        toasts: &adw::ToastOverlay,
    ) -> [adw::PreferencesGroup; 2] {
        // An open page cannot change navigation.
        self.close_editor();
        let old = self.0.nav.replace(nav.clone());
        old.remove(&self.0.editor);
        nav.add(&self.0.editor);
        self.watch_editor(nav);
        self.0.toasts.replace(toasts.clone());
        crate::ui::preferences::take_off_page(&self.0.group);
        crate::ui::preferences::take_off_page(&self.0.suggested);
        self.0.homed.set(true);
        let w = self.weak();
        glib::idle_add_local_once(move || with(&w, |a| {
            a.open_wanted();
        }));
        [self.0.group.clone(), self.0.suggested.clone()]
    }

    fn toast(&self, text: &str) {
        let t = adw::Toast::new(text);
        t.set_timeout(6);
        self.0.toasts.borrow().add_toast(t);
    }

    /// Ask EDS for the accounts, how each is signed in and their calendars,
    /// and read the mail accounts, off the main thread.
    fn load(&self) {
        let w = self.weak();
        glib::spawn_future_local(async move {
            let found = gtk::gio::spawn_blocking(find).await.ok();
            with(&w, |a| {
                let Some(found) = found else {
                    return;
                };
                a.0.add_btn.set_sensitive(found.eds);
                a.0.no_eds.set_visible(!found.eds);
                a.0.no_eds.set_label(&if found.installed {
                    i18n("Calendar accounts need Evolution Data Server, which is not running.")
                } else {
                    i18n("Calendar accounts need Evolution Data Server, which is not installed.")
                });
                *a.0.rows.borrow_mut() = found.rows;
                *a.0.twins.borrow_mut() = found.twins;
                a.rebuild();
                a.suggest(found.suggestions);
                a.open_wanted();
                let w = a.weak();
                crate::ui::calendar_twins::check(&a.0.group, move || with(&w, |a| {
                    a.load();
                    (a.0.calls.changed)();
                }));
            });
        });
    }

    fn rebuild(&self) {
        let list = &self.0.list;
        while let Some(child) = list.first_child() {
            list.remove(&child);
        }
        let (hidden, hidden_tasks) = hidden();
        let left_out = left_out();
        let dropped = self.dropped();
        // Marks and badges each get a column, held to one width down the
        // list, as on Mail Accounts.
        let mark_widths = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
        let badge_widths = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
        let slot = |child: &gtk::Widget, group: &gtk::SizeGroup| {
            let slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            slot.set_valign(gtk::Align::Center);
            child.set_halign(gtk::Align::Center);
            child.set_hexpand(true);
            slot.append(child);
            slot.set_hexpand(false);
            group.add_widget(&slot);
            slot
        };
        for (i, r) in self.0.rows.borrow().iter().enumerate() {
            let row = gtk::ListBoxRow::new();
            row.set_activatable(true);
            let hbox = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            hbox.add_css_class("account-list-row");
            hbox.append(&slot(&mark(r.mark(), 24), &mark_widths));
            let vbox = gtk::Box::new(gtk::Orientation::Vertical, 0);
            vbox.set_hexpand(true);
            vbox.set_valign(gtk::Align::Center);
            let title = gtk::Label::new(Some(&r.title()));
            title.set_halign(gtk::Align::Start);
            title.set_ellipsize(gtk::pango::EllipsizeMode::End);
            title.add_css_class("account-name");
            let elsewhere = twins::all_dropped(r, &dropped);
            let (text, problem) = self.line(r, &dropped);
            let line = gtk::Label::new(Some(&text));
            line.set_halign(gtk::Align::Start);
            line.set_ellipsize(gtk::pango::EllipsizeMode::End);
            line.add_css_class("account-email");
            line.set_tooltip_text(Some(&text));
            if problem {
                line.add_css_class("error");
            }
            crate::ui::tight::two_lines(&title);
            crate::ui::tight::two_lines(&line);
            vbox.append(&title);
            vbox.append(&line);
            hbox.append(&vbox);
            let (label, tip) = badge(r);
            let badge = gtk::Label::new(Some(&label));
            badge.add_css_class("account-source-badge");
            // Its slot stays, to keep the switches in line.
            badge.set_visible(!label.is_empty());
            if matches!(
                r,
                Row::Other(CalAccount {
                    origin: Origin::Online,
                    ..
                })
            ) {
                badge.add_css_class("goa");
            }
            badge.set_tooltip_text(Some(&tip));
            let badge = slot(badge.upcast_ref(), &badge_widths);
            crate::ui::tight::hide(&badge);
            hbox.append(&badge);
            let toggle = gtk::Switch::new();
            toggle.set_valign(gtk::Align::Center);
            toggle.set_active(match r {
                Row::CalDav { account, .. } => account.enabled && !elsewhere,
                Row::Other(a) => {
                    let on = |off: &HashSet<String>, u: &String, tasks: bool| {
                        !off.contains(u) && !dropped.contains(&(u.clone(), tasks))
                    };
                    a.calendars.iter().any(|(u, _)| on(&hidden, u, false))
                        || a.task_lists.iter().any(|(u, _)| on(&hidden_tasks, u, true))
                }
                Row::Local { .. } => r
                    .calendars()
                    .iter()
                    .chain(r.task_lists())
                    .any(|(u, _)| !left_out.contains(u)),
            });
            let tip = if r.task_lists().is_empty() {
                i18n("Show its calendars")
            } else {
                i18n("Show its calendars and task lists")
            };
            toggle.set_tooltip_text(Some(&tip));
            let w = self.weak();
            toggle.connect_state_set(move |_, on| {
                with(&w, |a| a.toggle(i, on));
                glib::Propagation::Proceed
            });
            hbox.append(&toggle);
            let next = gtk::Image::from_icon_name("go-next-symbolic");
            next.add_css_class("dim-label");
            hbox.append(&next);
            row.set_child(Some(&hbox));
            list.append(&row);
        }
    }

    /// List the mail accounts whose calendars could be added.
    fn suggest(&self, suggestions: Vec<Suggestion>) {
        let group = &self.0.suggested;
        for row in self.0.suggestion_rows.borrow_mut().drain(..) {
            group.remove(&row);
        }
        group.set_visible(!suggestions.is_empty());
        for s in suggestions {
            let kind = add_kind(s.service);
            let what = &ADD_KINDS[kind as usize];
            let row = adw::ActionRow::new();
            row.set_title(&glib::markup_escape_text(&s.title));
            row.set_subtitle(&glib::markup_escape_text(&i18n(what.label)));
            row.add_prefix(&mark(what.mark, 24));
            let add = gtk::Button::with_label(&i18n("Add…"));
            add.set_valign(gtk::Align::Center);
            let w = self.weak();
            let user = s.user.clone();
            add.connect_clicked(move |_| with(&w, |a| a.open_add(kind, user.clone())));
            row.add_suffix(&add);
            row.set_activatable_widget(Some(&add));
            group.add(&row);
            self.0.suggestion_rows.borrow_mut().push(row.upcast());
        }
    }

    fn toggle(&self, i: usize, on: bool) {
        let Some(row) = self.0.rows.borrow().get(i).cloned() else {
            return;
        };
        let chose = match (&row, on) {
            (_, true) => self.show_copies(&row),
            (Row::Other(_), false) => self.leave_copies(&row),
            _ => false,
        };
        match row {
            Row::CalDav { account, .. } => {
                if account.enabled != on {
                    // Set up elsewhere too, it is asked about again.
                    if on {
                        CalendarPrefs::update(|p| p.forget_choice(&account.uid));
                    }
                    self.run(move || carddav::set_enabled(&account, on).err());
                }
            }
            Row::Other(a) => {
                let dropped = self.dropped();
                let uids = |of: Vec<(String, String)>, tasks: bool| -> Vec<String> {
                    let of = of.into_iter().map(|(u, _)| u);
                    of.filter(|u| !dropped.contains(&(u.clone(), tasks))).collect()
                };
                self.show(&uids(a.calendars, false), &uids(a.task_lists, true), on);
            }
            Row::Local {
                calendars,
                task_lists,
            } => {
                let uids: Vec<String> =
                    calendars.into_iter().chain(task_lists).map(|(u, _)| u).collect();
                self.keep(&uids, on);
            }
        }
        if chose {
            self.load();
            (self.0.calls.changed)();
        }
    }

    /// Keep calendars and task lists on this computer in the calendar and
    /// the task panel, or leave them out of both and of every list there.
    fn keep(&self, uids: &[String], on: bool) {
        let mut p = CalendarPrefs::load();
        for uid in uids {
            if on {
                p.left_out.retain(|u| u != uid);
            } else if !p.left_out.contains(uid) {
                p.left_out.push(uid.clone());
            }
        }
        p.left_out.sort();
        p.save();
        (self.0.calls.changed)();
    }

    /// Show or hide calendars in the calendar, as its Calendars menu does,
    /// and task lists in the task panel (#783).
    fn show(&self, uids: &[String], task_lists: &[String], on: bool) {
        let mut p = CalendarPrefs::load();
        for (list, uids) in [(&mut p.hidden, uids), (&mut p.hidden_tasks, task_lists)] {
            for uid in uids {
                if on {
                    list.retain(|h| h != uid);
                } else if !list.contains(uid) {
                    list.push(uid.clone());
                }
            }
            list.sort();
        }
        p.save();
        (self.0.calls.hidden)(p.hidden);
    }

    /// Do `job` off the main thread, then say what went wrong, if anything,
    /// and read the accounts and the calendars again.
    fn run(&self, job: impl FnOnce() -> Option<String> + Send + 'static) {
        let w = self.weak();
        glib::spawn_future_local(async move {
            let error = gtk::gio::spawn_blocking(job).await.unwrap_or(None);
            with(&w, |a| {
                if let Some(e) = error {
                    a.toast(&e);
                }
                a.load();
                (a.0.calls.changed)();
            });
        });
    }

    fn on_editor(&self) -> bool {
        let page = self.0.nav.borrow().visible_page();
        page.and_then(|p| p.tag()).is_some_and(|t| t == EDITOR)
    }

    fn push_editor(&self) {
        if !self.on_editor() {
            self.0.nav.borrow().push_by_tag(EDITOR);
        }

        let form = self.0.save.borrow().is_some();
        (self.0.calls.page_open)(true, form);
    }

    /// Open the page of the calendars on this computer, from the
    /// calendar's Delete Calendar… on one EDS keeps (#800).
    pub(crate) fn open_local(&self) {
        self.0.wanted.set(Some(Wanted::Local));
        if !self.open_wanted() {
            self.load();
        }
    }

    /// Open the add page on a CalDAV server, from the calendar's Add
    /// CalDAV Account….
    pub(crate) fn add(&self) {
        self.0.wanted.set(Some(Wanted::Add));
        self.open_wanted();
    }

    /// Open the page asked for from outside if it can be now: answers
    /// whether it is open.
    fn open_wanted(&self) -> bool {
        if !self.0.homed.get() {
            return false;
        }
        let local = match self.0.wanted.get() {
            None => return false,
            Some(Wanted::Add) => None,
            Some(Wanted::Local) => {
                let rows = self.0.rows.borrow();
                let at = rows.iter().position(|r| matches!(r, Row::Local { .. }));
                if at.is_none() {
                    return false;
                }
                at
            }
        };
        self.0.wanted.set(None);
        match local {
            Some(i) => self.open(i),
            None => self.open_add(0, String::new()),
        }
        true
    }

    /// Close the open page, keeping nothing typed in it.
    pub(crate) fn close_editor(&self) {
        *self.0.save.borrow_mut() = None;
        if self.on_editor() {
            self.0.nav.borrow().pop();
        }
    }

    /// Save the open page's form, closing it if the form is complete.
    pub(crate) fn save_clicked(&self) {
        let action = self.0.save.borrow().clone();
        if action.is_some_and(|f| f()) {
            self.close_editor();
        }
    }
}

fn with(w: &Weak<Inner>, f: impl FnOnce(Accounts)) {
    if let Some(inner) = w.upgrade() {
        f(Accounts(inner));
    }
}

/// The calendars hidden in the calendar, and the task lists in the task
/// panel.
fn hidden() -> (HashSet<String>, HashSet<String>) {
    let p = CalendarPrefs::load();
    (p.hidden.into_iter().collect(), p.hidden_tasks.into_iter().collect())
}

/// The calendars and task lists on this computer left out (#800).
fn left_out() -> HashSet<String> {
    CalendarPrefs::load().left_out.into_iter().collect()
}

/// Everything the list shows. Blocking: EDS, the keyring and the mail
/// accounts' file.
fn find() -> Found {
    let mine = carddav::list();
    let eds = mine.is_ok();
    let mine: Vec<Account> = mine
        .unwrap_or_default()
        .into_iter()
        .filter(|a| !a.contacts)
        .collect();
    let registry: HashMap<String, String> = crate::contacts::registry_sources()
        .unwrap_or_default()
        .into_iter()
        .map(|(_, uid, data)| (uid, data))
        .collect();
    let mail = crate::config::load().unwrap_or_default();
    let mut names = crate::calendar::AccountNames::of(&mail);
    names.given = crate::contacts::contact_sources::names();
    let twins = crate::calendar::twins::find(&registry);
    let dropped = crate::calendar::twins::dropped(&twins, &CalendarPrefs::load().duplicates);
    let labels = crate::calendar::labels::accounts(&registry, &names, &dropped);
    let cals = if eds {
        crate::calendar::store::every_calendar(crate::calendar::store::Backend::Eds, names)
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let skip: HashSet<String> = mine.iter().map(|a| a.uid.clone()).collect();
    let goa: HashMap<String, String> = crate::services::goa::contacts_accounts()
        .into_iter()
        .map(|(id, a)| (id, a.provider_type))
        .collect();
    let mut rows: Vec<Row> = mine
        .into_iter()
        .map(|account| {
            let status = carddav::status(&account);
            let lists = |tasks: bool| {
                cals.iter()
                    .filter(|c| c.parent == account.uid && c.tasks == tasks)
                    .map(|c| (c.uid.clone(), c.name.clone()))
                    .collect()
            };
            let (calendars, task_lists) = (lists(false), lists(true));
            let label = labels.get(&account.uid).cloned().unwrap_or_else(|| account.title());
            Row::CalDav {
                account,
                label,
                status,
                calendars,
                task_lists,
            }
        })
        .collect();
    rows.extend(
        crate::calendar::accounts::others(&cals, &registry, &skip, &goa)
            .into_iter()
            .map(Row::Other),
    );
    rows.sort_by_key(|r| r.title().to_lowercase());
    // First, as in the calendar's own list.
    let here = |tasks: bool| -> Vec<(String, String)> {
        cals.iter()
            .filter(|c| c.tasks == tasks && crate::calendar::store::can_leave_out(c))
            .map(|c| (c.uid.clone(), c.name.clone()))
            .collect()
    };
    let (calendars, task_lists) = (here(false), here(true));
    if !calendars.is_empty() || !task_lists.is_empty() {
        rows.insert(
            0,
            Row::Local {
                calendars,
                task_lists,
            },
        );
    }
    let suggestions = if eds {
        let signed_in = crate::calendar::accounts::signed_in(&registry);
        crate::calendar::accounts::suggestions(&mail, &signed_in)
    } else {
        Vec::new()
    };
    Found {
        rows,
        suggestions,
        twins,
        eds,
        installed: eds || crate::contacts::eds_installed(),
    }
}

/// Where a row's account was set up: its badge, and the badge's tooltip.
fn badge(r: &Row) -> (String, String) {
    match r {
        Row::CalDav { .. } => (i18n("Hylki"), i18n("Set up in Hylki")),
        Row::Other(a) => match a.origin {
            Origin::Online => (i18n("GOA"), i18n("From GNOME Online Accounts")),
            Origin::Contacts => (
                i18n("Contacts"),
                i18n("A CardDAV account in Settings → Contacts"),
            ),
            Origin::Evolution => (
                i18n("Evolution"),
                i18n("Kept by Evolution Data Server, set up in Evolution or GNOME Calendar"),
            ),
        },
        Row::Local { .. } => (String::new(), String::new()),
    }
}

/// A row's line under its name, and whether it says what went wrong: the
/// sign-in's problem, or the calendars, those in `dropped` aside.
fn detail(r: &Row, dropped: &HashSet<(String, bool)>) -> (String, bool) {
    if let Row::CalDav {
        account, status, ..
    } = r
    {
        match status.problem() {
            Some(problem) if account.enabled => return (problem, true),
            _ if account.books.is_empty() => return (i18n("Looking for calendars…"), false),
            _ => {}
        }
    }
    let names: Vec<String> = match r {
        Row::CalDav {
            account, calendars, ..
        } if calendars.is_empty() => account.books.clone(),
        _ => {
            let shown = r.calendars().iter().filter(|(u, _)| !dropped.contains(&(u.clone(), false)));
            shown.map(|(_, n)| n.clone()).collect()
        }
    };
    let line = match names.len() {
        1..=3 => names.join(", "),
        n => ni18n_f(
            "{n} calendar",
            "{n} calendars",
            n as u32,
            &[("n", &n.to_string())],
        ),
    };
    (line, false)
}
