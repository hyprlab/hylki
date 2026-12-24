//! Focus Mode and focus.toml.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use super::{config_file, default_on, read_toml, save_plain_toml, ListLayout};

// ---- Focus Mode -----------------------------------------------------------

/// Focus Mode: a distraction-free layout for reading, switched on from the
/// main menu, Ctrl+Shift+F or Settings → Focus Mode. While it is on, these
/// fields decide the look of the message list and the reader, and whether
/// the sidebar folds; the sidebar is otherwise the user's own, in the
/// layout they have. Stored in focus.toml (like the toolbar
/// layout) so the ordinary settings file and its long save call stay as they
/// are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct FocusMode {
    /// The master switch: on, the parts below apply.
    #[serde(default)]
    pub(crate) enabled: bool,
    /// Whether the app opens in Focus Mode. Not a part — it strips nothing
    /// itself, it decides what [`Self::enabled`] starts each launch as, so
    /// the mode is a deliberate choice rather than whatever the last
    /// session happened to leave behind.
    #[serde(default)]
    pub(crate) start_focused: bool,
    /// Magic Focus Mode has stars and moving lights behind its sheets, or a
    /// plain dark room. Kept here with the rest of its page in Settings.
    #[serde(default = "default_on")]
    pub(crate) magic_backdrop: bool,
    /// Every button of the reading pane's toolbar folds into its ⋯ menu.
    #[serde(default = "default_on")]
    pub(crate) reader_toolbar: bool,
    /// The message list's search, filters, count and sort fold into a ⋯
    /// menu; only the sidebar toggle stays.
    #[serde(default = "default_on")]
    pub(crate) list_header: bool,
    /// The message list's sender avatars are hidden.
    #[serde(default = "default_on")]
    pub(crate) hide_avatars: bool,
    /// How many lines of preview text the message list shows, 0 to 3. Unset
    /// in a file saved before this setting: see [`Self::preview_line_count`].
    pub(crate) preview_lines: Option<u32>,
    /// The older switches [`Self::preview_lines`] replaced. Read so a file
    /// that has them keeps its choice, and never written again.
    #[serde(default = "default_on", skip_serializing)]
    pub(crate) one_preview_line: bool,
    #[serde(default = "default_on", skip_serializing)]
    pub(crate) hide_preview: bool,
    /// The message list shows no subject either: the sender, the date and
    /// the row's own marks, and nothing else.
    #[serde(default)]
    pub(crate) hide_subject: bool,
    /// The single-line layout has its column headings.
    #[serde(default)]
    pub(crate) column_headings: bool,
    /// The message list's rows show no star, and no column for it on one line.
    #[serde(default)]
    pub(crate) hide_stars: bool,
    /// The message list's rows show no paperclip, and no column for it on one
    /// line.
    #[serde(default)]
    pub(crate) hide_attachment_icons: bool,
    /// The sidebar folds, in whichever layout the user has: to the account
    /// rail's strip, or to the icon rail in the classic layout. The user's
    /// own choice is untouched: this is on screen for as long as Focus Mode
    /// is, and the sidebar comes back as it was. Everything else about the
    /// sidebar follows Settings → Sidebar.
    #[serde(default = "default_on")]
    pub(crate) rail_sidebar: bool,
    /// Every message opens in Reader View (the switch still works).
    #[serde(default = "default_on")]
    pub(crate) reader_view: bool,
    /// A card's tags and labels go on a line of their own under its text.
    #[serde(default)]
    pub(crate) tags_below: bool,
    /// How the message list lays out a message.
    #[serde(default)]
    pub(crate) layout: ListLayout,
}

/// What a new install starts with, when there is no focus.toml. A file that
/// is already there fills what it lacks from the field attributes above
/// instead, and those stay off for the subject, the stars, the paperclips and
/// the card layout, so an upgrade leaves a look someone has settled on alone.
impl Default for FocusMode {
    fn default() -> Self {
        FocusMode {
            enabled: false,
            start_focused: false,
            magic_backdrop: true,
            reader_toolbar: true,
            list_header: true,
            hide_avatars: true,
            preview_lines: None,
            one_preview_line: true,
            hide_preview: true,
            hide_subject: true,
            column_headings: false,
            hide_stars: true,
            hide_attachment_icons: true,
            rail_sidebar: true,
            reader_view: true,
            tags_below: false,
            layout: ListLayout::Automatic,
        }
    }
}

/// One switch of Focus Mode, for Settings rows that all set the same struct.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FocusPart {
    Enabled,
    /// Not a layout part: the launch switch (see [`FocusMode::start_focused`]).
    /// It rides here so Settings can set it the same way as the rest;
    /// [`FocusMode::active`] is meaningless for it and nothing asks.
    StartFocused,
    /// Not a part either: what Magic Focus Mode has behind its sheets
    /// (see [`FocusMode::magic_backdrop`]).
    MagicBackdrop,
    ReaderToolbar,
    ListHeader,
    HideAvatars,
    HideSubject,
    ColumnHeadings,
    HideStars,
    HideAttachmentIcons,
    RailSidebar,
    ReaderView,
    TagsBelow,
}

impl FocusMode {
    pub(crate) fn get(&self, part: FocusPart) -> bool {
        match part {
            FocusPart::Enabled => self.enabled,
            FocusPart::StartFocused => self.start_focused,
            FocusPart::MagicBackdrop => self.magic_backdrop,
            FocusPart::ReaderToolbar => self.reader_toolbar,
            FocusPart::ListHeader => self.list_header,
            FocusPart::HideAvatars => self.hide_avatars,
            FocusPart::HideSubject => self.hide_subject,
            FocusPart::ColumnHeadings => self.column_headings,
            FocusPart::HideStars => self.hide_stars,
            FocusPart::HideAttachmentIcons => self.hide_attachment_icons,
            FocusPart::RailSidebar => self.rail_sidebar,
            FocusPart::ReaderView => self.reader_view,
            FocusPart::TagsBelow => self.tags_below,
        }
    }

    pub(crate) fn set(&mut self, part: FocusPart, on: bool) {
        match part {
            FocusPart::Enabled => self.enabled = on,
            FocusPart::StartFocused => self.start_focused = on,
            FocusPart::MagicBackdrop => self.magic_backdrop = on,
            FocusPart::ReaderToolbar => self.reader_toolbar = on,
            FocusPart::ListHeader => self.list_header = on,
            FocusPart::HideAvatars => self.hide_avatars = on,
            FocusPart::HideSubject => self.hide_subject = on,
            FocusPart::ColumnHeadings => self.column_headings = on,
            FocusPart::HideStars => self.hide_stars = on,
            FocusPart::HideAttachmentIcons => self.hide_attachment_icons = on,
            FocusPart::RailSidebar => self.rail_sidebar = on,
            FocusPart::ReaderView => self.reader_view = on,
            FocusPart::TagsBelow => self.tags_below = on,
        }
    }

    /// How many lines of preview text the list shows. A file from before the
    /// setting keeps what its switches said; with both off they followed the
    /// list's own setting, whose default is one line.
    pub(crate) fn preview_line_count(&self) -> u32 {
        self.preview_lines
            .map_or_else(|| u32::from(!self.hide_preview), |lines| lines.min(3))
    }

    /// This with its preview lines written out. The older switches are not
    /// saved, so a file from before them would lose what they said.
    fn with_preview_lines_set(&self) -> Self {
        Self {
            preview_lines: Some(self.preview_line_count()),
            ..*self
        }
    }

    /// Whether `part` is in force: Focus Mode is on and the part is ticked.
    pub(crate) fn active(&self, part: FocusPart) -> bool {
        self.enabled && self.get(part)
    }
}

fn focus_path() -> Option<PathBuf> {
    config_file("focus.toml")
}

/// The saved Focus Mode settings, or the defaults (off) when there are none.
pub(crate) fn load_focus_mode() -> FocusMode {
    read_toml::<FocusMode>(focus_path()).unwrap_or_default()
}

pub(crate) fn save_focus_mode(focus: &FocusMode) {
    save_plain_toml(focus_path(), &focus.with_preview_lines_set());
}

#[cfg(test)]
mod focus_tests {
    use super::*;

    #[test]
    fn a_new_install_starts_out_of_the_mode_with_its_full_look_set() {
        let f = FocusMode::default();
        assert!(!f.enabled);
        // The app opens out of the mode until it is asked to do otherwise.
        assert!(!f.start_focused);
        assert!(f.reader_toolbar && f.list_header);
        assert!(f.hide_avatars && f.one_preview_line && f.reader_view);
        assert!(f.hide_preview && f.rail_sidebar);
        assert!(f.hide_subject && f.hide_stars && f.hide_attachment_icons);
        assert_eq!(f.layout, ListLayout::Automatic);
        assert_eq!(f.preview_line_count(), 0);
        // Off, no part is in force whatever its switch says.
        assert!(!f.active(FocusPart::ReaderView));
    }

    #[test]
    fn a_file_from_before_preview_lines_keeps_its_switches() {
        let read = |text: &str| {
            toml::from_str::<FocusMode>(text)
                .unwrap()
                .preview_line_count()
        };
        assert_eq!(read(""), 0, "hide_preview is the default");
        assert_eq!(read("hide_preview = true\none_preview_line = true"), 0);
        assert_eq!(read("hide_preview = false\none_preview_line = true"), 1);
        assert_eq!(read("hide_preview = false\none_preview_line = false"), 1);
        assert_eq!(read("preview_lines = 2\nhide_preview = true"), 2);
        assert_eq!(read("preview_lines = 9"), 3, "more than the list has");
    }

    #[test]
    fn saving_a_file_from_before_preview_lines_keeps_what_it_said() {
        let old: FocusMode =
            toml::from_str("hide_preview = false\none_preview_line = true").unwrap();
        let text = toml::to_string(&old.with_preview_lines_set()).unwrap();
        let saved: FocusMode = toml::from_str(&text).unwrap();
        assert_eq!(saved.preview_line_count(), 1, "{text}");
    }

    #[test]
    fn the_switches_it_replaced_are_never_written() {
        let text = toml::to_string(&FocusMode::default()).unwrap();
        assert!(!text.contains("hide_preview"), "{text}");
        assert!(!text.contains("one_preview_line"), "{text}");
    }

    /// The sidebar switches the mode once had (it now keeps the user's own
    /// sidebar and only folds it) are still in older files: they are read
    /// past, the rest of the file is kept, and a save drops them.
    #[test]
    fn a_file_with_the_old_sidebar_switches_still_reads() {
        let old = "enabled = true\nhide_accounts = false\nfold_unified = true\n\
                   rail_dots = false\nhover_expand = true\nfold_accounts = true\n\
                   click_folds = true\nunread_counts = false\nshow_favorites = false\n\
                   show_inboxes = false\nrail_sidebar = false\nhide_avatars = false\n\
                   [unified]\nstarred = false\n";
        let focus: FocusMode = toml::from_str(old).unwrap();
        assert!(focus.enabled);
        assert!(!focus.rail_sidebar && !focus.hide_avatars);
        let text = toml::to_string(&focus).unwrap();
        for gone in ["hide_accounts", "fold_unified", "unread_counts", "show_inboxes", "[unified]"] {
            assert!(!text.contains(gone), "{gone} in {text}");
        }
    }

    #[test]
    fn focus_round_trips_and_fills_missing_parts() {
        let mut f = FocusMode::default();
        f.set(FocusPart::Enabled, true);
        f.set(FocusPart::HideAvatars, false);
        let text = toml::to_string(&f).unwrap();
        let back: FocusMode = toml::from_str(&text).unwrap();
        assert_eq!(back, f);
        assert!(back.active(FocusPart::ReaderToolbar));
        assert!(!back.active(FocusPart::HideAvatars));
        // A file from before a part existed reads it as ticked — the
        // preview and rail parts included, so an upgrade gets the whole
        // mode without anyone going looking for the new switches.
        let partial: FocusMode = toml::from_str("enabled = true").unwrap();
        assert!(partial.enabled && partial.reader_toolbar);
        assert!(partial.hide_preview && partial.rail_sidebar);
        // Except what only a new install starts with: an existing file keeps
        // the look it has, whichever version wrote it.
        assert!(!partial.hide_subject);
        assert!(!partial.hide_stars && !partial.hide_attachment_icons);
        assert_eq!(partial.layout, ListLayout::Cards);
        assert!(!partial.column_headings);
    }
}
