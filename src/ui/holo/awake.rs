//! Who is looking. While someone is, the screen stays on: one looks at it
//! without touching anything, which to the system is nobody there. While one
//! is busy in another app or cannot see it, the place stands still, so that
//! the card has nothing to do, and the screen may go dark.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use crate::i18n::i18n;

use super::{HoloStage, State};

/// Without a frame for this long, in microseconds, the window was out of
/// sight, whether or not the desktop said so.
const UNSEEN_US: i64 = 300_000;

#[derive(Default)]
pub(super) struct Awake {
    /// What the session was asked by, to take it back again.
    cookie: Cell<Option<u32>>,
    /// The window is to be seen, and the app is the one in use.
    watched: Cell<bool>,
}

impl Awake {
    pub(super) fn is_watched(&self) -> bool {
        self.watched.get()
    }
}

/// Whether the keys go to any window of the app's: with Settings in front one
/// still looks at the place, to see what they do to it.
fn in_use() -> bool {
    gtk::Window::list_toplevels().iter().filter_map(|w| w.downcast_ref::<gtk::Window>()).any(|w| w.is_active())
}

impl HoloStage {
    /// Go by how things are now.
    pub(super) fn look_around(&self) {
        let inner = &self.0;
        let window = inner.root.root().and_downcast::<gtk::Window>();
        // Minimized or covered up there is nothing to look at.
        let seen = window.as_ref().is_some_and(|w| w.is_mapped() && !w.is_suspended());
        let watched = seen && in_use();
        self.keep_awake(window.as_ref(), watched);
        self.keep_watch(seen, watched);
    }

    /// Keep the screen on, or no longer.
    fn keep_awake(&self, window: Option<&gtk::Window>, watched: bool) {
        let inner = &self.0;
        let wanted = watched && inner.state.get() == State::On;
        let app = relm4::main_application();
        match inner.awake.cookie.get() {
            None if wanted => {
                let cookie = app.inhibit(window, gtk::ApplicationInhibitFlags::IDLE, Some(&i18n("Holo Mode")));
                // 0 is a session that has no such thing.
                inner.awake.cookie.set((cookie != 0).then_some(cookie));
                tracing::debug!(target: "hylki::holo", cookie, "the screen is kept on");
            }
            Some(cookie) if !wanted => {
                inner.awake.cookie.set(None);
                app.uninhibit(cookie);
                tracing::debug!(target: "hylki::holo", cookie, "the screen may go dark");
            }
            _ => {}
        }
    }

    /// Let the place come to rest when nobody looks, and back to life when
    /// someone does.
    fn keep_watch(&self, seen: bool, watched: bool) {
        let inner = &self.0;
        let was = inner.awake.watched.replace(watched);
        if inner.state.get() == State::Off {
            return;
        }
        if !watched {
            inner.scene.borrow_mut().doze(!seen);
        } else if !was {
            // Out of sight there are no frames for it to slow down in.
            if inner.ticking.get() && glib::monotonic_time() - inner.last.get() > UNSEEN_US {
                inner.scene.borrow_mut().doze(true);
            }
            self.wake();
        }
        if was != watched {
            tracing::debug!(target: "hylki::holo", seen, "{}", if watched { "the place comes back to life" } else { "the place comes to rest" });
        }
    }

    /// Go by whether `window` is to be seen, and which one is in use.
    pub(super) fn watch_eyes(&self, window: &adw::ApplicationWindow) {
        let weak = Rc::downgrade(&self.0);
        let look = move || {
            if let Some(inner) = weak.upgrade() {
                HoloStage(inner).look_around();
            }
        };
        let again = look.clone();
        window.connect_suspended_notify(move |_| again());
        let again = look.clone();
        window.connect_map(move |_| again());
        let again = look.clone();
        window.connect_unmap(move |_| again());
        // Of every window there is, and each that is opened later.
        let follow = move |windows: &gtk::gio::ListModel, from: u32, many: u32| {
            for window in (from..from + many).filter_map(|i| windows.item(i).and_downcast::<gtk::Window>()) {
                let look = look.clone();
                window.connect_is_active_notify(move |_| look());
            }
        };
        let windows = gtk::Window::toplevels();
        follow(&windows, 0, windows.n_items());
        windows.connect_items_changed(move |windows, at, _, added| follow(windows, at, added));
    }
}
