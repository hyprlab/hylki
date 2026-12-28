//! Where a message's menu opens: over its row, or in Holo Mode over its card,
//! where the list itself is out of sight.

use gtk::prelude::*;

pub(super) struct MenuPlace {
    /// What the menu hangs on, and the point on it.
    pub(super) over: gtk::Widget,
    pub(super) at: (f64, f64),
    /// It is a card's, which always stands for its whole conversation, while
    /// a row whose replies are listed under it stands for its message alone.
    pub(super) card: bool,
}

impl MenuPlace {
    pub(super) fn row(list: &impl IsA<gtk::Widget>, x: f64, y: f64) -> Self {
        Self { over: list.clone().upcast(), at: (x, y), card: false }
    }

    /// The point is one of the window `list` is in.
    pub(super) fn card(list: &impl IsA<gtk::Widget>, at: (f64, f64)) -> Option<Self> {
        Some(Self { over: list.root()?.upcast(), at, card: true })
    }

    /// The point in the window, where the app opens a folder picker.
    pub(super) fn in_window(&self) -> (f64, f64) {
        let (x, y) = self.at;
        let point = gtk::graphene::Point::new(x as f32, y as f32);
        self.over
            .root()
            .and_then(|root| self.over.compute_point(&root, &point))
            .map_or((x, y), |p| (f64::from(p.x()), f64::from(p.y())))
    }
}
