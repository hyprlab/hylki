//! The same menus on a phone (#728): a bottom sheet of rows sized for a
//! finger, as the GNOME HIG has a phone present a list of actions, in place
//! of a popover at the pointer. A submenu is a page of the sheet, with a
//! back button in its header; the keys an entry has are left out.

use adw::prelude::*;

use super::{swatch_widget, MenuEntry};

/// The window's class while the phone layout is on.
pub(crate) const PHONE_CLASS: &str = "phone";

/// Whether menus opened from `widget` go in a sheet.
pub(super) fn wanted(widget: &gtk::Widget) -> bool {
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
    dialog.add_css_class("menu-sheet");
    let nav = adw::NavigationView::new();
    // Each page as tall as its own rows: a short submenu makes a short sheet.
    nav.set_vhomogeneous(false);
    let page = build_page(&dialog, &nav, header, sections, true);
    nav.add(&page);
    dialog.set_child(Some(&nav));
    dialog.present(Some(parent));
    dialog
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
    content.set_margin_top(if first && title.is_none() { 18 } else { 6 });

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
/// opens a submenu or a tick when it is a switch that is on.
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
        tooltip,
        accel: _,
        activate,
        submenu,
    } = entry;
    let row = adw::ActionRow::new();
    row.set_use_markup(false);
    row.set_title(&label);
    row.set_title_lines(2);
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
    if checked {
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
