//! The keys as data (#803): every action a key can run, its default single
//! keys under Hylki's scheme and under Gmail's, its default keys held with
//! Ctrl or Alt (`held`), and the changes made in Settings on top. The windows' key handlers, the menus' hints, the
//! Ctrl+? list and the Settings editor all read this one table, so they
//! cannot disagree about which key does what.

use std::cell::RefCell;
use std::collections::BTreeMap;

use gtk::gdk::Key;
use gtk::glib::translate::IntoGlib;

use super::{Command, Shortcut, WindowCompose};
use crate::config::{KeyChanges, ReadingPane};
use crate::i18n::{i18n, i18n_noop};

/// Which defaults the single keys start from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scheme {
    Hylki,
    Gmail,
}

/// The sections of the Ctrl+? list and of the Settings editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    Move,
    Act,
    Write,
    Other,
}

impl Group {
    pub(crate) const ALL: [Group; 4] = [Group::Move, Group::Act, Group::Write, Group::Other];

    /// The heading, untranslated.
    pub(crate) fn title(self) -> &'static str {
        match self {
            Group::Move => i18n_noop("Move around"),
            Group::Act => i18n_noop("Act on a message"),
            Group::Write => i18n_noop("Writing"),
            Group::Other => i18n_noop("Everything else"),
        }
    }
}

/// One action a key can run.
pub(crate) struct Binding {
    /// The stable name `privacy.toml` keeps a change under.
    pub(crate) id: &'static str,
    pub(crate) action: Shortcut,
    pub(crate) group: Group,
    title: &'static str,
    gmail_title: Option<&'static str>,
    /// `None` where the action means nothing under Hylki's scheme: Gmail's
    /// cursor, which the list draws only with Gmail's keys.
    hylki: Option<&'static [&'static str]>,
    gmail: &'static [&'static str],
    /// Its default keys held with Ctrl or Alt, and function keys, the one
    /// to show first.
    pub(super) held: &'static [&'static str],
    /// The GTK action its held keys are accelerators of; without one the
    /// window's own handlers run them.
    pub(super) accel_action: Option<&'static str>,
    /// The action its menu entry runs, where that is not `accel_action`.
    pub(super) menu_action: Option<&'static str>,
    /// The keys that do the same and that no setting changes, for the
    /// Ctrl+? list: under Hylki's scheme, then under Gmail's.
    also: (&'static str, &'static str),
}

const fn b(id: &'static str, action: Shortcut, group: Group, title: &'static str) -> Binding {
    Binding {
        id,
        action,
        group,
        title,
        gmail_title: None,
        hylki: Some(&[]),
        gmail: &[],
        held: &[],
        accel_action: None,
        menu_action: None,
        also: ("", ""),
    }
}

/// An action whose held keys are GTK accelerators of `accel_action`.
const fn acc(
    id: &'static str,
    command: Command,
    group: Group,
    title: &'static str,
    accel_action: &'static str,
) -> Binding {
    Binding {
        accel_action: Some(accel_action),
        ..b(id, Shortcut::Run(command), group, title)
    }
}

/// Every action, in the order the lists show them.
static BINDINGS: &[Binding] = &[
    // Move around.
    Binding {
        hylki: Some(&["j"]),
        also: ("↓", "↓"),
        ..b("next-message", Shortcut::NextMessage, Group::Move, i18n_noop("Next message"))
    },
    Binding {
        hylki: Some(&["k"]),
        also: ("↑", "↑"),
        ..b("previous-message", Shortcut::PrevMessage, Group::Move, i18n_noop("Previous message"))
    },
    Binding {
        hylki: None,
        gmail: &["j"],
        ..b("cursor-down", Shortcut::MoveCursor(1), Group::Move, i18n_noop("Move down the list without opening"))
    },
    Binding {
        hylki: None,
        gmail: &["k"],
        ..b("cursor-up", Shortcut::MoveCursor(-1), Group::Move, i18n_noop("Move up the list without opening"))
    },
    Binding {
        hylki: None,
        gmail: &["o"],
        also: ("", "Enter"),
        ..b("open-cursor", Shortcut::OpenCursor, Group::Move, i18n_noop("Open the message the cursor is on"))
    },
    Binding {
        hylki: Some(&["l"]),
        also: ("→", ""),
        ..b("open-message", Shortcut::OpenMessage, Group::Move, i18n_noop("Open the selected message"))
    },
    Binding {
        gmail_title: Some(i18n_noop("Close the conversation, back to the list")),
        hylki: Some(&["h", "u"]),
        gmail: &["u"],
        also: ("←  or  Esc", "Esc"),
        ..b("back-to-list", Shortcut::BackToList, Group::Move, i18n_noop("Back to the message list"))
    },
    Binding {
        hylki: Some(&["w"]),
        gmail: &["n"],
        ..b("next-in-conversation", Shortcut::NextInThread, Group::Move, i18n_noop("Next message in the conversation"))
    },
    Binding {
        hylki: Some(&["b"]),
        gmail: &["p"],
        ..b("previous-in-conversation", Shortcut::PrevInThread, Group::Move, i18n_noop("Previous message in the conversation"))
    },
    Binding {
        gmail: &["semicolon"],
        ..b("expand-all", Shortcut::FoldAll(false), Group::Move, i18n_noop("Expand every message of the conversation"))
    },
    Binding {
        gmail: &["colon"],
        ..b("collapse-all", Shortcut::FoldAll(true), Group::Move, i18n_noop("Collapse every message of the conversation"))
    },
    // As Thunderbird has them (#820). Gmail's * starts a two-key shortcut.
    Binding {
        hylki: Some(&["asterisk"]),
        ..b("open-conversations", Shortcut::OpenConversations(true), Group::Move, i18n_noop("Open every conversation in the list"))
    },
    Binding {
        hylki: Some(&["backslash"]),
        ..b("fold-conversations", Shortcut::OpenConversations(false), Group::Move, i18n_noop("Fold every conversation in the list"))
    },
    Binding {
        hylki: Some(&["slash"]),
        gmail: &["slash"],
        held: &["<Control>f"],
        accel_action: Some("win.find"),
        ..b("search", Shortcut::Search, Group::Move, i18n_noop("Search"))
    },
    // The messages read before (#824).
    Binding {
        held: &["<Alt>Left"],
        ..b("go-back", Shortcut::Run(Command::GoBack), Group::Move, i18n_noop("Go back to the message read before"))
    },
    Binding {
        held: &["<Alt>Right"],
        ..b("go-forward", Shortcut::Run(Command::GoForward), Group::Move, i18n_noop("Go forward again"))
    },
    Binding {
        held: &["<Control>Tab"],
        ..b("switch-back", Shortcut::Run(Command::SwitchBack), Group::Move, i18n_noop("Switch to the message read before, and back"))
    },
    // H for history, as in browsers.
    Binding {
        held: &["<Control>h", "<Control><Shift>Tab"],
        ..b("recently-read", Shortcut::RecentlyRead, Group::Move, i18n_noop("Recently Read"))
    },
    // Act on a message.
    Binding {
        hylki: Some(&["r"]),
        gmail: &["r"],
        held: &["<Control>r"],
        ..b("reply", Shortcut::Reply, Group::Act, i18n_noop("Reply"))
    },
    Binding {
        hylki: Some(&["R"]),
        gmail: &["a"],
        held: &["<Control><Shift>r"],
        ..b("reply-all", Shortcut::ReplyAll, Group::Act, i18n_noop("Reply to all"))
    },
    Binding {
        hylki: Some(&["f"]),
        gmail: &["f"],
        ..b("forward", Shortcut::Forward, Group::Act, i18n_noop("Forward"))
    },
    Binding {
        gmail: &["R"],
        ..b("reply-in-window", Shortcut::InWindow(WindowCompose::Reply), Group::Act, i18n_noop("Reply in a window"))
    },
    Binding {
        gmail: &["A"],
        ..b("reply-all-in-window", Shortcut::InWindow(WindowCompose::ReplyAll), Group::Act, i18n_noop("Reply to all in a window"))
    },
    Binding {
        gmail: &["F"],
        ..b("forward-in-window", Shortcut::InWindow(WindowCompose::Forward), Group::Act, i18n_noop("Forward in a window"))
    },
    Binding {
        gmail_title: Some(i18n_noop("Archive the conversation")),
        hylki: Some(&["a"]),
        gmail: &["e"],
        ..b("archive", Shortcut::Archive, Group::Act, i18n_noop("Archive"))
    },
    Binding {
        gmail: &["bracketright", "braceright"],
        ..b("archive-open-older", Shortcut::ArchiveAndStep(1), Group::Act, i18n_noop("Archive the conversation and open the older one"))
    },
    Binding {
        gmail: &["bracketleft", "braceleft"],
        ..b("archive-open-newer", Shortcut::ArchiveAndStep(-1), Group::Act, i18n_noop("Archive the conversation and open the newer one"))
    },
    Binding {
        hylki: Some(&["z"]),
        gmail: &["b"],
        ..b("snooze", Shortcut::Snooze, Group::Act, i18n_noop("Snooze"))
    },
    Binding {
        hylki: Some(&["d"]),
        gmail: &["numbersign"],
        also: ("Delete", "Delete"),
        ..b("delete", Shortcut::Delete, Group::Act, i18n_noop("Delete"))
    },
    Binding {
        hylki: Some(&["D"]),
        also: ("Shift+Delete", "Shift+Delete"),
        ..b("delete-forever", Shortcut::DeleteForever, Group::Act, i18n_noop("Delete permanently, without going to Trash"))
    },
    Binding {
        hylki: Some(&["exclam"]),
        gmail: &["exclam"],
        ..b("spam", Shortcut::Spam, Group::Act, i18n_noop("Mark as spam"))
    },
    Binding {
        hylki: Some(&["s"]),
        gmail: &["s"],
        ..b("star", Shortcut::Star, Group::Act, i18n_noop("Star or remove star"))
    },
    Binding {
        hylki: Some(&["m"]),
        ..b("toggle-read", Shortcut::ToggleRead, Group::Act, i18n_noop("Mark as read or unread"))
    },
    Binding {
        gmail_title: Some(i18n_noop("Mark the conversation as read")),
        gmail: &["I"],
        ..b("mark-read", Shortcut::MarkRead(true), Group::Act, i18n_noop("Mark as read"))
    },
    Binding {
        gmail_title: Some(i18n_noop("Mark the conversation as unread and close it")),
        gmail: &["U"],
        ..b("mark-unread", Shortcut::MarkRead(false), Group::Act, i18n_noop("Mark as unread"))
    },
    Binding {
        gmail_title: Some(i18n_noop("Mark as unread from this message on and close it")),
        gmail: &["underscore"],
        ..b("mark-unread-from-here", Shortcut::MarkUnreadFrom, Group::Act, i18n_noop("Mark as unread from this message on"))
    },
    Binding {
        gmail_title: Some(i18n_noop("Select this row without opening it")),
        hylki: Some(&["x"]),
        gmail: &["x"],
        ..b("select-row", Shortcut::ToggleSelect, Group::Act, i18n_noop("Select this row (for a bulk action)"))
    },
    Binding {
        gmail: &["v"],
        ..b("move-to", Shortcut::MoveTo, Group::Act, i18n_noop("Move to a folder"))
    },
    Binding {
        gmail: &["l"],
        ..b("tags", Shortcut::Label, Group::Act, i18n_noop("Tags"))
    },
    Binding {
        gmail: &["z"],
        ..b("undo", Shortcut::Undo, Group::Act, i18n_noop("Undo the last action"))
    },
    // Ctrl+U as in other mail apps (#328). No mail app has a key for the
    // plain text; T for text. Ctrl+I is Evolution's (#785). The composer
    // keeps all three for itself.
    Binding {
        held: &["<Control>u"],
        ..b("view-source", Shortcut::Run(Command::ViewSource), Group::Act, i18n_noop("View Source"))
    },
    Binding {
        held: &["<Control><Shift>t"],
        ..b("plain-text", Shortcut::Run(Command::PlainText), Group::Act, i18n_noop("Show the plain text or the formatted text"))
    },
    Binding {
        held: &["<Control>i"],
        ..b("remote-content", Shortcut::Run(Command::RemoteContent), Group::Act, i18n_noop("Load remote content"))
    },
    // Evolution's key (#888). Where text is written it is still redo.
    Binding {
        held: &["<Control>y"],
        ..b("apply-filters", Shortcut::Run(Command::ApplyFilters), Group::Act, i18n_noop("Apply filters to the folder or the selected messages"))
    },
    Binding {
        held: &["<Control>p"],
        ..acc("print", Command::Print, Group::Act, i18n_noop("Print the message you are reading"), "win.print")
    },
    Binding {
        held: &["<Control><Shift>p"],
        ..acc("print-preview", Command::PrintPreview, Group::Act, i18n_noop("Preview before printing"), "win.print-preview")
    },
    // Writing.
    Binding {
        hylki: Some(&["c"]),
        gmail: &["c"],
        held: &["<Control>n"],
        ..b("compose", Shortcut::Compose, Group::Write, i18n_noop("Compose"))
    },
    Binding {
        gmail: &["d"],
        ..b("compose-in-window", Shortcut::InWindow(WindowCompose::New), Group::Write, i18n_noop("Compose in a window"))
    },
    Binding {
        held: &["<Control><Shift>n"],
        ..b("new-from-template", Shortcut::Run(Command::NewFromTemplate), Group::Write, i18n_noop("New message from a template"))
    },
    // Everything else.
    Binding {
        gmail: &["N"],
        held: &["F5"],
        accel_action: Some("app.refresh"),
        ..b("check-mail", Shortcut::Refresh, Group::Other, i18n_noop("Check for new mail"))
    },
    Binding {
        hylki: Some(&["question"]),
        gmail: &["question"],
        also: ("Ctrl+?  or  F1", "Ctrl+?  or  F1"),
        ..b("keyboard-shortcuts", Shortcut::Shortcuts, Group::Other, i18n_noop("Show the keyboard shortcuts"))
    },
    Binding {
        held: &["<Control>k"],
        ..b("command-palette", Shortcut::Run(Command::Palette(false)), Group::Other, i18n_noop("Command palette: search actions, folders and tags"))
    },
    Binding {
        held: &["<Control><Shift>k"],
        ..b("command-palette-actions", Shortcut::Run(Command::Palette(true)), Group::Other, i18n_noop("Command palette, actions only"))
    },
    Binding {
        held: &["<Control>comma"],
        ..acc("settings", Command::Settings, Group::Other, i18n_noop("Settings"), "win.accounts")
    },
    Binding {
        held: &["<Control>o"],
        ..acc("open-message-file", Command::OpenFile, Group::Other, i18n_noop("Open a message or mbox file"), "win.open-message-file")
    },
    // T for threads (PR #834).
    Binding {
        held: &["<Control>t"],
        ..b("group-conversations", Shortcut::Run(Command::Grouping), Group::Other, i18n_noop("Turn conversation grouping on or off"))
    },
    // GNOME's key for a sidebar (Files, Text Editor, Builder).
    Binding {
        held: &["F9"],
        ..acc("sidebar", Command::Sidebar, Group::Other, i18n_noop("Collapse or expand the sidebar"), "app.toggle-sidebar")
    },
    // Thunderbird's Attach, Bcc and Cc in a composer (#490, #491), so these
    // three have an action of their own that asks where the focus is
    // (AppMsg::ComposerKey). The menus keep the real one, so a click there
    // never reaches a composer that had the focus before.
    Binding {
        held: &["<Control><Shift>a"],
        menu_action: Some("app.show-accounts"),
        ..acc("show-accounts", Command::Accounts, Group::Other, i18n_noop("Show or hide the accounts in the sidebar"), "app.accounts-key")
    },
    Binding {
        held: &["<Control><Shift>b"],
        menu_action: Some("app.compose-button"),
        ..acc("compose-button", Command::ComposeButton, Group::Other, i18n_noop("Show or hide the New Message button"), "app.compose-button-key")
    },
    Binding {
        held: &["<Control><Shift>c"],
        menu_action: Some("win.console"),
        ..acc("console", Command::Console, Group::Other, i18n_noop("Show the console (when Console mode is on in Settings)"), "app.console-key")
    },
    // L for Layout, the menu it is in.
    Binding {
        held: &["<Control><Shift>l"],
        ..acc("classic-layout", Command::ClassicLayout, Group::Other, i18n_noop("Turn the classic layout on or off"), "app.classic-layout")
    },
    Binding {
        held: &["<Control><Shift>f"],
        ..acc("focus-mode", Command::FocusMode, Group::Other, i18n_noop("Turn Focus Mode on or off"), "app.focus-mode")
    },
    Binding {
        held: &["F11"],
        ..acc("fullscreen", Command::Fullscreen, Group::Other, i18n_noop("Turn fullscreen on or off"), "win.fullscreen")
    },
    // #475.
    Binding {
        held: &["<Control><Alt>1"],
        ..acc("pane-right", Command::Pane(ReadingPane::Right), Group::Other, i18n_noop("Show Reading Pane on the Right"), "app.reading-pane::right")
    },
    Binding {
        held: &["<Control><Alt>2"],
        ..acc("pane-below", Command::Pane(ReadingPane::Below), Group::Other, i18n_noop("Show Reading Pane Below the List"), "app.reading-pane::below")
    },
    Binding {
        held: &["<Control><Alt>3"],
        ..acc("pane-off", Command::Pane(ReadingPane::Off), Group::Other, i18n_noop("Hide Reading Pane"), "app.reading-pane::off")
    },
    Binding {
        held: &["<Control><Shift>d"],
        ..acc("day-panel", Command::DayPanel, Group::Other, i18n_noop("Show or hide the day panel"), "app.day-panel")
    },
    // O for to-do, the letters of "task" being taken (#783).
    Binding {
        held: &["<Control><Shift>o"],
        ..acc("task-panel", Command::TaskPanel, Group::Other, i18n_noop("Show or hide the task panel"), "app.task-panel")
    },
    // The = key stands in for + on layouts where + needs Shift, and the
    // keypad's keys count too, as in every browser.
    Binding {
        held: &["<Control>plus", "<Control>equal", "<Control>KP_Add"],
        ..acc("zoom-in", Command::Zoom(1), Group::Other, i18n_noop("Zoom the message in"), "app.zoom-in")
    },
    Binding {
        held: &["<Control>minus", "<Control>KP_Subtract"],
        ..acc("zoom-out", Command::Zoom(-1), Group::Other, i18n_noop("Zoom the message out"), "app.zoom-out")
    },
    Binding {
        held: &["<Control>0", "<Control>KP_0"],
        ..acc("zoom-reset", Command::Zoom(0), Group::Other, i18n_noop("Reset the message zoom"), "app.zoom-reset")
    },
    Binding {
        held: &["<Control><Shift>s"],
        ..acc("status-bar", Command::StatusBar, Group::Other, i18n_noop("Show the status bar (also: long-press Refresh)"), "win.status-bar")
    },
];

impl Binding {
    /// Its name in the lists, untranslated.
    pub(crate) fn title(&self, scheme: Scheme) -> &'static str {
        match (scheme, self.gmail_title) {
            (Scheme::Gmail, Some(title)) => title,
            _ => self.title,
        }
    }

    fn offered(&self, scheme: Scheme) -> bool {
        scheme == Scheme::Gmail || self.hylki.is_some()
    }

    fn defaults(&self, scheme: Scheme) -> Vec<Key> {
        let names = match scheme {
            Scheme::Hylki => self.hylki.unwrap_or(&[]),
            Scheme::Gmail => self.gmail,
        };
        names.iter().filter_map(|n| Key::from_name(*n)).collect()
    }

    /// The single keys that run it now.
    pub(crate) fn keys(&self, scheme: Scheme) -> Vec<Key> {
        CHANGES.with(|c| match changed(&c.borrow(), scheme).get(self.id) {
            Some(names) => names.iter().filter_map(|n| Key::from_name(n.as_str())).collect(),
            None => self.defaults(scheme),
        })
    }

    /// Whether Settings changed its keys.
    pub(crate) fn is_changed(&self, scheme: Scheme) -> bool {
        self.held_changed() || CHANGES.with(|c| changed(&c.borrow(), scheme).contains_key(self.id))
    }
}

thread_local! {
    /// What Settings changed, kept by the app from start-up on and by
    /// the editor as it changes it.
    pub(super) static CHANGES: RefCell<KeyChanges> = RefCell::new(KeyChanges::default());
    /// Menu accelerators by keyval: menus want a `&'static str`, and there
    /// is one per key ever bound.
    static ACCELS: RefCell<std::collections::HashMap<u32, &'static str>> = Default::default();
}

fn changed(changes: &KeyChanges, scheme: Scheme) -> &BTreeMap<String, Vec<String>> {
    match scheme {
        Scheme::Hylki => &changes.hylki,
        Scheme::Gmail => &changes.gmail,
    }
}

fn changed_mut(changes: &mut KeyChanges, scheme: Scheme) -> &mut BTreeMap<String, Vec<String>> {
    match scheme {
        Scheme::Hylki => &mut changes.hylki,
        Scheme::Gmail => &mut changes.gmail,
    }
}

pub(crate) fn set_key_changes(changes: KeyChanges) {
    CHANGES.with(|c| *c.borrow_mut() = changes);
}

pub(crate) fn key_changes() -> KeyChanges {
    CHANGES.with(|c| c.borrow().clone())
}

/// Every action there is, whichever the scheme.
pub(super) fn all() -> impl Iterator<Item = &'static Binding> {
    BINDINGS.iter()
}

/// The actions a key can be given under `scheme`, in the lists' order.
pub(crate) fn bindings(scheme: Scheme) -> impl Iterator<Item = &'static Binding> {
    BINDINGS.iter().filter(move |b| b.offered(scheme))
}

/// The key as the table holds it: Shift and a letter is the capital.
pub(crate) fn held(key: Key, shift: bool) -> Key {
    if shift && key.to_upper() != key {
        key.to_upper()
    } else {
        key
    }
}

/// The keys no change reaches: the digits toggle tags (#157), and the
/// arrows move as in every list.
fn fixed(scheme: Scheme, key: Key) -> Option<Shortcut> {
    let action = match key {
        Key::_1 | Key::KP_1 => Shortcut::Tag(1),
        Key::_2 | Key::KP_2 => Shortcut::Tag(2),
        Key::_3 | Key::KP_3 => Shortcut::Tag(3),
        Key::_4 | Key::KP_4 => Shortcut::Tag(4),
        Key::_5 | Key::KP_5 => Shortcut::Tag(5),
        Key::_6 | Key::KP_6 => Shortcut::Tag(6),
        Key::_7 | Key::KP_7 => Shortcut::Tag(7),
        Key::_8 | Key::KP_8 => Shortcut::Tag(8),
        Key::_9 | Key::KP_9 => Shortcut::Tag(9),
        Key::_0 | Key::KP_0 => Shortcut::ClearTags,
        Key::Down => Shortcut::NextMessage,
        Key::Up => Shortcut::PrevMessage,
        Key::Right if scheme == Scheme::Hylki => Shortcut::OpenMessage,
        Key::Left if scheme == Scheme::Hylki => Shortcut::BackToList,
        _ => return None,
    };
    Some(action)
}

/// What a key press runs under `scheme`, with Settings' changes.
pub(crate) fn lookup(scheme: Scheme, key: Key, shift: bool) -> Option<Shortcut> {
    let key = held(key, shift);
    fixed(scheme, key).or_else(|| holder(scheme, key).map(|b| b.action))
}

/// The action `key` runs under `scheme`, if a single key of the table.
pub(crate) fn holder(scheme: Scheme, key: Key) -> Option<&'static Binding> {
    bindings(scheme).find(|b| b.keys(scheme).contains(&key))
}

/// The first key that runs `action`, for a menu's hint.
pub(crate) fn first_key(scheme: Scheme, action: Shortcut) -> Option<Key> {
    bindings(scheme)
        .find(|b| b.action == action)
        .and_then(|b| b.keys(scheme).first().copied())
}

/// Why `key` cannot be given to an action under `scheme`, if it cannot.
pub(crate) fn refusal(scheme: Scheme, key: Key) -> Option<String> {
    let c = key.to_unicode();
    if c.is_some_and(|c| c.is_ascii_digit()) {
        return Some(i18n("The number keys add and remove tags."));
    }
    if scheme == Scheme::Gmail && matches!(key, Key::g | Key::asterisk) {
        return Some(i18n("With Gmail keys, g and * start a two-key shortcut."));
    }
    if !c.is_some_and(|c| !c.is_control() && !c.is_whitespace()) {
        return Some(i18n("Only a letter or a symbol can be a single-key shortcut."));
    }
    None
}

/// Give `b` the one key `key`, taking it from any other action.
pub(crate) fn assign(scheme: Scheme, b: &Binding, key: Key) {
    take_from_others(scheme, b, key);
    set_keys(scheme, b, vec![key]);
}

/// Leave `b` without a key.
pub(crate) fn clear(scheme: Scheme, b: &Binding) {
    set_keys(scheme, b, Vec::new());
}

/// Give `b` its default keys back, taking them from any other action.
pub(crate) fn reset(scheme: Scheme, b: &Binding) {
    CHANGES.with(|c| changed_mut(&mut c.borrow_mut(), scheme).remove(b.id));
    for key in b.defaults(scheme) {
        take_from_others(scheme, b, key);
    }
    super::held::held_reset(b);
}

/// Every action of `scheme` back to its default keys, the held ones
/// included.
pub(crate) fn reset_all(scheme: Scheme) {
    CHANGES.with(|c| {
        let mut c = c.borrow_mut();
        changed_mut(&mut c, scheme).clear();
        c.held.clear();
    });
}

pub(crate) fn any_changed(scheme: Scheme) -> bool {
    CHANGES.with(|c| {
        let c = c.borrow();
        !c.held.is_empty() || !changed(&c, scheme).is_empty()
    })
}

fn take_from_others(scheme: Scheme, b: &Binding, key: Key) {
    for other in bindings(scheme).filter(|o| o.id != b.id) {
        let keys = other.keys(scheme);
        if keys.contains(&key) {
            set_keys(scheme, other, keys.into_iter().filter(|k| *k != key).collect());
        }
    }
}

/// Note `keys` for `b`; keys that are its defaults are no change at all.
fn set_keys(scheme: Scheme, b: &Binding, keys: Vec<Key>) {
    CHANGES.with(|c| {
        let mut c = c.borrow_mut();
        let map = changed_mut(&mut c, scheme);
        if keys == b.defaults(scheme) {
            map.remove(b.id);
        } else {
            let names = keys
                .iter()
                .filter_map(|k| k.name().map(|n| n.to_string()))
                .collect();
            map.insert(b.id.to_string(), names);
        }
    });
}

/// The key as a GTK accelerator, for a menu entry or a shortcut label: a
/// capital letter is Shift and the letter.
pub(crate) fn accel(key: Key) -> &'static str {
    ACCELS.with(|a| {
        *a.borrow_mut().entry(key.into_glib()).or_insert_with(|| {
            let name = |k: Key| k.name().map(|n| n.to_string()).unwrap_or_default();
            let text = if key.to_lower() != key {
                format!("<Shift>{}", name(key.to_lower()))
            } else {
                name(key)
            };
            Box::leak(text.into_boxed_str())
        })
    })
}

/// The key as the Ctrl+? list writes it.
pub(crate) fn label(key: Key) -> String {
    let c = key.to_unicode();
    match c {
        Some(c) if key.to_lower() != key => format!("Shift+{c}"),
        Some(c) => c.to_string(),
        None => key.name().map(|n| n.to_string()).unwrap_or_default(),
    }
}

/// The Ctrl+? list's rows for `group`: each action with a key, its single
/// keys first, then the held one and the ones no setting changes.
pub(crate) fn help_rows(scheme: Scheme, group: Group) -> Vec<(String, String)> {
    bindings(scheme)
        .filter(|b| b.group == group)
        .filter_map(|b| {
            let mut keys: Vec<String> = b.keys(scheme).into_iter().map(label).collect();
            keys.extend(b.held().first().map(|k| k.label()));
            let also = match scheme {
                Scheme::Hylki => b.also.0,
                Scheme::Gmail => b.also.1,
            };
            if !also.is_empty() {
                keys.push(also.to_string());
            }
            (!keys.is_empty()).then(|| (keys.join("  or  "), i18n(b.title(scheme))))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn binding(id: &str) -> &'static Binding {
        BINDINGS.iter().find(|b| b.id == id).unwrap()
    }

    #[test]
    fn every_default_key_is_a_key() {
        let mut ids = std::collections::HashSet::new();
        for b in BINDINGS {
            assert!(ids.insert(b.id), "{} twice", b.id);
            for name in b.hylki.unwrap_or(&[]).iter().chain(b.gmail) {
                let key = Key::from_name(*name).unwrap_or_else(|| panic!("{name}"));
                assert!(refusal(Scheme::Hylki, key).is_none(), "{name}");
            }
        }
        // No default key is two actions'.
        for scheme in [Scheme::Hylki, Scheme::Gmail] {
            let mut seen = std::collections::HashSet::new();
            for b in bindings(scheme) {
                for key in b.defaults(scheme) {
                    assert!(seen.insert(key), "{:?} twice under {scheme:?}", key.name());
                }
            }
        }
    }

    #[test]
    fn a_key_moves_to_the_action_it_is_given() {
        set_key_changes(KeyChanges::default());
        // #803: r marks read instead of replying.
        assign(Scheme::Hylki, binding("mark-read"), Key::r);
        assert_eq!(
            lookup(Scheme::Hylki, Key::r, false),
            Some(Shortcut::MarkRead(true))
        );
        assert!(binding("reply").keys(Scheme::Hylki).is_empty());
        assert!(binding("reply").is_changed(Scheme::Hylki));
        // Gmail's keys are their own.
        assert_eq!(lookup(Scheme::Gmail, Key::r, false), Some(Shortcut::Reply));
        // Shift and a letter is the capital, whatever the keyval says.
        assert_eq!(lookup(Scheme::Hylki, Key::r, true), Some(Shortcut::ReplyAll));
        let saved = key_changes();
        assert_eq!(saved.hylki["mark-read"], vec!["r".to_string()]);
        assert!(saved.hylki["reply"].is_empty() && saved.gmail.is_empty());

        // Reply takes its key back, and mark-read loses it again.
        reset(Scheme::Hylki, binding("reply"));
        assert_eq!(lookup(Scheme::Hylki, Key::r, false), Some(Shortcut::Reply));
        assert!(binding("mark-read").keys(Scheme::Hylki).is_empty());
        assert!(!binding("mark-read").is_changed(Scheme::Hylki));
        assert!(!any_changed(Scheme::Hylki));

        clear(Scheme::Hylki, binding("archive"));
        assert_eq!(lookup(Scheme::Hylki, Key::a, false), None);
        reset_all(Scheme::Hylki);
        assert_eq!(lookup(Scheme::Hylki, Key::a, false), Some(Shortcut::Archive));
        // The digits and arrows stay.
        assert_eq!(lookup(Scheme::Hylki, Key::KP_3, false), Some(Shortcut::Tag(3)));
        assert_eq!(lookup(Scheme::Gmail, Key::Down, false), Some(Shortcut::NextMessage));
        assert_eq!(lookup(Scheme::Gmail, Key::Left, false), None);
    }

    #[test]
    fn some_keys_are_not_for_giving() {
        assert!(refusal(Scheme::Hylki, Key::_5).is_some());
        assert!(refusal(Scheme::Hylki, Key::KP_5).is_some());
        assert!(refusal(Scheme::Hylki, Key::space).is_some());
        assert!(refusal(Scheme::Hylki, Key::Left).is_some());
        assert!(refusal(Scheme::Hylki, Key::F5).is_some());
        assert!(refusal(Scheme::Gmail, Key::g).is_some());
        assert!(refusal(Scheme::Gmail, Key::asterisk).is_some());
        assert!(refusal(Scheme::Hylki, Key::g).is_none());
        assert!(refusal(Scheme::Hylki, Key::numbersign).is_none());
    }

    #[test]
    fn keys_read_as_they_are_pressed() {
        assert_eq!(accel(Key::R), "<Shift>r");
        assert_eq!(accel(Key::exclam), "exclam");
        assert_eq!(label(Key::I), "Shift+I");
        assert_eq!(label(Key::numbersign), "#");
    }
}
