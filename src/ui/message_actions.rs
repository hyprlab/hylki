//! The label and icon of each action on a message, as the reader's ⋯ menu
//! in the main window and the pop-out's both show them. One table, so the
//! two menus cannot drift apart. (The list's row menu and the card menu
//! word their entries differently and keep their own.)

use crate::i18n::i18n;
use crate::ui::message_row::RowAction;

/// Whose keys a menu's hints name: a message's own window has no View
/// Source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeysOf {
    Main,
    Popout,
}

/// One entry of a message's ⋯ menu. The two-faced actions (star, spam,
/// read) have one variant per face; the caller picks by the message's
/// state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MessageAction {
    Reply,
    ReplyAll,
    Forward,
    Star,
    RemoveStar,
    Archive,
    Snooze,
    Delete,
    MarkSpam,
    NotSpam,
    MarkRead,
    MarkUnread,
    Tags,
    MoveToInbox,
    MoveTo,
    Find,
    PrintPreview,
}

impl MessageAction {
    /// The entry's text, translated.
    pub(crate) fn label(self) -> String {
        match self {
            Self::Reply => i18n("Reply"),
            Self::ReplyAll => i18n("Reply All"),
            Self::Forward => i18n("Forward"),
            Self::Star => i18n("Star"),
            Self::RemoveStar => i18n("Remove Star"),
            Self::Archive => i18n("Archive"),
            Self::Snooze => i18n("Snooze"),
            Self::Delete => i18n("Delete"),
            Self::MarkSpam => i18n("Mark as Spam"),
            Self::NotSpam => i18n("Not Spam"),
            Self::MarkRead => i18n("Mark as Read"),
            Self::MarkUnread => i18n("Mark as Unread"),
            Self::Tags => i18n("Tags"),
            Self::MoveToInbox => i18n("Move to Inbox"),
            Self::MoveTo => i18n("Move To…"),
            Self::Find => i18n("Find in Message"),
            Self::PrintPreview => i18n("Print Preview"),
        }
    }

    /// The entry's icon, without the `-symbolic` the menus add.
    pub(crate) fn icon(self) -> &'static str {
        match self {
            Self::Reply => "mail-reply-sender",
            Self::ReplyAll => "mail-reply-all",
            Self::Forward => "mail-forward",
            Self::Star => "starred",
            Self::RemoveStar => "hylki-non-starred",
            Self::Archive => "mail-archive",
            Self::Snooze => "alarm",
            Self::Delete => "user-trash",
            Self::MarkSpam => "mail-mark-junk",
            Self::NotSpam => "mail-mark-notjunk",
            Self::MarkRead => "hylki-mail-read",
            Self::MarkUnread => "mail-unread",
            Self::Tags => "tag-outline",
            Self::MoveToInbox => "mail-inbox",
            Self::MoveTo => "folder",
            Self::Find => "loupe-with-arrow",
            Self::PrintPreview => "printer",
        }
    }
}

impl MessageAction {
    /// The keys for an action of the row and card menus, as [`Self::keys`].
    /// `unread` picks the face of the read toggle.
    pub(crate) fn row_keys(
        action: RowAction,
        unread: bool,
        window: KeysOf,
    ) -> Option<&'static str> {
        use crate::ui::keymap::{Command, Shortcut as S};
        match (action, window) {
            (RowAction::ViewSource, KeysOf::Main) => held(S::Run(Command::ViewSource)),
            _ => Self::of_row(action, unread)?.keys(),
        }
    }

    fn of_row(action: RowAction, unread: bool) -> Option<Self> {
        Some(match action {
            RowAction::Reply => Self::Reply,
            RowAction::ReplyAll => Self::ReplyAll,
            RowAction::Forward => Self::Forward,
            RowAction::ToggleStar => Self::Star,
            RowAction::ToggleRead if unread => Self::MarkRead,
            RowAction::ToggleRead => Self::MarkUnread,
            RowAction::Spam => Self::MarkSpam,
            RowAction::NotSpam => Self::NotSpam,
            RowAction::Archive => Self::Archive,
            RowAction::Delete => Self::Delete,
            RowAction::MoveToInbox => Self::MoveToInbox,
            _ => return None,
        })
    }

    /// The keys that do the same, with the keys Settings has
    /// on and the changes made there (#803), as a GTK accelerator for a
    /// menu to show beside the entry. While single keys are on, the single
    /// key is named over its Ctrl twin.
    pub(crate) fn keys(self) -> Option<&'static str> {
        use crate::ui::keymap::{Command, Shortcut as S};
        match self {
            Self::Delete => return Some("Delete"),
            Self::Find => return held(S::Search),
            Self::PrintPreview => return held(S::Run(Command::PrintPreview)),
            _ => {}
        }
        // The actions that do it, the closest first: a key that only
        // marks read beats the one that toggles.
        let actions: &[S] = match self {
            Self::Reply => &[S::Reply],
            Self::ReplyAll => &[S::ReplyAll],
            Self::Forward => &[S::Forward],
            Self::Star | Self::RemoveStar => &[S::Star],
            Self::Archive => &[S::Archive],
            Self::Snooze => &[S::Snooze],
            Self::MarkSpam | Self::NotSpam => &[S::Spam],
            Self::MarkRead => &[S::MarkRead(true), S::ToggleRead],
            Self::MarkUnread => &[S::MarkRead(false), S::ToggleRead],
            Self::Tags => &[S::Label],
            Self::MoveTo => &[S::MoveTo],
            _ => &[],
        };
        let single = crate::ui::keymap::scheme().and_then(|scheme| {
            actions
                .iter()
                .find_map(|a| crate::ui::keymap::first_key(scheme, *a))
                .map(crate::ui::keymap::accel)
        });
        single.or_else(|| actions.iter().find_map(|a| held(*a)))
    }
}

/// The key of `action` held with Ctrl or Alt, as a GTK accelerator.
fn held(action: crate::ui::keymap::Shortcut) -> Option<&'static str> {
    crate::ui::keymap::held_key(action).map(crate::ui::keymap::held_accel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::keymap::{gmail_shortcut_for, set_key_mode, shortcut_for, Shortcut};

    /// The single key a hint names, as the key handler receives it (GTK's
    /// own parser wants a display).
    fn pressed(accel: &str) -> (gtk::gdk::Key, bool) {
        let (shift, name) = match accel.strip_prefix("<Shift>") {
            Some(name) => (true, name),
            None => (false, accel),
        };
        assert!(!name.starts_with('<'), "{accel} is not a single key");
        let key = gtk::gdk::Key::from_name(name).unwrap();
        (if shift { key.to_upper() } else { key }, shift)
    }

    /// Every single key a menu names does that entry's action.
    #[test]
    fn hints_name_the_keys_that_act() {
        use MessageAction as A;
        let cases: [(A, Option<Shortcut>, Option<Shortcut>); 13] = [
            (A::Reply, Some(Shortcut::Reply), Some(Shortcut::Reply)),
            (
                A::ReplyAll,
                Some(Shortcut::ReplyAll),
                Some(Shortcut::ReplyAll),
            ),
            (A::Forward, Some(Shortcut::Forward), Some(Shortcut::Forward)),
            (A::Star, Some(Shortcut::Star), Some(Shortcut::Star)),
            (A::RemoveStar, Some(Shortcut::Star), Some(Shortcut::Star)),
            (A::Archive, Some(Shortcut::Archive), Some(Shortcut::Archive)),
            (A::Snooze, Some(Shortcut::Snooze), Some(Shortcut::Snooze)),
            (A::MarkSpam, Some(Shortcut::Spam), Some(Shortcut::Spam)),
            (
                A::MarkRead,
                Some(Shortcut::ToggleRead),
                Some(Shortcut::MarkRead(true)),
            ),
            (
                A::MarkUnread,
                Some(Shortcut::ToggleRead),
                Some(Shortcut::MarkRead(false)),
            ),
            (A::Tags, None, Some(Shortcut::Label)),
            (A::MoveTo, None, Some(Shortcut::MoveTo)),
            (A::MoveToInbox, None, None),
        ];
        for (gmail, map) in [
            (
                false,
                shortcut_for as fn(gtk::gdk::Key, bool) -> Option<Shortcut>,
            ),
            (true, gmail_shortcut_for),
        ] {
            set_key_mode(true, gmail);
            for (action, single, in_gmail) in cases {
                let want = if gmail { in_gmail } else { single };
                let got = action
                    .keys()
                    .map(pressed)
                    .and_then(|(key, shift)| map(key, shift));
                assert_eq!(got, want, "{action:?}, Gmail keys {gmail}");
            }
        }
        // Without single keys: only what works without them.
        set_key_mode(false, true);
        assert_eq!(A::Reply.keys(), Some("<Control>r"));
        assert_eq!(A::Archive.keys(), None);
        assert_eq!(A::Delete.keys(), Some("Delete"));
    }

    /// A key changed in Settings is the one the menus name (#803).
    #[test]
    fn hints_follow_a_change() {
        use crate::ui::keymap::{assign, bindings, held_assign, Combo, Scheme};
        set_key_mode(true, false);
        let mark_read = bindings(Scheme::Hylki)
            .find(|b| b.id == "mark-read")
            .unwrap();
        assign(Scheme::Hylki, mark_read, gtk::gdk::Key::r);
        assert_eq!(MessageAction::MarkRead.keys(), Some("r"));
        // Unread still toggles with m, and Reply is left its Ctrl key.
        assert_eq!(MessageAction::MarkUnread.keys(), Some("m"));
        assert_eq!(MessageAction::Reply.keys(), Some("<Control>r"));
        // Given another held key, and an action that came with none.
        for (id, key) in [("reply", "<Control>y"), ("forward", "<Alt>f")] {
            let binding = bindings(Scheme::Hylki).find(|b| b.id == id).unwrap();
            held_assign(binding, Combo::parse(key).unwrap());
        }
        assert_eq!(MessageAction::Reply.keys(), Some("<Control>y"));
        set_key_mode(false, false);
        assert_eq!(MessageAction::Forward.keys(), Some("<Alt>f"));
        crate::ui::keymap::set_key_changes(Default::default());
    }
}
