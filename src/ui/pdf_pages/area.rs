//! The widget the pages are drawn on. It scrolls itself (`GtkScrollable`),
//! so a new size or zoom lays the pages out and moves the view to match in
//! one frame, and only the pages near the view hold pixels.

use std::sync::Arc;

use gtk::glib;
use gtk::subclass::prelude::*;

glib::wrapper! {
    pub(crate) struct PageArea(ObjectSubclass<imp::PageArea>)
        @extends gtk::Widget,
        @implements gtk::Scrollable;
}

impl PageArea {
    pub(super) fn new() -> PageArea {
        glib::Object::new()
    }

    /// Hear the page in the middle of the view and how many there are, both
    /// from 1, whenever either changes.
    pub(super) fn connect_page(&self, f: impl Fn(usize, usize) + 'static) {
        self.imp().on_page.replace(Some(Box::new(f)));
    }

    pub(super) fn open(&self, data: Arc<[u8]>, on_done: impl FnOnce(u32, bool) + 'static) {
        self.imp().open(data, on_done);
    }

    pub(super) fn serial(&self) -> u32 {
        self.imp().serial.get()
    }

    pub(super) fn clear(&self) {
        self.imp().clear();
    }

    pub(super) fn on_page(&self, x: f64, y: f64) -> bool {
        let imp = self.imp();
        let (x, y) = imp.in_document(x, y);
        let on = imp.layout.borrow().on_page(x, y);
        on
    }

    pub(super) fn set_zoom(&self, zoom: f64, around: Option<(f64, f64)>) {
        self.imp().set_zoom(zoom, around);
    }
}

mod imp {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::sync::Arc;

    use gtk::prelude::*;
    use gtk::subclass::prelude::*;
    use gtk::{gdk, gio, glib, graphene, gsk};

    use super::super::layout::{Layout, Rect, Spot};
    use crate::ui::thumbnails::{pdf_page_sizes, render_pdf_page};

    /// The most pixels one page is drawn with: an A4 page of 1000 px on a
    /// display of twice the density, and some. Zoomed further than that, it
    /// is scaled up.
    const MAX_PIXELS: f64 = 12_000_000.0;
    /// Pages this far outside the view keep their pixels.
    const KEEP: usize = 2;
    const SPINNER: f64 = crate::ui::lightbox::SPINNER as f64;

    /// The file on show.
    struct Document {
        bytes: glib::Bytes,
        data: Arc<[u8]>,
        /// Each page's width and height in points.
        sizes: Vec<(f64, f64)>,
    }

    /// A page as last drawn: `None` for one that could not be, which stays
    /// white and is not tried again at that width.
    struct Drawn {
        width: i32,
        texture: Option<gdk::Texture>,
    }

    /// Told the page in view and how many there are.
    type OnPage = Box<dyn Fn(usize, usize)>;
    /// What a layout was made for: the view's size, and the zoom.
    type Fitted = (i32, i32, f64);

    #[derive(glib::Properties)]
    #[properties(wrapper_type = super::PageArea)]
    pub(crate) struct PageArea {
        #[property(get, set = Self::set_hadjustment, nullable, override_interface = gtk::Scrollable)]
        hadjustment: RefCell<Option<gtk::Adjustment>>,
        #[property(get, set = Self::set_vadjustment, nullable, override_interface = gtk::Scrollable)]
        vadjustment: RefCell<Option<gtk::Adjustment>>,
        #[property(get, set, override_interface = gtk::Scrollable)]
        hscroll_policy: Cell<gtk::ScrollablePolicy>,
        #[property(get, set, override_interface = gtk::Scrollable)]
        vscroll_policy: Cell<gtk::ScrollablePolicy>,
        /// The handlers on the two adjustments, taken off with them.
        moved: RefCell<[Option<glib::SignalHandlerId>; 2]>,

        /// Counts the files opened, so a late answer about one before is
        /// known for what it is.
        pub(super) serial: Cell<u32>,
        document: RefCell<Option<Document>>,
        zoom: Cell<f64>,
        pub(super) layout: RefCell<Layout>,
        fitted: Cell<Option<Fitted>>,
        /// The spot a zoom is to put in the middle of the view.
        zoom_to: Cell<Option<Spot>>,
        drawn: RefCell<HashMap<usize, Drawn>>,
        /// A page is being drawn. One at a time: poppler does no more.
        drawing: Cell<bool>,
        /// Turning on a page in view that is not drawn yet.
        spinner: RefCell<Option<adw::SpinnerPaintable>>,
        pub(super) on_page: RefCell<Option<OnPage>>,
        told: Cell<(usize, usize)>,
    }

    impl Default for PageArea {
        fn default() -> Self {
            PageArea {
                hadjustment: RefCell::default(),
                vadjustment: RefCell::default(),
                hscroll_policy: Cell::new(gtk::ScrollablePolicy::Minimum),
                vscroll_policy: Cell::new(gtk::ScrollablePolicy::Minimum),
                moved: RefCell::default(),
                serial: Cell::new(0),
                document: RefCell::default(),
                zoom: Cell::new(1.0),
                layout: RefCell::default(),
                fitted: Cell::new(None),
                zoom_to: Cell::new(None),
                drawn: RefCell::default(),
                drawing: Cell::new(false),
                spinner: RefCell::default(),
                on_page: RefCell::default(),
                told: Cell::new((0, 0)),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PageArea {
        const NAME: &'static str = "HylkiPdfPages";
        type Type = super::PageArea;
        type ParentType = gtk::Widget;
        type Interfaces = (gtk::Scrollable,);

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("pdfpages");
            klass.set_accessible_role(gtk::AccessibleRole::Img);
        }
    }

    #[glib::derived_properties]
    impl ObjectImpl for PageArea {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().set_overflow(gtk::Overflow::Hidden);
            self.obj()
                .connect_scale_factor_notify(|area| area.imp().draw_next());
        }

        fn dispose(&self) {
            self.set_hadjustment(None);
            self.set_vadjustment(None);
        }
    }

    impl ScrollableImpl for PageArea {
        // The provided method asks the parent class, and a plain widget has
        // no such interface to ask.
        fn border(&self) -> Option<gtk::Border> {
            None
        }
    }

    impl WidgetImpl for PageArea {
        fn measure(&self, _: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            (0, 0, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _: i32) {
            self.fit(width, height);
            self.draw_next();
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let layout = self.layout.borrow();
            let Some((first, last)) = self.in_view(&layout) else {
                return;
            };
            let scale = self.scale();
            let (left, top) = self.scrolled();
            // To whole pixels of the display, or the text would blur.
            let snap = |v: f64| ((v * scale).round() / scale) as f32;
            let drawn = self.drawn.borrow();
            for (n, page) in layout.pages[first..=last].iter().enumerate() {
                let area = graphene::Rect::new(
                    snap(page.x - left),
                    snap(page.y - top),
                    snap(page.w),
                    snap(page.h),
                );
                snapshot.append_color(&gdk::RGBA::WHITE, &area);
                match drawn.get(&(first + n)) {
                    Some(d) => {
                        if let Some(texture) = &d.texture {
                            snapshot.append_scaled_texture(
                                texture,
                                gsk::ScalingFilter::Linear,
                                &area,
                            );
                        }
                    }
                    None => self.draw_spinner(snapshot, page, (left, top)),
                }
            }
        }
    }

    impl PageArea {
        fn set_hadjustment(&self, adjustment: Option<gtk::Adjustment>) {
            self.adjust(0, &self.hadjustment, adjustment);
        }

        fn set_vadjustment(&self, adjustment: Option<gtk::Adjustment>) {
            self.adjust(1, &self.vadjustment, adjustment);
        }

        fn adjust(
            &self,
            slot: usize,
            held: &RefCell<Option<gtk::Adjustment>>,
            to: Option<gtk::Adjustment>,
        ) {
            let handler = self.moved.borrow_mut()[slot].take();
            if let (Some(old), Some(handler)) = (held.take(), handler) {
                old.disconnect(handler);
            }
            if let Some(new) = &to {
                let area = self.obj().downgrade();
                let handler = new.connect_value_changed(move |_| {
                    if let Some(area) = area.upgrade() {
                        area.queue_draw();
                        area.imp().draw_next();
                    }
                });
                self.moved.borrow_mut()[slot] = Some(handler);
            }
            held.replace(to);
            self.fitted.set(None);
            self.obj().queue_allocate();
        }

        /// How far the view is from the document's left and top.
        fn scrolled(&self) -> (f64, f64) {
            let at = |a: &RefCell<Option<gtk::Adjustment>>| {
                a.borrow().as_ref().map_or(0.0, gtk::Adjustment::value)
            };
            (at(&self.hadjustment), at(&self.vadjustment))
        }

        /// A point of the widget, from the document's left and top.
        pub(super) fn in_document(&self, x: f64, y: f64) -> (f64, f64) {
            let (left, top) = self.scrolled();
            (x + left, y + top)
        }

        fn in_view(&self, layout: &Layout) -> Option<(usize, usize)> {
            let top = self.scrolled().1;
            layout.between(top, top + f64::from(self.obj().height()))
        }

        /// Pixels of the display to a px.
        fn scale(&self) -> f64 {
            let obj = self.obj();
            obj.native()
                .and_then(|n| n.surface())
                .map_or(f64::from(obj.scale_factor()), |s| s.scale())
        }

        pub(super) fn open(&self, data: Arc<[u8]>, on_done: impl FnOnce(u32, bool) + 'static) {
            let shown = self
                .document
                .borrow()
                .as_ref()
                .is_some_and(|d| Arc::ptr_eq(&d.data, &data) || d.data == data);
            if shown {
                on_done(self.serial.get(), true);
                return;
            }
            self.clear();
            let serial = self.serial.get();
            let area = self.obj().downgrade();
            let bytes = glib::Bytes::from_owned(data.clone());
            glib::spawn_future_local(async move {
                let read = bytes.clone();
                let sizes = gio::spawn_blocking(move || pdf_page_sizes(&read))
                    .await
                    .ok()
                    .flatten();
                let Some(area) = area.upgrade() else { return };
                let imp = area.imp();
                if imp.serial.get() != serial {
                    return;
                }
                let opened = sizes.is_some();
                imp.document
                    .replace(sizes.map(|sizes| Document { bytes, data, sizes }));
                imp.fitted.set(None);
                area.queue_allocate();
                on_done(serial, opened);
            });
        }

        pub(super) fn clear(&self) {
            self.serial.set(self.serial.get().wrapping_add(1));
            self.document.take();
            self.drawn.borrow_mut().clear();
            self.layout.take();
            self.fitted.set(None);
            self.zoom.set(1.0);
            self.zoom_to.set(None);
            self.spinner.take();
            for a in [&self.hadjustment, &self.vadjustment] {
                let a = a.borrow().clone();
                if let Some(a) = a {
                    a.set_value(0.0);
                }
            }
            self.tell_page();
            self.obj().queue_draw();
        }

        pub(super) fn set_zoom(&self, zoom: f64, around: Option<(f64, f64)>) {
            if self.zoom.get() == zoom {
                return;
            }
            self.zoom.set(zoom);
            let to = around.and_then(|(x, y)| {
                let (x, y) = self.in_document(x, y);
                self.layout.borrow().spot(x, y)
            });
            self.zoom_to.set(to);
            self.obj().queue_allocate();
        }

        /// Lay the pages out for a view of this size, unless they are, and
        /// keep the place in the document.
        fn fit(&self, width: i32, height: i32) {
            let fitted = (width, height, self.zoom.get());
            if self.fitted.get() == Some(fitted) {
                return;
            }
            let document = self.document.borrow();
            let Some(document) = document.as_ref() else {
                return;
            };
            let view = (f64::from(width), f64::from(height));
            let new = Layout::new(&document.sizes, view, fitted.2);
            // A zoom puts its spot in the middle. A new size keeps what was at
            // the top of the view there, across its middle.
            let middle = view.0 / 2.0;
            let (left, top) = self.scrolled();
            let (spot, down) = match self.zoom_to.take() {
                Some(spot) => (Some(spot), view.1 / 2.0),
                None => {
                    let old = self.layout.borrow();
                    let half = self
                        .fitted
                        .get()
                        .map_or(old.width / 2.0, |f| left + f64::from(f.0) / 2.0);
                    // At the very top it stays there: no spot to look for.
                    let spot = (top > 0.0).then(|| old.spot(half, top)).flatten();
                    (spot, 0.0)
                }
            };
            let (x, y) = match spot.and_then(|s| new.find(s)) {
                Some((x, y)) => (x - middle, y - down),
                None => ((new.width - view.0) / 2.0, 0.0),
            };
            let (total_w, total_h) = (new.width, new.height);
            self.layout.replace(new);
            self.fitted.set(Some(fitted));
            // Held no longer: moving an adjustment calls back into here.
            let (h, v) = (
                self.hadjustment.borrow().clone(),
                self.vadjustment.borrow().clone(),
            );
            for (a, to, total, view) in [(h, x, total_w, view.0), (v, y, total_h, view.1)] {
                if let Some(a) = a {
                    let to = to.clamp(0.0, (total - view).max(0.0));
                    a.configure(to, 0.0, total, view * 0.1, view * 0.9, view);
                }
            }
            self.obj().queue_draw();
        }

        /// The width in pixels to draw a page at.
        fn pixels(&self, page: &Rect) -> i32 {
            let scale = self.scale();
            let (w, h) = (page.w * scale, page.h * scale);
            let less = (MAX_PIXELS / (w * h)).sqrt().min(1.0);
            (w * less).round().max(1.0) as i32
        }

        /// Draw the next page that needs it: those in view, then the one
        /// after and the one before. Pages far from the view are let go.
        pub(super) fn draw_next(&self) {
            self.tell_page();
            let next = {
                let layout = self.layout.borrow();
                let Some((first, last)) = self.in_view(&layout) else {
                    return;
                };
                let mut drawn = self.drawn.borrow_mut();
                drawn.retain(|&n, _| n + KEEP >= first && n <= last + KEEP);
                self.turn_spinner((first..=last).any(|n| !drawn.contains_key(&n)));
                if self.drawing.get() {
                    return;
                }
                (first..=last)
                    .chain([last + 1])
                    .chain(first.checked_sub(1))
                    .filter_map(|n| Some((n, self.pixels(layout.pages.get(n)?))))
                    .find(|(n, width)| drawn.get(n).is_none_or(|d| d.width != *width))
            };
            let Some((n, width)) = next else { return };
            let Some(bytes) = self.document.borrow().as_ref().map(|d| d.bytes.clone()) else {
                return;
            };
            self.drawing.set(true);
            let serial = self.serial.get();
            let area = self.obj().downgrade();
            glib::spawn_future_local(async move {
                let texture =
                    gio::spawn_blocking(move || render_pdf_page(&bytes, n, f64::from(width)))
                        .await
                        .ok()
                        .flatten();
                let Some(area) = area.upgrade() else { return };
                let imp = area.imp();
                imp.drawing.set(false);
                if imp.serial.get() == serial {
                    imp.drawn.borrow_mut().insert(n, Drawn { width, texture });
                    area.queue_draw();
                }
                imp.draw_next();
            });
        }

        /// A spinner turns only while a page in view waits for one, as it
        /// asks for a new frame all the time.
        fn turn_spinner(&self, on: bool) {
            if on == self.spinner.borrow().is_some() {
                return;
            }
            let spinner = on.then(|| {
                let spinner = adw::SpinnerPaintable::new(Some(&*self.obj()));
                let area = self.obj().downgrade();
                spinner.connect_invalidate_contents(move |_| {
                    if let Some(area) = area.upgrade() {
                        area.queue_draw();
                    }
                });
                spinner
            });
            self.spinner.replace(spinner);
        }

        /// In the middle of what the view shows of `page`.
        fn draw_spinner(&self, snapshot: &gtk::Snapshot, page: &Rect, (left, top): (f64, f64)) {
            let spinner = self.spinner.borrow();
            let Some(spinner) = spinner.as_ref() else {
                return;
            };
            let view = f64::from(self.obj().height());
            let (from, to) = ((page.y - top).max(0.0), (page.y + page.h - top).min(view));
            if to - from < SPINNER {
                return;
            }
            snapshot.save();
            snapshot.translate(&graphene::Point::new(
                (page.x - left + (page.w - SPINNER) / 2.0) as f32,
                ((from + to - SPINNER) / 2.0) as f32,
            ));
            spinner.snapshot(snapshot, SPINNER, SPINNER);
            snapshot.restore();
        }

        /// Say which page is in the middle of the view, once it changes.
        /// Later, as a label must not change its text while the window is
        /// being laid out.
        fn tell_page(&self) {
            let now = {
                let layout = self.layout.borrow();
                let middle = self.scrolled().1 + f64::from(self.obj().height()) / 2.0;
                match layout.pages.len() {
                    0 => (0, 0),
                    pages => (layout.page_at(middle) + 1, pages),
                }
            };
            if self.told.replace(now) == now {
                return;
            }
            let area = self.obj().downgrade();
            glib::idle_add_local_once(move || {
                let Some(area) = area.upgrade() else { return };
                let imp = area.imp();
                if imp.told.get() == now {
                    if let Some(f) = imp.on_page.borrow().as_ref() {
                        f(now.0, now.1);
                    }
                }
            });
        }
    }
}
