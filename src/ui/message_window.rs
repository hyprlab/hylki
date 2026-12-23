//! A message popped out of the main window: a standalone reader with the main
//! window's reader toolbar, in the layout Settings gives it, and the same
//! attachment drawer and lightbox. It fills a window of its own, or is one of
//! the messages of a window that lists them in a sidebar (see [`Place`]).
//!
//! It owns its own [`MessageView`] and attachment state, but defers the
//! real work (reply, move, load attachments, …) back to the app via outputs so
//! behaviour stays identical to the main window.

use self::toolbar::Toolbar;

use relm4::prelude::*;

use crate::config::{ReaderToolbar, Tag};
use crate::models::{Attachment, Message};
use crate::ui::attachment_drawer::AttachmentDrawer;
use crate::ui::lightbox::Lightbox;
use crate::ui::message_view::MessageView;

mod component;
mod content;
mod keys;
mod on_inputs;
mod place;
mod tabs;
mod toolbar;
mod types;

pub(crate) use place::Place;
pub(crate) use tabs::{MessageTabs, TabHead};
pub(crate) use types::{MessageWindowInit, MessageWindowInput, MessageWindowOutput};

pub(crate) struct MessageWindow {
    msg: Message,
    /// What the reader renders: the whole conversation, or just `[msg]`.
    thread: Vec<Message>,
    view: Controller<MessageView>,
    account_name: Option<String>,
    account_color: Option<String>,
    allow_remote: bool,
    loading: bool,
    /// Each member's files, in the order they arrived.
    attachments: Vec<((u32, u32), Vec<Attachment>)>,
    /// The members whose files are on their way.
    attachments_loading: std::collections::HashSet<(u32, u32)>,
    drawer_enabled: bool,
    drawer: Controller<AttachmentDrawer>,
    /// The reader and its drawer frozen as one pane while a message opens.
    swap: crate::ui::reader_swap::ReaderSwap,
    lightbox: Controller<Lightbox>,
    tags: Vec<Tag>,
    toolbar: ReaderToolbar,
    in_junk: bool,
    restorable: bool,
    /// What Move To reads for a window read from a file, which it imports
    /// from (#398); `None` for mail on a server.
    import_label: Option<String>,
    snooze: Option<bool>,
    /// The right group is folded into the ⋯ menu: the window is too narrow
    /// for the whole row.
    collapsed: bool,
    /// The right group stays folded at every width (Settings).
    fold_right: bool,
    /// The window it is in, its own or a shared one.
    place: Place,
    /// The page and what fills it, for keeping the page's minimum width at
    /// its content's (see [`MessageWindow::fit_min_width`]).
    page: adw::BreakpointBin,
    content: gtk::Overlay,
    bar: Toolbar,
    single_key: std::rc::Rc<std::cell::Cell<bool>>,
    gmail_keys: std::rc::Rc<std::cell::Cell<bool>>,
}

impl MessageWindow {}
