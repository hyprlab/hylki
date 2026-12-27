//! The lightbox's own controls: its keys, and the bar that moves between
//! the versions of a file (#841).

use std::cell::RefCell;

use adw::prelude::*;
use gtk::{gdk, glib};
use relm4::ComponentSender;

use crate::i18n::{i18n, i18n_f};
use crate::models::GalleryItem;
use crate::ui::lightbox::{close_on_ground, on_document};
use crate::ui::pdf_pages::PdfPages;

use super::labels::version_name;
use super::{AttachmentsGallery, GalleryInput};

/// Double-click opens the previewed file in its application; Left and
/// Right go through the files, and Escape closes the lightbox.
pub(super) fn wire(
    picture: &gtk::Picture,
    pages: &PdfPages,
    ground: &gtk::Box,
    root: &impl IsA<gtk::Widget>,
    sender: &ComponentSender<AttachmentsGallery>,
) {
    let dbl = gtk::GestureClick::new();
    dbl.set_button(gdk::BUTTON_PRIMARY);
    let s = sender.clone();
    dbl.connect_pressed(move |_, n, _, _| {
        if n == 2 {
            s.input(GalleryInput::OpenCurrent);
        }
    });
    picture.add_controller(dbl);

    // A click beside the document closes, as in the reader's (#874).
    let click = gtk::GestureClick::new();
    click.set_button(gdk::BUTTON_PRIMARY);
    let s = sender.clone();
    let p = picture.clone();
    click.connect_released(move |_, n, x, y| {
        if n == 1 && !on_document(&p, x, y) {
            s.input(GalleryInput::ClosePreview);
        }
    });
    picture.add_controller(click);
    let s = sender.clone();
    let p = pages.clone();
    pages.connect_click(move |n, x, y| {
        if n == 2 {
            s.input(GalleryInput::OpenCurrent);
        } else if n == 1 && !p.on_page(x, y) {
            s.input(GalleryInput::ClosePreview);
        }
    });
    let s = sender.clone();
    close_on_ground(
        ground,
        &[picture.upcast_ref(), pages.widget().upcast_ref()],
        move || s.input(GalleryInput::ClosePreview),
    );

    // Before the grid under the preview, which keeps the focus and would move
    // its own highlight with these keys.
    let key = gtk::EventControllerKey::new();
    key.set_propagation_phase(gtk::PropagationPhase::Capture);
    let s = sender.clone();
    let p = pages.clone();
    let shown = ground.clone();
    key.connect_key_pressed(move |_, keyval, _, mods| {
        // The list of versions is over the preview and has keys of its own.
        let in_list = shown
            .root()
            .and_then(|r| r.focus())
            .is_some_and(|w| w.ancestor(gtk::Popover::static_type()).is_some());
        if !shown.is_visible() || in_list {
            return glib::Propagation::Proceed;
        }
        if p.widget().is_mapped() && p.scroll_key(keyval, mods) {
            return glib::Propagation::Stop;
        }
        match keyval {
            gdk::Key::Left => s.input(GalleryInput::Prev),
            gdk::Key::Right => s.input(GalleryInput::Next),
            gdk::Key::Escape => s.input(GalleryInput::ClosePreview),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    root.add_controller(key);
}

/// "Version 2 of 3" with a list of them all, between an older and a newer
/// button.
pub(super) struct VersionBar {
    root: gtk::Box,
    older: gtk::Button,
    newer: gtk::Button,
    menu: gtk::MenuButton,
    list: gtk::ListBox,
    /// The list as drawn, its current row and the text of each, so it is
    /// filled again only when they change.
    drawn: RefCell<(usize, Vec<String>)>,
}

impl VersionBar {
    pub(super) fn new(sender: &ComponentSender<AttachmentsGallery>) -> VersionBar {
        let step = |icon: &str, tip: String, delta: i32| {
            let b = gtk::Button::from_icon_name(icon);
            b.set_tooltip_text(Some(&tip));
            b.add_css_class("flat");
            b.add_css_class("circular");
            let s = sender.clone();
            b.connect_clicked(move |_| s.input(GalleryInput::StepVersion(delta)));
            b
        };
        let older = step("go-previous-symbolic", i18n("Older version"), -1);
        let newer = step("go-next-symbolic", i18n("Newer version"), 1);

        let list = gtk::ListBox::new();
        list.add_css_class("navigation-sidebar");
        list.set_selection_mode(gtk::SelectionMode::None);
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .propagate_natural_width(true)
            .max_content_height(360)
            .child(&list)
            .build();
        let popover = gtk::Popover::builder().child(&scroller).build();
        popover.add_css_class("menu");
        let s = sender.clone();
        let p = popover.downgrade();
        list.connect_row_activated(move |_, row| {
            s.input(GalleryInput::PickVersion(row.index() as usize));
            if let Some(p) = p.upgrade() {
                p.popdown();
            }
        });
        let menu = gtk::MenuButton::builder()
            .popover(&popover)
            .always_show_arrow(true)
            .build();
        menu.add_css_class("flat");

        let root = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        root.set_visible(false);
        root.append(&older);
        root.append(&menu);
        root.append(&newer);
        VersionBar {
            root,
            older,
            newer,
            menu,
            list,
            drawn: RefCell::default(),
        }
    }

    pub(super) fn widget(&self) -> &gtk::Box {
        &self.root
    }

    /// Show the place of the current version among `versions`, or nothing
    /// for a file with only one.
    pub(super) fn show(&self, versions: Option<(&[GalleryItem], usize)>) {
        let several = versions.filter(|(list, _)| list.len() > 1);
        self.root.set_visible(several.is_some());
        let Some((versions, at)) = several else {
            return;
        };
        self.older.set_sensitive(at > 0);
        self.newer.set_sensitive(at + 1 < versions.len());
        self.menu.set_label(&i18n_f(
            "Version {n} of {total}",
            &[
                ("n", &(at + 1).to_string()),
                ("total", &versions.len().to_string()),
            ],
        ));
        let drawn = (at, versions.iter().map(detail).collect::<Vec<_>>());
        if *self.drawn.borrow() != drawn {
            self.list.remove_all();
            for (n, detail) in drawn.1.iter().enumerate() {
                self.list.append(&version_row(n, detail, n == at));
            }
            self.drawn.replace(drawn);
        }
    }
}

/// Who sent a version, when, and its size.
fn detail(item: &GalleryItem) -> String {
    [
        item.from_name.trim().to_string(),
        item.date_label(),
        item.human_size(),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" · ")
}

/// A line of the list of versions, with a check mark on the one shown.
fn version_row(n: usize, detail: &str, current: bool) -> gtk::Box {
    let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    text.set_hexpand(true);
    let title = gtk::Label::new(Some(&version_name(n)));
    title.set_xalign(0.0);
    text.append(&title);
    let detail = gtk::Label::new(Some(detail));
    detail.set_xalign(0.0);
    detail.set_ellipsize(gtk::pango::EllipsizeMode::End);
    detail.set_max_width_chars(40);
    detail.add_css_class("caption");
    detail.add_css_class("gallery-version-detail");
    text.append(&detail);

    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.set_margin_top(6);
    row.set_margin_bottom(6);
    row.append(&text);
    let check = gtk::Image::from_icon_name("object-select-symbolic");
    // Out of sight it still takes its room, so the lines keep one width.
    check.set_opacity(if current { 1.0 } else { 0.0 });
    row.append(&check);
    row
}
