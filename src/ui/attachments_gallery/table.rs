//! One row of the gallery's table view.

use adw::prelude::*;
use relm4::ComponentSender;

use crate::i18n::i18n;
use crate::models::{ext_of, GalleryItem};

use super::cell::{add_item_gestures, add_quick_actions, deleting_over};
use super::labels::{date_text, version_name, versions_text};
use super::{
    icon_color_class, icon_for, thumbnail_texture, AttachmentsGallery, GalleryInput, Thumbnail,
    TABLE_ACTIONS_WIDTH,
};

/// One table row: mini thumbnail/type icon, name, sender, type, date, size —
/// the same widths as the header buttons, so the columns line up. A file
/// with several versions has a button that folds them out beneath it:
/// `versions`, when they are.
pub(super) fn build_row(
    index: usize,
    item: &GalleryItem,
    deleting: bool,
    phone: bool,
    versions: Option<&[GalleryItem]>,
    sender: &ComponentSender<AttachmentsGallery>,
) -> gtk::ListBoxRow {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    line.add_css_class("gallery-table-row");

    // Cache-only mini thumbnail: a decode already paid for is shown, but a
    // 24px row never spawns a render of its own.
    let lead: gtk::Widget = match item.data.as_ref().map(|d| thumbnail_texture(&item.name, d)) {
        Some(Thumbnail::Ready(tex)) => {
            let pic = gtk::Picture::for_paintable(&tex);
            pic.set_content_fit(gtk::ContentFit::Cover);
            pic.set_size_request(28, 28);
            pic.add_css_class("gallery-table-thumb");
            pic.upcast()
        }
        _ => {
            let img = gtk::Image::from_icon_name(icon_for(&item.name));
            img.set_pixel_size(20);
            img.set_size_request(28, 28);
            img.add_css_class("gallery-file-icon");
            img.add_css_class(icon_color_class(&item.name));
            img.upcast()
        }
    };
    line.append(&lead);

    let name = gtk::Label::new(Some(&item.name));
    name.set_xalign(0.0);
    name.set_hexpand(true);
    name.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    name.set_tooltip_text(Some(&format!("{} — {}", item.subject, item.human_size())));
    if item.versions > 1 {
        let cell = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        cell.set_hexpand(true);
        name.set_hexpand(false);
        cell.append(&name);
        cell.append(&fold_button(index, item.versions, versions.is_some(), phone, sender));
        line.append(&cell);
    } else {
        line.append(&name);
    }

    append_columns(&line, item, phone);

    // The same quick actions the grid cells carry, as a trailing column.
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    actions.set_width_request(TABLE_ACTIONS_WIDTH);
    actions.set_halign(gtk::Align::End);
    add_quick_actions(&actions, item, index, sender, |icon, tip| {
        let b = gtk::Button::from_icon_name(icon);
        b.add_css_class("flat");
        b.set_valign(gtk::Align::Center);
        b.set_tooltip_text(Some(tip));
        b
    });
    if deleting {
        line.append(&deleting_over(&actions));
    } else {
        line.append(&actions);
    }

    let row = gtk::ListBoxRow::new();
    if deleting {
        row.set_child(Some(&line));
        // The ground on the row itself, where the hover and selection
        // highlights are drawn, so it has their shape.
        row.add_css_class("attachment-deleting");
        row.set_can_target(false);
        return row;
    }

    // The same gestures the grid cells carry: right-click for the context
    // menu, double-click to open externally (single click previews).
    let Some(versions) = versions else {
        row.set_child(Some(&line));
        add_item_gestures(&row, index, sender);
        return row;
    };
    // They are the newest version's, so not for the lines of the others.
    add_item_gestures(&line, index, sender);
    let whole = gtk::Box::new(gtk::Orientation::Vertical, 0);
    whole.append(&line);
    for (n, version) in versions.iter().enumerate() {
        whole.append(&version_line(index, n, version, phone, sender));
    }
    row.set_child(Some(&whole));
    row
}

/// "3 versions", folding them out beneath the row or away again; "3" alone
/// on a phone, where the name needs the room.
fn fold_button(
    index: usize,
    versions: u32,
    open: bool,
    phone: bool,
    sender: &ComponentSender<AttachmentsGallery>,
) -> gtk::Button {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    let text = versions_text(versions);
    line.append(&gtk::Label::new(Some(&if phone {
        versions.to_string()
    } else {
        text.clone()
    })));
    line.append(&gtk::Image::from_icon_name(if open {
        "pan-up-symbolic"
    } else {
        "pan-down-symbolic"
    }));
    let b = gtk::Button::new();
    b.set_child(Some(&line));
    b.set_valign(gtk::Align::Center);
    b.add_css_class("flat");
    b.add_css_class("caption");
    b.add_css_class("gallery-versions-fold");
    if phone {
        b.set_tooltip_text(Some(&text));
        b.update_property(&[gtk::accessible::Property::Label(&text)]);
    }
    b.update_state(&[gtk::accessible::State::Expanded(Some(open))]);
    let s = sender.clone();
    b.connect_clicked(move |_| s.input(GalleryInput::ToggleVersions(index)));
    b
}

/// One version beneath its file's row, in the same columns; a click opens
/// the preview on it.
fn version_line(
    index: usize,
    n: usize,
    item: &GalleryItem,
    phone: bool,
    sender: &ComponentSender<AttachmentsGallery>,
) -> gtk::Button {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let number = gtk::Label::new(Some(&(n + 1).to_string()));
    number.set_width_request(28);
    number.add_css_class("dim-label");
    number.add_css_class("numeric");
    line.append(&number);
    let name = gtk::Label::new(Some(&item.name));
    name.set_xalign(0.0);
    name.set_hexpand(true);
    name.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    line.append(&name);
    append_columns(&line, item, phone);
    line.append(&gtk::Box::builder().width_request(TABLE_ACTIONS_WIDTH).build());

    let b = gtk::Button::new();
    b.set_child(Some(&line));
    b.set_tooltip_text(Some(&version_name(n)));
    b.add_css_class("flat");
    b.add_css_class("gallery-version-line");
    let s = sender.clone();
    b.connect_clicked(move |_| s.input(GalleryInput::ShowVersion { index, version: n }));
    b
}

/// The columns after the name: sender, type, date and size.
fn append_columns(line: &gtk::Box, item: &GalleryItem, phone: bool) {
    let sender_label = gtk::Label::new(Some(&item.from_name));
    sender_label.set_xalign(0.0);
    sender_label.set_width_request(170);
    sender_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    sender_label.set_max_width_chars(1);
    line.append(&sender_label);
    // A phone keeps the name and the size (#728), as the header does.
    sender_label.set_visible(!phone);

    // Every fixed-width cell is clipped to its column (the width request is
    // the floor, the one-char max the ceiling): a value wider than its
    // column would otherwise widen the cell, and with the row's width
    // fixed, the expanding Name cell would give up the difference — sliding
    // Sender left of its header on that row alone.
    let fixed = |text: &str, width: i32, xalign: f32| {
        let l = gtk::Label::new(Some(text));
        l.set_xalign(xalign);
        l.set_width_request(width);
        l.set_ellipsize(gtk::pango::EllipsizeMode::End);
        l.set_max_width_chars(1);
        l.add_css_class("dim-label");
        l
    };
    // No extension: say so, rather than showing the name again.
    let ext = ext_of(&item.name);
    let kind_text = if ext.is_empty() {
        i18n("File")
    } else {
        ext.to_ascii_uppercase()
    };
    let kind = fixed(&kind_text, 90, 0.0);
    kind.set_visible(!phone);
    line.append(&kind);

    let date = fixed(&date_text(item.timestamp), 110, 0.0);
    date.set_visible(!phone);
    line.append(&date);

    let size = fixed(&item.human_size(), 90, 1.0);
    size.add_css_class("numeric");
    line.append(&size);
}
