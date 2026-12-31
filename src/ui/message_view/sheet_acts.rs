//! What is done most with a message, as buttons on its account line. Only in
//! Holo Mode, where the window's toolbar is out of sight.

use std::cell::{Cell, OnceCell};
use std::rc::Rc;

use gtk::prelude::*;

use crate::config::ToolbarItem;
use crate::ui::context_menu::hold_for_menu;
use crate::ui::message_actions::MessageAction as A;

/// Between two buttons, and between the last and the switch beside it.
const GAP: i32 = 4;

/// What the buttons go by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SheetActs {
    /// It is still being written, so there is no one to answer.
    pub(crate) draft: bool,
    pub(crate) starred: bool,
    /// They have their place but do not show yet: the sheet is still flying.
    pub(crate) veiled: bool,
}

#[derive(Clone)]
pub(super) struct SheetRow {
    row: gtk::Box,
    answers: gtk::Box,
    star: gtk::Button,
    says: Rc<Cell<Option<SheetActs>>>,
    /// The gestures that open the message's menu on its header. They wait
    /// for the buttons to show: elsewhere a press there is the header's own.
    menu: Rc<OnceCell<[gtk::Gesture; 2]>>,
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
        let this = Self { row, answers, star, says: Rc::default(), menu: Rc::default() };
        this.set(None);
        this
    }

    pub(super) fn widget(&self) -> &gtk::Box {
        &self.row
    }

    pub(super) fn shown(&self) -> bool {
        self.says.get().is_some()
    }

    /// A right click on `header`, or a finger held on it, opens the menu of
    /// the message at a point of the window. Selected words of the subject
    /// keep theirs, which copies them.
    pub(super) fn wire_menu(&self, header: &gtk::Box, open: impl Fn(f64, f64) + 'static) {
        let click = gtk::GestureClick::new();
        click.set_button(gtk::gdk::BUTTON_SECONDARY);
        click.connect_pressed(move |click, _, x, y| {
            let Some(header) = click.widget() else { return };
            let label = header.pick(x, y, gtk::PickFlags::DEFAULT).and_downcast::<gtk::Label>();
            if label.is_some_and(|l| l.selection_bounds().is_some()) {
                return;
            }
            click.set_state(gtk::EventSequenceState::Claimed);
            let point = gtk::graphene::Point::new(x as f32, y as f32);
            if let Some(at) = header.root().and_then(|root| header.compute_point(&root, &point)) {
                open(f64::from(at.x()), f64::from(at.y()));
            }
        });
        let hold = hold_for_menu(header, &click);
        header.add_controller(click.clone());
        let _ = self.menu.set([click.upcast(), hold.upcast()]);
        self.listen();
    }

    fn listen(&self) {
        let phase = if self.shown() { gtk::PropagationPhase::Capture } else { gtk::PropagationPhase::None };
        self.menu.get().into_iter().flatten().for_each(|g| g.set_propagation_phase(phase));
    }

    pub(super) fn set(&self, acts: Option<SheetActs>) {
        self.says.set(acts);
        // First, so that they do not fade out as they are put up.
        let veiled = acts.is_some_and(|a| a.veiled);
        self.row.set_can_target(!veiled);
        if veiled {
            self.row.add_css_class("veiled");
        } else {
            self.row.remove_css_class("veiled");
        }
        self.row.set_visible(acts.is_some());
        self.listen();
        let Some(SheetActs { draft, starred, .. }) = acts else { return };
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
