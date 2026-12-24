//! What can be done with the message in front, in the drawer at the right
//! edge.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::pango;

use crate::ui::context_menu::{show_context_menu, MenuEntry, Shown};

use super::drawer::Drawer;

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
    drawer: Drawer,
    list: gtk::Box,
    rows: RefCell<Vec<Row>>,
    /// What the rows say, group by group, and what they do.
    shown: RefCell<Vec<Vec<Shown>>>,
    groups: RefCell<Vec<ActionGroup>>,
    /// The row used last, which a menu it asks for hangs from.
    used: RefCell<Option<gtk::Button>>,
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
        scroller.set_propagate_natural_height(true);
        scroller.set_child(Some(&list));
        scroller.add_css_class("holo-panel");
        Self(Rc::new(Inner {
            drawer: Drawer::new(&scroller, gtk::PositionType::Right),
            list,
            rows: RefCell::default(),
            shown: RefCell::default(),
            groups: RefCell::default(),
            used: RefCell::default(),
            ask: Box::new(ask),
        }))
    }

    pub(super) fn drawer(&self) -> &Drawer {
        &self.0.drawer
    }

    pub(super) fn open(&self) -> bool {
        self.0.drawer.is_open()
    }

    /// Slide out. `by_keys` puts the keyboard on the first action.
    pub(super) fn show(&self, by_keys: bool) {
        (self.0.ask)();
        if !by_keys {
            self.0.drawer.open();
            return;
        }
        let weak = Rc::downgrade(&self.0);
        self.0.drawer.open_for_keys(move || {
            let Some(inner) = weak.upgrade() else { return };
            let first = inner.rows.borrow().iter().find(|r| r.button.is_sensitive()).map(|r| r.button.clone());
            if let Some(button) = first {
                button.grab_focus();
            }
        });
    }

    pub(super) fn close(&self) {
        self.0.drawer.close();
    }

    /// Where a menu that belongs to an action opens, while the panel is out.
    pub(super) fn anchor(&self) -> Option<gtk::Button> {
        self.0.used.borrow().clone().filter(|b| self.open() && b.is_mapped())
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
