//! Settings → Composing → Attachment Reminder: the words that make Send ask
//! when nothing is attached. Every change is saved at once.

use adw::prelude::*;

use super::super::{PrefOutput, ViewSender};
use super::word_chips::WordChips;
use crate::i18n::i18n;
use crate::mail::attachment_reminder::{is_default, words, DEFAULT_KEYWORDS};

pub(super) struct AttachmentWords {
    chips: WordChips,
    reset: gtk::Button,
}

impl std::fmt::Debug for AttachmentWords {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AttachmentWords").finish_non_exhaustive()
    }
}

impl AttachmentWords {
    pub(super) fn build(sender: &ViewSender) -> Self {
        let reset = gtk::Button::from_icon_name("edit-undo-symbolic");
        reset.set_valign(gtk::Align::Center);
        reset.set_tooltip_text(Some(i18n("Restore Default").as_str()));
        reset.add_css_class("flat");
        let save = {
            let (reset, sender) = (reset.clone(), sender.clone());
            move |chips: &WordChips| {
                let list = chips.words().join(", ");
                reset.set_visible(!is_default(&list));
                let _ = sender.output(PrefOutput::SetAttachmentKeywords(list));
            }
        };
        let changed = save.clone();
        let chips = WordChips::build(
            &i18n("Attachment Reminder"),
            &i18n("Send asks first when the message mentions one of these words and nothing is attached."),
            words,
            |a, b| a.to_lowercase() == b.to_lowercase(),
            move |chips, _| changed(chips),
        );
        chips.group().set_header_suffix(Some(&reset));
        let c = chips.clone();
        reset.connect_clicked(move |_| {
            // The button is hidden by this: the keyboard goes to the row.
            c.focus_add();
            c.show(words(DEFAULT_KEYWORDS));
            save(&c);
        });
        Self { chips, reset }
    }

    pub(super) fn group(&self) -> &adw::PreferencesGroup {
        self.chips.group()
    }

    /// Show the words of a comma-separated `stored`.
    pub(super) fn show(&self, stored: &str) {
        self.chips.show(words(stored));
        self.reset.set_visible(!is_default(stored));
    }
}
