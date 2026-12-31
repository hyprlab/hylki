//! Drawing the mails for the tiles of Holo Mode's wall (`ui::holo::mails`):
//! a few readers that nobody sees do so side by side, the tiles in view
//! first. A mail is asked for only as `ahead` does, so none is marked as
//! read and nothing is fetched from the web for it.

use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use relm4::prelude::*;

use super::super::conversation::body_key;
use super::super::model::AppModel;
use super::super::msg::AppMsg;
use super::HoloMsg;
use crate::models::{preview_is_encrypted, Message};
use crate::ui::holo::{AheadReader, Key, SHOWN};
use crate::ui::message_view::MessageViewInput;

/// As many mails are drawn at a time. Each has a web process of its own.
const READERS: usize = 3;
/// Between one look at the tiles and the next, and while the wall moves.
const LOOK_MS: u64 = 15;
const WAIT_MS: u64 = 90;

struct Reader {
    number: u64,
    reader: AheadReader,
    /// The tile it draws the mail of, the mail's mark, and whether in dark
    /// colors.
    drawing: Option<(Key, u64, bool)>,
}

#[derive(Default)]
pub(crate) struct Mails {
    readers: Vec<Reader>,
    /// How many there have ever been: one that is gone may still report.
    count: u64,
    looks: bool,
    /// The tiles whose mail is as it should be, since the wall came up.
    checked: HashSet<Key>,
    /// Those that could not be drawn, and keep their text.
    failed: HashSet<Key>,
}

impl AppModel {
    /// Look, shortly, whether a tile is without its mail.
    pub(super) fn look_mails(&mut self) {
        self.look_mails_in(LOOK_MS);
    }

    fn look_mails_in(&mut self, ms: u64) {
        if !self.holo.wall.on || std::mem::replace(&mut self.holo.mails.looks, true) {
            return;
        }
        let s = self.self_sender.clone();
        gtk::glib::timeout_add_local_once(Duration::from_millis(ms), move || {
            let _ = s.send(AppMsg::Holo(HoloMsg::LookMails));
        });
    }

    /// What was drawn may no longer be how things are.
    pub(super) fn recheck_mails(&mut self) {
        self.holo.mails.checked.clear();
        self.holo.mails.failed.clear();
    }

    /// The wall is gone, or the readers are set up another way.
    pub(super) fn end_mails(&mut self) {
        let mails = &mut self.holo.mails;
        mails.checked.clear();
        mails.failed.clear();
        for r in mails.readers.drain(..) {
            if let Some(stage) = &self.holo.stage {
                stage.unseat_mails(r.reader.widget());
            }
        }
    }

    /// Give each reader that has nothing to do the next mail.
    pub(super) fn on_look_mails(&mut self) {
        self.holo.mails.looks = false;
        let Some(stage) = self.holo.stage.clone().filter(|_| self.holo.on && self.holo.wall.on) else {
            return;
        };
        if self.showing_outbox || !self.mail_on_screen() {
            return;
        }
        // The message being opened goes first.
        if !stage.wall_rests() || self.reader_swap.held() {
            self.look_mails_in(WAIT_MS);
            return;
        }
        let dark = adw::StyleManager::default().is_dark();
        let busy: HashSet<Key> =
            self.holo.mails.readers.iter().filter_map(|r| r.drawing).filter(|d| d.2 == dark).map(|d| d.0).collect();
        let tiles: Vec<(Rc<Message>, Key, bool)> = {
            let list = self.message_list.model();
            stage
                .tiles()
                .into_iter()
                .filter(|(_, key, _)| !busy.contains(key) && !self.holo.mails.failed.contains(key))
                // One let go of since is to be drawn again.
                .filter(|(_, key, _)| !self.holo.mails.checked.contains(key) || stage.mail_mark(*key).is_none())
                .filter_map(|(i, key, seen)| {
                    let row = list.stacked_at(0, *self.holo.wall.heads.get(i)? as usize)?;
                    ((row.message.account_id, row.message.id) == key).then_some((row.message, key, seen))
                })
                .collect()
        };
        self.ask_mails_in_view(&tiles);
        let mut waits = false;
        for (message, key, _) in tiles {
            let Some((mark, order)) = self.mail_order(&message, &mut waits) else { continue };
            if stage.mail_mark(key) == Some(mark) {
                self.holo.mails.checked.insert(key);
                continue;
            }
            let Some(at) = self.free_reader() else { return };
            let r = &mut self.holo.mails.readers[at];
            r.drawing = Some((key, mark, dark));
            r.reader.draw(order);
        }
        if waits {
            self.look_mails_in(WAIT_MS);
        }
    }

    /// A reader with nothing to do, a new one if there may be more.
    fn free_reader(&mut self) -> Option<usize> {
        if let Some(at) = self.holo.mails.readers.iter().position(|r| r.drawing.is_none()) {
            return Some(at);
        }
        if self.holo.mails.readers.len() >= READERS {
            return None;
        }
        let stage = self.holo.stage.clone()?;
        let mut settings = self.unseen_settings();
        // The sender is on the mail's own card, and all else on the tile.
        settings.push(MessageViewInput::SetSingleMessageCard(true));
        settings.push(MessageViewInput::SetFitWide(true));
        settings.push(MessageViewInput::SetAttachmentDrawer(false));
        self.holo.mails.count += 1;
        let number = self.holo.mails.count;
        let s = self.self_sender.clone();
        let reader = AheadReader::new(settings, move |_| {
            let _ = s.send(AppMsg::Holo(HoloMsg::MailDrawn(number)));
        });
        reader.keep_plain();
        stage.seat_mails(reader.widget());
        self.holo.mails.readers.push(Reader { number, reader, drawing: None });
        Some(self.holo.mails.readers.len() - 1)
    }

    pub(super) fn on_mail_drawn(&mut self, number: u64) {
        let Some(stage) = self.holo.stage.clone() else { return };
        let Some(r) = self.holo.mails.readers.iter_mut().find(|r| r.number == number) else { return };
        let Some((key, mark, dark)) = r.drawing.take() else { return };
        // It may have turned dark or light meanwhile.
        if dark == adw::StyleManager::default().is_dark() {
            let since = std::time::Instant::now();
            if let Some(picture) = r.reader.mail(SHOWN) {
                stage.set_mail(key, mark, picture);
                self.holo.mails.checked.insert(key);
            } else {
                self.holo.mails.failed.insert(key);
            }
            tracing::debug!(target: "hylki::holo", "{key:?} drawn for its tile, kept in {:?}", since.elapsed());
        }
        self.look_mails();
    }

    /// The message a tile shows: the newest of the row's conversation, which
    /// is what the row speaks for.
    fn mail_of(&self, m: &Message) -> Message {
        let (mut conv, solo) = self.message_list.model().conversation_at(m);
        let mut mail = if solo { None } else { conv.pop() }.unwrap_or_else(|| m.clone());
        if mail.body.is_empty() {
            if let Some(body) = self.body_cache.get(&body_key(&mail)) {
                mail.body.clone_from(body);
            }
        }
        mail
    }

    /// Ask for the bodies of all the tiles in view at once.
    fn ask_mails_in_view(&mut self, tiles: &[(Rc<Message>, Key, bool)]) {
        let missing: Vec<Message> = tiles
            .iter()
            .filter(|(_, _, seen)| *seen)
            .map(|(m, ..)| self.mail_of(m))
            // One that is encrypted would have `ask_bodies` ask for none.
            .filter(|m| m.body.is_empty() && !m.preview.is_empty() && !preview_is_encrypted(&m.preview))
            .collect();
        if !missing.is_empty() {
            self.ask_bodies(&missing.iter().collect::<Vec<_>>());
        }
    }

    fn mail_order(&mut self, m: &Message, waits: &mut bool) -> Option<(u64, crate::ui::holo::Order)> {
        let mail = self.mail_of(m);
        if mail.body.is_empty() {
            return None;
        }
        let key = (mail.account_id, mail.id);
        let (mark, mut order) = self.order_of(vec![mail], key, false, false, 100, waits)?;
        order.files.clear();
        order.read.clear();
        Some((mark, order))
    }
}
