//! The gallery's controls on a phone (#728): the footer's view toggle,
//! account, type and sort drop-downs and folders, as one sheet of choices
//! from a filter button beside the search, as the message list's sort and
//! filter sheet lays them out.
//!
//! The footer's own widgets stay the record of what is chosen: the sheet is
//! filled from them each time it opens, and a choice in it sets them.

use adw::prelude::*;
use gtk::glib;
use relm4::ComponentSender;

use crate::i18n::i18n;

use super::{AttachmentsGallery, GalleryInput};

#[derive(Clone)]
pub(super) struct FilterParts {
    pub(super) column: gtk::Box,
    pub(super) table: gtk::ToggleButton,
    pub(super) account: gtk::DropDown,
    pub(super) kind: gtk::DropDown,
    pub(super) sort: gtk::DropDown,
    pub(super) versions: gtk::ToggleButton,
    pub(super) folders: gtk::MenuButton,
    pub(super) sender: ComponentSender<AttachmentsGallery>,
}

/// Wire the filter button: its sheet is filled as it opens.
pub(super) fn wire(button: &gtk::MenuButton, parts: FilterParts) {
    crate::ui::context_menu::sheet_on_phone_with(button, move |sheet| {
        if sheet {
            fill(&parts);
        }
    });
}

fn fill(p: &FilterParts) {
    while let Some(c) = p.column.first_child() {
        p.column.remove(&c);
    }
    let mut first = true;
    let mut caption = |text: &str| {
        let label = gtk::Label::new(Some(text));
        label.set_xalign(0.0);
        label.add_css_class("dim-label");
        label.add_css_class("caption-heading");
        if !first {
            label.add_css_class("sort-filter-caption-next");
        }
        first = false;
        p.column.append(&label);
    };

    caption(&i18n("View"));
    let table = p.table.is_active();
    let s = p.sender.clone();
    radios(
        &p.column,
        &[i18n("Show as thumbnails"), i18n("Show as a list")],
        u32::from(table),
        move |i| s.input(GalleryInput::SetViewTable(i == 1)),
    );

    // One account leaves nothing to choose, as the footer hides it then.
    if p.account.is_visible() {
        caption(&i18n("Account"));
        choices(&p.column, &p.account);
    }
    caption(&i18n("Type"));
    choices(&p.column, &p.kind);
    caption(&i18n("Sort by"));
    choices(&p.column, &p.sort);

    let versions = gtk::CheckButton::with_label(&i18n("Group file versions"));
    versions.set_margin_top(12);
    versions.set_active(p.versions.is_active());
    let toggle = p.versions.clone();
    versions.connect_toggled(move |c| toggle.set_active(c.is_active()));
    p.column.append(&versions);

    let folders = gtk::Button::new();
    folders.add_css_class("flat");
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    line.append(&gtk::Image::from_icon_name("folder-symbolic"));
    let label = gtk::Label::new(Some(&i18n("Folders to pull from")));
    label.set_xalign(0.0);
    line.append(&label);
    folders.set_child(Some(&line));
    folders.set_margin_top(12);
    let menu = p.folders.clone();
    folders.connect_clicked(move |b| {
        crate::ui::context_menu::dismiss(b);
        let menu = menu.clone();
        // Once this sheet has gone: the folders open as a sheet of their own.
        glib::idle_add_local_once(move || menu.popup());
    });
    p.column.append(&folders);
}

/// A drop-down's choices as radio buttons that set it.
fn choices(column: &gtk::Box, dropdown: &gtk::DropDown) {
    let Some(model) = dropdown.model() else {
        return;
    };
    let labels: Vec<String> = (0..model.n_items())
        .filter_map(|i| model.item(i).and_downcast::<gtk::StringObject>())
        .map(|s| s.string().to_string())
        .collect();
    let d = dropdown.clone();
    radios(column, &labels, dropdown.selected(), move |i| d.set_selected(i));
}

fn radios(column: &gtk::Box, labels: &[String], selected: u32, pick: impl Fn(u32) + 'static) {
    let pick = std::rc::Rc::new(pick);
    let mut group: Option<gtk::CheckButton> = None;
    for (i, label) in labels.iter().enumerate() {
        let i = i as u32;
        let radio = gtk::CheckButton::with_label(label);
        if let Some(first) = &group {
            radio.set_group(Some(first));
        } else {
            group = Some(radio.clone());
        }
        radio.set_active(i == selected);
        let pick = pick.clone();
        radio.connect_toggled(move |r| {
            if r.is_active() {
                pick(i);
            }
        });
        column.append(&radio);
    }
}
