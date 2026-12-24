//! The sidebar's own Refresh. Collapsed, the header only has room for the
//! menu button, so Refresh is a button right below it. With the account
//! rail it can be an item of the strip instead, above Settings, collapsed
//! or not (#780, Settings → Sidebar); the app's headers then go without
//! theirs, and the strip runs up beside the header into its place.

use super::widgets::pin_icon_size;
use super::*;

/// Room over the strip's first circle at the window's top edge, on top of
/// the item's own. The circle is then 12px from the edge and 11px from the
/// rule under it: the window's outline takes a pixel of the first, and the
/// two look the same.
const STRIP_TOP: i32 = 3;

/// Folded, how far the strip reaches up under the menu button's header. The
/// first circle is then 18px from the menu's icon, as it is from Refresh
/// when that is between them, and starts where the header ends, so all of
/// it takes clicks.
const FOLDED_LIFT: i32 = 8;

impl Sidebar {
    /// Whether Refresh is the strip's, above Settings.
    pub(super) fn refresh_in_strip(&self) -> bool {
        self.account_rail && self.refresh_bottom
    }

    /// Run the strip up to the window's top edge while Refresh is at its
    /// foot: the header over it would be empty there. The header then
    /// starts after the strip, and the sidebar beside the strip keeps clear
    /// of it. Folded, the menu button is over the strip, which starts close
    /// below it.
    pub(super) fn place_strip(
        &mut self,
        widgets: &SidebarWidgets,
        sender: &ComponentSender<Self>,
    ) {
        if self.glass {
            // No header here, and rounded corners to keep clear of.
            widgets.rail_box.set_margin_top(STRIP_TOP);
            widgets.body_box.set_margin_top(0);
            return;
        }
        let Some(view) = widgets
            .rail_box
            .ancestor(adw::ToolbarView::static_type())
            .and_downcast::<adw::ToolbarView>()
        else {
            return;
        };
        let Some(bar) = top_bar(&view, widgets.rail_box.upcast_ref()) else {
            return;
        };
        let up = self.refresh_in_strip() && !self.sections.is_empty();
        if up && !self.header_watched {
            self.header_watched = true;
            let s = sender.input_sender().clone();
            view.connect_top_bar_height_notify(move |_| {
                let _ = s.send(SidebarInput::HeaderResized);
            });
        }
        // Not laid out yet at launch: what it will ask for.
        let height = match view.top_bar_height() {
            0 => bar.measure(gtk::Orientation::Vertical, -1).1,
            h => h,
        };
        let room = if up { height } else { 0 };
        view.set_extend_content_to_top_edge(up);
        // A margin, not padding: the strip's items under it take clicks.
        bar.set_margin_start(if up && !self.collapsed {
            // And the line beside the strip.
            ACCOUNT_RAIL_WIDTH + 1
        } else {
            0
        });
        widgets.rail_box.set_margin_top(match (up, self.collapsed) {
            (false, _) => 0,
            (true, false) => STRIP_TOP,
            (true, true) => (room - FOLDED_LIFT).max(0),
        });
        widgets.body_box.set_margin_top(room);
    }

    /// Refresh's two faces, the icon and the spinner shown while any
    /// account syncs, kept for `on_set_busy`.
    fn refresh_faces(&mut self, icon: &gtk::Image) -> gtk::Stack {
        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.add_named(icon, Some("icon"));
        let spinner = gtk::Spinner::new();
        spinner.set_spinning(self.busy);
        stack.add_named(&spinner, Some("spinner"));
        stack.set_visible_child_name(if self.busy { "spinner" } else { "icon" });
        self.sync_stack = Some(stack.clone());
        self.sync_spinner = Some(spinner);
        stack
    }

    /// The button at the head of the collapsed sidebar.
    pub(super) fn refresh_button(&mut self, sender: &ComponentSender<Self>) -> gtk::Button {
        let button = gtk::Button::new();
        button.add_css_class("flat");
        button.set_valign(gtk::Align::Center);
        button.set_halign(gtk::Align::Center);
        let icon = gtk::Image::from_icon_name("view-refresh-symbolic");
        button.set_child(Some(&self.refresh_faces(&icon)));
        let s = sender.clone();
        button.connect_clicked(move |_| {
            let _ = s.output(SidebarOutput::RefreshRequested);
        });
        button.add_controller(hold_for_status_bar(sender));
        crate::ui::show_refresh_offline(&button, self.offline);
        self.sync_button = Some(button.clone());
        button
    }

    /// The strip's item above Settings, when it is there. Its click is the
    /// list's (see `build_rail_settings`).
    pub(super) fn refresh_rail_row(
        &mut self,
        sender: &ComponentSender<Self>,
    ) -> Option<gtk::ListBoxRow> {
        if !self.refresh_in_strip() {
            return None;
        }
        let icon = gtk::Image::from_icon_name("view-refresh-symbolic");
        icon.add_css_class("folder-icon");
        pin_icon_size(&icon);
        let hbox = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        hbox.add_css_class("folder-row");
        hbox.set_halign(gtk::Align::Center);
        hbox.append(&self.refresh_faces(&icon));
        let row = gtk::ListBoxRow::new();
        row.set_child(Some(&hbox));
        // The label beside the item has the name on its first line.
        let tip = crate::ui::refresh_tip(self.offline);
        if self.offline {
            row.add_css_class("refresh-offline");
            row.set_tooltip_text(Some(&format!("{}\n{tip}", i18n("Refresh"))));
        } else {
            row.set_tooltip_text(Some(&tip));
        }
        row.add_controller(hold_for_status_bar(sender));
        Some(row)
    }

    pub(super) fn on_set_busy(&mut self, busy: bool) {
        self.busy = busy;
        if let Some(sp) = &self.sync_spinner {
            sp.set_spinning(busy);
        }
        if let Some(stack) = &self.sync_stack {
            stack.set_visible_child_name(if busy { "spinner" } else { "icon" });
        }
    }

    pub(super) fn on_set_offline(
        &mut self,
        offline: bool,
        widgets: &SidebarWidgets,
        sender: &ComponentSender<Self>,
    ) {
        let changed = self.offline != offline;
        self.offline = offline;
        if let Some(button) = &self.sync_button {
            crate::ui::show_refresh_offline(button, offline);
        }
        // The strip's item has its label made with it.
        if changed && self.refresh_in_strip() {
            self.rebuild(widgets, sender);
        }
    }
}

/// The part of `view` that holds its top bars: the child the sidebar's
/// `content` is not in, and that is not the bottom bars'.
fn top_bar(view: &adw::ToolbarView, content: &gtk::Widget) -> Option<gtk::Widget> {
    let mut child = view.first_child();
    while let Some(c) = child {
        if !content.is_ancestor(&c) && holds_header(&c) {
            return Some(c);
        }
        child = c.next_sibling();
    }
    None
}

fn holds_header(widget: &gtk::Widget) -> bool {
    if widget.is::<adw::HeaderBar>() {
        return true;
    }
    let mut child = widget.first_child();
    while let Some(c) = child {
        if holds_header(&c) {
            return true;
        }
        child = c.next_sibling();
    }
    false
}

/// A long press on Refresh reveals the status bar, as on the headers'
/// Refresh; claiming the sequence suppresses the click.
fn hold_for_status_bar(sender: &ComponentSender<Sidebar>) -> gtk::GestureLongPress {
    let long = gtk::GestureLongPress::new();
    let s = sender.clone();
    long.connect_pressed(move |gesture, _, _| {
        gesture.set_state(gtk::EventSequenceState::Claimed);
        let _ = s.output(SidebarOutput::StatusBarRequested);
    });
    long
}
