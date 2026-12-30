//! The menu of a heading (#900): everything under it at once, and folding
//! the list down to its headings.

use super::menus::BulkTarget;
use super::types::{MessageListInput, MessageListOutput};
use super::MessageList;
use crate::i18n::i18n;
use crate::models::Message;
use crate::ui::context_menu::MenuEntry;
use crate::ui::message_row::Section;
use relm4::prelude::*;
use std::rc::Rc;

impl MessageList {
    pub(super) fn on_section_menu(
        &mut self,
        section: Section,
        x: f64,
        y: f64,
        sender: &ComponentSender<Self>,
    ) {
        let messages: Rc<[Message]> = self.messages_under(&section).into();
        let label = section.label();
        let mut sections = Vec::new();
        if !messages.is_empty() {
            let (s, all) = (sender.clone(), messages.clone());
            let target = BulkTarget {
                act: Rc::new(move |action| {
                    let _ = s.output(MessageListOutput::Bulk {
                        action,
                        messages: all.to_vec(),
                    });
                }),
                keys: false,
                any_unread: messages.iter().any(|m| m.unread),
                all_starred: None,
                tags: self.tag_entries_for(messages.clone(), sender),
                messages,
            };
            sections = self.bulk_sections(target, x, y, sender);
        }
        let entry = |label: String, input: fn(Section) -> MessageListInput| {
            let (s, section) = (sender.clone(), section.clone());
            MenuEntry::new(label, move || s.input(input(section.clone())))
        };
        sections.push(vec![
            entry(i18n("Select Group"), MessageListInput::SelectSection)
                .icon("edit-select-all-symbolic"),
            entry(i18n("Collapse All Groups"), |section| MessageListInput::FoldAll {
                section,
                fold: true,
            })
            .icon("pan-up-symbolic"),
            entry(i18n("Expand All Groups"), |section| MessageListInput::FoldAll {
                section,
                fold: false,
            })
            .icon("pan-down-symbolic"),
        ]);
        self.popup_menu(x, y, Some(&label), sections);
    }
}
