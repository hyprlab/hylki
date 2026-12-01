//! The Calendars popover in the calendar's header, laid out like the
//! message list's sort and filter popover: the calendars grouped by
//! account in columns, each with a check that shows or hides it and a menu,
//! and the ways to add one. The header button is tinted while any calendar
//! is hidden, as the filter button is while the list is narrowed.
//!
//! Beside the account rail the same list is the sidebar's (see
//! [`Side::sidebar_panel`]), one column, and the header button is hidden.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use adw::prelude::*;

use crate::calendar::store::{CalInfo, CalKind};
use crate::i18n::{i18n, ni18n_f};

/// What the popover asks of the page.
#[derive(Debug, Clone)]
pub(crate) enum SideAct {
    Show(String, bool),
    Only(String),
    ShowAll,
    Look(String),
    Delete(String),
    Refresh(String),
    NewCalendar,
    Subscribe,
    Import,
    AddAccount,
}

/// Rows a column holds before the groups spread into another.
const COLUMN_ROWS: usize = 10;
const MAX_COLUMNS: usize = 3;

/// The list in a sidebar: the calendars, and the buttons for its foot.
struct Panel {
    list: gtk::Box,
    show_all: gtk::Button,
}

#[derive(Clone)]
pub(crate) struct Side {
    /// The header button that opens it.
    pub(crate) button: gtk::MenuButton,
    columns: gtk::Box,
    /// The columns stand one above the other, in a phone's sheet (#728).
    stacked: Rc<Cell<bool>>,
    show_all: gtk::Button,
    css: gtk::CssProvider,
    on: Rc<dyn Fn(SideAct)>,
    /// The Add Calendar menu's actions, for the sidebars' buttons too.
    group: gtk::gio::SimpleActionGroup,
    /// The sidebars' lists, and what they were last filled with, for one
    /// asked for later.
    panels: Rc<RefCell<Vec<Panel>>>,
    last: Rc<RefCell<(Vec<CalInfo>, HashSet<String>)>>,
    /// Every check, by calendar, to keep the lists in step.
    checks: Rc<RefCell<Vec<(String, gtk::CheckButton)>>>,
}

impl Side {
    pub(crate) fn new(on: impl Fn(SideAct) + 'static) -> Side {
        let on: Rc<dyn Fn(SideAct)> = Rc::new(on);
        let button = gtk::MenuButton::new();
        button.set_icon_name("x-office-calendar-symbolic");
        button.set_tooltip_text(Some(&i18n("Calendars")));

        let columns = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        columns.add_css_class("sort-filter-popover");
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
        scroller.set_propagate_natural_height(true);
        scroller.set_propagate_natural_width(true);
        scroller.set_max_content_height(560);
        scroller.set_child(Some(&columns));

        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        footer.add_css_class("calendar-popover-footer");
        let show_all = gtk::Button::with_label(&i18n("Show All"));
        show_all.add_css_class("flat");
        show_all.set_sensitive(false);
        footer.append(&show_all);
        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        footer.append(&spacer);
        let add = add_button();
        footer.append(&add);

        let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        body.append(&scroller);
        body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        body.append(&footer);
        let popover = gtk::Popover::new();
        popover.set_child(Some(&body));
        button.set_popover(Some(&popover));
        let stacked = Rc::new(Cell::new(false));
        {
            // A phone's sheet is one column wide, and as tall as the
            // sheet lets it be: its own scroller keeps the whole list.
            let (columns, scroller, stacked) = (columns.clone(), scroller.clone(), stacked.clone());
            crate::ui::context_menu::sheet_on_phone_with(&button, move |sheet| {
                stacked.set(sheet);
                lay_out(&columns, sheet);
                // Room at the end for the scroller's bar, clear of the
                // calendars' menu buttons.
                columns.set_margin_end(if sheet { 14 } else { 0 });
                scroller.set_max_content_height(if sheet { -1 } else { 560 });
            });
        }

        let group = gtk::gio::SimpleActionGroup::new();
        for (name, act) in [
            ("new", SideAct::NewCalendar),
            ("subscribe", SideAct::Subscribe),
            ("import", SideAct::Import),
            ("account", SideAct::AddAccount),
        ] {
            let a = gtk::gio::SimpleAction::new(name, None);
            let (on, p) = (on.clone(), popover.clone());
            a.connect_activate(move |_, _| {
                crate::ui::context_menu::popdown(&p);
                on(act.clone());
            });
            group.add_action(&a);
        }
        button.insert_action_group("calside", Some(&group));
        let o = on.clone();
        show_all.connect_clicked(move |_| o(SideAct::ShowAll));
        crate::ui::context_menu::sheet_on_phone(&add);

        let css = gtk::CssProvider::new();
        if let Some(display) = gtk::gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &css,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 2,
            );
        }
        Side {
            button,
            columns,
            stacked,
            show_all,
            css,
            on,
            group,
            panels: Rc::default(),
            last: Rc::default(),
            checks: Rc::default(),
        }
    }

    /// A sidebar's copy of the list, kept filled from here: the calendars,
    /// and Show All with Add Calendar for the sidebar's foot.
    pub(crate) fn sidebar_panel(&self) -> (gtk::Widget, gtk::Widget) {
        let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
        list.add_css_class("calendar-sidebar");
        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        footer.add_css_class("calendar-sidebar-footer");
        // The labels give way before the sidebar widens for them.
        let show_all = gtk::Button::new();
        show_all.set_child(Some(&shrinking_label(&i18n("Show All"))));
        show_all.add_css_class("flat");
        show_all.set_sensitive(false);
        let o = self.on.clone();
        show_all.connect_clicked(move |_| o(SideAct::ShowAll));
        footer.append(&show_all);
        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        footer.append(&spacer);
        let add = add_button();
        add.set_direction(gtk::ArrowType::Up);
        let inner = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        inner.append(&shrinking_label(&i18n("Add Calendar")));
        inner.append(&gtk::Image::from_icon_name("pan-up-symbolic"));
        add.set_always_show_arrow(false);
        add.set_child(Some(&inner));
        footer.append(&add);
        footer.insert_action_group("calside", Some(&self.group));
        let panel = Panel {
            list: list.clone(),
            show_all,
        };
        {
            let last = self.last.borrow();
            self.fill_panel(&panel, &last.0, &last.1);
        }
        self.panels.borrow_mut().push(panel);
        (list.upcast(), footer.upcast())
    }

    /// Check or uncheck a calendar in every list.
    pub(crate) fn set_shown(&self, uid: &str, shown: bool) {
        for (u, check) in self.checks.borrow().iter() {
            if u == uid && check.is_active() != shown {
                check.set_active(shown);
            }
        }
        let mut last = self.last.borrow_mut();
        if shown {
            last.1.remove(uid);
        } else {
            last.1.insert(uid.to_string());
        }
    }

    /// Fill a sidebar's list: the groups one under another.
    fn fill_panel(&self, panel: &Panel, calendars: &[CalInfo], hidden: &HashSet<String>) {
        while let Some(c) = panel.list.first_child() {
            panel.list.remove(&c);
        }
        let index = calendar_index(calendars);
        for (heading, cals) in groups(calendars) {
            let caption = gtk::Label::new(Some(&heading));
            caption.set_xalign(0.0);
            caption.add_css_class("dim-label");
            caption.add_css_class("caption-heading");
            caption.add_css_class("calendar-sidebar-caption");
            caption.set_ellipsize(gtk::pango::EllipsizeMode::End);
            // Short asked for, so a long name never widens the sidebar.
            caption.set_max_width_chars(8);
            panel.list.append(&caption);
            for c in cals {
                let i = index.get(c.uid.as_str()).copied().unwrap_or(0);
                let row = self.row(c, i, !hidden.contains(&c.uid));
                row.add_css_class("calendar-sidebar-row");
                if let Some(label) = row
                    .first_child()
                    .and_then(|check| check.last_child())
                    .and_downcast::<gtk::Label>()
                {
                    label.set_max_width_chars(8);
                }
                panel.list.append(&row);
            }
        }
        panel
            .show_all
            .set_sensitive(hidden.iter().any(|h| calendars.iter().any(|c| &c.uid == h)));
    }

    /// List `calendars`, `hidden` unchecked.
    pub(crate) fn set_calendars(&self, calendars: &[CalInfo], hidden: &HashSet<String>) {
        while let Some(c) = self.columns.first_child() {
            self.columns.remove(&c);
        }
        self.checks.borrow_mut().clear();
        *self.last.borrow_mut() = (calendars.to_vec(), hidden.clone());
        for panel in self.panels.borrow().iter() {
            self.fill_panel(panel, calendars, hidden);
        }
        let groups = groups(calendars);
        let index = calendar_index(calendars);
        let mut css = String::new();
        for c in calendars {
            let i = index.get(c.uid.as_str()).copied().unwrap_or(0);
            css.push_str(&check_css(i, &c.color));
        }
        self.css.load_from_string(&css);

        // Groups stay whole; a new column starts once one is long enough.
        let rows: usize = groups.iter().map(|(_, v)| v.len() + 1).sum();
        let ncols = rows.div_ceil(COLUMN_ROWS).clamp(1, MAX_COLUMNS);
        let per = rows.div_ceil(ncols);
        let mut column = new_column();
        let mut filled = 0;
        for (heading, cals) in groups {
            let n = cals.len();
            if filled > 0 && filled + cals.len() + 1 > per && self.column_count() + 1 < ncols {
                self.push_column(&column);
                column = new_column();
                filled = 0;
            }
            let caption = gtk::Label::new(Some(&heading));
            caption.set_xalign(0.0);
            caption.add_css_class("dim-label");
            caption.add_css_class("caption-heading");
            caption.set_ellipsize(gtk::pango::EllipsizeMode::End);
            caption.set_max_width_chars(28);
            if filled > 0 {
                caption.add_css_class("sort-filter-caption-next");
            }
            column.append(&caption);
            for c in cals {
                let i = index.get(c.uid.as_str()).copied().unwrap_or(0);
                column.append(&self.row(c, i, !hidden.contains(&c.uid)));
            }
            filled += n + 1;
        }
        self.push_column(&column);
        self.show_hidden(hidden.iter().any(|h| calendars.iter().any(|c| &c.uid == h)), hidden.len());
    }

    fn column_count(&self) -> usize {
        let mut n = 0;
        let mut w = self.columns.first_child();
        while let Some(c) = w {
            if c.has_css_class("sort-filter-column") {
                n += 1;
            }
            w = c.next_sibling();
        }
        n
    }

    fn push_column(&self, column: &gtk::Box) {
        if self.columns.first_child().is_some() {
            let across = if self.stacked.get() {
                gtk::Orientation::Horizontal
            } else {
                gtk::Orientation::Vertical
            };
            self.columns.append(&gtk::Separator::new(across));
        }
        self.columns.append(column);
    }

    /// Open the popover and the first calendar's menu (a showcase).
    pub(crate) fn showcase_menu(&self) {
        self.button.popup();
        let (columns, last, on) = (self.columns.clone(), self.last.clone(), self.on.clone());
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(800), move || {
            let last = last.borrow();
            let Some(info) = groups(&last.0).first().and_then(|(_, v)| v.first().copied()).cloned()
            else {
                return;
            };
            let mut stack = vec![columns.upcast::<gtk::Widget>()];
            while let Some(w) = stack.pop() {
                if w.has_css_class("calendar-popover-row") {
                    let (x, y) = (f64::from(w.width()) / 2.0, f64::from(w.height()));
                    calendar_menu(&w, x, y, &info, on);
                    return;
                }
                let mut c = w.last_child();
                while let Some(x) = c {
                    c = x.prev_sibling();
                    stack.push(x);
                }
            }
        });
    }

    /// Tint the button, and say how many are hidden, while any is.
    pub(crate) fn show_hidden(&self, any: bool, n: usize) {
        self.show_all.set_sensitive(any);
        for panel in self.panels.borrow().iter() {
            panel.show_all.set_sensitive(any);
        }
        if any {
            self.button.add_css_class("list-filter-active");
            self.button.set_tooltip_text(Some(&ni18n_f(
                "Calendars: {n} hidden",
                "Calendars: {n} hidden",
                n as u32,
                &[("n", &n.to_string())],
            )));
        } else {
            self.button.remove_css_class("list-filter-active");
            self.button.set_tooltip_text(Some(&i18n("Calendars")));
        }
    }

    fn row(&self, c: &CalInfo, i: usize, shown: bool) -> gtk::Box {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        row.add_css_class("calendar-popover-row");
        let check = gtk::CheckButton::with_label(&c.name);
        check.add_css_class(&format!("cal-c-{i}"));
        check.set_active(shown);
        check.set_hexpand(true);
        check.set_tooltip_text(Some(&c.full_name()));
        if let Some(label) = check.last_child().and_downcast::<gtk::Label>() {
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            label.set_max_width_chars(28);
        }
        let uid = c.uid.clone();
        let on = self.on.clone();
        check.connect_toggled(move |b| on(SideAct::Show(uid.clone(), b.is_active())));
        self.checks
            .borrow_mut()
            .push((c.uid.clone(), check.clone()));
        row.append(&check);
        if !c.writable {
            let lock = gtk::Image::from_icon_name("changes-prevent-symbolic");
            lock.add_css_class("dim-label");
            lock.set_tooltip_text(Some(&i18n("Read-only")));
            lock.set_margin_end(4);
            row.append(&lock);
        }
        // The menu is a right click away, or a touch held on the row, a
        // phone's right click (#728): no button of its own on every row.
        let menu = gtk::GestureClick::new();
        menu.set_button(3);
        let (info, on) = (c.clone(), self.on.clone());
        menu.connect_pressed(move |g, _, x, y| {
            if let Some(w) = g.widget() {
                calendar_menu(&w, x, y, &info, on.clone());
            }
        });
        row.add_controller(menu);
        // In the capture phase, so claiming it keeps the check from
        // toggling on the release.
        let hold = gtk::GestureLongPress::new();
        hold.set_touch_only(true);
        hold.set_propagation_phase(gtk::PropagationPhase::Capture);
        let (info, on) = (c.clone(), self.on.clone());
        hold.connect_pressed(move |g, x, y| {
            g.set_state(gtk::EventSequenceState::Claimed);
            if let Some(w) = g.widget() {
                calendar_menu(&w, x, y, &info, on.clone());
            }
        });
        row.add_controller(hold);
        row
    }
}

/// The columns side by side, as the popover has them, or one above the
/// other, with the rules between them turned to match.
fn lay_out(columns: &gtk::Box, stacked: bool) {
    let (along, across) = if stacked {
        (gtk::Orientation::Vertical, gtk::Orientation::Horizontal)
    } else {
        (gtk::Orientation::Horizontal, gtk::Orientation::Vertical)
    };
    columns.set_orientation(along);
    let mut w = columns.first_child();
    while let Some(c) = w {
        if let Some(rule) = c.downcast_ref::<gtk::Separator>() {
            rule.set_orientation(across);
        }
        w = c.next_sibling();
    }
}

/// The calendars by account, in the order they come.
fn groups(calendars: &[CalInfo]) -> Vec<(String, Vec<&CalInfo>)> {
    let mut groups: Vec<(String, Vec<&CalInfo>)> = Vec::new();
    for c in calendars.iter().filter(|c| !c.tasks) {
        let heading = match c.kind {
            CalKind::Local => i18n("On This Computer"),
            CalKind::Subscription => i18n("Subscriptions"),
            CalKind::Birthdays | CalKind::Other => i18n("Other"),
            CalKind::Remote => c.account.clone().unwrap_or_else(|| i18n("Online")),
        };
        match groups.iter_mut().find(|(h, _)| *h == heading) {
            Some((_, v)) => v.push(c),
            None => groups.push((heading, vec![c])),
        }
    }
    groups
}

/// Each calendar's place, which names its check's color class.
fn calendar_index(calendars: &[CalInfo]) -> HashMap<&str, usize> {
    calendars
        .iter()
        .enumerate()
        .map(|(i, c)| (c.uid.as_str(), i))
        .collect()
}

/// A button's label that ellipsizes rather than widen what holds it.
fn shrinking_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_width_chars(3);
    label
}

/// Add Calendar, with its menu.
fn add_button() -> gtk::MenuButton {
    let add = gtk::MenuButton::new();
    add.set_label(&i18n("Add Calendar"));
    add.add_css_class("flat");
    add.set_always_show_arrow(true);
    let menu = gtk::gio::Menu::new();
    menu.append(Some(&i18n("New Calendar…")), Some("calside.new"));
    menu.append(Some(&i18n("Subscribe to Calendar…")), Some("calside.subscribe"));
    menu.append(Some(&i18n("Import Events…")), Some("calside.import"));
    menu.append(Some(&i18n("Add CalDAV Account…")), Some("calside.account"));
    add.set_menu_model(Some(&menu));
    add
}

fn new_column() -> gtk::Box {
    let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
    col.add_css_class("sort-filter-column");
    col
}

/// A check in its calendar's color.
fn check_css(i: usize, color: &str) -> String {
    let fg = super::paint::Rgba::hex(color);
    let mark = if fg.luminance() > 0.62 { "black" } else { "white" };
    format!(
        "checkbutton.cal-c-{i} check {{ border-color: {color}; box-shadow: inset 0 0 0 2px {color}; }}\n\
         checkbutton.cal-c-{i} check:checked {{ background-color: {color}; color: {mark}; box-shadow: none; }}\n"
    )
}

fn calendar_menu(w: &gtk::Widget, x: f64, y: f64, c: &CalInfo, on: Rc<dyn Fn(SideAct)>) {
    use crate::ui::context_menu::{show_context_menu, MenuEntry};
    let mut entries = Vec::new();
    let uid = c.uid.clone();
    let o = on.clone();
    entries.push(MenuEntry::new(i18n("Show Only This Calendar"), move || o(SideAct::Only(uid.clone()))));
    let uid = c.uid.clone();
    let o = on.clone();
    let look = if matches!(c.kind, CalKind::Local | CalKind::Subscription) {
        i18n("Name and Color…")
    } else {
        i18n("Color…")
    };
    entries.push(MenuEntry::new(look, move || o(SideAct::Look(uid.clone()))));
    if c.kind != CalKind::Local {
        let uid = c.uid.clone();
        let o = on.clone();
        entries.push(MenuEntry::new(i18n("Refresh"), move || o(SideAct::Refresh(uid.clone()))));
    }
    let mut groups = vec![entries];
    if matches!(c.kind, CalKind::Local | CalKind::Subscription) {
        let uid = c.uid.clone();
        groups.push(vec![MenuEntry::new(i18n("Delete Calendar…"), move || {
            on(SideAct::Delete(uid.clone()))
        })
        .icon("user-trash-symbolic")]);
    }
    show_context_menu(w, x, y, groups);
}
