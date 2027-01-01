//! The same menus on a phone (#728): a bottom sheet of rows sized for a
//! finger, as the GNOME HIG has a phone present a list of actions, in place
//! of a popover at the pointer. A submenu is a page of the sheet, with a
//! back button in its header; the keys an entry has are left out.

use adw::prelude::*;

use super::{swatch_widget, MenuEntry};

/// The window's class while the phone layout is on.
pub(crate) const PHONE_CLASS: &str = "phone";

/// Whether menus opened from `widget` go in a sheet.
pub(crate) fn wanted(widget: &impl IsA<gtk::Widget>) -> bool {
    widget.root().is_some_and(|r| r.has_css_class(PHONE_CLASS))
}

/// Present `sections` as a sheet over `parent`'s window, headed by `header`
/// (a bulk menu's "5 selected") when there is one.
pub(super) fn show(
    parent: &gtk::Widget,
    header: Option<&str>,
    sections: Vec<Vec<MenuEntry>>,
) -> adw::Dialog {
    let dialog = adw::Dialog::new();
    let nav = adw::NavigationView::new();
    // Each page as tall as its own rows: a short submenu makes a short sheet.
    nav.set_vhomogeneous(false);
    let page = build_page(&dialog, &nav, header, sections, true);
    nav.add(&page);
    present(&dialog, parent, &nav);
    // HYLKI_SHOWCASE_MENU=<submenu label> opens that submenu's page.
    if let Ok(which) = std::env::var("HYLKI_SHOWCASE_MENU") {
        let page = page.clone();
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(400), move || {
            let mut next = page.first_child();
            while let Some(w) = next {
                if let Some(row) = w.downcast_ref::<adw::ActionRow>() {
                    if row.title() == which {
                        ActionRowExt::activate(row);
                        return;
                    }
                }
                next = w.first_child().or_else(|| {
                    let mut up = Some(w.clone());
                    while let Some(u) = up {
                        if let Some(n) = u.next_sibling() {
                            return Some(n);
                        }
                        up = u.parent().filter(|p| p != page.upcast_ref::<gtk::Widget>());
                    }
                    None
                });
            }
        });
    }
    dialog
}

/// Present `child` in `dialog` as a sheet over `parent`'s window: a menu,
/// or a popover's content (the list's sort and filter) on a phone.
pub(crate) fn present(
    dialog: &adw::Dialog,
    parent: &impl IsA<gtk::Widget>,
    child: &impl IsA<gtk::Widget>,
) {
    dialog.add_css_class("menu-sheet");
    // A sheet whatever the window's width: the phone layout can hold a
    // window wider than a phone (a page with a floor of its own), where a
    // dialog would float in the middle with no way to close it but Esc.
    dialog.set_presentation_mode(adw::DialogPresentationMode::BottomSheet);
    // A dialog's sheet has no handle, and without one it follows a finger
    // but not a mouse: the sheet it sits in is given one each time the
    // dialog becomes a sheet again.
    child.connect_map(|child| {
        if let Some(sheet) = child
            .ancestor(adw::BottomSheet::static_type())
            .and_downcast::<adw::BottomSheet>()
        {
            sheet.set_show_drag_handle(true);
        }
    });
    dialog.set_child(Some(child));
    if let Some(height) = sheet_height(parent.upcast_ref(), child.upcast_ref()) {
        dialog.set_content_height(height);
        // The handle takes its room out of the content's height, which cut
        // off a menu's last row: once the sheet is up, it grows by what
        // the content came up short, within the same tenth of the window.
        let weak = dialog.downgrade();
        let cap = parent.root().map_or(height, |w| w.height() * 9 / 10);
        child.connect_map(move |child| {
            let (weak, child) = (weak.clone(), child.clone());
            gtk::glib::idle_add_local_once(move || {
                let Some(dialog) = weak.upgrade() else {
                    return;
                };
                let have = child.height();
                let (_, need, _, _) = child.measure(gtk::Orientation::Vertical, child.width());
                let grown = (dialog.content_height() + need - have).min(cap);
                if have > 0 && need > have && grown > dialog.content_height() {
                    dialog.set_content_height(grown);
                }
            });
        });
    }
    dialog.present(Some(parent));
}

/// The sheet's height: its content's, but never so tall that there is no
/// strip of the window left above it to tap to close it. A tenth of the
/// window stays clear; libadwaita alone leaves 30 pixels on a phone.
fn sheet_height(parent: &gtk::Widget, child: &gtk::Widget) -> Option<i32> {
    let window = parent.root()?;
    let (width, height) = (window.width(), window.height());
    if width <= 0 || height <= 0 {
        return None;
    }
    let (_, natural, _, _) = child.measure(gtk::Orientation::Vertical, width);
    Some(natural.min(height * 9 / 10))
}

/// One page: a header (a submenu's, with the way back, or the caption), and
/// each section as a list of its own.
fn build_page(
    dialog: &adw::Dialog,
    nav: &adw::NavigationView,
    title: Option<&str>,
    sections: Vec<Vec<MenuEntry>>,
    first: bool,
) -> adw::NavigationPage {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_start(12);
    content.set_margin_end(12);
    content.set_margin_bottom(12);
    // The sheet's drag handle sits above the first page and leaves its own gap.
    content.set_margin_top(6);

    let has_icons = sections
        .iter()
        .flatten()
        .any(|e| e.icon.is_some() || e.swatch.is_some());
    for entries in sections.into_iter().filter(|s| !s.is_empty()) {
        let list = gtk::ListBox::new();
        list.add_css_class("boxed-list");
        list.set_selection_mode(gtk::SelectionMode::None);
        for entry in entries {
            list.append(&build_row(dialog, nav, entry, has_icons));
        }
        content.append(&list);
    }

    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .child(&content)
        .build();
    let view = adw::ToolbarView::new();
    // The first page needs no header of its own: the sheet's handle, a tap
    // outside it or Esc closes it.
    if !first || title.is_some() {
        let bar = adw::HeaderBar::new();
        // Below the sheet's drag handle, which would sit on the title.
        bar.add_css_class("menu-sheet-header");
        // No ✕ here when the first page has none: one way to close, the
        // same on every page.
        bar.set_show_end_title_buttons(false);
        bar.set_show_start_title_buttons(false);
        bar.set_title_widget(Some(&adw::WindowTitle::new(title.unwrap_or(""), "")));
        view.add_top_bar(&bar);
    }
    view.set_content(Some(&scroller));
    adw::NavigationPage::new(&view, title.unwrap_or(""))
}

/// An entry's row: its icon or swatch, its label, and a chevron when it
/// opens a submenu, or a switch or a tick when it is one that is on.
fn build_row(
    dialog: &adw::Dialog,
    nav: &adw::NavigationView,
    entry: MenuEntry,
    has_icons: bool,
) -> adw::ActionRow {
    let MenuEntry {
        label,
        icon,
        swatch,
        enabled,
        selected,
        checked,
        switch,
        tooltip,
        subtitle,
        accel: _,
        activate,
        submenu,
    } = entry;
    let row = adw::ActionRow::new();
    row.set_use_markup(false);
    row.set_title(&label);
    row.set_title_lines(2);
    // The title is plain text (an address has angle brackets), so the
    // subtitle goes without its markup too.
    if let Some(text) = subtitle
        .as_deref()
        .and_then(|m| gtk::pango::parse_markup(m, '\0').ok())
        .map(|(_, text, _)| text)
    {
        row.set_subtitle(&text);
    }
    row.set_activatable(enabled);
    row.set_sensitive(enabled);
    if let Some(tip) = &tooltip {
        row.set_tooltip_text(Some(tip));
    }
    if selected {
        row.add_css_class("context-menu-selected");
    }
    if let Some((color, on)) = swatch {
        row.add_prefix(&swatch_widget(&color, on));
    } else if has_icons {
        let img = match &icon {
            Some(name) => gtk::Image::from_icon_name(name),
            None => gtk::Image::new(),
        };
        img.set_pixel_size(16);
        row.add_prefix(&img);
    }
    // Flipped by the row, so the whole of it can be tapped.
    let switch = switch.then(|| {
        let sw = gtk::Switch::new();
        sw.set_active(checked);
        sw.set_valign(gtk::Align::Center);
        sw.set_can_target(false);
        sw.set_focusable(false);
        sw.update_property(&[gtk::accessible::Property::Label(&label)]);
        row.add_suffix(&sw);
        sw
    });
    if checked && switch.is_none() {
        let tick = gtk::Image::from_icon_name("object-select-symbolic");
        tick.add_css_class("accent");
        row.add_suffix(&tick);
    }
    match submenu {
        Some(sections) => {
            row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
            let page = build_page(dialog, nav, Some(&label), sections, false);
            let nav = nav.clone();
            row.connect_activated(move |_| nav.push(&page));
        }
        None => {
            let dialog = dialog.downgrade();
            row.connect_activated(move |_| {
                if let Some(sw) = &switch {
                    sw.set_active(!checked);
                }
                // Closed first: an entry that opens a dialog of its own
                // (Move To's picker) opens it over the window, not the sheet.
                if let Some(d) = dialog.upgrade() {
                    d.close();
                }
                activate();
            });
        }
    }
    row
}
