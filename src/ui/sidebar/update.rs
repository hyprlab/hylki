//! The sidebar's update indicator, after the one in T3 Code: it says an
//! update is pending without a dialog appearing by itself, and clicking it
//! opens the update dialog (the window's `updates` action, see
//! `app::updates`). With the account rail it stands in the strip above
//! Settings; in the classic sidebar it is a round button at the bottom
//! right corner, or an icon row in the footer once collapsed.

use super::*;

/// The indicator's icon, from the GNOME Icon Library: its strokes drawn as
/// fills, which every GTK's symbolic icons can recolor, and bundled like
/// the rest (data/icons).
const ICON: &str = "arrows-circle-rotated-symbolic";

impl Sidebar {
    /// What the app says about the update: its tooltip, or None for none.
    pub(super) fn on_set_update(
        &mut self,
        label: Option<String>,
        widgets: &SidebarWidgets,
        sender: ComponentSender<Self>,
    ) {
        if self.update == label {
            return;
        }
        self.update = label;
        if self.collapsed || self.rail_on() {
            self.rebuild(widgets, &sender);
        } else {
            self.sync_update_button(widgets);
        }
    }

    /// Whether the account rail's strip is on screen (as
    /// `build_account_rail` decides).
    fn rail_on(&self) -> bool {
        self.account_rail && !self.sections.is_empty()
    }

    /// The round button beside the footer, in the full classic sidebar.
    pub(super) fn sync_update_button(&self, widgets: &SidebarWidgets) {
        let button = &widgets.update_button;
        let label = self.update.as_deref().filter(|_| !self.collapsed && !self.rail_on());
        button.set_visible(label.is_some());
        button.set_tooltip_text(label);
        if let Some(label) = label {
            button.update_property(&[gtk::accessible::Property::Label(label)]);
        }
    }

    /// The collapsed classic sidebar's icon row for it, in the footer.
    pub(super) fn build_update_row(&self, into: &gtk::Box) {
        let Some(name) = self.update.as_deref().filter(|_| self.collapsed) else {
            return;
        };
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("navigation-sidebar");
        list.add_css_class("sidebar-footer");
        list.append(&self.indicator_row(name));
        list.connect_row_activated(|list, _| {
            let _ = list.activate_action("win.updates", None);
        });
        into.append(&list);
    }

    /// The strip's row for it, above Settings (see `build_rail_settings`).
    pub(super) fn update_rail_row(&self) -> Option<gtk::ListBoxRow> {
        self.update.as_deref().map(|name| self.indicator_row(name))
    }

    fn indicator_row(&self, name: &str) -> gtk::ListBoxRow {
        let row = self.footer_row(ICON, name, true);
        row.add_css_class("update-indicator");
        row
    }
}
