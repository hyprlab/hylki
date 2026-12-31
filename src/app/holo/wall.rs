//! What the wall of all messages in Holo Mode (`ui::holo::wall`) is told of
//! the list: how long it is, and a few messages at a time what they say.

use std::ops::Range;
use std::time::Duration;

use relm4::prelude::*;

use super::super::model::AppModel;
use super::super::msg::AppMsg;
use super::HoloMsg;
use crate::ui::message_list::MessageListInput;

/// By then the list has put its last rows on screen.
const WHOLE_MS: u64 = 40;

#[derive(Default)]
pub(crate) struct WallRows {
    /// The wall is up, or about to be.
    pub(super) on: bool,
    /// The rows of the list that begin a conversation.
    pub(super) heads: Vec<u32>,
}

impl AppModel {
    pub(super) fn on_browse(&mut self, on: bool) {
        self.holo.wall = WallRows { on, heads: Vec::new() };
        self.recheck_mails();
        if !on {
            self.end_mails();
            return;
        }
        if self.mail_on_screen() {
            // The list puts its rows on screen as it is scrolled down to them.
            self.message_list.emit(MessageListInput::ShowWholeList);
        }
        let s = self.self_sender.clone();
        gtk::glib::timeout_add_local_once(Duration::from_millis(WHOLE_MS), move || {
            let _ = s.send(AppMsg::Holo(HoloMsg::Look));
        });
    }

    /// Tell the wall of the list as it is now.
    pub(super) fn sync_wall(&mut self) {
        if !self.holo.wall.on {
            return;
        }
        let Some(stage) = &self.holo.stage else { return };
        let list = self.message_list.model();
        let heads = list.heads();
        let open = list.open_head(&heads);
        stage.set_wall(heads.len(), open, |i| list.key_at(*heads.get(i)? as usize));
        // What is said of a message there may be another by now.
        let known = stage.known_marks();
        let other: Vec<_> = known
            .into_iter()
            .filter_map(|(i, key, marks, faced)| {
                let row = list.stacked_at(0, *heads.get(i)? as usize)?;
                if (row.message.account_id, row.message.id) != key {
                    return None;
                }
                let face = || {
                    let from = row.from.as_ref().map_or(&row.message.from_addr, |f| &f.1);
                    crate::ui::message_view::faces::known_texture(from).is_some()
                };
                (row.marks != marks || (!faced && face())).then(|| (i, key, self.holo_page(&row)))
            })
            .collect();
        if !other.is_empty() {
            stage.add_tiles(other);
        }
        drop(list);
        self.holo.wall.heads = heads;
    }

    pub(super) fn on_tiles(&mut self, range: Range<usize>) {
        let Some(stage) = &self.holo.stage else { return };
        let list = self.message_list.model();
        let tiles = range
            .filter_map(|i| {
                let row = list.stacked_at(0, *self.holo.wall.heads.get(i)? as usize)?;
                Some((i, (row.message.account_id, row.message.id), self.holo_page(&row)))
            })
            .collect();
        drop(list);
        stage.add_tiles(tiles);
        self.look_mails();
    }
}
