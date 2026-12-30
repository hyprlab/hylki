//! The area Holo Mode is drawn on. GTK's own one lets the driver lay its
//! picture out in memory as it likes, and on some cards the Vulkan that GTK
//! draws the window with cannot read that. Every frame then goes through the
//! computer's memory and back, 33 MB each way on a 4K screen, which takes
//! longer than drawing it. This one draws on buffers that are laid out as both
//! know it, and is GTK's own wherever that does not work.

use std::cell::{Cell, RefCell};

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene};

use super::handover::Handover;

glib::wrapper! {
    pub(super) struct Pane(ObjectSubclass<imp::Pane>)
        @extends gtk::GLArea, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Pane {
    pub(super) fn new() -> Self {
        glib::Object::new()
    }

    /// Have what is drawn next go to the window.
    pub(super) fn attach(&self) {
        match self.imp().handover.borrow().as_ref() {
            Some(Some(handover)) if self.imp().direct.get() => handover.attach(),
            _ => self.attach_buffers(),
        }
    }
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub(in crate::ui::holo) struct Pane {
        /// Nothing until it was tried, and nothing in it where it cannot be.
        pub(super) handover: RefCell<Option<Option<Handover>>>,
        /// This frame is drawn on one of its buffers.
        pub(super) direct: Cell<bool>,
        size: Cell<(i32, i32)>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Pane {
        const NAME: &'static str = "HylkiHoloPane";
        type Type = super::Pane;
        type ParentType = gtk::GLArea;
    }

    impl ObjectImpl for Pane {}
    impl GLAreaImpl for Pane {}

    impl WidgetImpl for Pane {
        fn unrealize(&self) {
            // It goes with the context, which goes now.
            self.obj().make_current();
            if let Some(Some(handover)) = self.handover.take() {
                handover.close();
            }
            self.size.set((0, 0));
            self.parent_unrealize();
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            match self.draw() {
                Some(texture) => self.lay(snapshot, &texture),
                None => self.parent_snapshot(snapshot),
            }
        }
    }

    impl Pane {
        /// The frame, drawn on a buffer of its own, or nothing if GTK is to
        /// do it.
        fn draw(&self) -> Option<gdk::Texture> {
            let area = self.obj();
            let context = area.context().filter(|_| area.error().is_none())?;
            let surface = area.native()?.surface()?;
            let size = [area.width(), area.height()].map(|n| (f64::from(n) * surface.scale()).ceil() as i32);
            if size.contains(&0) {
                return None;
            }
            area.make_current();
            let ready = self.handover.borrow_mut().get_or_insert_with(|| start(&area)).as_mut().map(|h| h.next(size[0], size[1]))?;
            if let Err(why) = ready {
                self.give_up(&why);
                return None;
            }
            self.direct.set(true);
            if self.size.replace((size[0], size[1])) != (size[0], size[1]) {
                area.emit_by_name::<()>("resize", &[&size[0], &size[1]]);
            }
            area.emit_by_name::<bool>("render", &[&context]);
            self.direct.set(false);
            area.make_current();
            let done = self.handover.borrow_mut().as_mut()?.as_mut()?.hand_over(&area.display());
            done.map_err(|why| self.give_up(&why)).ok()
        }

        fn give_up(&self, why: &str) {
            tracing::warn!(target: "hylki::holo", "the frames go through GTK from here on: {why}");
            if let Some(Some(handover)) = self.handover.replace(Some(None)) {
                handover.close();
            }
            // Its own picture has nothing on it yet.
            self.obj().queue_render();
        }

        /// OpenGL has the first line at the bottom.
        fn lay(&self, snapshot: &gtk::Snapshot, texture: &gdk::Texture) {
            let (w, h) = (self.obj().width() as f32, self.obj().height() as f32);
            snapshot.save();
            snapshot.translate(&graphene::Point::new(0.0, h));
            snapshot.scale(1.0, -1.0);
            snapshot.append_texture(texture, &graphene::Rect::new(0.0, 0.0, w, h));
            snapshot.restore();
        }
    }

    /// GTK's OpenGL reads what OpenGL drew as it is, so only its Vulkan needs
    /// this.
    fn start(area: &super::Pane) -> Option<Handover> {
        let renderer = area.native().and_then(|n| n.renderer())?;
        if renderer.type_().name() != "GskVulkanRenderer" {
            return None;
        }
        Handover::new(&area.display())
            .inspect_err(|why| tracing::info!(target: "hylki::holo", "the frames go through GTK: {why}"))
            .ok()
    }
}
