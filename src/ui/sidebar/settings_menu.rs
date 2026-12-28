//! The right-click menu of an icon that has a page of its own in Settings,
//! and the way there: Holo Mode's, Calendars' and Contacts'.

use super::account_rail::item_rect;
use super::picks::hold_picks;
use super::*;
use crate::ui::context_menu::{hold_for_menu, show_context_menu_anchored, MenuAnchor};

/// A page of Settings the sidebar leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OwnPage {
    Holo,
    Calendar,
    Contacts,
}

impl OwnPage {
    /// As Settings knows the page.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Holo => "holo",
            Self::Calendar => "calendar",
            Self::Contacts => "contacts",
        }
    }

    fn label(self) -> String {
        match self {
            Self::Holo => i18n("Holo Mode Settings…"),
            Self::Calendar => i18n("Calendar Settings…"),
            Self::Contacts => i18n("Contacts Settings…"),
        }
    }
}

/// Hang the menu on `row`: beside it in the rail, where the icons' names
/// are, else where the click was.
pub(super) fn hang_settings_menu(row: &gtk::ListBoxRow, page: OwnPage, sender: &ComponentSender<Sidebar>) {
    let click = gtk::GestureClick::new();
    click.set_button(gtk::gdk::BUTTON_SECONDARY);
    let s = sender.clone();
    click.connect_pressed(move |gesture, _, x, y| {
        let Some(widget) = gesture.widget() else { return };
        let mut sections = Vec::new();
        if page == OwnPage::Contacts {
            let s = s.clone();
            sections.push(vec![MenuEntry::new(i18n("Open GNOME Contacts"), move || {
                let _ = s.output(SidebarOutput::OpenGnomeContacts);
            })
            .icon("adw-external-link-symbolic")]);
        }
        let s = s.clone();
        sections.push(vec![MenuEntry::new(page.label(), move || {
            let _ = s.output(SidebarOutput::SettingsPage(page));
        })
        .icon("emblem-system-symbolic")]);
        let anchor = item_rect(&widget).map_or(MenuAnchor::Point(x, y), MenuAnchor::Beside);
        hold_picks(&widget, || show_context_menu_anchored(&widget, anchor, None, sections));
    });
    hold_for_menu(row, &click);
    row.add_controller(click);
}
