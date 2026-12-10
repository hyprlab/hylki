//! The sidebar's own Refresh. Collapsed, the header only has room for the
//! menu button, so Refresh is a button right below it. With the account
//! rail it can be an item of the strip instead, above Settings, collapsed
//! or not (#780, Settings → Sidebar); the app's headers then go without
//! theirs.

use super::widgets::pin_icon_size;
use super::*;

impl Sidebar {
    /// Whether Refresh is the strip's, above Settings.
    pub(super) fn refresh_in_strip(&self) -> bool {
        self.account_rail && self.refresh_bottom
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
