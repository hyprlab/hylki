//! The Task Lists popover in the task panel's header (#783), laid out like
//! the calendar's Calendars popover: the lists grouped by account, a check
//! on each that shows or hides it, and one on each account for all of its
//! lists at once. The button is tinted while any list is hidden, as the
//! Calendars button is.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use adw::prelude::*;

use super::TaskInput;
use crate::calendar::store::{CalInfo, CalKind};
use crate::i18n::{i18n, ni18n_f};
use crate::ui::context_menu::{show_context_menu, MenuEntry};

/// The popover's height before it scrolls, in pixels.
const MAX_HEIGHT: i32 = 480;

pub(super) struct ListsMenu {
    pub(super) button: gtk::MenuButton,
    column: gtk::Box,
    show_all: gtk::Button,
    css: gtk::CssProvider,
    /// Each list's check, by UID.
    checks: Vec<(String, gtk::CheckButton)>,
    /// Each account's check, with its lists.
    accounts: Vec<(Vec<String>, gtk::CheckButton)>,
    /// Setting the checks, not the user clicking them.
    syncing: Rc<Cell<bool>>,
    input: relm4::Sender<TaskInput>,
    /// What the checks were made from: (UID, name, account, color).
    made_from: Vec<(String, String, Option<String>, String)>,
}

impl ListsMenu {
    pub(super) fn new(input: &relm4::Sender<TaskInput>) -> ListsMenu {
        let button = gtk::MenuButton::new();
        button.set_icon_name("filter-symbolic");
        button.set_tooltip_text(Some(&i18n("Task Lists")));

        let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
        column.add_css_class("sort-filter-column");
        let wrap = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        wrap.add_css_class("sort-filter-popover");
        wrap.append(&column);
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
        scroller.set_propagate_natural_height(true);
        scroller.set_propagate_natural_width(true);
        scroller.set_max_content_height(MAX_HEIGHT);
        scroller.set_child(Some(&wrap));

        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        footer.add_css_class("calendar-popover-footer");
        let show_all = gtk::Button::with_label(&i18n("Show All"));
        show_all.add_css_class("flat");
        show_all.set_sensitive(false);
        let s = input.clone();
        show_all.connect_clicked(move |_| {
            let _ = s.send(TaskInput::ShowAllLists);
        });
        footer.append(&show_all);
        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        footer.append(&spacer);
        // It asks for lists made since, too.
        let refresh = gtk::Button::with_label(&i18n("Refresh"));
        refresh.add_css_class("flat");
        footer.append(&refresh);

        let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        body.append(&scroller);
        body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        body.append(&footer);
        let popover = gtk::Popover::new();
        popover.set_child(Some(&body));
        button.set_popover(Some(&popover));
        let (s, p) = (input.clone(), popover.clone());
        refresh.connect_clicked(move |_| {
            p.popdown();
            let _ = s.send(TaskInput::Refresh);
        });

        let css = gtk::CssProvider::new();
        if let Some(display) = gtk::gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &css,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 2,
            );
        }
        ListsMenu {
            button,
            column,
            show_all,
            css,
            checks: Vec::new(),
            accounts: Vec::new(),
            syncing: Rc::default(),
            input: input.clone(),
            made_from: Vec::new(),
        }
    }

    /// List `lists`, `hidden` unchecked. The checks are made again only
    /// when the lists themselves changed, so one clicked keeps its focus.
    pub(super) fn fill(&mut self, lists: &[CalInfo], hidden: &HashSet<String>) {
        let from: Vec<_> = lists
            .iter()
            .map(|c| {
                (
                    c.uid.clone(),
                    c.name.clone(),
                    c.account.clone(),
                    c.color.clone(),
                )
            })
            .collect();
        if from != self.made_from {
            self.made_from = from;
            self.build(lists);
        }
        self.sync(lists, hidden);
    }

    fn build(&mut self, lists: &[CalInfo]) {
        while let Some(c) = self.column.first_child() {
            self.column.remove(&c);
        }
        self.checks.clear();
        self.accounts.clear();
        let mut css = String::new();
        for (n, (heading, members)) in groups(lists).into_iter().enumerate() {
            let head = gtk::CheckButton::with_label(&heading);
            head.add_css_class("task-lists-account");
            if n > 0 {
                head.add_css_class("sort-filter-caption-next");
            }
            if let Some(label) = head.last_child().and_downcast::<gtk::Label>() {
                label.add_css_class("heading");
                label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                label.set_max_width_chars(28);
            }
            let uids: Vec<String> = members.iter().map(|c| c.uid.clone()).collect();
            let (s, syncing, u) = (self.input.clone(), self.syncing.clone(), uids.clone());
            head.connect_toggled(move |b| {
                if !syncing.get() {
                    let _ = s.send(TaskInput::ShowLists(u.clone(), b.is_active()));
                }
            });
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            row.add_css_class("calendar-popover-row");
            head.set_hexpand(true);
            row.append(&head);
            self.column.append(&row);
            self.accounts.push((uids, head));
            for c in members {
                let class = format!("task-c-{}", self.checks.len());
                css.push_str(&crate::ui::calendar_page::check_css(&class, &c.color));
                let row = self.row(c, &class);
                self.column.append(&row);
            }
        }
        self.css.load_from_string(&css);
    }

    fn row(&mut self, c: &CalInfo, class: &str) -> gtk::Box {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        row.add_css_class("calendar-popover-row");
        // Under its account's check, as a subtask is under its task.
        row.set_margin_start(16);
        let check = gtk::CheckButton::with_label(&c.name);
        check.add_css_class(class);
        check.set_hexpand(true);
        check.set_tooltip_text(Some(&c.full_name()));
        if let Some(label) = check.last_child().and_downcast::<gtk::Label>() {
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            label.set_max_width_chars(28);
        }
        let (s, syncing, uid) = (self.input.clone(), self.syncing.clone(), c.uid.clone());
        check.connect_toggled(move |b| {
            if !syncing.get() {
                let _ = s.send(TaskInput::ShowLists(vec![uid.clone()], b.is_active()));
            }
        });
        row.append(&check);
        let menu = gtk::GestureClick::new();
        menu.set_button(3);
        let (s, uid) = (self.input.clone(), c.uid.clone());
        menu.connect_pressed(move |g, _, x, y| {
            let Some(w) = g.widget() else {
                return;
            };
            let (s, uid) = (s.clone(), uid.clone());
            let only = MenuEntry::new(i18n("Show Only This List"), move || {
                let _ = s.send(TaskInput::OnlyList(uid.clone()));
            });
            show_context_menu(&w, x, y, vec![vec![only]]);
        });
        crate::ui::context_menu::hold_for_menu(&row, &menu);
        row.add_controller(menu);
        self.checks.push((c.uid.clone(), check));
        row
    }

    /// Check what is shown, and tint the button while anything is hidden.
    fn sync(&self, lists: &[CalInfo], hidden: &HashSet<String>) {
        self.syncing.set(true);
        for (uid, check) in &self.checks {
            check.set_active(!hidden.contains(uid));
        }
        for (uids, check) in &self.accounts {
            let shown = uids.iter().filter(|u| !hidden.contains(*u)).count();
            // Mixed reads as off, so a click shows them all, as GNOME's
            // mixed checks do.
            check.set_active(shown == uids.len());
            check.set_inconsistent(shown > 0 && shown < uids.len());
        }
        self.syncing.set(false);
        let n = lists.iter().filter(|c| hidden.contains(&c.uid)).count();
        self.show_all.set_sensitive(n > 0);
        if n > 0 {
            self.button.add_css_class("list-filter-active");
            self.button.set_tooltip_text(Some(&ni18n_f(
                "Task Lists: {n} hidden",
                "Task Lists: {n} hidden",
                n as u32,
                &[("n", &n.to_string())],
            )));
        } else {
            self.button.remove_css_class("list-filter-active");
            self.button.set_tooltip_text(Some(&i18n("Task Lists")));
        }
    }
}

/// The lists by account, in the order they come.
fn groups(lists: &[CalInfo]) -> Vec<(String, Vec<&CalInfo>)> {
    let mut groups: Vec<(String, Vec<&CalInfo>)> = Vec::new();
    for c in lists {
        let heading = match c.kind {
            CalKind::Local => i18n("On This Computer"),
            CalKind::Remote => c.account.clone().unwrap_or_else(|| i18n("Online")),
            _ => i18n("Other"),
        };
        match groups.iter_mut().find(|(h, _)| *h == heading) {
            Some((_, v)) => v.push(c),
            None => groups.push((heading, vec![c])),
        }
    }
    groups
}
