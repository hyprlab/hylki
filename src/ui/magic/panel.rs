//! What can be done with the message in front: a panel at the right edge
//! that slides out when the pointer is on its handle, as the sidebar does at
//! the left, and goes again once the pointer has left it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{glib, pango};

use crate::ui::context_menu::{show_context_menu, MenuEntry, Shown};

/// How long the pointer may be off the panel before it goes.
const LEAVE_MS: u64 = 320;
const SLIDE_MS: u32 = 260;

/// Actions that belong together. One that opens something elsewhere sends
/// the panel away.
pub(crate) struct ActionGroup {
    pub(crate) closes: bool,
    pub(crate) entries: Vec<MenuEntry>,
}

struct Row {
    button: gtk::Button,
    icon: gtk::Image,
    label: gtk::Label,
    keys: gtk::Label,
}

struct Inner {
    slot: gtk::Revealer,
    list: gtk::Box,
    pointer: gtk::EventControllerMotion,
    rows: RefCell<Vec<Row>>,
    /// What the rows say, group by group, and what they do.
    shown: RefCell<Vec<Vec<Shown>>>,
    groups: RefCell<Vec<ActionGroup>>,
    /// The row used last, which a menu it asks for hangs from.
    used: RefCell<Option<gtk::Button>>,
    waits: Cell<bool>,
    /// Ask the app for the groups as they are now.
    ask: Box<dyn Fn()>,
}

#[derive(Clone)]
pub(super) struct Panel(Rc<Inner>);

impl Panel {
    pub(super) fn new(ask: impl Fn() + 'static) -> Self {
        let list = gtk::Box::new(gtk::Orientation::Vertical, 2);
        list.set_valign(gtk::Align::Center);
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroller.set_child(Some(&list));
        scroller.add_css_class("magic-panel");
        let slot = gtk::Revealer::new();
        slot.set_transition_type(gtk::RevealerTransitionType::SlideLeft);
        slot.set_transition_duration(SLIDE_MS);
        slot.set_halign(gtk::Align::End);
        slot.set_child(Some(&scroller));
        let pointer = gtk::EventControllerMotion::new();
        slot.add_controller(pointer.clone());
        let this = Self(Rc::new(Inner {
            slot,
            list,
            pointer,
            rows: RefCell::default(),
            shown: RefCell::default(),
            groups: RefCell::default(),
            used: RefCell::default(),
            waits: Cell::new(false),
            ask: Box::new(ask),
        }));
        let weak = Rc::downgrade(&this.0);
        this.0.pointer.connect_leave(move |_| {
            if let Some(inner) = weak.upgrade() {
                Self(inner).wait_to_close();
            }
        });
        this
    }

    pub(super) fn widget(&self) -> &gtk::Revealer {
        &self.0.slot
    }

    pub(super) fn open(&self) -> bool {
        self.0.slot.reveals_child()
    }

    /// Slide out. `by_keys` puts the keyboard on the first action.
    pub(super) fn show(&self, by_keys: bool) {
        (self.0.ask)();
        self.0.slot.set_reveal_child(true);
        if by_keys {
            let first = self.0.rows.borrow().iter().find(|r| r.button.is_sensitive()).map(|r| r.button.clone());
            if let Some(button) = first {
                // Not on screen until the slide has begun.
                glib::idle_add_local_once(move || {
                    button.grab_focus();
                });
            }
        }
    }

    pub(super) fn close(&self) {
        self.0.slot.set_reveal_child(false);
    }

    /// Where a menu that belongs to an action opens, while the panel is out.
    pub(super) fn anchor(&self) -> Option<gtk::Button> {
        self.0.used.borrow().clone().filter(|b| self.open() && b.is_mapped())
    }

    fn menu_open(&self) -> bool {
        self.0.rows.borrow().iter().any(|row| {
            let mut child = row.button.first_child();
            while let Some(c) = child {
                if c.is::<gtk::Popover>() && c.is_visible() {
                    return true;
                }
                child = c.next_sibling();
            }
            false
        })
    }

    /// Go once the pointer has stayed away, unless a menu of the panel's is
    /// open: the pointer is in that.
    fn wait_to_close(&self) {
        if self.0.waits.replace(true) {
            return;
        }
        let weak = Rc::downgrade(&self.0);
        glib::timeout_add_local(Duration::from_millis(LEAVE_MS), move || {
            let Some(inner) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let this = Self(inner);
            if this.open() && !this.0.pointer.contains_pointer() {
                if this.menu_open() {
                    return glib::ControlFlow::Continue;
                }
                this.close();
            }
            this.0.waits.set(false);
            glib::ControlFlow::Break
        });
    }

    /// The actions as they are now. The rows stay the same widgets as long
    /// as there are as many, so one under the pointer is not taken away.
    pub(super) fn set(&self, groups: Vec<ActionGroup>) {
        let shown: Vec<Vec<Shown>> =
            groups.iter().map(|g| g.entries.iter().map(MenuEntry::shown).collect()).collect();
        self.0.groups.replace(groups);
        let was = self.0.shown.replace(shown);
        let shown = self.0.shown.borrow();
        if *shown == was {
            return;
        }
        let sizes = |all: &[Vec<Shown>]| all.iter().map(Vec::len).collect::<Vec<_>>();
        if sizes(&was) != sizes(&shown) {
            self.build(&shown);
        }
        for (row, says) in self.0.rows.borrow().iter().zip(shown.iter().flatten()) {
            row.icon.set_icon_name(says.icon.as_deref());
            row.label.set_label(&says.label);
            row.keys.set_label(says.keys.as_deref().unwrap_or(if says.more { "›" } else { "" }));
            row.button.set_sensitive(says.enabled);
        }
    }

    fn build(&self, shown: &[Vec<Shown>]) {
        while let Some(child) = self.0.list.first_child() {
            self.0.list.remove(&child);
        }
        let mut rows = Vec::new();
        for (g, group) in shown.iter().enumerate().filter(|(_, group)| !group.is_empty()) {
            if self.0.list.first_child().is_some() {
                let line = gtk::Separator::new(gtk::Orientation::Horizontal);
                self.0.list.append(&line);
            }
            for i in 0..group.len() {
                let icon = gtk::Image::new();
                let label = gtk::Label::new(None);
                label.set_xalign(0.0);
                label.set_hexpand(true);
                label.set_ellipsize(pango::EllipsizeMode::End);
                let keys = gtk::Label::new(None);
                keys.add_css_class("dim-label");
                let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
                line.append(&icon);
                line.append(&label);
                line.append(&keys);
                let button = gtk::Button::new();
                button.add_css_class("flat");
                button.set_child(Some(&line));
                button.set_focus_on_click(false);
                let weak = Rc::downgrade(&self.0);
                button.connect_clicked(move |button| {
                    if let Some(inner) = weak.upgrade() {
                        Self(inner).run(g, i, button);
                    }
                });
                self.0.list.append(&button);
                rows.push(Row { button, icon, label, keys });
            }
        }
        self.0.rows.replace(rows);
    }

    fn run(&self, group: usize, entry: usize, button: &gtk::Button) {
        self.0.used.replace(Some(button.clone()));
        let (more, closes) = {
            let mut groups = self.0.groups.borrow_mut();
            let Some(group) = groups.get_mut(group) else { return };
            let Some(entry) = group.entries.get_mut(entry) else { return };
            (entry.take_submenu(), group.closes)
        };
        if let Some(sections) = more {
            show_context_menu(button, f64::from(button.width() / 2), f64::from(button.height()), sections);
            // The menu took them along.
            (self.0.ask)();
            return;
        }
        if let Some(entry) = self.0.groups.borrow().get(group).and_then(|g| g.entries.get(entry)) {
            entry.run();
        }
        if closes {
            self.close();
        }
    }
}
