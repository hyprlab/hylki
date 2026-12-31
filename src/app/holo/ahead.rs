//! Drawing the messages next in line in Holo Mode before they are
//! opened (`ui::holo::ahead`): which ones, from what, and when.
//!
//! Only the few sheets a step or two away are drawn, however long the list
//! is, and one at a time. What a message needs for it is asked for the way
//! opening it would, except where that would show the user or the sender
//! something: a passphrase prompt, a read receipt, a picture fetched from
//! the web.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

use relm4::prelude::*;

use super::super::conversation::{body_key, BodyKey};
use super::super::model::AppModel;
use super::super::msg::AppMsg;
use super::HoloMsg;
use crate::models::{preview_is_encrypted, thread_ids, Message};
use crate::ui::holo::{AheadReader, Key, Order};
use crate::ui::message_list::Stacked;
use crate::ui::message_view::{CardAttachment, MessageViewInput};
use crate::worker::MailRequest;

/// The sheets drawn ahead, the likeliest first, walking down the list.
const PLACES: [i32; 5] = [1, 2, -1, 3, -2];
/// How long a message's files are waited for, once asked for.
const FILES_MS: u128 = 700;
/// Between one look at what is to be drawn and the next.
const LOOK_MS: u64 = 25;

#[derive(Default)]
pub(crate) struct Ahead {
    reader: Option<AheadReader>,
    /// The sheet being drawn, and its mark.
    drawing: Option<(Key, u64)>,
    /// A look is due.
    looks: bool,
    /// The way the stack is walked: 1 down the list.
    pub(super) heading: i32,
    /// What was asked for already. An answer goes to the caches the reader
    /// itself opens messages from.
    bodies: HashSet<BodyKey>,
    files: HashMap<BodyKey, Instant>,
    /// The rest of a row's conversation from the account's other folders:
    /// asked for, and what came.
    related: HashMap<Key, Option<Vec<Message>>>,
}

impl AppModel {
    /// Look, shortly, whether there is a message to draw ahead.
    pub(in crate::app) fn look_ahead(&mut self) {
        self.look_ahead_in(LOOK_MS);
        self.look_mails();
    }

    fn look_ahead_in(&mut self, ms: u64) {
        if !self.holo.on || std::mem::replace(&mut self.holo.ahead.looks, true) {
            return;
        }
        let s = self.self_sender.clone();
        gtk::glib::timeout_add_local_once(Duration::from_millis(ms), move || {
            let _ = s.send(AppMsg::Holo(HoloMsg::LookAhead));
        });
    }

    /// The settings of the reader changed, or the mode ended: begin anew.
    pub(in crate::app) fn end_ahead(&mut self) {
        let heading = self.holo.ahead.heading;
        self.holo.ahead = Ahead { heading, ..Ahead::default() };
        if let Some(stage) = &self.holo.stage {
            stage.forget_ahead();
            stage.forget_mails();
        }
        self.end_mails();
    }

    /// The answer to a [`MailRequest::LoadRelated`] sent from here.
    pub(in crate::app) fn related_ahead(&mut self, key: Key, messages: &[Message]) {
        if let Some(slot @ None) = self.holo.ahead.related.get_mut(&key) {
            *slot = Some(messages.to_vec());
            self.look_ahead();
        }
    }

    /// Conversations of the account have changed.
    pub(in crate::app) fn forget_related_ahead(&mut self, account_id: u32) {
        self.holo.ahead.related.retain(|(a, _), _| *a != account_id);
        self.look_ahead();
    }

    /// Draw the first sheet in reach that does not wear its page yet.
    pub(super) fn on_look_ahead(&mut self) {
        self.holo.ahead.looks = false;
        let Some(stage) = self.holo.stage.clone().filter(|_| self.holo.on && self.holo.reading) else {
            return;
        };
        if self.holo.ahead.drawing.is_some() || self.showing_outbox || !self.mail_on_screen() || self.holo_writes() {
            return;
        }
        // It asks again when they are back.
        if stage.relaxed() {
            return;
        }
        // The message being opened goes first.
        if !stage.takes_pages() || self.reader_swap.held() {
            self.look_ahead_in(80);
            return;
        }
        let back = self.holo.ahead.heading < 0;
        let reach = PLACES.map(|p| if back { -p } else { p });
        let most = |sign: i32| reach.iter().map(|p| p * sign).max().unwrap_or(0);
        let mut stack = self.message_list.model().stack(most(-1), most(1));
        let mut waits = false;
        for place in reach {
            let Some(at) = stack.iter().position(|s| s.place == place) else { continue };
            let row = stack.swap_remove(at);
            let key = (row.message.account_id, row.message.id);
            match self.order_for(&row, &mut waits) {
                Some((mark, order)) if stage.wears(key) != Some(mark) => {
                    self.draw_ahead(key, mark, order);
                    return;
                }
                _ => {}
            }
        }
        if waits {
            self.look_ahead_in(120);
        }
    }

    /// How a reader is set up that nobody sees.
    pub(super) fn unseen_settings(&self) -> Vec<MessageViewInput> {
        let mut settings = self.reader_settings();
        settings.push(MessageViewInput::SetTags(self.tags.clone()));
        settings.push(MessageViewInput::SetTemplateFolders(self.template_folders()));
        settings.push(MessageViewInput::SetReadMark(crate::config::ReadMark::Manual));
        settings.push(MessageViewInput::SetUnopened(!self.remote_ahead));
        settings
    }

    fn draw_ahead(&mut self, key: Key, mark: u64, order: Order) {
        let Some(stage) = self.holo.stage.clone() else { return };
        if self.holo.ahead.reader.is_none() {
            let settings = self.unseen_settings();
            let s = self.self_sender.clone();
            let reader = AheadReader::new(settings, move |whole| {
                let _ = s.send(AppMsg::Holo(HoloMsg::DrawnAhead(whole)));
            });
            stage.seat_ahead(reader.widget());
            self.holo.ahead.reader = Some(reader);
        }
        self.holo.ahead.drawing = Some((key, mark));
        if let Some(reader) = &self.holo.ahead.reader {
            reader.draw(order);
        }
    }

    pub(super) fn on_drawn_ahead(&mut self, whole: bool) {
        let Some((key, mark)) = self.holo.ahead.drawing.take() else { return };
        let (Some(stage), Some(reader)) = (&self.holo.stage, &self.holo.ahead.reader) else { return };
        let since = Instant::now();
        if let Some(picture) = reader.picture() {
            stage.set_ahead(key, mark, &picture);
        }
        tracing::debug!(
            target: "hylki::holo",
            "{key:?} drawn ahead (whole: {whole}), on its sheet in {:?}", since.elapsed(),
        );
        self.look_ahead();
    }

    /// What the reader is to be given for the message of `row`, and the mark
    /// of it all. `None` while something of it is still to come, with
    /// `waits` set where nothing will say that it has.
    fn order_for(&mut self, row: &Stacked, waits: &mut bool) -> Option<(u64, Order)> {
        let m = Message::clone(&row.message);
        let key = (m.account_id, m.id);
        let (conv, solo) = self.message_list.model().conversation_at(&m);
        let lone = conv.len() <= 1;
        let mut conv = if conv.is_empty() { vec![m.clone()] } else { conv };
        if !solo {
            conv = self.whole_conversation(&m, conv)?;
        }
        self.fill_bodies(&mut conv)?;
        if conv.len() > 1 && !solo {
            // Opening it finds the conversation put together.
            self.remember_thread_for(body_key(&m), conv.clone());
        }
        let near = row.place.abs() == 1;
        let acts = self.sheet_acts(&m);
        let (mark, mut order) = self.order_of(conv, key, lone, near, self.zoom, waits)?;
        order.inputs.insert(0, MessageViewInput::SetSheetActs(Some(acts)));
        Some((mark, order))
    }

    /// The same for the message `key` in the conversation `conv`, whose
    /// bodies are all there.
    pub(super) fn order_of(
        &mut self,
        mut conv: Vec<Message>,
        key: Key,
        lone: bool,
        near: bool,
        zoom: u32,
        waits: &mut bool,
    ) -> Option<(u64, Order)> {
        self.ask_files(&conv, near, waits)?;
        let at = conv.iter().position(|c| (c.account_id, c.id) == key)?;
        if lone {
            // Opening it is reading it.
            conv[at].unread = false;
        }
        let current = conv[at].clone();

        let mut cards: HashMap<Key, Vec<CardAttachment>> = HashMap::new();
        let mut files = Vec::new();
        let mut seen = HashSet::new();
        let mut inputs = Vec::new();
        let mark = &mut std::hash::DefaultHasher::new();
        let dark = adw::StyleManager::default().is_dark();
        (zoom, self.effective_reader_mode(), self.remote_allowed(&current), dark).hash(mark);
        for c in &conv {
            (c.account_id, c.id, c.unread, c.starred, c.body.len(), &c.keywords).hash(mark);
            if let Some(items) = self.attachment_cache.get(&body_key(c)).filter(|i| !i.is_empty()) {
                items.len().hash(mark);
                cards.insert((c.account_id, c.id), items.iter().map(CardAttachment::of).collect());
                files.extend(items.iter().filter(|a| seen.insert((a.name.clone(), a.data.len()))).cloned());
            }
        }
        if !self.drawer_enabled {
            files.clear();
        }
        inputs.push(MessageViewInput::SetZoom(zoom));
        inputs.push(MessageViewInput::SetReaderMode(self.effective_reader_mode()));
        inputs.push(MessageViewInput::SetSelectedCards(vec![key]));
        inputs.push(MessageViewInput::SetCardAttachments(cards));
        inputs.push(self.showing(&conv, current.clone(), false, true));
        for c in &conv {
            let Some(stored) = self.sender_cache.get(&body_key(c)).cloned() else { continue };
            format!("{stored:?}").hash(mark);
            if (c.account_id, c.id) == key {
                let mut check = stored.clone();
                self.vouchers.gate(Some(c.account_id), &mut check);
                inputs.push(MessageViewInput::SetSenderCheck(check));
            }
            let check = self.reader_check(c, &stored, false);
            inputs.push(MessageViewInput::SenderCheckFor { account_id: c.account_id, id: c.id, check });
        }
        let shown = self.read_mark == crate::config::ReadMark::Shown;
        let read = conv.iter().filter(|c| shown && c.unread).map(|c| (c.account_id, c.id)).collect();
        Some((mark.finish(), Order { inputs, files, read }))
    }

    /// The conversation `conv` with what the account's other folders hold of
    /// it, as opening it puts it together. `None` until that is known.
    fn whole_conversation(&mut self, m: &Message, conv: Vec<Message>) -> Option<Vec<Message>> {
        if !self.threading {
            return Some(conv);
        }
        if let Some(mut stored) = self.thread_cache.get(&body_key(m)).cloned() {
            for tm in &mut stored {
                if let Some(now) = conv.iter().find(|c| (c.account_id, c.id) == (tm.account_id, tm.id)) {
                    (tm.unread, tm.starred) = (now.unread, now.starred);
                    tm.keywords.clone_from(&now.keywords);
                }
            }
            return Some(stored);
        }
        let ids = thread_ids(&conv);
        if ids.is_empty() {
            return Some(conv);
        }
        match self.holo.ahead.related.get(&(m.account_id, m.id)) {
            Some(Some(messages)) => {
                let messages = messages.clone();
                Some(self.joined(m, conv.clone(), messages).unwrap_or(conv))
            }
            Some(None) => None,
            None => {
                self.holo.ahead.related.insert((m.account_id, m.id), None);
                self.send_to(m.account_id, MailRequest::LoadRelated { message_id: m.id, ids });
                None
            }
        }
    }

    /// Give every message of `conv` its body. `None` while one is missing.
    fn fill_bodies(&mut self, conv: &mut [Message]) -> Option<()> {
        for m in conv.iter_mut().filter(|m| m.body.is_empty()) {
            if let Some(body) = self.body_cache.get(&body_key(m)) {
                m.body.clone_from(body);
            }
        }
        let missing: Vec<&Message> = conv.iter().filter(|m| m.body.is_empty()).collect();
        if missing.is_empty() {
            return Some(());
        }
        self.ask_bodies(&missing);
        None
    }

    /// Ask for the bodies of `missing`, all or none.
    pub(super) fn ask_bodies(&mut self, missing: &[&Message]) {
        // An encrypted one may ask for a passphrase, which only opening it
        // may do. Without a preview it is not known whether it is one.
        let may_ask = |m: &&Message| !m.preview.is_empty() && !preview_is_encrypted(&m.preview);
        if crate::desktop::power::fetches_ahead() && missing.iter().all(may_ask) {
            let load = missing
                .iter()
                .filter(|m| !self.holo.ahead.bodies.contains(&body_key(m)))
                .filter_map(|m| Some((m.account_id, m.id, m.uid, self.resolve_folder_path(m)?)))
                .collect();
            let asked: Vec<BodyKey> = missing.iter().map(|m| body_key(m)).collect();
            self.request_bodies(load);
            self.holo.ahead.bodies.extend(asked);
        }
    }

    /// Ask for the files of `conv`: those on disk, and for a `near` one the
    /// others too. `None` for as long as they are waited for.
    fn ask_files(&mut self, conv: &[Message], near: bool, waits: &mut bool) -> Option<()> {
        let mut open = false;
        for m in conv.iter().filter(|m| m.has_attachment) {
            let key = body_key(m);
            if self.attachment_cache.contains_key(&key) {
                continue;
            }
            let Some(path) = self.resolve_folder_path(m) else { continue };
            let known = self.holo.ahead.files.get(&key).copied();
            let asked = known.unwrap_or_else(Instant::now);
            if known.is_none() {
                let download = near && crate::desktop::power::fetches_ahead();
                self.holo.ahead.files.insert(key, asked);
                self.send_to(
                    m.account_id,
                    MailRequest::LoadAttachments { message_id: m.id, path, uid: m.uid, download },
                );
            }
            open |= asked.elapsed().as_millis() < FILES_MS;
        }
        *waits |= open;
        (!open).then_some(())
    }
}
