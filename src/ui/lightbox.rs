//! The attachment lightbox: images and PDFs shown over a whole window, from
//! the attachment drawer or a card's attachment row.
//!
//! A component of its own so that a message's own window can have one as
//! well as the main window. Each lays the lightbox over its content with a
//! `gtk::Overlay`; it looks like the gallery's own lightbox (same CSS).

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use relm4::prelude::*;

use crate::i18n::{i18n, i18n_f};
use crate::models::Attachment;
use crate::ui::pdf_pages::{pan_on_drag, PdfPages, CLICK_SLACK};
use crate::ui::thumbnails;

/// What a preview has in its middle: the page of its stack.
#[derive(Default)]
pub(crate) enum Shown {
    /// A file there is nothing to show of but its icon and name.
    #[default]
    File,
    /// The same, for one that should have had more: a PDF poppler cannot
    /// open, or an image that does not decode.
    Failed,
    /// One still being downloaded, or a PDF being opened.
    Loading,
    Image(gtk::gdk::Texture),
    /// A PDF, in the preview's [`PdfPages`].
    Pages,
}

impl Shown {
    pub(crate) fn image(data: &[u8]) -> Shown {
        thumbnails::texture_from(data).map_or(Shown::Failed, Shown::Image)
    }

    pub(crate) fn texture(&self) -> Option<&gtk::gdk::Texture> {
        match self {
            Shown::Image(texture) => Some(texture),
            _ => None,
        }
    }

    pub(crate) fn failed(&self) -> bool {
        matches!(self, Shown::Failed)
    }

    /// The stack's page for it, by name.
    pub(crate) fn page(&self) -> &'static str {
        match self {
            Shown::File | Shown::Failed => "file",
            Shown::Loading => "loading",
            Shown::Image(_) => "image",
            Shown::Pages => "pages",
        }
    }
}

pub(crate) struct Lightbox {
    items: Vec<Attachment>,
    pos: usize,
    shown: Shown,
    /// Holds the PDF while one is shown.
    pages: PdfPages,
    /// Current zoom (1 or 3, whatever a PDF's own is): a click on the
    /// document toggles it, Escape unwinds it before closing.
    zoom: i32,
    picture: gtk::Picture,
    scroller: gtk::ScrolledWindow,
    /// The lightbox itself: zoomed, the scroller takes all of it.
    root: gtk::Box,
    /// Whether the window's key handler has been added: once, the first
    /// time the lightbox opens, when the window it sits in is known.
    keys_added: bool,
    /// Mirror of "the lightbox is open", read by that key handler.
    open: Rc<Cell<bool>>,
}

#[derive(Debug)]
pub(crate) enum LightboxInput {
    /// Show these previewable attachments, starting at `start`.
    Show {
        items: Vec<Attachment>,
        start: usize,
    },
    Prev,
    Next,
    Close,
    /// Click on the picture: on the document, toggle zoom 1x ↔ 3x, anchored
    /// at the clicked point (picture coordinates at the fitted size); on the
    /// dimmed area beside it, close (#874).
    ZoomCycle {
        x: f64,
        y: f64,
    },
    /// Escape: unwind zoom first; close only from normal view.
    Escape,
    /// Open the shown item in its default application.
    OpenCurrent,
    /// Save the shown item via a file chooser.
    DownloadCurrent,
    /// Print the shown item: Ctrl+P while the lightbox is open (#632).
    PrintCurrent,
    /// The PDF was opened, or could not be: [`PdfPages::open`]'s answer.
    Opened(u32, bool),
}

#[relm4::component(pub(crate))]
impl Component for Lightbox {
    type Init = ();
    type Input = LightboxInput;
    type Output = ();
    type CommandOutput = ();

    view! {
        gtk::Box {
            add_css_class: "gallery-lightbox",
            set_orientation: gtk::Orientation::Vertical,
            #[watch]
            set_visible: !model.items.is_empty(),
            // Zoomed, the bars, arrows and padding step aside and the
            // document fills the window.
            #[watch]
            set_class_active: ("zoomed", model.zoom != 1),

            gtk::CenterBox {
                add_css_class: "gallery-lightbox-bar",
                #[watch]
                set_visible: model.zoom == 1,
                #[wrap(Some)]
                set_start_widget = &gtk::Label {
                    #[watch]
                    set_label: model.items.get(model.pos).map(|a| a.name.as_str()).unwrap_or(""),
                    set_ellipsize: gtk::pango::EllipsizeMode::Middle,
                    set_halign: gtk::Align::Start,
                    add_css_class: "gallery-lightbox-title",
                },
                #[wrap(Some)]
                set_end_widget = &gtk::Button {
                    set_icon_name: "window-close-symbolic",
                    set_tooltip_text: Some(i18n("Close").as_str()),
                    add_css_class: "circular",
                    add_css_class: "flat",
                    connect_clicked => LightboxInput::Close,
                },
            },

            gtk::Box {
                set_orientation: gtk::Orientation::Horizontal,
                set_vexpand: true,
                #[watch]
                set_spacing: if model.zoom == 1 { 8 } else { 0 },

                gtk::Button {
                    set_icon_name: "go-previous-symbolic",
                    set_tooltip_text: Some(i18n("Previous").as_str()),
                    set_valign: gtk::Align::Center,
                    add_css_class: "circular",
                    add_css_class: "osd",
                    #[watch]
                    set_visible: model.items.len() > 1 && model.zoom == 1,
                    connect_clicked => LightboxInput::Prev,
                },

                gtk::Stack {
                    set_hexpand: true,
                    set_vexpand: true,

                    #[name = "scroller"]
                    add_named[Some("image")] = &gtk::ScrolledWindow {
                        set_hscrollbar_policy: gtk::PolicyType::Automatic,
                        set_vscrollbar_policy: gtk::PolicyType::Automatic,
                        set_hexpand: true,
                        set_vexpand: true,

                        #[name = "picture"]
                        gtk::Picture {
                            set_can_shrink: true,
                            set_content_fit: gtk::ContentFit::Contain,
                            #[watch]
                            set_paintable: model.shown.texture(),
                        },
                    },

                    add_named[Some("pages")] = model.pages.widget(),

                    add_named[Some("loading")] = &loading_spinner(),

                    add_named[Some("file")] = &gtk::Box {
                        add_css_class: "gallery-lightbox-file",
                        set_orientation: gtk::Orientation::Vertical,
                        set_halign: gtk::Align::Center,
                        set_valign: gtk::Align::Center,
                        set_spacing: 12,
                        gtk::Image {
                            #[watch]
                            set_icon_name: model.items.get(model.pos).map(|a| thumbnails::icon_for(&a.name)),
                            set_pixel_size: 96,
                            #[watch]
                            set_css_classes: &[
                                "gallery-file-icon",
                                model.items.get(model.pos).map(|a| thumbnails::icon_color_class(&a.name)).unwrap_or("ftype-generic"),
                            ],
                        },
                        gtk::Label {
                            set_label: &i18n("No preview available"),
                            add_css_class: "title-3",
                        },
                    },

                    #[watch]
                    set_visible_child_name: model.shown.page(),
                },

                gtk::Button {
                    set_icon_name: "go-next-symbolic",
                    set_tooltip_text: Some(i18n("Next").as_str()),
                    set_valign: gtk::Align::Center,
                    add_css_class: "circular",
                    add_css_class: "osd",
                    #[watch]
                    set_visible: model.items.len() > 1 && model.zoom == 1,
                    connect_clicked => LightboxInput::Next,
                },
            },

            gtk::CenterBox {
                add_css_class: "gallery-lightbox-bar",
                #[watch]
                set_visible: model.zoom == 1,
                #[wrap(Some)]
                set_start_widget = &gtk::Label {
                    #[watch]
                    set_label: &model.caption(),
                    set_halign: gtk::Align::Start,
                    set_ellipsize: gtk::pango::EllipsizeMode::End,
                    add_css_class: "dim-label",
                },
                set_center_widget: Some(model.pages.label()),
                #[wrap(Some)]
                set_end_widget = &gtk::Box {
                    set_spacing: 6,
                    gtk::Button {
                        set_icon_name: "document-open-symbolic",
                        set_tooltip_text: Some(i18n("Open").as_str()),
                        add_css_class: "flat",
                        connect_clicked => LightboxInput::OpenCurrent,
                    },
                    gtk::Button {
                        set_icon_name: "printer-symbolic",
                        set_tooltip_text: Some(i18n("Print…").as_str()),
                        add_css_class: "flat",
                        #[watch]
                        set_sensitive: model.printable(),
                        connect_clicked => LightboxInput::PrintCurrent,
                    },
                    gtk::Button {
                        set_icon_name: "folder-download-symbolic",
                        set_tooltip_text: Some(i18n("Download…").as_str()),
                        add_css_class: "flat",
                        connect_clicked => LightboxInput::DownloadCurrent,
                    },
                },
            },
        }
    }

    fn init(_: (), root: Self::Root, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        let mut model = Lightbox {
            items: Vec::new(),
            pos: 0,
            shown: Shown::default(),
            pages: PdfPages::new(),
            zoom: 1,
            picture: gtk::Picture::new(),
            scroller: gtk::ScrolledWindow::new(),
            root: root.clone(),
            keys_added: false,
            open: Rc::new(Cell::new(false)),
        };
        let widgets = view_output!();
        model.picture = widgets.picture.clone();
        model.scroller = widgets.scroller.clone();

        // Dragging pans the zoomed picture; a clean click, a release with no
        // meaningful movement, cycles the zoom. The pages do both themselves.
        {
            let moved = pan_on_drag(&model.scroller);
            let click = gtk::GestureClick::new();
            click.set_button(gtk::gdk::BUTTON_PRIMARY);
            let s = sender.clone();
            click.connect_released(move |_, n, x, y| {
                if n == 1 && moved.get() < CLICK_SLACK {
                    s.input_sender().emit(LightboxInput::ZoomCycle { x, y });
                }
            });
            model.picture.add_controller(click);
            let s = sender.input_sender().clone();
            model.pages.connect_click(move |n, x, y| {
                if n == 1 {
                    s.emit(LightboxInput::ZoomCycle { x, y });
                }
            });
        }
        let s = sender.input_sender().clone();
        close_on_ground(
            &root,
            &[
                model.picture.upcast_ref(),
                model.pages.widget().upcast_ref(),
            ],
            move || {
                let _ = s.send(LightboxInput::Close);
            },
        );

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: LightboxInput, sender: ComponentSender<Self>, root: &Self::Root) {
        match msg {
            LightboxInput::Show { items, start } => {
                if items.is_empty() {
                    return;
                }
                self.add_keys(root, &sender);
                self.pos = start.min(items.len() - 1);
                self.items = items;
                self.open.set(true);
                self.set_zoom(1);
                self.refresh(&sender);
            }
            LightboxInput::Prev => self.step(-1, &sender),
            LightboxInput::Next => self.step(1, &sender),
            LightboxInput::Close => {
                self.items.clear();
                self.shown = Shown::default();
                self.pages.clear();
                self.open.set(false);
                self.set_zoom(1);
            }
            LightboxInput::ZoomCycle { x, y } => {
                if matches!(self.shown, Shown::Pages) {
                    if self.zoom != 1 || self.pages.on_page(x, y) {
                        self.pages.zoom(self.zoom == 1, Some((x, y)));
                        self.set_zoom(if self.zoom == 1 { 3 } else { 1 });
                    } else {
                        sender.input_sender().emit(LightboxInput::Close);
                    }
                } else if self.zoom != 1 {
                    self.set_zoom(1);
                } else if on_document(&self.picture, x, y) {
                    self.zoom_to_point(x, y);
                } else {
                    sender.input_sender().emit(LightboxInput::Close);
                }
            }
            LightboxInput::Escape => {
                // Zoomed in, Escape returns to the fitted view; from there it
                // closes the lightbox.
                if self.zoom != 1 {
                    self.set_zoom(1);
                } else {
                    sender.input_sender().emit(LightboxInput::Close);
                }
            }
            LightboxInput::OpenCurrent => {
                if let Some(att) = self.items.get(self.pos) {
                    let window = root.root().and_downcast::<gtk::Window>();
                    crate::ui::attachment_io::open_bytes(&att.name, &att.data, window.as_ref());
                }
            }
            LightboxInput::DownloadCurrent => {
                if let Some(att) = self.items.get(self.pos).cloned() {
                    let window = root.root().and_downcast::<gtk::Window>();
                    // A failed write is dropped.
                    crate::ui::attachment_io::save_attachment_as(
                        &att.name,
                        att.data,
                        window.as_ref(),
                        |_| {},
                    );
                }
            }
            LightboxInput::PrintCurrent => {
                if let Some(att) = self.items.get(self.pos) {
                    let window = root.root().and_downcast::<gtk::Window>();
                    crate::ui::print_preview::print_attachment(&att.name, &att.data, window);
                }
            }
            LightboxInput::Opened(serial, opened) => {
                if self.pages.is_current(serial) {
                    self.shown = if opened { Shown::Pages } else { Shown::Failed };
                }
            }
        }
    }
}

/// What turns in the middle of a preview while its file is on its way.
pub(crate) fn loading_spinner() -> adw::Spinner {
    let spinner = adw::Spinner::new();
    spinner.add_css_class("gallery-lightbox-spinner");
    spinner.set_size_request(SPINNER, SPINNER);
    spinner.set_halign(gtk::Align::Center);
    spinner.set_valign(gtk::Align::Center);
    spinner
}

/// Its size, and that of the one on a page still being drawn, which takes
/// over in the same spot.
pub(crate) const SPINNER: i32 = 48;

/// Where a `doc` of some size lands in a `room` it is fitted to, centred:
/// its scale and its top-left corner.
fn fitted(doc: (f64, f64), room: (f64, f64)) -> (f64, f64, f64) {
    let s = (room.0 / doc.0).min(room.1 / doc.1);
    (s, (room.0 - doc.0 * s) / 2.0, (room.1 - doc.1 * s) / 2.0)
}

/// Whether `(x, y)` in a `room` falls on the `doc` fitted to it.
fn falls_on(doc: (f64, f64), room: (f64, f64), (x, y): (f64, f64)) -> bool {
    if doc.0 <= 0.0 || doc.1 <= 0.0 {
        return false;
    }
    let (s, left, top) = fitted(doc, room);
    (left..=left + doc.0 * s).contains(&x) && (top..=top + doc.1 * s).contains(&y)
}

/// Whether `(x, y)`, in `picture`'s coordinates, is on what it draws rather
/// than the empty room beside it: the widget takes all the room there is.
pub(crate) fn on_document(picture: &gtk::Picture, x: f64, y: f64) -> bool {
    picture.paintable().is_some_and(|p| {
        falls_on(
            (
                f64::from(p.intrinsic_width()),
                f64::from(p.intrinsic_height()),
            ),
            (f64::from(picture.width()), f64::from(picture.height())),
            (x, y),
        )
    })
}

/// Call `close` for a click on the lightbox `root`'s dimmed ground: not on
/// its bars, buttons or scrollbars, nor on `documents`, which answer their own
/// clicks.
pub(crate) fn close_on_ground(
    root: &impl IsA<gtk::Widget>,
    documents: &[&gtk::Widget],
    close: impl Fn() + 'static,
) {
    let click = gtk::GestureClick::new();
    click.set_button(gtk::gdk::BUTTON_PRIMARY);
    let documents: Vec<gtk::Widget> = documents.iter().map(|&d| d.clone()).collect();
    click.connect_released(move |g, n, x, y| {
        let Some(root) = g.widget().filter(|_| n == 1) else {
            return;
        };
        let mut at = root.pick(x, y, gtk::PickFlags::DEFAULT);
        while let Some(w) = at.filter(|w| *w != root) {
            if documents.contains(&w)
                || w.is::<gtk::Scrollbar>()
                || w.is::<gtk::Button>()
                || w.has_css_class("gallery-lightbox-bar")
                || w.has_css_class("gallery-lightbox-file")
            {
                return;
            }
            at = w.parent();
        }
        close();
    });
    root.add_controller(click);
}

impl Lightbox {
    /// Whether the lightbox covers its window: the window's Ctrl+P then
    /// prints the attachment rather than the message under it.
    pub(crate) fn is_open(&self) -> bool {
        !self.items.is_empty()
    }

    /// An image that does not decode has nothing to print; a PDF poppler
    /// cannot open may still print, as the printer reads it, not poppler.
    fn printable(&self) -> bool {
        self.items
            .get(self.pos)
            .is_some_and(|a| !(self.shown.failed() && crate::models::is_image_name(&a.name)))
    }

    /// Escape and the arrow keys drive the lightbox from anywhere in its
    /// window: capture phase, and only while it is open, so typing
    /// elsewhere is untouched.
    fn add_keys(&mut self, root: &gtk::Box, sender: &ComponentSender<Self>) {
        if self.keys_added {
            return;
        }
        let Some(window) = root.root().and_downcast::<gtk::Window>() else {
            return;
        };
        self.keys_added = true;
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let open = self.open.clone();
        let pages = self.pages.clone();
        let s = sender.input_sender().clone();
        keys.connect_key_pressed(move |_, key, _, mods| {
            if !open.get() {
                return gtk::glib::Propagation::Proceed;
            }
            if pages.widget().is_mapped() && pages.scroll_key(key, mods) {
                return gtk::glib::Propagation::Stop;
            }
            let msg = match key {
                gtk::gdk::Key::Escape => LightboxInput::Escape,
                gtk::gdk::Key::Left => LightboxInput::Prev,
                gtk::gdk::Key::Right => LightboxInput::Next,
                _ => return gtk::glib::Propagation::Proceed,
            };
            let _ = s.send(msg);
            gtk::glib::Propagation::Stop
        });
        window.add_controller(keys);
    }

    /// "name · n of m" for the bottom bar.
    fn caption(&self) -> String {
        match self.items.get(self.pos) {
            Some(att) => i18n_f(
                "{name} · {current} of {total}",
                &[
                    ("name", &att.name),
                    ("current", &(self.pos + 1).to_string()),
                    ("total", &self.items.len().to_string()),
                ],
            ),
            None => String::new(),
        }
    }

    fn step(&mut self, delta: i32, sender: &ComponentSender<Self>) {
        let n = self.items.len() as i32;
        if n == 0 {
            return;
        }
        self.pos = (((self.pos as i32 + delta) % n + n) % n) as usize;
        self.set_zoom(1);
        self.refresh(sender);
    }

    /// Zoom to 3x anchored at `(x, y)`, the clicked point in the fitted
    /// picture's coordinates. The zoomed scroller is the whole lightbox,
    /// not the fitted one between the bars, so the scale is not exactly 3:
    /// the click is turned into a point on the document first, and once the
    /// resize has been laid out (the scroller's range exists) the
    /// adjustments put that point at the viewport's centre. Without this the
    /// view stayed at the top-left of the grown, mostly-letterboxed box, the
    /// content apparently shoved off-screen.
    fn zoom_to_point(&mut self, x: f64, y: f64) {
        let Some((tw, th)) = self
            .shown
            .texture()
            .map(|t| (f64::from(t.width()), f64::from(t.height())))
        else {
            return;
        };
        if tw <= 0.0 || th <= 0.0 {
            return;
        }
        // Where the click lands on the document, 0..1 each way.
        let fit = move |w: f64, h: f64| fitted((tw, th), (w, h));
        let (s0, ox0, oy0) = fit(
            f64::from(self.picture.width()),
            f64::from(self.picture.height()),
        );
        let u = ((x - ox0) / (tw * s0)).clamp(0.0, 1.0);
        let v = ((y - oy0) / (th * s0)).clamp(0.0, 1.0);

        self.set_zoom(3);
        let hadj = self.scroller.hadjustment();
        let vadj = self.scroller.vadjustment();
        let tries = Cell::new(0u8);
        self.picture.add_tick_callback(move |_, _| {
            let laid_out =
                hadj.upper() > hadj.page_size() + 1.0 || vadj.upper() > vadj.page_size() + 1.0;
            if laid_out {
                let (s1, ox1, oy1) = fit(hadj.upper(), vadj.upper());
                hadj.set_value(ox1 + u * tw * s1 - hadj.page_size() / 2.0);
                vadj.set_value(oy1 + v * th * s1 - vadj.page_size() / 2.0);
                return gtk::glib::ControlFlow::Break;
            }
            tries.set(tries.get() + 1);
            if tries.get() > 30 {
                return gtk::glib::ControlFlow::Break;
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    /// At 1x the picture fits its scroller; at 3x its box grows to that
    /// multiple of the whole lightbox, which the scroller fills once the
    /// bars have gone (Contain keeps the aspect), and the scroller pans the
    /// overflow.
    fn set_zoom(&mut self, zoom: i32) {
        self.zoom = zoom;
        self.pages.zoom(zoom != 1, None);
        if zoom <= 1 {
            self.picture.set_size_request(-1, -1);
        } else {
            self.picture
                .set_size_request(self.root.width() * zoom, self.root.height() * zoom);
        }
    }

    /// Work out what the current item shows: an image decodes on the spot; a
    /// PDF is opened on a worker, whose [`LightboxInput::Opened`] shows it.
    fn refresh(&mut self, sender: &ComponentSender<Self>) {
        self.shown = Shown::default();
        let Some(att) = self.items.get(self.pos) else {
            return;
        };
        if crate::models::is_image_name(&att.name) {
            self.shown = Shown::image(&att.data);
            self.pages.clear();
            return;
        }
        // The answer travels in the message and does not come back through
        // here: one that did looped for ever on a PDF that fails, with the
        // window frozen (#582).
        self.shown = Shown::Loading;
        let s = sender.input_sender().clone();
        self.pages.open(att.data.clone(), move |serial, opened| {
            let _ = s.send(LightboxInput::Opened(serial, opened));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_beside_the_document_is_not_on_it() {
        // A portrait page in a wide room: empty to its left and right.
        let (page, room) = ((600.0, 800.0), (1600.0, 800.0));
        assert!(falls_on(page, room, (800.0, 400.0)));
        assert!(falls_on(page, room, (501.0, 1.0)));
        assert!(!falls_on(page, room, (499.0, 400.0)));
        assert!(!falls_on(page, room, (1101.0, 400.0)));
        // A wide picture: empty above and below.
        let wide = (1600.0, 400.0);
        assert!(!falls_on(wide, room, (800.0, 199.0)));
        assert!(falls_on(wide, room, (800.0, 201.0)));
        assert!(!falls_on((0.0, 0.0), room, (800.0, 400.0)));
    }
}
