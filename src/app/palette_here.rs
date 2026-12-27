//! What the command palette offers for the place the keyboard is in: the
//! composer being written in, or the calendar on show. Their keys work
//! nowhere else, so neither do these entries.

use adw::prelude::*;
use relm4::prelude::*;

use crate::calendar::prefs::View;
use crate::i18n::{i18n, i18n_noop};
use crate::ui::calendar_page::CalendarInput;
use crate::ui::command_palette::Entry;
use crate::ui::compose::{BodyEdit, Compose, ComposeInput, Field, FieldTarget};
use crate::ui::keymap::focus_in_compose;

use super::AppModel;

/// An entry's key, its name and what it asks for.
type Key<T> = (&'static str, &'static str, fn() -> T);

/// The composer's. Sending is not first, where Enter straight after Ctrl+K
/// would do it.
const WRITING: &[Key<ComposeInput>] = &[
    ("Ctrl+Shift+A", i18n_noop("Attach Files"), || ComposeInput::AttachFiles),
    ("Ctrl+Shift+T", i18n_noop("Go to To"), || ComposeInput::FocusField(Field::To)),
    ("Ctrl+Shift+C", i18n_noop("Go to Cc"), || ComposeInput::FocusField(Field::Cc)),
    ("Ctrl+Shift+B", i18n_noop("Go to Bcc"), || ComposeInput::FocusField(Field::Bcc)),
    ("Ctrl+B", i18n_noop("Bold"), || ComposeInput::Body(BodyEdit::Bold)),
    ("Ctrl+I", i18n_noop("Italic"), || ComposeInput::Body(BodyEdit::Italic)),
    ("Ctrl+U", i18n_noop("Underline"), || ComposeInput::Body(BodyEdit::Underline)),
    ("Ctrl+.", i18n_noop("Insert Emoji"), || ComposeInput::Body(BodyEdit::Emoji)),
    ("Ctrl+Shift+M", i18n_noop("Insert Merge Field"), || {
        ComposeInput::MergeFields(FieldTarget::Focused)
    }),
    ("Ctrl+Shift+V", i18n_noop("Paste as Plain Text"), || {
        ComposeInput::Body(BodyEdit::PasteText)
    }),
    ("Ctrl+F", i18n_noop("Find in the Text"), || ComposeInput::Find),
    ("Ctrl+Z", i18n_noop("Undo"), || ComposeInput::History { redo: false }),
    ("Ctrl+Shift+Z", i18n_noop("Redo"), || ComposeInput::History { redo: true }),
    ("Ctrl++", i18n_noop("Zoom In"), || ComposeInput::Zoom(1)),
    ("Ctrl+-", i18n_noop("Zoom Out"), || ComposeInput::Zoom(-1)),
    ("Ctrl+0", i18n_noop("Reset Zoom"), || ComposeInput::Zoom(0)),
    ("Ctrl+Enter", i18n_noop("Send"), || ComposeInput::Send),
    ("Esc", i18n_noop("Cancel This Message"), || ComposeInput::Cancel),
];

/// The calendar's.
const CALENDAR: &[Key<CalendarInput>] = &[
    ("Ctrl+N", i18n_noop("New Event"), || CalendarInput::NewEvent),
    ("t", i18n_noop("Go to Today"), || CalendarInput::Today),
    ("←", i18n_noop("Previous"), || CalendarInput::Step(-1)),
    ("→", i18n_noop("Next"), || CalendarInput::Step(1)),
    ("Ctrl+1", i18n_noop("Day View"), || CalendarInput::View(View::Day)),
    ("Ctrl+2", i18n_noop("Week View"), || CalendarInput::View(View::Week)),
    ("Ctrl+3", i18n_noop("Month View"), || CalendarInput::View(View::Month)),
    ("Ctrl+4", i18n_noop("Year View"), || CalendarInput::View(View::Year)),
    ("Ctrl+5", i18n_noop("List View"), || CalendarInput::View(View::Agenda)),
    ("Ctrl+F", i18n_noop("Search Events"), || CalendarInput::OpenSearch),
    ("Ctrl+R", i18n_noop("Refresh Calendars"), || CalendarInput::Reload),
];

/// Those for the event selected in it, which come first while there is one.
const EVENT: &[Key<CalendarInput>] = &[
    ("Enter", i18n_noop("Open the Selected Event"), || CalendarInput::OpenSelected),
    ("Delete", i18n_noop("Delete Event"), || CalendarInput::DeleteSelected),
];

/// The two together: `here` first, and of `rest` what it does not already
/// name. A key `here` has does that and nothing else at the moment, so the
/// others lose it.
pub(super) fn merged(here: Vec<Entry>, rest: Vec<Entry>) -> Vec<Entry> {
    let mut out = here;
    let own = out.len();
    for mut e in rest {
        let mine = &out[..own];
        if e.action && mine.iter().any(|h| h.title == e.title) {
            continue;
        }
        if mine.iter().any(|h| h.key == e.key) {
            e.key.clear();
        }
        out.push(e);
    }
    out
}

impl AppModel {
    /// The composer the keyboard is in, and its window if it has its own.
    fn composer_in_use(&self) -> Option<(&Controller<Compose>, Option<&adw::Window>)> {
        if let Some(r) = &self.reader_compose {
            let here = match &r.window {
                Some(w) => w.is_active(),
                None => self.window.is_active() && focus_in_compose(&self.window),
            };
            if here {
                return Some((&r.controller, r.window.as_ref()));
            }
        }
        self.composers
            .iter()
            .find(|h| h.window.is_active())
            .map(|h| (&h.controller, Some(&h.window)))
    }

    /// The entries of the composer in use, else of the calendar on show.
    pub(super) fn here_entries(&self) -> Vec<Entry> {
        let entry = |title: String, detail: &str, key: &str, run: Box<dyn Fn()>| Entry {
            title,
            detail: detail.to_string(),
            key: key.to_string(),
            action: true,
            run,
        };
        if let Some((composer, window)) = self.composer_in_use() {
            let formats = composer.model().formats_text();
            let detail = i18n("Writing");
            let mut out: Vec<Entry> = WRITING
                .iter()
                .filter(|(_, _, input)| formats || !input().needs_formatting())
                .map(|&(key, title, input)| {
                    let s = composer.sender().clone();
                    entry(i18n(title), &detail, key, Box::new(move || s.emit(input())))
                })
                .collect();
            if let Some(window) = window.cloned() {
                out.push(entry(
                    i18n("Close Window"),
                    &detail,
                    "Ctrl+W",
                    Box::new(move || window.close()),
                ));
            }
            return out;
        }
        if !(self.showing_calendar && self.window.is_active()) {
            return Vec::new();
        }
        let event = if self.calendar_page.model().has_selection() {
            EVENT
        } else {
            &[]
        };
        let detail = i18n("Calendar");
        event
            .iter()
            .chain(CALENDAR)
            .map(|&(key, title, input)| {
                let s = self.calendar_page.sender().clone();
                entry(i18n(title), &detail, key, Box::new(move || s.emit(input())))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::keymap::composer_keys;

    #[test]
    fn every_composer_key_is_in_the_palette() {
        // The find bar's own, a second spelling of Ctrl+. and of Ctrl+Enter,
        // and Ctrl+Y, which redoes as Ctrl+Shift+Z does.
        let left_out = ["<Control>g", "<Control><Shift>g", "<Control>semicolon", "<Control>KP_Enter", "<Control>y"];
        for (spelled, key) in composer_keys() {
            let listed = WRITING.iter().any(|(k, _, _)| *k == key);
            assert_ne!(listed, left_out.contains(&spelled), "{spelled} ({key})");
        }
    }

    #[test]
    fn a_key_stands_beside_one_action() {
        let entry = |title: &str, key: &str| Entry {
            title: title.into(),
            detail: String::new(),
            key: key.into(),
            action: true,
            run: Box::new(|| {}),
        };
        let out = merged(
            vec![entry("Underline", "Ctrl+U"), entry("Undo", "Ctrl+Z")],
            vec![
                entry("Undo", "Ctrl+Z"),
                entry("View Source", "Ctrl+U"),
                entry("Print", "Ctrl+P"),
                entry("About", ""),
            ],
        );
        let shown: Vec<_> = out.iter().map(|e| (e.title.as_str(), e.key.as_str())).collect();
        assert_eq!(
            shown,
            [
                ("Underline", "Ctrl+U"),
                ("Undo", "Ctrl+Z"),
                ("View Source", ""),
                ("Print", "Ctrl+P"),
                ("About", ""),
            ]
        );
    }
}
