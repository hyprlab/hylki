//! A whole PDF to read in a preview: its pages one under another in a
//! scroller, with the page on screen counted in a label (#880).
//!
//! Both previews use it, the reader's (`lightbox.rs`) and the Attachments
//! view's. Each places the scroller and the label among its own bars, and
//! says what a click on a page does.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gtk::prelude::*;
use gtk::{gdk, glib};

use crate::i18n::i18n_f;

mod area;
mod layout;
use area::PageArea;

/// How much larger the pages are drawn once a click has zoomed them.
const ZOOM: f64 = 2.0;

#[derive(Clone)]
pub(crate) struct PdfPages {
    scroller: gtk::ScrolledWindow,
    area: PageArea,
    label: gtk::Label,
    /// How far the pointer moved since the button went down, so the end of
    /// a drag is not taken for a click.
    moved: Rc<Cell<f64>>,
}

impl PdfPages {
    pub(crate) fn new() -> PdfPages {
        let area = PageArea::new();
        let scroller = gtk::ScrolledWindow::builder()
            .child(&area)
            .hexpand(true)
            .vexpand(true)
            .build();
        let label = gtk::Label::new(None);
        label.add_css_class("dim-label");
        label.add_css_class("numeric");
        label.set_visible(false);
        let shown = label.clone();
        area.connect_page(move |page, pages| {
            shown.set_visible(pages > 1);
            shown.set_label(&i18n_f(
                "Page {page} of {pages}",
                &[("page", &page.to_string()), ("pages", &pages.to_string())],
            ));
        });
        let moved = pan_on_drag(&scroller);
        PdfPages {
            scroller,
            area,
            label,
            moved,
        }
    }

    pub(crate) fn widget(&self) -> &gtk::ScrolledWindow {
        &self.scroller
    }

    /// "Page 2 of 5", hidden for a file with one page.
    pub(crate) fn label(&self) -> &gtk::Label {
        &self.label
    }

    /// Read the PDF in `data` off the main thread and say whether it could
    /// be opened, with the number this call returned: an answer that comes
    /// after another file was opened is dropped, and one already on its way
    /// is told apart by [`Self::is_current`]. The file already shown keeps
    /// its place.
    pub(crate) fn open(&self, data: Arc<[u8]>, on_done: impl FnOnce(u32, bool) + 'static) {
        self.area.open(data, on_done);
    }

    /// Whether the answer numbered `serial` is about the file opened last.
    pub(crate) fn is_current(&self, serial: u32) -> bool {
        self.area.serial() == serial
    }

    /// Let go of the file and its pages.
    pub(crate) fn clear(&self) {
        self.area.clear();
    }

    /// Whether `(x, y)`, as [`Self::connect_click`] gives it, is on a page.
    pub(crate) fn on_page(&self, x: f64, y: f64) -> bool {
        self.area.on_page(x, y)
    }

    /// Zoom in or back out, with what was at `around` moved to the middle,
    /// or the top of the view kept where it is.
    pub(crate) fn zoom(&self, zoomed: bool, around: Option<(f64, f64)>) {
        self.area.set_zoom(if zoomed { ZOOM } else { 1.0 }, around);
    }

    /// Clicks on the pages or beside them, with how many came in a row.
    pub(crate) fn connect_click(&self, clicked: impl Fn(i32, f64, f64) + 'static) {
        let click = gtk::GestureClick::new();
        click.set_button(gdk::BUTTON_PRIMARY);
        let moved = self.moved.clone();
        click.connect_released(move |_, n, x, y| {
            if moved.get() < CLICK_SLACK {
                clicked(n, x, y);
            }
        });
        self.area.add_controller(click);
    }

    /// The keys that move through a document. True when `key` was one.
    pub(crate) fn scroll_key(&self, key: gdk::Key, mods: gdk::ModifierType) -> bool {
        if mods.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK) {
            return false;
        }
        let Some(to) = scroll_for(key) else {
            return false;
        };
        self.scroller.emit_scroll_child(to, false);
        true
    }
}

fn scroll_for(key: gdk::Key) -> Option<gtk::ScrollType> {
    Some(match key {
        gdk::Key::Up | gdk::Key::KP_Up => gtk::ScrollType::StepUp,
        gdk::Key::Down | gdk::Key::KP_Down => gtk::ScrollType::StepDown,
        gdk::Key::Page_Up | gdk::Key::KP_Page_Up => gtk::ScrollType::PageUp,
        gdk::Key::Page_Down | gdk::Key::KP_Page_Down => gtk::ScrollType::PageDown,
        gdk::Key::Home | gdk::Key::KP_Home => gtk::ScrollType::Start,
        gdk::Key::End | gdk::Key::KP_End => gtk::ScrollType::End,
        _ => return None,
    })
}

/// Pointer movement, in px, up to which a press and release is a click.
pub(crate) const CLICK_SLACK: f64 = 8.0;

/// Let a drag with the pointer move what `scroller` holds. The cell given
/// back is how far the pointer went since the button was pressed.
pub(crate) fn pan_on_drag(scroller: &gtk::ScrolledWindow) -> Rc<Cell<f64>> {
    let start = Rc::new(Cell::new((0.0_f64, 0.0_f64)));
    let moved = Rc::new(Cell::new(0.0_f64));
    // Asked for when they are used: a scroller takes the adjustments of the
    // widget it is given.
    let place = |g: &gtk::GestureDrag| {
        let scroller = g.widget().and_downcast::<gtk::ScrolledWindow>()?;
        Some((scroller.hadjustment(), scroller.vadjustment()))
    };
    let drag = gtk::GestureDrag::new();
    drag.set_button(gdk::BUTTON_PRIMARY);
    drag.connect_drag_begin(glib::clone!(
        #[strong]
        start,
        #[strong]
        moved,
        move |g, _, _| {
            if let Some((h, v)) = place(g) {
                start.set((h.value(), v.value()));
            }
            moved.set(0.0);
        }
    ));
    let gone = moved.clone();
    drag.connect_drag_update(move |g, dx, dy| {
        gone.set(gone.get().max(dx.abs().max(dy.abs())));
        if let Some((h, v)) = place(g) {
            let (h0, v0) = start.get();
            h.set_value(h0 - dx);
            v.set_value(v0 - dy);
        }
    });
    // On the scroller, not on what it holds: that moves with every pan, so
    // offsets measured in it oscillate (scroll, shift, un-scroll) and the
    // drag jitters. The scroller stays put, so its offsets are stable.
    scroller.add_controller(drag);
    moved
}
