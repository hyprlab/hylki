//! A layer that has all it covers drawn again on demand.
//!
//! GTK draws again only where its drawing changed, and takes a text to reach
//! as far as its measured ink. Drawn on the GPU, a letter can reach a pixel
//! past that, so a text that goes or changes can leave the tops of its
//! letters behind (GTK 4.24). This layer lies over the text's area and draws
//! one fully transparent color, another one each time it is asked: GTK sees
//! a change as large as the layer and clears all of it, and nothing shows.

use std::cell::Cell;

use adw::prelude::*;
use gtk::{gdk, glib, graphene, gsk, subclass::prelude::*};

/// The color for turn `turn`: transparent, and never the one before it.
fn color(turn: u8) -> gdk::RGBA {
    gdk::RGBA::new(f32::from(turn) / 255.0, 0.0, 0.0, 0.0)
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub(crate) struct FullRedraw {
        pub(super) turn: Cell<u8>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for FullRedraw {
        const NAME: &'static str = "HylkiFullRedraw";
        type Type = super::FullRedraw;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_accessible_role(gtk::AccessibleRole::Presentation);
        }
    }

    impl ObjectImpl for FullRedraw {}

    impl WidgetImpl for FullRedraw {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let (w, h) = (self.obj().width() as f32, self.obj().height() as f32);
            let area = graphene::Rect::new(0.0, 0.0, w, h);
            // As a node of its own: a snapshot may drop a transparent color.
            snapshot.append_node(gsk::ColorNode::new(&color(self.turn.get()), &area));
        }
    }
}

glib::wrapper! {
    pub(crate) struct FullRedraw(ObjectSubclass<imp::FullRedraw>)
        @extends gtk::Widget;
}

impl FullRedraw {
    pub(crate) fn new() -> Self {
        let obj: Self = glib::Object::new();
        obj.set_can_target(false);
        obj.set_can_focus(false);
        obj
    }

    /// Have everything under the layer drawn again with the next frame.
    pub(crate) fn redraw(&self) {
        let turn = &self.imp().turn;
        turn.set(turn.get().wrapping_add(1));
        self.queue_draw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_turn_is_another_color_and_none_shows() {
        for turn in 0..=u8::MAX {
            assert_ne!(color(turn), color(turn.wrapping_add(1)));
            assert_eq!(color(turn).alpha(), 0.0);
        }
    }
}
