//! The calendar's and the attachments gallery's own sidebars beside the
//! account rail: while one is open the sidebar shows its panel under a
//! heading, with its buttons or status at the foot, in place of the mail.
//! The calendar's is its list of calendars (see `calendar_page::side`),
//! the gallery's its footer's controls (see `attachments_gallery::side`),
//! each handed over once. Without the rail, the calendar keeps its
//! Calendars popover and the gallery its footer.
//!
//! The calendar gives each instance a list of its own; the gallery's
//! controls and the modules' searches are single widgets lent to both, and
//! only the instance on screen (`holds_modules`) puts them in its boxes:
//! the docked sidebar, or the peek panel while it is open over the rail.

use super::widgets::{pin_icon_size, ROW_LEFT_INSET};
use super::*;

impl Sidebar {
    /// The calendar page's list for this sidebar, and its foot.
    pub(crate) fn set_calendar_panel(&mut self, list: gtk::Widget, foot: gtk::Widget) {
        self.calendar_list = Some(list);
        self.calendar_foot = Some(foot);
    }

    /// A module's search, for under its heading.
    pub(crate) fn set_module_search(&mut self, sel: Sel, search: gtk::Widget) {
        self.module_search.retain(|(s, _)| *s != sel);
        self.module_search.push((sel, search));
    }

    /// The button that opens a module's search, for its heading.
    pub(crate) fn set_module_search_button(&mut self, sel: Sel, button: gtk::Widget) {
        self.module_search_buttons.retain(|(s, _)| *s != sel);
        self.module_search_buttons.push((sel, button));
    }

    /// Put a module's search under its heading: after `heading` in
    /// `container`, or at its end.
    pub(super) fn place_module_search(
        &self,
        sel: &Sel,
        container: &gtk::Box,
        heading: Option<&gtk::Widget>,
    ) {
        if !self.holds_modules {
            return;
        }
        let Some((_, search)) = self.module_search.iter().find(|(s, _)| s == sel) else {
            return;
        };
        if let Some(parent) = search.parent().and_downcast::<gtk::Box>() {
            parent.remove(search);
        }
        match heading {
            Some(h) => container.insert_child_after(search, Some(h)),
            None => container.append(search),
        }
    }

    /// The gallery's controls for this sidebar, and its foot.
    pub(crate) fn set_attachments_panel(&mut self, list: gtk::Widget, foot: gtk::Widget) {
        self.attachments_panel = Some(list);
        self.attachments_foot = Some(foot);
    }

    /// The app says whether this instance is the one on screen. Taking the
    /// lent widgets over means drawing the module again; the peek panel
    /// also only shows the gallery's panel while it holds its controls.
    pub(super) fn on_hold_modules(
        &mut self,
        on: bool,
        widgets: &SidebarWidgets,
        sender: &ComponentSender<Self>,
    ) {
        if self.holds_modules == on {
            return;
        }
        self.holds_modules = on;
        let shown = self.panel_shown();
        let want = if self.account_rail {
            self.wanted_panel()
        } else {
            shown.clone()
        };
        if want != shown {
            self.set_panel_shown(want);
            self.rebuild(widgets, sender);
        } else if on && (shown.is_some() || self.contacts_view) {
            self.rebuild(widgets, sender);
        }
    }

    /// The panel the view asks for, when this instance can show it.
    fn wanted_panel(&self) -> Option<Sel> {
        [Sel::Calendar, Sel::Attachments]
            .into_iter()
            .find(|sel| self.selected == *sel && self.panel_of(sel).is_some())
    }

    /// After every message: swap the sidebar to the calendar's or the
    /// gallery's panel when the view moved into one, and back to the mail
    /// when it moved out.
    pub(super) fn follow_panel_views(
        &mut self,
        was: &Sel,
        widgets: &SidebarWidgets,
        sender: &ComponentSender<Self>,
    ) {
        let shown = self.panel_shown();
        let want = self.wanted_panel();
        if shown == want {
            return;
        }
        // Into a panel from the mail, or straight from the other panel (the
        // rail's Calendars button with the gallery open). A panel left for
        // the mail by a rail pick keeps the view's selection until the
        // mail's row takes it: no new move, so it is not entered again.
        let moved = *was != self.selected || shown.is_some();
        if self.account_rail && want.is_some() && moved {
            if was.rail_scope() == Some(self.rail_scope) {
                self.rail_last.insert(self.rail_scope, was.clone());
            }
            self.set_panel_shown(want);
            self.rebuild(widgets, sender);
        } else if shown.is_some() {
            self.set_panel_shown(None);
            self.rebuild(widgets, sender);
        }
    }

    /// Which panel the sidebar shows, if any.
    pub(super) fn panel_shown(&self) -> Option<Sel> {
        if self.calendar_view {
            Some(Sel::Calendar)
        } else if self.attachments_view {
            Some(Sel::Attachments)
        } else {
            None
        }
    }

    pub(super) fn set_panel_shown(&mut self, sel: Option<Sel>) {
        self.calendar_view = sel == Some(Sel::Calendar);
        self.attachments_view = sel == Some(Sel::Attachments);
    }

    /// A view's panel and its foot, when it has been handed one. The
    /// peek panel has the gallery's only while it holds them: closed, or
    /// on a phone, where the gallery keeps its own footer, it lists the
    /// mail. The docked sidebar keeps its view under the open peek.
    pub(super) fn panel_of(&self, sel: &Sel) -> Option<(&gtk::Widget, Option<&gtk::Widget>)> {
        match sel {
            Sel::Calendar => Some((self.calendar_list.as_ref()?, self.calendar_foot.as_ref())),
            Sel::Attachments if self.mirror && !self.holds_modules => None,
            Sel::Attachments => Some((
                self.attachments_panel.as_ref()?,
                self.attachments_foot.as_ref(),
            )),
            _ => None,
        }
    }

    /// The sidebar while the calendar or the gallery is open: its heading,
    /// its panel, and the panel's foot.
    pub(super) fn build_panel_view(&mut self, container: &gtk::Box, footer: &gtk::Box) {
        let Some(sel) = self.panel_shown() else {
            return;
        };
        let (icon, title) = match sel {
            Sel::Calendar => ("x-office-calendar-symbolic", i18n("Calendar")),
            _ => ("mail-attachment-symbolic", i18n("Attachments")),
        };
        self.build_module_heading(container, &sel, icon, &title);
        self.place_module_search(&sel, container, None);
        let Some((panel, foot)) = self.panel_of(&sel) else {
            return;
        };
        // The gallery's controls stay where they are while the other
        // instance is the one on screen.
        if sel == Sel::Attachments && !self.holds_modules {
            return;
        }
        for (w, into) in [(Some(panel), container), (foot, footer)] {
            let Some(w) = w else { continue };
            if let Some(parent) = w.parent().and_downcast::<gtk::Box>() {
                parent.remove(w);
            }
            into.append(w);
        }
    }

    /// A module's heading over its own sidebar, drawn as a unified row
    /// (see `build_unified_row`) and always lit, but not for the pointer.
    /// The module's search button sits where the chevron would.
    fn build_module_heading(&self, container: &gtk::Box, sel: &Sel, icon: &str, title: &str) {
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::Single);
        list.add_css_class("navigation-sidebar");
        list.add_css_class("unified-item");
        list.add_css_class("unified-first");
        let row = gtk::ListBoxRow::new();
        row.add_css_class("unified-row");
        row.add_css_class(if self.chevrons_left {
            "chev-left"
        } else {
            "chev-right"
        });
        let hbox = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        hbox.add_css_class("folder-row");
        let img = gtk::Image::from_icon_name(icon);
        img.add_css_class("folder-icon");
        pin_icon_size(&img);
        if self.chevrons_left {
            img.set_margin_start(ROW_LEFT_INSET + 9);
        }
        hbox.append(&img);
        let label = gtk::Label::new(Some(title));
        label.set_halign(gtk::Align::Start);
        label.set_hexpand(true);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.add_css_class("account-name");
        if self.chevrons_left {
            label.set_margin_start(-2);
        }
        hbox.append(&label);
        // Unseen, a chevron's button gives the row the height of the
        // others.
        let room = gtk::Button::from_icon_name("pan-down-symbolic");
        room.add_css_class("flat");
        room.add_css_class("chevron-btn");
        room.set_valign(gtk::Align::Center);
        room.set_opacity(0.0);
        hbox.append(&room);
        row.set_child(Some(&hbox));
        list.append(&row);
        list.select_row(Some(&row));
        row.set_activatable(false);
        row.set_can_target(false);
        row.set_can_focus(false);
        container.append(&list);
        self.lay_search_button(sel, &list, room.upcast_ref());
    }

    /// Lay a module's search button over its heading `list`, on the spot
    /// of the row's unseen chevron `room`: the row takes no pointer, so
    /// neither would a button inside it.
    pub(super) fn lay_search_button(&self, sel: &Sel, list: &gtk::ListBox, room: &gtk::Widget) {
        if !self.holds_modules {
            return;
        }
        let Some((_, button)) = self.module_search_buttons.iter().find(|(s, _)| s == sel) else {
            return;
        };
        let Some(container) = list.parent().and_downcast::<gtk::Box>() else {
            return;
        };
        if let Some(parent) = button.parent() {
            match parent.downcast_ref::<gtk::Overlay>() {
                Some(o) => o.remove_overlay(button),
                None => button.unparent(),
            }
        }
        button.add_css_class("flat");
        button.add_css_class("chevron-btn");
        let before = list.prev_sibling();
        container.remove(list);
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(list));
        overlay.add_overlay(button);
        let room = room.clone();
        overlay.connect_get_child_position(move |o, _| {
            let b = room.compute_bounds(o)?;
            Some(gtk::gdk::Rectangle::new(
                b.x().round() as i32,
                b.y().round() as i32,
                b.width().round() as i32,
                b.height().round() as i32,
            ))
        });
        container.insert_child_after(&overlay, before.as_ref());
    }
}
