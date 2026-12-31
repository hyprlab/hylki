//! The window's size in Holo Mode: larger when the mode comes on, and as it
//! was before once that has gone.

use std::cell::Cell;

use adw::prelude::*;

use crate::app::model::AppModel;
use crate::app::window::save_window_geometry;

/// How long the desktop may take to maximize the window. Some never do.
const LARGER_MS: u128 = 500;

thread_local! {
    /// Whether the window goes back to another size than it has now.
    static LENT: Cell<bool> = const { Cell::new(false) };
}

/// Whether the main window has a size for a while only, which is not the one
/// to start with the next time.
pub(crate) fn size_is_lent() -> bool {
    LENT.with(Cell::get)
}

/// A window as it was before the mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Before {
    /// The one it has when neither of the two below, whichever it is now.
    size: (i32, i32),
    maximized: bool,
    fullscreen: bool,
}

impl Before {
    fn of(w: &gtk::Window) -> Self {
        Self { size: w.default_size(), maximized: w.is_maximized(), fullscreen: w.is_fullscreen() }
    }

    fn give_back(self, w: &gtk::Window) {
        let now = Self::of(w);
        if now.size != self.size {
            w.set_default_size(self.size.0, self.size.1);
        }
        if now.maximized != self.maximized {
            w.set_maximized(self.maximized);
        }
        if now.fullscreen != self.fullscreen {
            w.set_fullscreened(self.fullscreen);
        }
    }
}

impl AppModel {
    /// The mode is to come on: before it takes the window's picture.
    pub(super) fn lend_size(&mut self) {
        // One that was resized a moment ago is not saved yet.
        save_window_geometry(&self.window);
        self.holo.before = Some(Before::of(self.window.upcast_ref()));
        self.sync_lent();
        if self.holo.settings.maximize && !self.window.is_fullscreen() {
            self.window.maximize();
        }
    }

    /// Whether the window has yet to become larger.
    pub(super) fn grows(&self) -> bool {
        let recent = self.holo.since.is_some_and(|s| s.elapsed().as_millis() < LARGER_MS);
        recent && self.holo.settings.maximize && !self.window.is_maximized() && !self.window.is_fullscreen()
    }

    /// Nothing is left of the mode in the window.
    pub(super) fn take_back_size(&mut self) {
        let Some(before) = self.holo.before.take() else { return };
        if self.holo.settings.restore_size {
            before.give_back(self.window.upcast_ref());
        }
        self.sync_lent();
    }

    /// The setting can change while the mode is on.
    pub(super) fn sync_lent(&self) {
        let lent = self.holo.before.is_some() && self.holo.settings.restore_size;
        if LENT.with(|l| l.replace(lent)) && self.holo.before.is_some() && !lent {
            save_window_geometry(&self.window);
        }
    }
}
