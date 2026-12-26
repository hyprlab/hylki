//! The screen stays on while the mode does: one looks at it without touching
//! anything, which to the system is nobody there.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;

use crate::i18n::i18n;

use super::{HoloStage, State};

/// What the session was asked by, to take it back again.
#[derive(Default)]
pub(super) struct Awake(Cell<Option<u32>>);

impl HoloStage {
    /// Keep the screen on, or no longer, as things are now. In a window that
    /// is minimized or covered up there is nothing to look at.
    pub(super) fn keep_awake(&self) {
        let inner = &self.0;
        let window = inner.root.root().and_downcast::<gtk::Window>();
        let seen = window.as_ref().is_some_and(|w| w.is_mapped() && !w.is_suspended());
        let wanted = seen && inner.state.get() == State::On;
        let app = relm4::main_application();
        match inner.awake.0.get() {
            None if wanted => {
                let cookie = app.inhibit(window.as_ref(), gtk::ApplicationInhibitFlags::IDLE, Some(&i18n("Holo Mode")));
                // 0 is a session that has no such thing.
                inner.awake.0.set((cookie != 0).then_some(cookie));
                tracing::debug!(target: "hylki::holo", cookie, "the screen is kept on");
            }
            Some(cookie) if !wanted => {
                inner.awake.0.set(None);
                app.uninhibit(cookie);
                tracing::debug!(target: "hylki::holo", cookie, "the screen may go dark");
            }
            _ => {}
        }
    }

    /// Go by whether `window` is to be seen.
    pub(super) fn watch_awake(&self, window: &adw::ApplicationWindow) {
        let weak = Rc::downgrade(&self.0);
        let look = move || {
            if let Some(inner) = weak.upgrade() {
                HoloStage(inner).keep_awake();
            }
        };
        let again = look.clone();
        window.connect_suspended_notify(move |_| again());
        let again = look.clone();
        window.connect_map(move |_| again());
        window.connect_unmap(move |_| look());
    }
}
