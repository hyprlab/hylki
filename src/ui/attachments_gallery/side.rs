//! The gallery's footer controls and search in the sidebar beside the
//! account rail: the same widgets, moved into boxes the sidebar shows
//! (handed over once, see [`AttachmentsGallery::sidebar_panel`]) and back
//! to the gallery when the rail goes. Moving them keeps every binding and
//! handler they have. The search slides down under the sidebar's heading
//! from the header's search button, as the message list's does.

use adw::prelude::*;
use gtk::glib;

use crate::i18n::i18n;

use super::{AttachmentsGallery, AttachmentsGalleryWidgets};

/// The sidebar's boxes the controls move into.
pub(super) struct SideSlots {
    /// The search, under the sidebar's heading: revealed by the header's
    /// search button.
    search: gtk::Revealer,
    search_row: gtk::Box,
    /// Everything but the status: each control under its caption.
    root: gtk::Box,
    view: gtk::Box,
    account: gtk::Box,
    kind: gtk::Box,
    sort: gtk::Box,
    folders: gtk::Box,
    /// The sidebar's foot: what the network is doing, and the count.
    foot: gtk::Box,
    foot_status: gtk::Box,
    foot_count: gtk::Box,
    /// The account slot follows the drop-down's visibility, bound once.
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
            if std::ptr::eq(b, &account) {
                // No choice with one account, as the footer has it.
                b.bind_property("visible", &caption, "visible")
                    .sync_create()
                    .build();
            }
        }
        let search_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        search_row.add_css_class("list-search-row");
        let search = gtk::Revealer::new();
        search.set_transition_type(gtk::RevealerTransitionType::SlideDown);
        search.set_child(Some(&search_row));
        let foot = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        foot.add_css_class("gallery-sidebar-footer");
        let foot_status = slot();
        foot_status.set_hexpand(true);
        let foot_count = slot();
        foot.append(&foot_status);
        foot.append(&foot_count);
        SideSlots {
            search,
            search_row,
            root,
            view,
            account,
            kind,
            sort,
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
            // The slot comes and goes with the drop-down.
            if !self.bound.replace(true) {
                w.account_dropdown
                    .bind_property("visible", &self.account, "visible")
                    .sync_create()
                    .build();
            }
            self.kind.append(&w.type_dropdown);
            self.sort.append(&w.sort_dropdown);
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            line.append(&gtk::Image::from_icon_name("folder-symbolic"));
            let label = gtk::Label::new(Some(&i18n("Folders to pull from")));
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            line.append(&label);
            w.folders_button.set_child(Some(&line));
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

/// The header's search button: hidden until the controls go to the
/// sidebar, where the search bar hides behind it.
pub(super) fn search_toggle(
    sender: &relm4::ComponentSender<AttachmentsGallery>,
) -> gtk::ToggleButton {
    let toggle = gtk::ToggleButton::new();
    toggle.set_icon_name("system-search-symbolic");
    toggle.set_tooltip_text(Some(&i18n("Search Attachments")));
    toggle.set_visible(false);
    let s = sender.input_sender().clone();
    toggle.connect_toggled(move |t| {
        let _ = s.send(super::GalleryInput::SetSearchOpen(t.is_active()));
    });
    toggle
}

impl AttachmentsGallery {
    /// The header's search button, for the app to place.
    pub(crate) fn search_button(&self) -> gtk::ToggleButton {
        self.search_toggle.clone()
    }

    /// The sidebar's boxes for the search, the controls, and its foot.
    pub(crate) fn sidebar_panel(&self) -> (gtk::Widget, gtk::Widget, gtk::Widget) {
        (
            self.side.search.clone().upcast(),
            self.side.root.clone().upcast(),
            self.side.foot.clone().upcast(),
        )
    }

    /// Ctrl+F: the search, opened first when the sidebar holds it (its
    /// button focuses it once shown).
    pub(super) fn open_search(&self, w: &AttachmentsGalleryWidgets) {
        if self.in_sidebar && !self.search_toggle.is_active() {
            self.search_toggle.set_active(true);
        } else {
            w.search_entry.grab_focus();
        }
    }

    /// Show or hide the search under the sidebar's heading.
    pub(super) fn reveal_side_search(&self, on: bool) {
        self.side.search.set_reveal_child(on);
    }
}

/// Wire the controls once: Escape closes the search the header's button
/// opened, and the drop-downs shorten long names on their buttons.
pub(super) fn wire(w: &AttachmentsGalleryWidgets, search_toggle: &gtk::ToggleButton) {
    // Escape in the search closes it, where the header's button opened it.
    let toggle = search_toggle.clone();
    w.search_entry.connect_stop_search(move |_| {
        if toggle.is_visible() {
            toggle.set_active(false);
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
