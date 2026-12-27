//! What the command palette offers for the keys that have no entry of their
//! own in `command_palette_entries`, and the key it shows beside each.

use adw::prelude::*;
use relm4::prelude::*;

use crate::i18n::{i18n, i18n_f, i18n_noop};
use crate::models::FolderKind;
use crate::ui::command_palette::Entry;
use crate::ui::keymap::{
    first_key, held_key, label, scheme, tag_key, Command, Scheme, Shortcut, WindowCompose,
};
use crate::ui::message_list::CheckFilter;

use super::{AppModel, AppMsg};

/// When an action has something to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum When {
    Always,
    /// The message list is on show.
    List,
    /// It is, and its conversations open out.
    Folding,
    /// A message is open.
    Reading,
    /// A conversation of several messages is.
    Conversation,
    /// Messages are open or selected.
    Acting,
    /// They are, and there are tags.
    Tags,
    /// A message was read before this one.
    ReadBefore,
    /// Console mode is on in Settings.
    Console,
}

/// The actions, in the order the palette lists them.
const MORE: &[(Shortcut, &str, When)] = &[
    (Shortcut::NextMessage, i18n_noop("Next Message"), When::List),
    (Shortcut::PrevMessage, i18n_noop("Previous Message"), When::List),
    (Shortcut::OpenMessage, i18n_noop("Open the Selected Message"), When::Reading),
    (Shortcut::BackToList, i18n_noop("Back to the Message List"), When::Reading),
    (Shortcut::NextInThread, i18n_noop("Next Message in the Conversation"), When::Conversation),
    (Shortcut::PrevInThread, i18n_noop("Previous Message in the Conversation"), When::Conversation),
    (Shortcut::FoldAll(false), i18n_noop("Expand Every Message of the Conversation"), When::Conversation),
    (Shortcut::FoldAll(true), i18n_noop("Collapse Every Message of the Conversation"), When::Conversation),
    (Shortcut::OpenConversations(true), i18n_noop("Open Every Conversation in the List"), When::Folding),
    (Shortcut::OpenConversations(false), i18n_noop("Fold Every Conversation in the List"), When::Folding),
    (Shortcut::Run(Command::SwitchBack), i18n_noop("Switch to the Message Read Before"), When::ReadBefore),
    (Shortcut::InWindow(WindowCompose::New), i18n_noop("New Message in a Window"), When::Always),
    (Shortcut::InWindow(WindowCompose::Reply), i18n_noop("Reply in a Window"), When::Reading),
    (Shortcut::InWindow(WindowCompose::ReplyAll), i18n_noop("Reply to All in a Window"), When::Reading),
    (Shortcut::InWindow(WindowCompose::Forward), i18n_noop("Forward in a Window"), When::Reading),
    (Shortcut::ArchiveAndStep(1), i18n_noop("Archive and Open the Older Conversation"), When::Acting),
    (Shortcut::ArchiveAndStep(-1), i18n_noop("Archive and Open the Newer Conversation"), When::Acting),
    (Shortcut::MarkRead(true), i18n_noop("Mark as Read"), When::Acting),
    (Shortcut::MarkRead(false), i18n_noop("Mark as Unread"), When::Acting),
    (Shortcut::MarkUnreadFrom, i18n_noop("Mark as Unread from This Message On"), When::Acting),
    (Shortcut::ClearTags, i18n_noop("Remove Every Tag"), When::Tags),
    (Shortcut::ToggleSelect, i18n_noop("Select This Row"), When::List),
    (Shortcut::SelectAll, i18n_noop("Select All"), When::List),
    (Shortcut::SelectNone, i18n_noop("Select None"), When::List),
    (Shortcut::SelectWhere(CheckFilter::Read), i18n_noop("Select Read Conversations"), When::List),
    (Shortcut::SelectWhere(CheckFilter::Unread), i18n_noop("Select Unread Conversations"), When::List),
    (Shortcut::SelectWhere(CheckFilter::Starred), i18n_noop("Select Starred Conversations"), When::List),
    (Shortcut::SelectWhere(CheckFilter::Unstarred), i18n_noop("Select Unstarred Conversations"), When::List),
    (Shortcut::Run(Command::PlainText), i18n_noop("Show Plain or Formatted Text"), When::Reading),
    (Shortcut::Run(Command::RemoteContent), i18n_noop("Load Remote Content"), When::Reading),
    (Shortcut::Run(Command::Zoom(1)), i18n_noop("Zoom In"), When::Reading),
    (Shortcut::Run(Command::Zoom(-1)), i18n_noop("Zoom Out"), When::Reading),
    (Shortcut::Run(Command::Zoom(0)), i18n_noop("Reset Zoom"), When::Reading),
    (Shortcut::Run(Command::Accounts), i18n_noop("Show or Hide the Accounts"), When::Always),
    (Shortcut::Run(Command::ComposeButton), i18n_noop("Show or Hide the New Message Button"), When::Always),
    (Shortcut::Run(Command::StatusBar), i18n_noop("Show or Hide the Status Bar"), When::Always),
    (Shortcut::Run(Command::ClassicLayout), i18n_noop("Turn the Classic Layout On or Off"), When::Always),
    (Shortcut::Run(Command::Fullscreen), i18n_noop("Turn Fullscreen On or Off"), When::Always),
    (Shortcut::Run(Command::Console), i18n_noop("Console"), When::Console),
];

/// The key of `action` as the palette shows it: one held with Ctrl or Alt,
/// else its single key while those are on. Empty with none.
pub(super) fn key_of(action: Shortcut) -> String {
    let gmail = scheme() == Some(Scheme::Gmail);
    let fixed = match action {
        Shortcut::SelectAll => "Ctrl+A",
        Shortcut::ClearTags if scheme().is_some() => "0",
        Shortcut::SelectNone if gmail => "*  n",
        Shortcut::SelectWhere(CheckFilter::Read) if gmail => "*  r",
        Shortcut::SelectWhere(CheckFilter::Unread) if gmail => "*  u",
        Shortcut::SelectWhere(CheckFilter::Starred) if gmail => "*  s",
        Shortcut::SelectWhere(CheckFilter::Unstarred) if gmail => "*  t",
        _ => "",
    };
    if !fixed.is_empty() {
        return fixed.to_string();
    }
    held_key(action)
        .map(|k| k.label())
        .or_else(|| first_key(scheme()?, action).map(label))
        .unwrap_or_default()
}

/// Gmail's keys for a merged view, while they are on.
pub(super) fn view_key(kind: FolderKind) -> &'static str {
    if scheme() != Some(Scheme::Gmail) {
        return "";
    }
    match kind {
        FolderKind::Inbox => "g  i",
        FolderKind::Starred => "g  s",
        FolderKind::Sent => "g  t",
        FolderKind::Drafts => "g  d",
        FolderKind::Archive => "g  a",
        _ => "",
    }
}

/// Gmail's key for Contacts, while they are on.
pub(super) fn contacts_key() -> &'static str {
    if scheme() == Some(Scheme::Gmail) {
        "g  c"
    } else {
        ""
    }
}

impl AppModel {
    fn applies(&self, when: When) -> bool {
        let mail = !(self.showing_contacts
            || self.showing_calendar
            || self.showing_gallery
            || self.showing_outbox);
        match when {
            When::Always => true,
            When::List => mail,
            When::Folding => mail && self.threading && self.thread_expansion,
            When::Reading => mail && self.reply_target().is_some(),
            When::Conversation => mail && self.current_thread.len() > 1,
            When::Acting => mail && self.acts_on_selection(),
            When::Tags => mail && self.acts_on_selection() && !self.tags.is_empty(),
            When::ReadBefore => self.read_history.can_go_back(),
            When::Console => self.console_mode,
        }
    }

    /// The entries above that apply now, a tag to add or remove for each of
    /// the tags, and closing the window.
    pub(super) fn more_palette_entries(&self, sender: &ComponentSender<Self>) -> Vec<Entry> {
        let action = i18n("Action");
        let entry = |title: String, key: String, run: Box<dyn Fn()>| Entry {
            title,
            detail: action.clone(),
            key,
            action: true,
            run,
        };
        let mut out: Vec<Entry> = MORE
            .iter()
            .filter(|(_, _, when)| self.applies(*when))
            .map(|&(shortcut, title, _)| {
                let s = sender.input_sender().clone();
                entry(
                    i18n(title),
                    key_of(shortcut),
                    Box::new(move || s.emit(AppMsg::Shortcut(shortcut))),
                )
            })
            .collect();
        if self.applies(When::Tags) {
            for (i, tag) in self.tags.iter().enumerate() {
                let s = sender.input_sender().clone();
                let keyword = tag.keyword.clone();
                out.push(entry(
                    i18n_f("Add or Remove Tag: {name}", &[("name", &tag.name)]),
                    tag_key(i).unwrap_or_default().to_string(),
                    Box::new(move || s.emit(AppMsg::ToggleTagCurrent(keyword.clone()))),
                ));
            }
        }
        // Asked from a window of its own, a message's or a composer's, the
        // one to close would not be this one.
        if self.window.is_active() {
            let window = self.window.clone();
            out.push(entry(
                i18n("Close Window"),
                "Ctrl+W".to_string(),
                Box::new(move || window.close()),
            ));
        }
        out.push(entry(
            i18n("Quit"),
            "Ctrl+Q".to_string(),
            Box::new(|| relm4::main_application().activate_action("quit", None)),
        ));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{KeyChanges, ReadingPane};
    use crate::ui::keymap::{bindings, set_key_changes, set_key_mode};

    /// Those with an entry in `command_palette_entries`.
    const OWN: &[Shortcut] = &[
        Shortcut::Search,
        Shortcut::RecentlyRead,
        Shortcut::Reply,
        Shortcut::ReplyAll,
        Shortcut::Forward,
        Shortcut::Archive,
        Shortcut::Snooze,
        Shortcut::Delete,
        Shortcut::DeleteForever,
        Shortcut::Spam,
        Shortcut::Star,
        Shortcut::ToggleRead,
        Shortcut::MoveTo,
        Shortcut::Label,
        Shortcut::Undo,
        Shortcut::Compose,
        Shortcut::Refresh,
        Shortcut::Shortcuts,
        Shortcut::Run(Command::GoBack),
        Shortcut::Run(Command::GoForward),
        Shortcut::Run(Command::ViewSource),
        Shortcut::Run(Command::ApplyFilters),
        Shortcut::Run(Command::Print),
        Shortcut::Run(Command::PrintPreview),
        Shortcut::Run(Command::NewFromTemplate),
        Shortcut::Run(Command::Settings),
        Shortcut::Run(Command::OpenFile),
        Shortcut::Run(Command::Grouping),
        Shortcut::Run(Command::Sidebar),
        Shortcut::Run(Command::FocusMode),
        Shortcut::Run(Command::Pane(ReadingPane::Right)),
        Shortcut::Run(Command::Pane(ReadingPane::Below)),
        Shortcut::Run(Command::Pane(ReadingPane::Off)),
        Shortcut::Run(Command::DayPanel),
        Shortcut::Run(Command::TaskPanel),
    ];

    /// Those that mean nothing there: the palette itself, and Gmail's
    /// cursor, which only the keyboard moves.
    const LEFT_OUT: &[Shortcut] = &[
        Shortcut::Run(Command::Palette(false)),
        Shortcut::Run(Command::Palette(true)),
        Shortcut::MoveCursor(1),
        Shortcut::MoveCursor(-1),
        Shortcut::OpenCursor,
    ];

    #[test]
    fn every_shortcut_is_in_the_palette() {
        // Gmail's scheme offers every action there is.
        for b in bindings(Scheme::Gmail) {
            let places = usize::from(OWN.contains(&b.action))
                + usize::from(LEFT_OUT.contains(&b.action))
                + MORE.iter().filter(|(a, _, _)| *a == b.action).count();
            assert_eq!(places, 1, "{} is in {places} of the lists", b.id);
        }
    }

    #[test]
    fn the_palette_names_the_key_that_works() {
        set_key_changes(KeyChanges::default());
        let filters = Shortcut::Run(Command::ApplyFilters);
        set_key_mode(false, false);
        assert_eq!(key_of(filters), "Ctrl+Y");
        assert_eq!(key_of(Shortcut::Archive), "");
        assert_eq!(key_of(Shortcut::ClearTags), "");
        set_key_mode(true, false);
        assert_eq!(key_of(filters), "Ctrl+Y");
        assert_eq!(key_of(Shortcut::Reply), "Ctrl+R");
        assert_eq!(key_of(Shortcut::Archive), "a");
        assert_eq!(key_of(Shortcut::SelectNone), "");
        assert_eq!(view_key(FolderKind::Inbox), "");
        set_key_mode(true, true);
        assert_eq!(key_of(Shortcut::Archive), "e");
        assert_eq!(key_of(Shortcut::SelectNone), "*  n");
        assert_eq!(view_key(FolderKind::Inbox), "g  i");
        set_key_mode(false, false);
    }
}
