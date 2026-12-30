//! Settings → Composing → Added Words: the words the spell checker was
//! taught, here or with Learn Spelling in the composer. Every change is
//! saved at once.

use adw::prelude::*;

use super::word_chips::{Change, WordChips};
use crate::desktop::spell::{add_personal_word, personal_words, remove_personal_word};
use crate::i18n::i18n;
use crate::mail::attachment_reminder::words;

pub(super) fn group() -> adw::PreferencesGroup {
    let chips = WordChips::build(
        &i18n("Added Words"),
        &i18n("Applies after app restarts."),
        words,
        // The case counts in a dictionary: "Polish" is not "polish".
        |a, b| a == b,
        |chips, change| {
            match change {
                // Last to first, so that the lists end with the first one.
                Change::Added(words) => words.iter().rev().for_each(|w| add_personal_word(w)),
                Change::Removed(word) => remove_personal_word(&word),
            }
            // What the word lists really hold now.
            chips.show(newest_first());
        },
    );
    let group = chips.group().clone();
    // Read again each time the page opens: the composer adds words too.
    group.connect_map(move |_| chips.show(newest_first()));
    group
}

/// The words, the last one learned first, as a new one is shown.
fn newest_first() -> Vec<String> {
    let mut words = personal_words();
    words.reverse();
    words
}
