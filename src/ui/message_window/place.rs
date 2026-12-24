//! Where an open message sits: in a window of its own, or beside others in
//! the one window that lists them in its sidebar (#835). The reader page is
//! the same in both; what it asks of its window goes through here.

use super::tabs::{MessageTabs, TabHead};
use adw::prelude::*;
use std::rc::Rc;

#[derive(Debug, Clone)]
pub(crate) enum Place {
    /// A window holding this message alone.
    Alone(adw::Window),
    /// One of the messages of a shared window, by its number there.
    Tab(Rc<MessageTabs>, u32),
}

impl Place {
    /// A window for one message; `closed` runs once it is gone.
    pub(crate) fn alone(closed: impl Fn() + 'static) -> Self {
        let window = adw::Window::builder()
            .default_width(720)
            .default_height(820)
            .build();
        window.connect_close_request(move |_| {
            closed();
            gtk::glib::Propagation::Proceed
        });
        window.add_controller(crate::ui::close_key());
        Self::Alone(window)
    }

    /// A place at the end of `tabs`; `closed` runs once the message is
    /// closed, alone or with the whole window.
    pub(crate) fn tab(tabs: &Rc<MessageTabs>, head: TabHead, closed: impl Fn() + 'static) -> Self {
        let id = tabs.add(head, Box::new(closed));
        Self::Tab(tabs.clone(), id)
    }

    pub(crate) fn window(&self) -> &adw::Window {
        match self {
            Self::Alone(window) => window,
            Self::Tab(tabs, _) => tabs.window(),
        }
    }

    /// Bring the message forward: its window, and in a shared one its page.
    pub(crate) fn present(&self) {
        self.select();
        self.window().present();
    }

    /// Show the message's page in a shared window.
    pub(crate) fn select(&self) {
        if let Self::Tab(tabs, id) = self {
            tabs.select(*id);
        }
    }

    /// Close the message. A shared window stays while it holds another.
    pub(crate) fn close(&self) {
        match self {
            Self::Alone(window) => window.close(),
            Self::Tab(tabs, id) => tabs.close(*id),
        }
    }

    /// The message is the one its window shows.
    pub(crate) fn is_shown(&self) -> bool {
        match self {
            Self::Alone(_) => true,
            Self::Tab(tabs, id) => tabs.selected() == Some(*id),
        }
    }

    /// The message is what the user has in front: its window is active and
    /// shows it.
    pub(crate) fn is_in_front(&self) -> bool {
        self.window().is_active() && self.is_shown()
    }

    /// Let the page go to another place, and with it the window it had to
    /// itself. Nothing is told that the message closed.
    pub(super) fn leave(&self) {
        if let Self::Alone(window) = self {
            window.set_content(None::<&gtk::Widget>);
            window.destroy();
        }
    }

    pub(super) fn set_page(&self, page: &impl IsA<gtk::Widget>) {
        match self {
            Self::Alone(window) => window.set_content(Some(page)),
            Self::Tab(tabs, id) => tabs.set_page(*id, page.upcast_ref()),
        }
    }

    pub(super) fn set_title(&self, title: &str) {
        match self {
            Self::Alone(window) => window.set_title(Some(title)),
            Self::Tab(tabs, id) => tabs.set_subject(*id, title),
        }
    }

    /// The page's keys. They are the window's, so they work wherever its
    /// focus is, and in a shared window they leave with the page.
    pub(super) fn add_keys(&self, keys: gtk::EventControllerKey) {
        match self {
            Self::Alone(window) => window.add_controller(keys),
            Self::Tab(tabs, id) => tabs.add_keys(*id, keys),
        }
    }

    /// What puts the keyboard on the message, for a shared window to call
    /// when the page is switched to.
    pub(super) fn on_focus(&self, focus: impl Fn() + 'static) {
        if let Self::Tab(tabs, id) = self {
            tabs.on_focus(*id, Rc::new(focus));
        }
    }

    /// What to do when the shared window's sidebar comes or goes.
    pub(super) fn on_sidebar(&self, changed: impl Fn() + 'static) {
        if let Self::Tab(tabs, id) = self {
            tabs.on_sidebar(*id, Rc::new(changed));
        }
    }

    /// The button for the shared window's sidebar, first in the page's
    /// header; the window shows it while there is a sidebar to show.
    pub(super) fn sidebar_button(&self) -> Option<gtk::ToggleButton> {
        match self {
            Self::Alone(_) => None,
            Self::Tab(tabs, id) => tabs.sidebar_button(*id),
        }
    }
}
