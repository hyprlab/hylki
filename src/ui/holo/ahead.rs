//! A second reader that nobody sees: it is given the messages next in line
//! while the one in front is read, and its pictures are what their sheets
//! wear by the time they come to the front.
//!
//! It takes no input and what it reports goes nowhere, so nothing is marked
//! as read, answered or fetched from the web by it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;
use relm4::prelude::*;

use crate::models::Attachment;
use crate::ui::attachment_drawer::{AttachmentDrawer, AttachmentDrawerInput, DrawerInit};
use crate::ui::message_view::{MessageView, MessageViewInput};
use crate::ui::reader_swap::{still_of, ReaderSwap};

/// How long a message may take to draw itself. Nobody waits for it.
const AT_MOST_MS: u64 = 4000;
/// The frames between a page saying it is drawn and that being on screen.
const FRAMES: u32 = 4;

/// What is to be drawn: the reader's inputs in order, `Show` last but for
/// what is known about the messages it shows, and the drawer's files.
pub(crate) struct Order {
    pub(crate) inputs: Vec<MessageViewInput>,
    pub(crate) files: Vec<Attachment>,
    /// The messages opening it marks as read: their dots go as it is shown,
    /// so a picture of it has none.
    pub(crate) read: Vec<(u32, u32)>,
}

pub(crate) struct AheadReader {
    swap: ReaderSwap,
    view: Controller<MessageView>,
    drawer: Controller<AttachmentDrawer>,
    read: Rc<RefCell<Vec<(u32, u32)>>>,
}

impl AheadReader {
    /// `drawn` is called when an order is on screen, with whether all of it
    /// is.
    pub(crate) fn new(settings: Vec<MessageViewInput>, drawn: impl Fn(bool) + 'static) -> Self {
        let swap = ReaderSwap::new();
        let view = MessageView::builder().launch(swap.clone()).detach();
        for setting in settings {
            view.emit(setting);
        }
        let drawer = AttachmentDrawer::builder()
            .launch(DrawerInit {
                state: crate::config::load_drawer_state(),
                reader: view.widget().clone().upcast(),
            })
            .detach();
        swap.set_pane(drawer.widget());
        let drawn = Rc::new(drawn);
        let read: Rc<RefCell<Vec<(u32, u32)>>> = Rc::default();
        let (reads, page) = (read.clone(), view.sender().clone());
        let host = swap.host().downgrade();
        swap.connect_revealed(move |ready| {
            let Some(host) = host.upgrade() else { return };
            for (account_id, id) in reads.take() {
                let _ = page.send(MessageViewInput::ClearDot { account_id, id });
            }
            let (drawn, left) = (drawn.clone(), Cell::new(FRAMES));
            host.add_tick_callback(move |_, _| {
                left.set(left.get() - 1);
                if left.get() > 0 {
                    return gtk::glib::ControlFlow::Continue;
                }
                drawn(ready);
                gtk::glib::ControlFlow::Break
            });
        });
        Self { swap, view, drawer, read }
    }

    pub(crate) fn widget(&self) -> &gtk::Overlay {
        self.swap.host()
    }

    pub(crate) fn draw(&self, order: Order) {
        self.swap.hold(AT_MOST_MS);
        self.read.replace(order.read);
        self.drawer.emit(AttachmentDrawerInput::SetItems(order.files));
        for input in order.inputs {
            self.view.emit(input);
        }
    }

    pub(crate) fn picture(&self) -> Option<gtk::gdk::Texture> {
        let pane = self.swap.host().child().filter(|p| p.is_mapped())?;
        still_of(self.swap.host(), &pane).ok()
    }
}
