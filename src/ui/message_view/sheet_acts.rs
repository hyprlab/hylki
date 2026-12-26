//! What is done most with a message, as buttons on its account line. Only in
//! Holo Mode, where the window's toolbar is out of sight.

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::*;

use crate::config::ToolbarItem;
use crate::ui::message_actions::MessageAction as A;

/// Between two buttons, and between the last and the switch beside it.
const GAP: i32 = 4;

/// What the buttons go by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SheetActs {
    /// It is still being written, so there is no one to answer.
    pub(crate) draft: bool,
    pub(crate) starred: bool,
}

#[derive(Clone)]
pub(super) struct SheetRow {
    row: gtk::Box,
    answers: gtk::Box,
    star: gtk::Button,
    says: Rc<Cell<Option<SheetActs>>>,
}

impl SheetRow {
    pub(super) fn new(act: impl Fn(ToolbarItem) + 'static) -> Self {
        let act = Rc::new(act);
        let button = |action: A, item: ToolbarItem| {
            let button = gtk::Button::new();
            button.add_css_class("flat");
            button.set_valign(gtk::Align::Center);
            // The message keeps the keyboard, which scrolls it.
            button.set_focus_on_click(false);
            dress(&button, action, action.icon());
            let act = act.clone();
            button.connect_clicked(move |_| act(item));
            button
        };
        let answers = gtk::Box::new(gtk::Orientation::Horizontal, GAP);
        for (action, item) in [(A::Reply, ToolbarItem::Reply), (A::ReplyAll, ToolbarItem::ReplyAll), (A::Forward, ToolbarItem::Forward)] {
            answers.append(&button(action, item));
        }
        let star = button(A::Star, ToolbarItem::Star);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, GAP);
        row.add_css_class("sheet-acts");
        row.set_valign(gtk::Align::Center);
        row.set_margin_end(GAP);
        row.append(&answers);
        row.append(&star);
        row.append(&button(A::Archive, ToolbarItem::Archive));
        row.append(&button(A::Delete, ToolbarItem::Delete));
        let this = Self { row, answers, star, says: Rc::default() };
        this.set(None);
        this
    }

    pub(super) fn widget(&self) -> &gtk::Box {
        &self.row
    }

    pub(super) fn shown(&self) -> bool {
        self.says.get().is_some()
    }

    pub(super) fn set(&self, acts: Option<SheetActs>) {
        self.says.set(acts);
        self.row.set_visible(acts.is_some());
        let Some(SheetActs { draft, starred }) = acts else { return };
        self.answers.set_visible(!draft);
        // The icon says how it is, as on the toolbar, and the words what a
        // click does.
        if starred {
            dress(&self.star, A::RemoveStar, A::Star.icon());
            self.star.add_css_class("starred");
        } else {
            dress(&self.star, A::Star, A::RemoveStar.icon());
            self.star.remove_css_class("starred");
        }
    }
}

fn dress(button: &gtk::Button, action: A, icon: &str) {
    button.set_icon_name(&format!("{icon}-symbolic"));
    button.set_tooltip_text(Some(&action.label()));
    button.update_property(&[gtk::accessible::Property::Label(&action.label())]);
}
