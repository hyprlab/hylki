//! Settings → Focus Mode: everything about the mode, in one place. While it is
//! on these decide the look of the list and the reader, in place of the
//! settings on the other pages, and whether the sidebar folds; the sidebar
//! otherwise keeps the user's own layout and settings.

use adw::prelude::*;

use super::super::choices::list_layout_index;
use super::super::rows::no_truncate;
use super::super::{PrefInput, Preferences, ViewSender};
use crate::config::{FocusPart, ListLayout};
use crate::i18n::i18n;
use crate::ui::keymap::{follow, held_is_default, Command, Shortcut};

/// The page, and the rows on it that the window reaches later.
#[derive(Debug)]
pub(in crate::ui::preferences) struct FocusPage {
    pub(in crate::ui::preferences) page: adw::PreferencesPage,
    /// Every switch, with the part it sets: the mode can change from the main
    /// menu or a shortcut while the page is open.
    switches: Vec<(adw::SwitchRow, FocusPart)>,
}

/// One switch of the mode, added to `group` and noted in `switches`.
fn switch(
    group: &adw::PreferencesGroup,
    switches: &mut Vec<(adw::SwitchRow, FocusPart)>,
    sender: &ViewSender,
    part: FocusPart,
    title: &str,
    subtitle: Option<&str>,
) {
    let row = adw::SwitchRow::new();
    row.set_title(title);
    if let Some(subtitle) = subtitle {
        row.set_subtitle(subtitle);
    }
    let sender = sender.clone();
    row.connect_active_notify(move |row| {
        sender.input(PrefInput::ToggleFocus(part, row.is_active()));
    });
    group.add(&row);
    switches.push((row, part));
}

impl FocusPage {
    pub(in crate::ui::preferences) fn build(model: &Preferences, sender: &ViewSender) -> Self {
        use FocusPart as F;
        let page = adw::PreferencesPage::new();
        let mut switches = Vec::new();
        let new_group = |title: String, description: Option<String>| {
            let group = adw::PreferencesGroup::new();
            group.set_title(&title);
            group.set_description(description.as_deref());
            page.add(&group);
            group
        };

        let group = new_group(
            i18n("Focus Mode"),
            None,
        );
        follow(&group, |group| {
            group.set_description(Some(&if held_is_default(Shortcut::Run(Command::FocusMode)) {
                i18n("While it is on, the message list and the reader follow this page in place of their own settings. Ctrl+Shift+F or the main menu turns it on.")
            } else {
                i18n("While it is on, the message list and the reader follow this page in place of their own settings.")
            }));
        });
        let mut add =
            |group: &adw::PreferencesGroup, part, title: String, subtitle: Option<String>| {
                switch(
                    group,
                    &mut switches,
                    sender,
                    part,
                    &title,
                    subtitle.as_deref(),
                );
            };
        add(&group, F::Enabled, i18n("Focus Mode"), None);
        add(&group, F::StartFocused, i18n("Start in Focus Mode"), None);

        // The sidebar keeps the user's layout and settings; the mode only
        // folds it, to the account rail's strip or the icon rail.
        let group = new_group(i18n("Sidebar"), None);
        add(
            &group,
            F::RailSidebar,
            i18n("Fold the sidebar"),
            Some(i18n("Everything else follows Settings → Sidebar.")),
        );

        let list_group = new_group(i18n("Message List"), None);
        // Set once, here: a combo's selection is never set from the view
        // again, or the two would chase each other.
        let layout = adw::ComboRow::new();
        layout.set_title(&i18n("Layout"));
        layout.set_model(Some(&gtk::StringList::new(&[
            &i18n("Cards"),
            &i18n("Single line"),
            &i18n("Automatic"),
        ])));
        no_truncate(&layout);
        layout.set_selected(list_layout_index(model.focus.layout));
        {
            let sender = sender.clone();
            layout.connect_selected_notify(move |row| {
                sender.input(PrefInput::SetFocusLayout(row.selected()));
            });
        }
        list_group.add(&layout);

        add(
            &list_group,
            F::ColumnHeadings,
            i18n("Show column headings"),
            None,
        );

        let preview = adw::ComboRow::new();
        preview.set_title(&i18n("Preview lines"));
        preview.set_model(Some(&gtk::StringList::new(&[
            &i18n("Off"),
            &i18n("1 line"),
            &i18n("2 lines"),
            &i18n("3 lines"),
        ])));
        no_truncate(&preview);
        preview.set_selected(model.focus.preview_line_count());
        {
            let sender = sender.clone();
            preview.connect_selected_notify(move |row| {
                sender.input(PrefInput::SetFocusPreviewLines(row.selected()));
            });
        }
        list_group.add(&preview);

        add(
            &list_group,
            F::ListHeader,
            i18n("Fold the message list’s header"),
            Some(i18n("Everything but the sidebar toggle goes into ⋯.")),
        );
        add(
            &list_group,
            F::HideAvatars,
            i18n("Hide sender avatars"),
            None,
        );
        add(
            &list_group,
            F::HideSubject,
            i18n("Hide the subject"),
            Some(i18n("Tag chips hide with it.")),
        );
        add(
            &list_group,
            F::TagsBelow,
            i18n("Tags and labels under the text"),
            None,
        );
        add(&list_group, F::HideStars, i18n("Hide stars"), None);
        add(
            &list_group,
            F::HideAttachmentIcons,
            i18n("Hide attachment icons"),
            None,
        );

        let group = new_group(i18n("Reading"), None);
        add(
            &group,
            F::ReaderToolbar,
            i18n("Fold the reading pane’s toolbar"),
            Some(i18n("Every button goes into its ⋯ menu.")),
        );
        add(
            &group,
            F::ReaderView,
            i18n("Reader View"),
            Some(i18n("Open messages in Reader View.")),
        );

        // A mode of its own, with nothing of the above in it.
        let group = new_group(i18n("Magic Focus Mode"), None);
        add(
            &group,
            F::MagicBackdrop,
            i18n("Stars and moving lights"),
            Some(i18n("What is behind the messages. Off, it is plain and still.")),
        );

        let page = Self { page, switches };
        page.update_view(model);
        page
    }

    /// The switches as the mode now has them.
    pub(in crate::ui::preferences) fn update_view(&self, model: &Preferences) {
        for (row, part) in &self.switches {
            row.set_active(model.focus.get(*part));
            // A switch with nothing left to act on, while another has taken
            // its marks away.
            match part {
                FocusPart::TagsBelow => row.set_sensitive(!model.focus.hide_subject),
                FocusPart::ColumnHeadings => {
                    row.set_sensitive(model.focus.layout != ListLayout::Cards);
                }
                _ => {}
            }
        }
    }
}
