//! A chooser of symbols (#821): a grid of the symbolic icons Hylki carries,
//! for a smart folder to show in place of its folder icon.
//!
//! Only icons from this list can be chosen, and every one is named here in
//! full, so `tools/gen-icon-gresource.sh` bundles each and the app's test
//! of the bundle fails if one goes missing. Hylki draws its icons from its
//! own bundle rather than the desktop's theme, so a symbol looks the same
//! everywhere and never turns up missing. A stored name that is not on the
//! list (a later version's, or one edited in by hand) is not drawn: the
//! folder keeps its usual icon.
//!
//! Like the emoji chooser ([`super::emoji::lazy_button`]), the grid is
//! built only when its button is opened, and dropped as soon as it closes:
//! a chooser nobody opens costs nothing, and one closed holds nothing.

use crate::i18n::{i18n, i18n_noop};
use gtk::glib;
use gtk::prelude::*;

/// Every symbol offered, in the order shown, with the name a screen reader
/// and the tooltip give it.
pub(crate) const SYMBOLS: &[(&str, &str)] = &[
    // Mail and folders.
    ("folder-symbolic", i18n_noop("Folder")),
    ("folder-documents-symbolic", i18n_noop("Documents")),
    ("folder-download-symbolic", i18n_noop("Downloads")),
    ("folder-pictures-symbolic", i18n_noop("Pictures")),
    ("folder-music-symbolic", i18n_noop("Music")),
    ("folder-videos-symbolic", i18n_noop("Videos")),
    ("folder-projects-symbolic", i18n_noop("Projects")),
    ("mail-inbox-symbolic", i18n_noop("Inbox")),
    ("mail-unread-symbolic", i18n_noop("Envelope")),
    ("mail-send-symbolic", i18n_noop("Paper plane")),
    ("mail-archive-symbolic", i18n_noop("Archive")),
    ("mail-attachment-symbolic", i18n_noop("Paperclip")),
    ("mail-mark-important-symbolic", i18n_noop("Important")),
    ("mail-mark-junk-symbolic", i18n_noop("Junk")),
    ("user-trash-symbolic", i18n_noop("Trash")),
    ("starred-symbolic", i18n_noop("Star")),
    ("user-bookmarks-symbolic", i18n_noop("Bookmark")),
    ("tag-symbolic", i18n_noop("Tag")),
    ("filter-symbolic", i18n_noop("Filter")),
    ("chat-bubbles-text-symbolic", i18n_noop("Conversation")),
    // People and places.
    ("avatar-default-symbolic", i18n_noop("Person")),
    ("system-users-symbolic", i18n_noop("People")),
    ("x-office-address-book-symbolic", i18n_noop("Address book")),
    ("emote-love-symbolic", i18n_noop("Heart")),
    ("face-smile-symbolic", i18n_noop("Smile")),
    ("user-home-symbolic", i18n_noop("Home")),
    ("network-workgroup-symbolic", i18n_noop("Network")),
    ("web-browser-symbolic", i18n_noop("Globe")),
    ("mark-location-symbolic", i18n_noop("Location")),
    ("airplane-mode-symbolic", i18n_noop("Airplane")),
    ("emoji-travel-symbolic", i18n_noop("Travel")),
    ("emoji-food-symbolic", i18n_noop("Food")),
    ("emoji-nature-symbolic", i18n_noop("Nature")),
    ("emoji-activities-symbolic", i18n_noop("Activities")),
    ("applications-games-symbolic", i18n_noop("Games")),
    // Time.
    ("x-office-calendar-symbolic", i18n_noop("Calendar")),
    ("alarm-symbolic", i18n_noop("Alarm")),
    ("appointment-soon-symbolic", i18n_noop("Clock")),
    ("task-due-symbolic", i18n_noop("Due")),
    ("hylki-tasks-symbolic", i18n_noop("Tasks")),
    (
        "preferences-system-notifications-symbolic",
        i18n_noop("Bell"),
    ),
    // Work and things.
    ("x-office-document-symbolic", i18n_noop("Document")),
    ("x-office-spreadsheet-symbolic", i18n_noop("Spreadsheet")),
    ("x-office-presentation-symbolic", i18n_noop("Presentation")),
    ("document-edit-symbolic", i18n_noop("Pencil")),
    ("signature-symbolic", i18n_noop("Signature")),
    ("open-book-symbolic", i18n_noop("Book")),
    ("application-certificate-symbolic", i18n_noop("Certificate")),
    ("package-x-generic-symbolic", i18n_noop("Package")),
    ("printer-symbolic", i18n_noop("Printer")),
    ("code-symbolic", i18n_noop("Code")),
    ("utilities-terminal-symbolic", i18n_noop("Terminal")),
    (
        "applications-engineering-symbolic",
        i18n_noop("Engineering"),
    ),
    ("applications-science-symbolic", i18n_noop("Science")),
    ("puzzle-piece-symbolic", i18n_noop("Puzzle")),
    ("emoji-objects-symbolic", i18n_noop("Light bulb")),
    ("computer-symbolic", i18n_noop("Computer")),
    ("phone-symbolic", i18n_noop("Phone")),
    ("camera-photo-symbolic", i18n_noop("Camera")),
    ("image-x-generic-symbolic", i18n_noop("Picture")),
    ("audio-x-generic-symbolic", i18n_noop("Music note")),
    ("cloud-symbolic", i18n_noop("Cloud")),
    ("weather-clear-symbolic", i18n_noop("Sun")),
    ("weather-clear-night-symbolic", i18n_noop("Moon")),
    // Signs.
    ("security-high-symbolic", i18n_noop("Shield")),
    ("channel-secure-symbolic", i18n_noop("Lock")),
    ("dialog-password-symbolic", i18n_noop("Key")),
    ("verified-checkmark-symbolic", i18n_noop("Verified")),
    ("object-select-symbolic", i18n_noop("Check mark")),
    ("dialog-information-symbolic", i18n_noop("Information")),
    ("dialog-warning-symbolic", i18n_noop("Warning")),
    ("dialog-question-symbolic", i18n_noop("Question")),
    ("emoji-symbols-symbolic", i18n_noop("Symbols")),
];

/// Whether `name` is one of the symbols offered, and so one to draw.
pub(crate) fn known(name: &str) -> bool {
    SYMBOLS.iter().any(|(n, _)| *n == name)
}

/// How many symbols to a row of the grid.
const PER_ROW: u32 = 8;

/// Give `button` a grid of symbols, made each time it is opened and
/// dropped each time it closes. `on_pick` gets the icon name chosen.
pub(crate) fn lazy_button(button: &gtk::MenuButton, on_pick: impl Fn(&str) + 'static) {
    let on_pick = std::rc::Rc::new(on_pick);
    button.set_create_popup_func(move |btn| {
        if btn.popover().is_some() {
            return;
        }
        let popover = build(on_pick.clone());
        let weak = btn.downgrade();
        popover.connect_closed(move |_| {
            // After GTK has finished closing it, not inside its own signal.
            let weak = weak.clone();
            glib::idle_add_local_once(move || {
                if let Some(btn) = weak.upgrade() {
                    if btn.popover().is_some_and(|p| !p.is_visible()) {
                        btn.set_popover(gtk::Widget::NONE);
                    }
                }
            });
        });
        btn.set_popover(Some(&popover));
    });
}

fn build(on_pick: std::rc::Rc<impl Fn(&str) + 'static>) -> gtk::Popover {
    let popover = gtk::Popover::new();
    popover.add_css_class("symbol-chooser");
    let grid = gtk::FlowBox::new();
    grid.set_selection_mode(gtk::SelectionMode::None);
    grid.set_homogeneous(true);
    grid.set_min_children_per_line(PER_ROW);
    grid.set_max_children_per_line(PER_ROW);
    grid.set_column_spacing(2);
    grid.set_row_spacing(2);
    grid.set_margin_top(6);
    grid.set_margin_bottom(6);
    grid.set_margin_start(6);
    grid.set_margin_end(6);
    for (name, label) in SYMBOLS {
        let button = gtk::Button::from_icon_name(name);
        button.add_css_class("flat");
        let label = i18n(label);
        button.set_tooltip_text(Some(&label));
        button.update_property(&[gtk::accessible::Property::Label(&label)]);
        let (pop, on_pick, name) = (popover.downgrade(), on_pick.clone(), *name);
        button.connect_clicked(move |_| {
            on_pick(name);
            if let Some(pop) = pop.upgrade() {
                pop.popdown();
            }
        });
        grid.insert(&button, -1);
    }
    // The buttons take the focus, not the cells around them.
    let mut child = grid.first_child();
    while let Some(c) = child {
        c.set_focusable(false);
        child = c.next_sibling();
    }
    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scrolled.set_propagate_natural_width(true);
    scrolled.set_propagate_natural_height(true);
    scrolled.set_max_content_height(320);
    scrolled.set_child(Some(&grid));
    popover.set_child(Some(&scrolled));
    popover
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_are_symbolic_and_listed_once() {
        let mut seen = std::collections::HashSet::new();
        for (name, label) in SYMBOLS {
            assert!(name.ends_with("-symbolic"), "{name}");
            assert!(!label.is_empty(), "{name}");
            assert!(seen.insert(*name), "{name} twice");
        }
        assert!(known("folder-symbolic"));
        assert!(!known("folder-saved-search"));
    }
}
