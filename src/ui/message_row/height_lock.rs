//! Holds a row's text at its height while the actions slide open beside it
//! (#838). The text has less width as they come, and a preview that wraps,
//! or an emoji cut off that made its line taller, changed the row's height
//! with every frame, which shook the rows under it. Locked, the box asks for
//! the height it had, and what is taller runs on past its foot. It never
//! clips: the account ring is drawn outside the circle (#706).

use adw::prelude::*;
use gtk::{glib, subclass::prelude::*};

mod imp {
    use super::*;
    use std::cell::Cell;

    #[derive(Default)]
    pub(crate) struct HeightLock {
        /// The height held, while locked.
        pub(super) held: Cell<Option<i32>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for HeightLock {
        const NAME: &'static str = "HylkiHeightLock";
        type Type = super::HeightLock;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for HeightLock {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for HeightLock {
        // The default for a custom widget is constant size, under which GTK
        // asks for the height with no width: a wrapping preview then counts
        // as one line and is cut off (#885, and #146 before it).
        fn request_mode(&self) -> gtk::SizeRequestMode {
            self.obj()
                .first_child()
                .map_or(gtk::SizeRequestMode::ConstantSize, |c| c.request_mode())
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let Some(child) = self.obj().first_child() else {
                return (0, 0, -1, -1);
            };
            let measured = child.measure(orientation, for_size);
            match self.held.get() {
                Some(height) if orientation == gtk::Orientation::Vertical => {
                    (height, height, -1, -1)
                }
                _ => measured,
            }
        }

        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            let Some(child) = self.obj().first_child() else {
                return;
            };
            // Never less than the child needs at this width: what is over
            // runs on, not squeezed.
            let (min, ..) = child.measure(gtk::Orientation::Vertical, width);
            let baseline = if self.held.get().is_some() {
                -1
            } else {
                baseline
            };
            child.allocate(width, height.max(min), baseline, None);
        }
    }
}

glib::wrapper! {
    pub(crate) struct HeightLock(ObjectSubclass<imp::HeightLock>)
        @extends gtk::Widget;
}

impl HeightLock {
    pub(crate) fn new(child: &impl IsA<gtk::Widget>) -> Self {
        let obj: Self = glib::Object::new();
        child.set_parent(&obj);
        obj
    }

    /// Hold the height it has now, unless it holds one already or has not
    /// been laid out yet.
    pub(crate) fn lock(&self) {
        let imp = self.imp();
        if imp.held.get().is_none() && self.height() > 0 {
            imp.held.set(Some(self.height()));
        }
    }

    /// Follow the text's height again.
    pub(crate) fn unlock(&self) {
        if self.imp().held.take().is_some() {
            self.queue_resize();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs a display"]
    fn a_wrapping_preview_gets_all_its_lines() {
        gtk::init().expect("a display");
        let height = |lines: i32| {
            let preview = gtk::Label::new(Some(&"the quick brown fox ".repeat(40)));
            preview.set_wrap(lines > 1);
            preview.set_lines(lines);
            preview.set_ellipsize(gtk::pango::EllipsizeMode::End);
            // As a row holds it: the box asks its child how to be measured.
            let row = gtk::Box::new(gtk::Orientation::Vertical, 0);
            row.append(&HeightLock::new(&preview));
            row.measure(gtk::Orientation::Vertical, 300).1
        };
        let one = height(1);
        assert!(height(2) > one * 3 / 2);
        assert!(height(3) > one * 5 / 2);
    }
}
