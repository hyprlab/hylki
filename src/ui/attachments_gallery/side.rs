//! The gallery's footer controls and search in the sidebar beside the
//! account rail: the same widgets, moved into boxes the sidebar shows
//! (handed over once, see [`AttachmentsGallery::sidebar_panel`]) and back
//! to the gallery when the rail goes. Moving them keeps every binding and
//! handler they have. The search is the top of the sidebar, always shown.

use adw::prelude::*;
use gtk::glib;

use crate::i18n::i18n;

use super::{AttachmentsGallery, AttachmentsGalleryWidgets};

/// The sidebar's boxes the controls move into.
pub(super) struct SideSlots {
    /// The search, at the top of the sidebar.
    search_row: gtk::Box,
    /// Everything but the status: each control under its caption.
    root: gtk::Box,
    /// How the window lays the files out: gone while Holo Mode does that.
    pub(super) view: gtk::Box,
    account: gtk::Box,
    kind: gtk::Box,
    sort: gtk::Box,
    versions: gtk::Box,
    folders: gtk::Box,
    /// The sidebar's foot: what the network is doing above the count, a
    /// line of its own so its changing number never widens the sidebar
    /// (#840).
    foot: gtk::Box,
    foot_status: gtk::Box,
    foot_count: gtk::Box,
    /// The account and status slots follow their widgets' visibility,
    /// bound once.
    bound: std::cell::Cell<bool>,
}

impl SideSlots {
    pub(super) fn new() -> SideSlots {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.add_css_class("gallery-sidebar");
        let slot = || gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let view = slot();
        let account = slot();
        let kind = slot();
        let sort = slot();
        let versions = slot();
        // As far from the drop-down as from the caption below it.
        versions.set_margin_top(17);
        let folders = slot();
        for (title, b) in [
            (i18n("View"), &view),
            (i18n("Account"), &account),
            (i18n("Type"), &kind),
            (i18n("Sort by"), &sort),
            (i18n("Folders"), &folders),
        ] {
            let caption = gtk::Label::new(Some(&title));
            caption.set_xalign(0.0);
            caption.add_css_class("dim-label");
            caption.add_css_class("caption-heading");
            caption.add_css_class("gallery-sidebar-caption");
            root.append(&caption);
            root.append(b);
            if std::ptr::eq(b, &sort) {
                root.append(&versions);
            }
            if std::ptr::eq(b, &account) || std::ptr::eq(b, &view) {
                // No choice with one account, as the footer has it.
                b.bind_property("visible", &caption, "visible")
                    .sync_create()
                    .build();
            }
        }
        let search_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        search_row.add_css_class("list-search-row");
        let foot = gtk::Box::new(gtk::Orientation::Vertical, 4);
        foot.add_css_class("gallery-sidebar-footer");
        let foot_status = slot();
        let foot_count = slot();
        foot_count.set_halign(gtk::Align::End);
        foot.append(&foot_status);
        foot.append(&foot_count);
        SideSlots {
            search_row,
            root,
            view,
            account,
            kind,
            sort,
            versions,
            folders,
            foot,
            foot_status,
            foot_count,
            bound: std::cell::Cell::new(false),
        }
    }

    /// Move the controls into the sidebar's boxes, or back where the
    /// gallery has them.
    pub(super) fn hold(&self, w: &AttachmentsGalleryWidgets, on: bool) {
        // A focused search taken out leaves the window to pick the next
        // focus, which can select a sidebar row: the gallery takes it.
        if w.search_entry.has_focus() || w.search_entry.focus_child().is_some() {
            w.toolbar.parent().map(|p| p.grab_focus());
        }
        for c in [
            w.search_entry.upcast_ref::<gtk::Widget>(),
            w.view_toggles.upcast_ref(),
            w.size_scale.upcast_ref(),
            w.account_dropdown.upcast_ref(),
            w.type_dropdown.upcast_ref(),
            w.sort_dropdown.upcast_ref(),
            w.versions_toggle.upcast_ref(),
            w.folders_button.upcast_ref(),
            w.status_box.upcast_ref(),
            w.count_label.upcast_ref(),
        ] {
            detach(c);
        }
        for d in [&w.account_dropdown, &w.type_dropdown, &w.sort_dropdown] {
            d.set_hexpand(on);
        }
        w.size_scale.set_hexpand(on);
        w.size_scale.set_width_request(if on { 60 } else { 140 });
        if on {
            self.search_row.append(&w.search_entry);
            self.view.append(&w.view_toggles);
            self.view.append(&w.size_scale);
            self.account.append(&w.account_dropdown);
            // The slots come and go with what they hold.
            if !self.bound.replace(true) {
                w.account_dropdown
                    .bind_property("visible", &self.account, "visible")
                    .sync_create()
                    .build();
                w.status_box
                    .bind_property("visible", &self.foot_status, "visible")
                    .sync_create()
                    .build();
            }
            self.kind.append(&w.type_dropdown);
            self.sort.append(&w.sort_dropdown);
            // The footer's button, a switch where there is room for one.
            if self.versions.first_child().is_none() {
                self.versions.append(&versions_switch(&w.versions_toggle));
            }
            w.folders_button
                .set_child(Some(&line("folder-symbolic", &i18n("Folders to pull from"))));
            w.folders_button.set_hexpand(true);
            self.folders.append(&w.folders_button);
            self.foot_status.append(&w.status_box);
            self.foot_count.append(&w.count_label);
        } else {
            w.toolbar.prepend(&w.search_entry);
            w.folders_button.set_icon_name("folder-symbolic");
            w.folders_button.set_hexpand(false);
            for c in [
                w.view_toggles.upcast_ref::<gtk::Widget>(),
                w.account_dropdown.upcast_ref(),
                w.folders_button.upcast_ref(),
                w.type_dropdown.upcast_ref(),
                w.sort_dropdown.upcast_ref(),
                w.versions_toggle.upcast_ref(),
            ] {
                w.wrap.append(c);
            }
            // First packed is furthest to the end, as the view has them.
            w.footer.pack_end(&w.count_label);
            w.footer.pack_end(&w.status_box);
            w.footer.pack_end(&w.size_scale);
        }
    }
}

impl AttachmentsGallery {
    /// The sidebar's boxes for the search, the controls, and its foot.
    pub(crate) fn sidebar_panel(&self) -> (gtk::Widget, gtk::Widget, gtk::Widget) {
        (
            self.side.search_row.clone().upcast(),
            self.side.root.clone().upcast(),
            self.side.foot.clone().upcast(),
        )
    }

    /// Ctrl+F: the cursor in the search.
    pub(super) fn open_search(&self, w: &AttachmentsGalleryWidgets) {
        w.search_entry.grab_focus();
    }
}

/// Wire the controls once: Escape empties the search, and the drop-downs
/// shorten long names on their buttons.
pub(super) fn wire(w: &AttachmentsGalleryWidgets) {
    w.search_entry.connect_stop_search(|e| {
        if !e.text().is_empty() {
            e.set_text("");
        }
    });
    // Long names shorten on the button rather than widen what holds it
    // (the sidebar, beside the account rail); the list shows them whole.
    for d in [&w.account_dropdown, &w.type_dropdown, &w.sort_dropdown] {
        d.set_factory(Some(&crate::ui::contacts_page::book_label_factory(true)));
        d.set_list_factory(Some(&crate::ui::contacts_page::book_label_factory(false)));
    }
    // HYLKI_SHOWCASE_GALLERY_FOLDERS=<s> opens the folders popover then,
    // and saves it beside the window's shot (it is a surface of its own).
    if let Some(secs) = std::env::var("HYLKI_SHOWCASE_GALLERY_FOLDERS")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
    {
        let b = w.folders_button.clone();
        glib::timeout_add_local_once(std::time::Duration::from_secs(secs), move || {
            b.popup();
            let Some(pop) = b.popover() else { return };
            let Ok(shot) = std::env::var("HYLKI_SHOWCASE") else {
                return;
            };
            glib::timeout_add_local_once(std::time::Duration::from_millis(1200), move || {
                let path = shot.replace(".png", "-popover.png");
                crate::ui::showcase::showcase_capture(pop.upcast_ref(), &path);
            });
        });
    }
}

/// "Group file versions" and its switch, as one with the footer's button.
pub(super) fn versions_switch(button: &gtk::ToggleButton) -> gtk::Box {
    let text = i18n("Group file versions");
    let label = gtk::Label::new(Some(&text));
    label.set_xalign(0.0);
    label.set_hexpand(true);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let switch = gtk::Switch::new();
    switch.set_valign(gtk::Align::Center);
    switch.update_property(&[gtk::accessible::Property::Label(&text)]);
    button
        .bind_property("active", &switch, "active")
        .bidirectional()
        .sync_create()
        .build();
    // The words work the switch too.
    let click = gtk::GestureClick::new();
    let s = switch.downgrade();
    click.connect_released(move |_, _, _, _| {
        if let Some(s) = s.upgrade() {
            s.set_active(!s.is_active());
        }
    });
    label.add_controller(click);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    row.set_hexpand(true);
    row.add_css_class("gallery-versions-switch");
    row.append(&label);
    row.append(&switch);
    row
}

/// An icon and its text, for a button with the sidebar's width to fill.
fn line(icon: &str, text: &str) -> gtk::Box {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    line.append(&gtk::Image::from_icon_name(icon));
    let label = gtk::Label::new(Some(text));
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    line.append(&label);
    line
}

/// Take a widget out of whatever box holds it.
fn detach(w: &gtk::Widget) {
    let Some(parent) = w.parent() else {
        return;
    };
    if let Some(b) = parent.downcast_ref::<gtk::Box>() {
        b.remove(w);
    } else if let Some(b) = parent.downcast_ref::<adw::WrapBox>() {
        b.remove(w);
    } else {
        w.unparent();
    }
}
