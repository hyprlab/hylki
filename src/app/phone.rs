//! The phone layout (#728): one pane at a time, as the GNOME HIG lays out
//! a mail client on a narrow screen.
//!
//! It takes over when the window is narrower than the icon rail, the list
//! and the reader need side by side. The sidebar becomes a drawer over the
//! window (the peek panel the narrow desktop window already slides out),
//! the list fills the window, and a message opens over it, with a back
//! button at the start of the reader's header. The reader's actions move
//! to a bar along its bottom edge, in reach of a thumb, and the right
//! group stays behind the header's ⋯.
//!
//! The reading pane setting is left alone: the phone layout reads in the
//! pane beside the list whatever it says, and gives it back when the
//! window widens.

use std::cell::{Cell, OnceCell};
use std::rc::Rc;

use adw::prelude::*;
use relm4::prelude::*;

use crate::config;
use crate::i18n::i18n;
use crate::ui::context_menu::MenuEntry;
use crate::ui::message_view::MessageViewInput;

use super::compose_host::ReaderCompose;
use super::model::AppModel;
use super::msg::AppMsg;
use super::reader_toolbar::{detach, ReaderToolbarWidgets};
use super::AppModelWidgets;

/// The narrowest the window goes: a phone held upright, as the HIG asks.
pub(super) const PHONE_WIDTH: i32 = 360;
/// The window's floor in height in the phone layout: a phone on its side.
pub(super) const PHONE_HEIGHT: i32 = 294;
/// The reader's floor in the phone layout. Under the window's, so a border
/// or the split's handle never pushes it past the edge.
const PHONE_PANE_WIDTH: i32 = 320;
/// The widest the sidebar's drawer opens: some of the page beneath it stays
/// in sight, to tap and close it.
pub(super) const PHONE_DRAWER_WIDTH: f64 = 320.0;

/// The class of a window other than the main one at a phone's width: its
/// switches are GNOME's size (see styles.css). Not the main window's own
/// class, which says that menus open as sheets.
const PHONE_WIDTH_CLASS: &str = "phone-width";
/// The class of a window that has been wider than that.
const HAD_ROOM_CLASS: &str = "had-room";
/// The widest a window is at a phone's width: where Settings folds to one
/// pane.
const PHONE_WIDTH_MAX: i32 = 640;

pub(crate) struct Phone {
    /// The window is in the phone layout.
    pub(super) on: bool,
    /// The reader's page is showing, not the list's.
    pub(super) reading: bool,
    /// Set the moment the breakpoint applies, before its message is
    /// handled: the window's floor follows it from the next frame.
    pub(super) applied: Rc<Cell<bool>>,
    /// `on`, for the floor's measure: the panes are laid out for the phone
    /// until the model has handled the breakpoint.
    pub(super) laid_out: Rc<Cell<bool>>,
    /// The phone layout's breakpoint, and the narrow window's that puts
    /// the sidebar on its rail.
    pub(super) breakpoint: adw::Breakpoint,
    pub(super) rail_breakpoint: OnceCell<adw::Breakpoint>,
    /// At the start of the reader's header.
    back: gtk::Button,
    /// The reader's actions, along its bottom edge.
    bar: gtk::Box,
    view: OnceCell<adw::ToolbarView>,
}

impl Phone {
    pub(super) fn new(sender: &ComponentSender<AppModel>) -> Self {
        let back = gtk::Button::from_icon_name("go-previous-symbolic");
        back.set_tooltip_text(Some(&i18n("Back")));
        back.add_css_class("flat");
        back.set_visible(false);
        let s = sender.input_sender().clone();
        back.connect_clicked(move |_| {
            let _ = s.send(AppMsg::PhonePage { reading: false });
        });
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        bar.add_css_class("toolbar");
        bar.add_css_class("phone-bar");
        bar.set_homogeneous(true);
        bar.set_hexpand(true);
        // Until the first frame is measured: the floor a desktop window
        // has had all along, the rail, the list and the reader.
        let breakpoint = adw::Breakpoint::new(narrower_than(811));
        Self {
            on: false,
            reading: false,
            applied: Rc::new(Cell::new(false)),
            laid_out: Rc::new(Cell::new(false)),
            breakpoint,
            rail_breakpoint: OnceCell::new(),
            back,
            bar,
            view: OnceCell::new(),
        }
    }
}

/// A window narrower than `width`.
pub(super) fn narrower_than(width: i32) -> adw::BreakpointCondition {
    adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        f64::from(width - 1),
        adw::LengthUnit::Px,
    )
}

/// Mark `window` as at a phone's width or not. A narrow window is, beside a
/// main window in the phone layout (`phone`) or once it has been wider: a
/// dialog that is small on a desktop too is not.
fn mark_phone_width(window: &gtk::Window, phone: bool) {
    let width = window.width();
    if width > PHONE_WIDTH_MAX {
        window.add_css_class(HAD_ROOM_CLASS);
    }
    // Before it is laid out the width is 0, and the main window's layout is
    // the best guess.
    if width <= PHONE_WIDTH_MAX && (phone || window.has_css_class(HAD_ROOM_CLASS)) {
        window.add_css_class(PHONE_WIDTH_CLASS);
    } else {
        window.remove_css_class(PHONE_WIDTH_CLASS);
    }
}

/// Keep every window marked as its width changes, those open now and those
/// still to come. `phone` is the main window's layout.
fn follow_widths(phone: Rc<Cell<bool>>) {
    let each = move |model: &gtk::gio::ListModel, from: u32, count: u32| {
        for w in (from..from + count).filter_map(|i| model.item(i).and_downcast::<gtk::Window>()) {
            mark_phone_width(&w, phone.get());
            let phone = phone.clone();
            // A window realized again has a new surface.
            w.connect_realize(move |w| {
                let Some(surface) = w.surface() else {
                    return;
                };
                let (window, phone) = (w.downgrade(), phone.clone());
                surface.connect_layout(move |_, _, _| {
                    if let Some(w) = window.upgrade() {
                        mark_phone_width(&w, phone.get());
                    }
                });
            });
        }
    };
    let windows = gtk::Window::toplevels();
    each(&windows, 0, windows.n_items());
    windows.connect_items_changed(move |model, from, _, added| each(model, from, added));
}

impl AppModel {
    /// The reader's bottom bar, the way back, and the keys and mouse
    /// button that go back as a navigation view's do.
    pub(super) fn init_phone(&self, root: &adw::ApplicationWindow, widgets: &AppModelWidgets) {
        if let Some(view) = widgets
            .reader_header
            .parent()
            .and_then(|p| p.ancestor(adw::ToolbarView::static_type()))
            .and_downcast::<adw::ToolbarView>()
        {
            view.add_bottom_bar(&self.phone.bar);
            view.set_reveal_bottom_bars(false);
            let _ = self.phone.view.set(view);
        }
        // Alt+Left and the mouse's back button go back to the list from
        // a message; anywhere else they step back to the one read before.
        self.install_history_keys(root);
        follow_widths(self.phone.laid_out.clone());
    }

    /// The reading pane in effect: the one beside the list in the phone
    /// layout, whatever the setting says.
    pub(super) fn pane(&self) -> config::ReadingPane {
        if self.phone.on {
            config::ReadingPane::Right
        } else {
            self.reading_pane
        }
    }

    /// Whether the list is on screen: always, but on the reader's page.
    pub(super) fn list_pane_shown(&self) -> bool {
        !self.phone.on || !self.phone.reading
    }

    /// Whether the reader is on screen.
    pub(super) fn reader_pane_shown(&self) -> bool {
        self.reader_shown() && (!self.phone.on || self.phone.reading)
    }

    /// Whether the reader's actions are in its bottom bar.
    pub(super) fn toolbar_in_bar(&self) -> bool {
        self.phone.on
    }

    /// The window changed shape: work out from the breakpoint now in force
    /// whether the sidebar goes to its rail, and whether the phone layout
    /// takes over.
    pub(super) fn on_window_shape(&mut self) {
        let current = self.window.current_breakpoint();
        let phone = current.as_ref() == Some(&self.phone.breakpoint);
        let rail =
            phone || (current.is_some() && current.as_ref() == self.phone.rail_breakpoint.get());
        if rail != self.auto_rail {
            self.on_sidebar_peek(AppMsg::AutoRail(rail));
        }
        self.set_phone(phone);
    }

    fn set_phone(&mut self, on: bool) {
        if self.phone.on == on {
            return;
        }
        tracing::info!("phone layout: {on}");
        let was = self.pane();
        if !on {
            self.close_sidebar_peek();
        }
        self.phone.on = on;
        self.phone.laid_out.set(on);
        // The floating sidebar goes to its usual width on a phone and back
        // to the docked one's after, before the window measures its floor
        // by it again.
        self.apply_peek_width();
        self.attachment_drawer
            .emit(crate::ui::attachment_drawer::AttachmentDrawerInput::SetPhone(on));
        self.calendar_page
            .emit(crate::ui::calendar_page::CalendarInput::Phone(on));
        self.contacts_page
            .emit(crate::ui::contacts_page::ContactsPageInput::Phone(on));
        self.gallery
            .emit(crate::ui::attachments_gallery::GalleryInput::Phone(on));
        // A phone keeps the modules' controls in their own pages.
        self.sync_module_sidebars();
        // Menus read it from the window: a sheet in place of a popover.
        if on {
            self.window
                .add_css_class(crate::ui::context_menu::PHONE_CLASS);
        } else {
            self.window
                .remove_css_class(crate::ui::context_menu::PHONE_CLASS);
        }
        let windows = gtk::Window::toplevels();
        for w in
            (0..windows.n_items()).filter_map(|i| windows.item(i).and_downcast::<gtk::Window>())
        {
            mark_phone_width(&w, on);
        }
        // A composer's narrowest header has the window's controls only off a
        // phone.
        if let Some(r) = &self.reader_compose {
            r.controller
                .emit(crate::ui::compose::ComposeInput::PhoneLayout);
        }
        // A message being written in the reader stays on screen.
        self.phone.reading = on && self.reader_compose.is_some();
        // Over an empty reader it closes to the list, as on a window opened
        // by a mailto: link.
        let empty = self.current.is_none();
        if let Some(r) = self.reader_compose.as_mut().filter(|_| on) {
            r.from_list = empty;
        }
        // The drawer stands in for the docked sidebar.
        if let Some(split) = &self.sidebar_split {
            split.set_show_sidebar(!on);
        }
        // The panel on the right is never shown on a phone, but put away it
        // still held the window to the width it was last dragged to.
        if let Some(frame) = self.side_panel_stack.get().and_then(|s| s.parent()) {
            frame.set_visible(!on);
        }
        crate::ui::cover_slot::set_floor(
            &self.reader_compose_revealer,
            if on {
                PHONE_PANE_WIDTH
            } else {
                super::consts::READER_MIN_WIDTH
            },
        );
        self.sync_reader_switches();
        self.repane(was);
        self.place_reader();
        self.relayout_reader_toolbar();
        self.reader_overflow_btn
            .set_visible(self.reader_overflow_wanted());
        self.sync_phone_chrome();
    }

    /// Go to the reader's page or back to the list's.
    pub(super) fn set_phone_page(&mut self, reading: bool) {
        // The keys and the mouse's back button go back in Contacts too.
        if self.phone.on && !reading && self.showing_contacts {
            self.contacts_page
                .emit(crate::ui::contacts_page::ContactsPageInput::PhonePage(false));
            return;
        }
        if !self.phone.on || self.phone.reading == reading {
            return;
        }
        if reading && self.many_selected() {
            return;
        }
        self.phone.reading = reading;
        if !reading {
            self.message_list
                .emit(crate::ui::message_list::MessageListInput::ReclaimFocus);
        }
    }

    /// The composer in the reader's slot needs the reader's page: on the
    /// list's it would be open and out of sight. Several messages selected
    /// in the list do not keep it there, as they do a message.
    pub(super) fn show_phone_composer(&mut self) {
        if self.phone.on && !self.showing_contacts {
            // The drawer has a New Message of its own, and would cover it.
            self.close_sidebar_peek();
            self.phone.reading = true;
        }
    }

    /// Composer `r` leaves the reader: back to the list it was begun at.
    pub(super) fn leave_phone_composer(&mut self, r: &ReaderCompose) {
        if r.from_list && !self.showing_contacts {
            self.set_phone_page(false);
        }
    }

    /// The back button and the bottom bar, as the layout and Focus Mode
    /// say. Cheap enough for every update.
    pub(super) fn sync_phone_chrome(&self) {
        let back = self.phone.on;
        if self.phone.back.get_visible() != back {
            self.phone.back.set_visible(back);
        }
        let bar = self.phone.on && !self.focus.active(config::FocusPart::ReaderToolbar);
        if let Some(view) = self.phone.view.get() {
            if view.reveals_bottom_bars() != bar {
                view.set_reveal_bottom_bars(bar);
            }
        }
    }

    /// Which of Light / Dark Mode and Reader View the reader's header shows:
    /// none on a phone, where they are in the ⋯ menu.
    pub(super) fn sync_reader_switches(&self) {
        let header = !self.phone.on;
        self.message_view
            .emit(MessageViewInput::SetThemeSwitchShown(
                header && self.theme_switch,
            ));
        self.message_view
            .emit(MessageViewInput::SetReaderSwitchShown(
                header && self.reader_switch,
            ));
        // The ⋯ may have nothing else in it. A composer over the reader
        // hides it by hand.
        let covered = self
            .reader_compose
            .as_ref()
            .is_some_and(|r| r.window.is_none());
        if self.phone.on && !covered {
            self.reader_overflow_btn
                .set_visible(self.reader_overflow_wanted());
        }
    }

    /// Whether the ⋯ menu has the reader's switches.
    pub(super) fn switches_in_menu(&self) -> bool {
        self.phone.on && (self.theme_switch || self.reader_switch)
    }

    /// The reader's switches as the ⋯ menu's first section, those Settings
    /// has on.
    pub(super) fn switch_entries(&self, sender: &ComponentSender<Self>) -> Vec<MenuEntry> {
        if !self.switches_in_menu() {
            return Vec::new();
        }
        let (flipped, reading) = self.message_view.model().switches();
        let open = self.current.is_some();
        let mut entries = Vec::new();
        if self.theme_switch {
            let view = self.message_view.sender().clone();
            entries.push(
                MenuEntry::new(i18n("Light / Dark Mode"), move || {
                    view.emit(MessageViewInput::SetMessageFlipped(!flipped));
                })
                .icon("highlights-symbolic")
                .switch(flipped)
                .enabled(open),
            );
        }
        if self.reader_switch {
            let app = sender.input_sender().clone();
            entries.push(
                MenuEntry::new(i18n("Reader View"), move || {
                    app.emit(AppMsg::SetReaderMode(!reading));
                })
                .icon("glasses-symbolic")
                .switch(reading)
                .enabled(open),
            );
        }
        entries
    }

    /// Put the back button first in the reader's header, ahead of anything
    /// else packed at its start.
    pub(super) fn lead_with_back(&self, header: &adw::HeaderBar) {
        let back: gtk::Widget = self.phone.back.clone().upcast();
        detach(&back);
        header.pack_start(&back);
    }

    /// The phone layout's toolbar: the Outbox's buttons and the left group
    /// in the bottom bar, evenly spread; the ⋯ and the spinner in the
    /// header. The right group is behind the ⋯.
    pub(super) fn layout_phone_bar(&self, header: &adw::HeaderBar, tb: &ReaderToolbarWidgets) {
        let overflow: gtk::Widget = self.reader_overflow_btn.clone().upcast();
        if !overflow.is_ancestor(header) {
            detach(&overflow);
            header.pack_end(&overflow);
        }
        self.lead_with_back(header);
        for r in &tb.outbox {
            detach(r.upcast_ref());
        }
        for (_, w) in &tb.buttons {
            detach(w);
        }
        detach(&tb.spinner);
        for r in &tb.outbox {
            r.set_halign(gtk::Align::Center);
            self.phone.bar.append(r);
        }
        let find =
            |item: &config::ToolbarItem| tb.buttons.iter().find(|(i, _)| i == item).map(|(_, w)| w);
        for w in self.reader_toolbar.left.iter().filter_map(find) {
            w.set_halign(gtk::Align::Center);
            self.phone.bar.append(w);
        }
        header.pack_end(&tb.spinner);
    }
}
