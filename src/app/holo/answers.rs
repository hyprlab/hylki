//! An answer asked for on a card's menu: the message comes to the front first,
//! and is then answered on the sheet beside it, as from its own buttons.

use std::time::{Duration, Instant};

use relm4::prelude::*;

use super::super::model::AppModel;
use crate::config::ToolbarItem;
use crate::models::Message;
use crate::ui::holo::Key;
use crate::ui::message_list::RowAction;

/// A message takes no longer to come to the front.
const PATIENCE: Duration = Duration::from_secs(4);

/// What is to be done with a message once it is in front, and since when.
pub(super) type Answer = (Key, ToolbarItem, Instant);

fn answer(action: RowAction) -> Option<ToolbarItem> {
    match action {
        RowAction::Reply => Some(ToolbarItem::Reply),
        RowAction::ReplyAll => Some(ToolbarItem::ReplyAll),
        RowAction::Forward => Some(ToolbarItem::Forward),
        _ => None,
    }
}

impl AppModel {
    /// `false` when `action` is none, or the mode is off.
    pub(in crate::app) fn answer_in_holo(&mut self, action: RowAction, m: &Message, sender: &ComponentSender<Self>) -> bool {
        let Some(item) = answer(action).filter(|_| self.holo_desk()) else { return false };
        let Some(stage) = &self.holo.stage else { return false };
        let key = (m.account_id, m.id);
        if stage.turn_to(key) {
            self.on_sheet_act(item, sender);
        } else {
            self.holo.answer = Some((key, item, Instant::now()));
        }
        true
    }

    /// A message is in front.
    pub(super) fn answer_front(&mut self, sender: &ComponentSender<Self>) {
        let Some((key, item, since)) = self.holo.answer.take_if(|(key, _, since)| {
            since.elapsed() > PATIENCE || self.holo.told.0.contains(&(*key, 0))
        }) else {
            return;
        };
        if since.elapsed() <= PATIENCE && self.holo.told.0.contains(&(key, 0)) {
            self.on_sheet_act(item, sender);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_answers_wait_for_their_message() {
        assert_eq!(answer(RowAction::Reply), Some(ToolbarItem::Reply));
        assert_eq!(answer(RowAction::ReplyAll), Some(ToolbarItem::ReplyAll));
        assert_eq!(answer(RowAction::Forward), Some(ToolbarItem::Forward));
        assert_eq!(answer(RowAction::Archive), None);
        assert_eq!(answer(RowAction::EditAsNew), None);
    }
}
