//! The place of a row's actions beside its text (#838). Sliding open on
//! hover, they must not make the row taller: a strip of two rows of buttons
//! stood a few pixels over a card's three lines, so the row grew and the
//! rows under it moved, or with its height held the text slid down. While
//! floating, the bin asks for no height and centres the strip on the row,
//! over its padding if it is the taller. Shown on every row, the strip
//! takes its height as any child does.

use adw::prelude::*;
use gtk::{glib, graphene, gsk, subclass::prelude::*};

mod imp {
    use super::*;
    use std::cell::Cell;

    #[derive(Default)]
    pub(crate) struct StripBin {
        pub(super) floating: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for StripBin {
        const NAME: &'static str = "HylkiStripBin";
        type Type = super::StripBin;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for StripBin {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for StripBin {
        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let Some(child) = self.obj().first_child() else {
                return (0, 0, -1, -1);
            };
            if orientation == gtk::Orientation::Vertical && self.floating.get() {
                return (0, 0, -1, -1);
            }
            child.measure(orientation, for_size)
        }

        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            let Some(child) = self.obj().first_child() else {
                return;
            };
            let (min, ..) = child.measure(gtk::Orientation::Vertical, width);
            if min <= height {
                child.allocate(width, height, baseline, None);
                return;
            }
            let over = (min - height) as f32 / 2.0;
            let at = gsk::Transform::new().translate(&graphene::Point::new(0.0, -over));
            child.allocate(width, min, -1, Some(at));
        }
    }
}

glib::wrapper! {
    pub(crate) struct StripBin(ObjectSubclass<imp::StripBin>)
        @extends gtk::Widget;
}

impl StripBin {
    pub(crate) fn new(child: &impl IsA<gtk::Widget>) -> Self {
        let obj: Self = glib::Object::new();
        child.set_parent(&obj);
        obj
    }

    /// Whether the strip leaves the row's height to its text.
    pub(crate) fn set_floating(&self, floating: bool) {
        if self.imp().floating.replace(floating) != floating {
            self.queue_resize();
        }
    }
}
