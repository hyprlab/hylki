//! The warning on an account whose mail is not coming in (#915): a triangle
//! on its header or on the corner of its circle, and the popover saying why.

use super::account_rail::item_rect;
use super::account_section::account_display_name;
use super::*;

const ICON: &str = "dialog-warning-symbolic";

/// What the popover of one account's warning says.
#[derive(Clone)]
pub(super) struct Trouble {
    account_id: u32,
    name: String,
    error: String,
}

impl Trouble {
    /// The account's trouble, if it has any.
    pub(super) fn of(section: &SectionData) -> Option<Self> {
        Some(Self {
            account_id: section.account.id,
            name: account_display_name(section),
            error: section.trouble.clone()?,
        })
    }

    /// Say why, beside `parent` or the part of it at `at`, with what can be
    /// done about it.
    pub(super) fn open(
        &self,
        parent: &impl IsA<gtk::Widget>,
        at: Option<gtk::gdk::Rectangle>,
        sender: &ComponentSender<Sidebar>,
    ) {
        let body = gtk::Box::new(gtk::Orientation::Vertical, 6);
        body.add_css_class("account-trouble-popover");
        let name = gtk::Label::new(Some(&self.name));
        name.add_css_class("heading");
        name.set_xalign(0.0);
        name.set_ellipsize(gtk::pango::EllipsizeMode::End);
        name.set_max_width_chars(34);
        body.append(&name);
        let error = gtk::Label::new(Some(&self.error));
        error.set_xalign(0.0);
        error.set_wrap(true);
        // A server's reply can be one long word.
        error.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        error.set_max_width_chars(34);
        // Copyable, as the status bar's errors are (#246).
        error.set_selectable(true);
        body.append(&error);

        let popover = gtk::Popover::new();
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        buttons.set_halign(gtk::Align::End);
        buttons.set_margin_top(6);
        let button = |label: String, action: CtxAction| {
            let b = gtk::Button::with_label(&label);
            let (pop, s) = (popover.downgrade(), sender.clone());
            b.connect_clicked(move |_| {
                if let Some(pop) = pop.upgrade() {
                    pop.popdown();
                }
                // Once the popover is gone: the action can rebuild the
                // sidebar it stands on.
                let (s, action) = (s.clone(), action.clone());
                gtk::glib::idle_add_local_once(move || {
                    let _ = s.output(SidebarOutput::Context(action));
                });
            });
            buttons.append(&b);
            b
        };
        button(
            i18n("Account Settings…"),
            CtxAction::OpenAccountSettings(self.account_id),
        );
        let retry = button(i18n("Retry"), CtxAction::RetryAccount(self.account_id));
        retry.add_css_class("suggested-action");
        body.append(&buttons);

        popover.set_child(Some(&body));
        popover.set_position(if at.is_some() {
            gtk::PositionType::Right
        } else {
            gtk::PositionType::Bottom
        });
        popover.set_parent(parent);
        popover.set_pointing_to(at.as_ref());
        popover.connect_closed(|p| p.unparent());
        // The sidebar rebuilt under it: it goes with its account's row.
        let pop = popover.downgrade();
        parent.as_ref().connect_unmap(move |_| {
            if let Some(pop) = pop.upgrade() {
                pop.popdown();
            }
        });
        // The keyboard starts on Retry: an opening popover hands it to the
        // first thing that takes it, and the error would select all of itself.
        error.set_focusable(false);
        popover.popup();
        retry.grab_focus();
        gtk::glib::idle_add_local_once(move || error.set_focusable(true));
    }

    /// The menu entries of an account in trouble, over its others.
    pub(super) fn menu_items(
        self,
        parent: &gtk::Widget,
        at: Option<gtk::gdk::Rectangle>,
        sender: &ComponentSender<Sidebar>,
    ) -> Vec<(&'static str, super::menus::Pick)> {
        let id = self.account_id;
        let (parent, sender) = (parent.downgrade(), sender.clone());
        let show = move || {
            if let Some(parent) = parent.upgrade() {
                self.open(&parent, at, &sender);
            }
        };
        vec![
            (i18n_noop("Show Error"), super::menus::Pick::here(show)),
            (i18n_noop("Retry"), CtxAction::RetryAccount(id).into()),
        ]
    }
}

/// Put the warning at the end of an account's header, where a click on it
/// says why. `row` is the header's own line.
pub(super) fn add_to_header(
    header: &gtk::Button,
    row: &gtk::Box,
    section: &SectionData,
    sender: &ComponentSender<Sidebar>,
) {
    let Some(trouble) = Trouble::of(section) else {
        return;
    };
    let mark = gtk::Button::from_icon_name(ICON);
    mark.add_css_class("flat");
    mark.add_css_class("circular");
    mark.add_css_class("account-trouble");
    mark.set_valign(gtk::Align::Center);
    mark.set_tooltip_text(Some(&trouble.error));
    mark.update_property(&[gtk::accessible::Property::Label(&i18n("Show Error"))]);
    row.append(&mark);

    // From the keyboard.
    let (t, s) = (trouble.clone(), sender.clone());
    mark.connect_clicked(move |m| t.open(m, None, &s));
    // With the pointer: the header is a button too and takes the click
    // before the one inside it sees it, so it is claimed here, as the
    // header's chevron has it (see `build_account_header`).
    let click = gtk::GestureClick::new();
    click.set_button(gtk::gdk::BUTTON_PRIMARY);
    click.set_propagation_phase(gtk::PropagationPhase::Capture);
    let on_mark = |header: &gtk::Widget, mark: &gtk::Button, x, y| {
        header
            .pick(x, y, gtk::PickFlags::DEFAULT)
            .is_some_and(|w| w == *mark || w.is_ancestor(mark))
    };
    let m = mark.downgrade();
    click.connect_pressed(move |g, _, x, y| {
        let (Some(header), Some(mark)) = (g.widget(), m.upgrade()) else {
            return;
        };
        g.set_state(if on_mark(&header, &mark, x, y) {
            gtk::EventSequenceState::Claimed
        } else {
            gtk::EventSequenceState::Denied
        });
    });
    let (m, s) = (mark.downgrade(), sender.clone());
    click.connect_released(move |g, _, x, y| {
        let (Some(header), Some(mark)) = (g.widget(), m.upgrade()) else {
            return;
        };
        if on_mark(&header, &mark, x, y) {
            trouble.open(&mark, None, &s);
        }
    });
    header.add_controller(click);
}

/// Put the warning on the corner of an account's circle, under the unread
/// count's, where there is no room for it beside the name.
pub(super) fn add_to_circle(overlay: &gtk::Overlay, section: &SectionData) {
    if section.trouble.is_none() {
        return;
    }
    let mark = gtk::Image::from_icon_name(ICON);
    mark.add_css_class("account-trouble-mark");
    mark.set_halign(gtk::Align::End);
    mark.set_valign(gtk::Align::End);
    mark.set_can_target(false);
    overlay.add_overlay(&mark);
}

/// A circle's tooltip, with the error under it.
pub(super) fn with_error(tip: String, section: &SectionData) -> String {
    match &section.trouble {
        Some(error) => format!("{tip}\n{error}"),
        None => tip,
    }
}

/// Where the popover opened from a menu points: a strip item's circle when
/// the menu was `beside` one.
pub(super) fn pointing(parent: &gtk::Widget, beside: bool) -> Option<gtk::gdk::Rectangle> {
    beside.then(|| item_rect(parent)).flatten()
}
