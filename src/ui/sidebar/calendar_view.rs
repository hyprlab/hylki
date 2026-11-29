//! Calendar's own sidebar beside the account rail: while the calendar is
//! open the sidebar lists the calendars, under a Calendar heading, with
//! Show All and Add Calendar at its foot, in place of the mail. The list
//! is the calendar page's (see `calendar_page::side`), handed over once.
//! Without the rail, the calendar keeps its Calendars popover.

use super::widgets::{pin_icon_size, ROW_LEFT_INSET};
use super::*;

impl Sidebar {
    /// The calendar page's list for this sidebar, and its foot.
    pub(crate) fn set_calendar_panel(&mut self, list: gtk::Widget, foot: gtk::Widget) {
        self.calendar_list = Some(list);
        self.calendar_foot = Some(foot);
    }

    /// After every message: swap the sidebar to the calendars when the view
    /// moved into the calendar, and back to the mail when it moved out.
    pub(super) fn follow_calendar_view(
        &mut self,
        was: &Sel,
        widgets: &SidebarWidgets,
        sender: &ComponentSender<Self>,
    ) {
        let open = self.selected == Sel::Calendar;
        let entering = self.account_rail
            && !self.calendar_view
            && open
            && *was != Sel::Calendar
            && self.calendar_list.is_some();
        if entering {
            if was.rail_scope() == Some(self.rail_scope) {
                self.rail_last.insert(self.rail_scope, was.clone());
            }
            self.calendar_view = true;
            self.rebuild(widgets, sender);
        } else if self.calendar_view && !open {
            self.calendar_view = false;
            self.rebuild(widgets, sender);
        }
    }

    /// The sidebar while the calendar is open: its heading, the calendars,
    /// and their buttons in the foot.
    pub(super) fn build_calendar_view(&mut self, container: &gtk::Box, footer: &gtk::Box) {
        self.build_module_heading(container, "x-office-calendar-symbolic", &i18n("Calendar"));
        if let Some(list) = &self.calendar_list {
            if list.parent().is_some() {
                list.unparent();
            }
            container.append(list);
        }
        if let Some(foot) = &self.calendar_foot {
            if foot.parent().is_some() {
                foot.unparent();
            }
            footer.append(foot);
        }
    }

    /// A module's heading over its own sidebar, drawn as a unified row
    /// (see `build_unified_row`) and always lit, but not for the pointer.
    fn build_module_heading(&self, container: &gtk::Box, icon: &str, title: &str) {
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
    }
}
