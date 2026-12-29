//! privacy.toml: every app preference in one file, its defaults for a new
//! install and for an upgrade, and the one-time migrations applied when it
//! is read.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use super::hover_actions::{default_hover_actions, ActionsPlace};
use super::keys::KeyChanges;
use super::look::{
    default_list_columns, default_text_scale, AppTheme, ClockStyle, DateStyle, ListGrouping, ListLayout,
    MessageTheme, ReadingPane, TrayIcon,
};
use super::mail_age::MailAge;
use super::prefs::{
    default_files_limit_mb, default_reader_zoom, default_swipe_sensitivity, default_undo_send_secs,
    ComposeFormat, FilesAction, FilesLarge, FoldMessages, LauncherBadge, NotificationButtons,
    PrintOptions, ReadMark, ReaderDefault, ReceiptPolicy, ReplyPosition, ReturnedReceipts,
    SearchStart, SignaturePosition, VerificationCodes,
};
use super::sections::{
    FolderSort, RailFold, SectionPlacement, SectionStyle, StartView, UnifiedChips, UnifiedKinds,
};
use super::{config_file, default_on, is_zero, save_private_toml, write_private};

mod upgrade;
pub(crate) use upgrade::settle_privacy;
pub(super) use upgrade::{apply_new_defaults, LegacySwitches};

/// A sort a view keeps for itself: `SortOrder`'s key, and whether a heading
/// turned it the other way.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(crate) struct ListSort {
    pub(crate) order: String,
    #[serde(default)]
    pub(crate) reversed: bool,
}

/// Every preference privacy.toml holds. The name is historical: the file
/// began as the remote-content allowlist (`allowed_senders`).
#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct PrivacyFile {
    #[serde(default)]
    pub(crate) allowed_senders: Vec<String>,
    /// Whether remote content (images, trackers) is auto-loaded for every new
    /// message, not just those from allowed senders. Off by default, since
    /// remote content can be used to track when and where a message is read.
    #[serde(default)]
    pub(crate) auto_remote_content: bool,
    /// Whether the remote content of the next messages in the list is
    /// fetched while one is read (#474), where remote content is allowed.
    /// Off by default: a sender's tracking learns of a message never opened.
    #[serde(default)]
    pub(crate) remote_ahead: bool,
    /// Whether a link opened from a message loses its tracking parameters
    /// (`utm_*`, `fbclid`, …) and known redirectors (Google's `/url`,
    /// Facebook's `l.php`) first; see [`crate::mail::link_clean`]. On unless
    /// switched off: a site that needs one of them is the rare case.
    #[serde(default = "default_on")]
    pub(crate) clean_links: bool,
    /// Whether to load sender avatars from Gravatar (off by default — it sends
    /// a hash of each sender's email to a third party).
    #[serde(default)]
    pub(crate) gravatar: bool,
    /// Whether the colored avatars are drawn in the message list and the
    /// reader (#29 — they cost horizontal room on a small screen).
    #[serde(default = "default_on")]
    pub(crate) avatars: bool,
    /// Whether a sender's site icon may be fetched to fill their circle (#30).
    #[serde(default)]
    pub(crate) sender_logos: bool,
    /// Whether the mail you sent wears its mailbox's face — the account's
    /// Gravatar, picture or emoji (#189) — instead of the circle any other
    /// sender would get.
    #[serde(default = "default_on")]
    pub(crate) own_mailbox_face: bool,
    /// Whether a tagged message's row in the list is washed with its first
    /// tag's color (PR #383). On unless switched off.
    #[serde(default = "default_on")]
    pub(crate) tag_row_tint: bool,
    /// The address book new contacts go to: an EDS source UID, or the
    /// Hylki book's. Empty picks the first writable EDS book, else Hylki.
    #[serde(default)]
    pub(crate) contact_book: String,
    /// How dates are written (#32).
    #[serde(default)]
    pub(crate) date_style: DateStyle,
    /// Whether the clock runs to 12 or 24 (#32).
    #[serde(default)]
    pub(crate) clock_style: ClockStyle,
    /// Seconds between automatic mail checks; 0 = manual only.
    #[serde(default = "default_fetch_interval")]
    pub(crate) fetch_interval_secs: u64,
    /// Whether to use IMAP IDLE push for instant new-mail delivery.
    #[serde(default = "default_on")]
    pub(crate) push: bool,
    /// On a metered connection, hold back the work done ahead of the user:
    /// prefetching bodies and attachments, indexing old mail, watching
    /// folders other than the Inbox, fetching sender logos (#442).
    #[serde(default = "default_on")]
    pub(crate) metered_save_data: bool,
    /// Addresses or whole domains whose incoming mail is auto-deleted (to Trash).
    /// Stored lowercased; a bare domain like "spam.com" matches any sender there.
    #[serde(default)]
    pub(crate) blacklist: Vec<String>,
    /// Group messages into conversation threads in the list.
    #[serde(default = "default_on")]
    pub(crate) threading: bool,
    /// Whether conversation threads start expanded in the message list
    /// (collapsed to their newest message by default).
    #[serde(default)]
    pub(crate) threads_expanded: bool,
    /// Whether a conversation row can expand into its member rows in the
    /// message list. Off: the row keeps its count chip and chevron, but the
    /// thread itself opens only in the reading pane's cards.
    #[serde(default = "default_thread_expansion")]
    pub(crate) thread_expansion: bool,
    /// Whether a conversation's row in the message list speaks for the newest
    /// message anywhere in the account rather than the newest one the folder
    /// itself holds: the reply you sent, which is filed in Sent (#236). Off by
    /// default, so the row goes on describing the last mail that arrived.
    #[serde(default)]
    pub(crate) thread_row_newest: bool,
    /// Whether a reply you sent moves its conversation up the list, by the
    /// time it was sent, as the row with `thread_row_newest` already says
    /// (#809). Off by default.
    #[serde(default)]
    pub(crate) thread_sort_replies: bool,
    /// Whether a conversation's row names everyone who wrote in it, as
    /// "Ann … Carol, me", rather than only who wrote last (#752).
    #[serde(default = "default_on")]
    pub(crate) thread_senders: bool,
    /// Whether an opened-out conversation in the one-line list puts each
    /// reply under the message it answers, rather than in time order (#820).
    /// Cards keep time order.
    #[serde(default = "default_on")]
    pub(crate) thread_tree: bool,
    /// Whether the reading pane shows a conversation newest-message-first.
    #[serde(default)]
    pub(crate) thread_newest_first: bool,
    /// Which messages of a conversation open folded to one line (#326).
    #[serde(default)]
    pub(crate) fold_messages: FoldMessages,
    /// Whether the reader always shows the recipients line under the sender.
    #[serde(default)]
    pub(crate) always_show_recipients: bool,
    /// Whether mail a little wider than the reader is scaled down to fit it,
    /// and wider mail has its text wrapped at the reader's width (#712).
    #[serde(default = "default_on")]
    pub(crate) fit_wide_mail: bool,
    /// Whether the OpenPGP chip beside a sender's name says its verdict in
    /// words (#300); off, the default, shows the lock and shield icons alone.
    #[serde(default)]
    pub(crate) pgp_labels: bool,
    /// The composer looks each recipient's OpenPGP key up by WKD, on their
    /// own domain's server, while the message is addressed. Off by default:
    /// it tells that domain that someone is writing to the address.
    #[serde(default)]
    pub(crate) key_lookup: bool,
    /// Recipients WKD has no key for are also looked up on a keyserver
    /// (keys.openpgp.org). Off by default: that tells a third party who
    /// the user writes to.
    #[serde(default)]
    pub(crate) keyserver_lookup: bool,
    /// The reader's find bar opens under the message instead of above it
    /// (#392). Off by default.
    #[serde(default)]
    pub(crate) reader_find_bottom: bool,
    /// Whether a lone message renders as an inset card like a conversation's
    /// messages (#57); off keeps the full-bleed view.
    #[serde(default = "default_single_message_card")]
    pub(crate) single_message_card: bool,
    /// Reader View (the reader header's toggle): every message shown as its
    /// content alone, in the reader's own sheet.
    #[serde(default)]
    pub(crate) reader_mode: bool,
    /// Whether the Reader View switch is shown in the reader header at all.
    #[serde(default = "default_on")]
    pub(crate) reader_switch: bool,
    /// Whether the Light / Dark Mode switch, which draws one message in the
    /// other scheme, is shown in the reader header (PR #386). On by default
    /// under a new key: the switch first shipped off, and that `false` was
    /// saved as `theme_switch` for everyone, chosen or not, so the old key is
    /// left unread and drops out at the next save.
    #[serde(rename = "theme_switch_shown", default = "default_on")]
    pub(crate) theme_switch: bool,
    /// Whether the chip naming the message's account is shown above the
    /// subject in the reader header. On by default.
    #[serde(default = "default_on")]
    pub(crate) account_chip: bool,
    /// Draw icons from the desktop's icon theme instead of Hylki's own
    /// (Settings → Appearance). Off: the app looks the same everywhere.
    #[serde(default)]
    pub(crate) desktop_icons: bool,
    /// What Reader View does when a message is opened: keep the last choice,
    /// or start every message on or off.
    #[serde(default)]
    pub(crate) reader_default: ReaderDefault,
    /// The message zoom every launch starts at, in percent (Settings →
    /// Reading). Ctrl+ and Ctrl- move away from it for the session; the
    /// next launch is back here.
    #[serde(default = "default_reader_zoom")]
    pub(crate) reader_zoom: u32,
    /// Each conversation message lists its own attachments beneath its body
    /// (#213), so which file came with which message is never in doubt.
    #[serde(default = "default_on")]
    pub(crate) card_attachments: bool,
    /// Messages attached to a message are shown in full beneath it (#778).
    #[serde(default = "default_on")]
    pub(crate) attached_messages: bool,
    /// Messages opened out of the list share one window, with a sidebar that
    /// lists them (#835); off, each has a window of its own. On for everyone
    /// once since 2.3 (see `apply_new_defaults`).
    #[serde(default)]
    pub(crate) message_tabs: bool,
    /// Whether that has been turned on once for a file from before it was
    /// the default. A new install starts with this set.
    #[serde(default)]
    pub(crate) message_tabs_default_applied: bool,
    /// The attachment drawer beneath the reader, gathering every attachment
    /// in the open conversation (#213).
    #[serde(default = "default_on")]
    pub(crate) attachment_drawer: bool,
    /// Space sends pictures and PDFs to the GNOME file previewer too (#625).
    /// Off, Space shows them in the full-window preview, as a click does.
    #[serde(default)]
    pub(crate) previewer_pictures: bool,
    /// Whether deleting a whole selected conversation asks for confirmation
    /// first.
    #[serde(default = "default_on")]
    pub(crate) confirm_thread_delete: bool,
    /// How email content is themed (independent of the app UI theme).
    #[serde(default)]
    pub(crate) message_theme: MessageTheme,
    /// Set every message in the reader's own font instead of the sender's
    /// (#56).
    #[serde(default)]
    pub(crate) override_fonts: bool,
    /// That font, as a Pango description ("Cantarell 11"); empty = the
    /// interface font.
    #[serde(default)]
    pub(crate) reader_font: String,
    /// Ignore the sender's text and background colors (#56).
    #[serde(default)]
    pub(crate) override_colors: bool,
    /// Show plain-text messages in a monospace font (#181).
    #[serde(default)]
    pub(crate) plain_monospace: bool,
    /// Show mail sent with a plain-text version as that version (#747).
    #[serde(default)]
    pub(crate) prefer_plain: bool,
    /// That font, as a Pango description; empty = the desktop's monospace font.
    #[serde(default)]
    pub(crate) plain_font: String,
    /// Whether to post desktop notifications (new mail, error alerts).
    #[serde(default = "default_on")]
    pub(crate) notifications: bool,
    /// Whether new-mail notifications name the sender and subject. On by
    /// default — that is what makes them useful — but GNOME draws notifications
    /// on the lock screen, so turning it off is worth offering.
    #[serde(default = "default_on")]
    pub(crate) notification_content: bool,
    /// Which action buttons a new-mail notification carries (#244), by
    /// name: `mark_read`, `archive`, `delete`, `reply`, `forward`, `spam`;
    /// at most three count. Absent = mark_read, archive, delete.
    #[serde(default = "default_notification_buttons")]
    pub(crate) notification_buttons: Vec<String>,
    /// Verification codes in new mail: offered for copying in the
    /// notification and above the message.
    #[serde(default)]
    pub(crate) verification_codes: VerificationCodes,
    /// Whether the sidebar's pinned footer shows the "Attachments" row (the
    /// gallery of every account's attachments).
    #[serde(default = "default_on")]
    pub(crate) show_attachments: bool,
    /// Whether the sidebar's pinned footer shows the "Calendar" row (#715).
    #[serde(default = "default_on")]
    pub(crate) show_calendar: bool,
    /// Whether the combined Accounts & Preferences window opens showing the
    /// Accounts view instead of Preferences (the default).
    #[serde(default)]
    pub(crate) settings_open_accounts: bool,
    /// Whether message rows take a sideways swipe at all (#92, PR #135).
    #[serde(default = "default_on")]
    pub(crate) swipe_enabled: bool,
    /// Swap the message list's swipe-gesture sides: off (default) swipes
    /// left to delete and right to archive, on reverses them.
    #[serde(default)]
    pub(crate) swipe_reversed: bool,
    /// Whether a message row shows action buttons. On for a new install; a file from before the key keeps the
    /// rows as they were.
    #[serde(default)]
    pub(crate) hover_actions: bool,
    /// Those buttons, in order, by name: names, not the enum, so a button a
    /// later version adds does not make an older one throw the file away.
    #[serde(default = "default_hover_actions")]
    pub(crate) hover_action_buttons: Vec<String>,
    /// Whether they show only on the row under the pointer, not on every
    /// row (#838).
    #[serde(default = "default_on")]
    pub(crate) actions_on_hover: bool,
    /// Where on the row they sit (#838). At the right for a new install; a
    /// file without the key is an older one's and keeps them under the text.
    #[serde(default)]
    pub(crate) actions_place: ActionsPlace,
    /// How far a trackpad's two-finger swipe has to travel before a row
    /// commits (higher = shorter swipe). Trackpads differ enough that one
    /// fixed figure suits nobody, hence the knob; mouse and touchscreen
    /// drags follow the finger 1:1 and ignore this.
    #[serde(default = "default_swipe_sensitivity")]
    pub(crate) swipe_sensitivity: f64,
    /// Whether "New message" opens inline over the reading pane (like a
    /// reply) rather than in its own window.
    #[serde(default = "default_on")]
    pub(crate) compose_inline: bool,
    /// A compose window stays above the main window, as a transient window
    /// does (#729). Off, it stacks like any other window.
    #[serde(default = "default_on")]
    pub(crate) compose_window_above: bool,
    /// Whether Reply, Reply All and Forward open in the reading pane (#86)
    /// rather than in a window of their own (#295).
    #[serde(default = "default_on")]
    pub(crate) reply_inline: bool,
    /// Whether the inline reply panel shows its From, To and Subject rows
    /// from the start (#154); off, a button in its header reveals them.
    #[serde(default)]
    pub(crate) reply_fields: bool,
    /// The identity new messages are sent from (#157): an account's or
    /// alias's address, or empty for the account of the open folder (the
    /// original behaviour). Replies keep answering from the address the
    /// original was sent to, whatever this says.
    #[serde(default)]
    pub(crate) compose_default_from: String,
    /// The inset-card default for lone messages (#57, #153) was applied
    /// once to installs that predate it. Set on the first load that did so.
    #[serde(default)]
    pub(crate) single_card_default_applied: bool,
    /// Whether pasting into the composer strips the clipboard's formatting
    /// (the default). Off, a paste keeps its formatting. The editor's context
    /// menu always offers both, whichever way this is set.
    #[serde(default = "default_on")]
    pub(crate) paste_plain: bool,
    /// Whether Return in the composer starts a new paragraph (a hard
    /// return) rather than breaking the line (the default). Shift+Return
    /// does whichever this does not.
    #[serde(default)]
    pub(crate) return_paragraph: bool,
    /// Whether the composer's format bar starts with its extra tools shown
    /// (paragraph styles, fonts, colors, indents, emoji and pictures, #358)
    /// rather than behind its chevron, the default.
    #[serde(default)]
    pub(crate) toolbar_expanded: bool,
    /// The font rich-text messages are written and sent in, as a CSS family
    /// list. Empty, the editor shows the interface font and the message
    /// names none, so it reads in the recipient's own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) compose_font: String,
    /// Their text size in points; 0 leaves it to the recipient.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub(crate) compose_font_size: u32,
    /// The zoom a new message opens at, in percent; 0 follows the
    /// reader's `reader_zoom` (#535).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub(crate) compose_zoom: u32,
    /// Light or dark for the editor of a new message, or the system's
    /// (#746). The message sent carries no scheme either way.
    #[serde(default)]
    pub(crate) composer_theme: MessageTheme,
    /// New messages start as plain text, without formatting (#180). Kept
    /// written so a version that predates `compose_format` still opens its
    /// composer the way this one was left.
    #[serde(default)]
    pub(crate) compose_plain: bool,
    /// What new messages are written in: rich text, Markdown, HTML
    /// source, or plain text. Absent on installs that predate the choice,
    /// where `compose_plain` above still says which of the two it is.
    #[serde(default)]
    pub(crate) compose_format: Option<ComposeFormat>,
    /// Whether a reply or forward answers in the original's format: plain
    /// text to mail that had no HTML part whatever `compose_format` says
    /// (#436), and rich text to formatted mail when `compose_format` is
    /// plain (#646). Mailing lists and the people on them often write plain
    /// text and expect it back; formatted mail keeps its look.
    #[serde(default)]
    pub(crate) follow_plain: bool,
    /// Whether switching a message from rich to plain text asks first when
    /// it holds formatting, pictures or links that plain text drops.
    #[serde(default = "default_on")]
    pub(crate) ask_plain_switch: bool,
    /// Where the split reply opens in the reading pane (#212).
    #[serde(default)]
    pub(crate) reply_position: ReplyPosition,
    /// Where the signature sits in a reply or forward (#237): above the
    /// quoted original, or below it.
    #[serde(default)]
    pub(crate) signature_position: SignaturePosition,
    /// Whether the signature follows a `-- ` line, the delimiter some mail
    /// programs use to dim a signature and leave it out of their quotes.
    /// Off by default, as in most mail programs today.
    #[serde(default)]
    pub(crate) signature_dashes: bool,
    /// Whether a reply or forward opens with the quoted original folded
    /// behind a button (#549): the reading pane beside the composer already
    /// shows it. It is sent either way.
    #[serde(default = "default_on")]
    pub(crate) fold_quote: bool,
    /// The line above the quote in a reply, with `{name}`, `{address}`,
    /// `{date}` and `{time}` filled in (#528). Empty for the default, in the
    /// app's language.
    #[serde(default)]
    pub(crate) reply_header: String,
    /// Undo Send (#434): seconds a sent message waits, with Undo on offer,
    /// before it is handed to the server. 0 sends at once.
    #[serde(default = "default_undo_send_secs")]
    pub(crate) undo_send_secs: u32,
    /// A notice with Undo after a written message is discarded (#678). Off,
    /// it is still taken back with Undo in the main menu or Ctrl+Z.
    #[serde(default)]
    pub(crate) discard_notice: bool,
    /// Send asks first when the subject is empty (#726).
    #[serde(default = "default_on")]
    pub(crate) ask_empty_subject: bool,
    /// The words, comma-separated, that make Send ask when nothing is
    /// attached. Empty never asks. Absent is the default list, left out of
    /// the file so that a list grown in a later version reaches it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) attachment_keywords: Option<String>,
    /// Whether the composer underlines misspelled words as you type.
    #[serde(default = "default_on")]
    pub(crate) spellcheck: bool,
    /// Languages to check against, comma-separated (e.g. "en_US, de_DE").
    /// Empty = follow the session locale (WebKit's own default).
    #[serde(default)]
    pub(crate) spellcheck_langs: String,
    /// Resting the pointer on the sidebar button while the sidebar is
    /// folded (narrow window or user-collapsed) floats the full sidebar
    /// out over the panes without a click. On for everyone since 2.0 (see
    /// `apply_new_defaults`).
    #[serde(default)]
    pub(crate) sidebar_hover_expand: bool,
    /// Reopen with the accounts, folders and sections as they were left.
    /// Off starts every launch with everything folded up.
    #[serde(default = "default_on")]
    pub(crate) remember_sidebar: bool,
    /// Reopen collapsed to the icon rail if that is how it was left. Off
    /// starts every launch with the full sidebar.
    #[serde(default = "default_on")]
    pub(crate) remember_rail: bool,
    /// Icon rail: a dot for unread mail in place of the count. On by
    /// default, as are the fold-ups below.
    #[serde(default = "default_on")]
    pub(crate) rail_dots: bool,
    /// Unread counts in the accent color only for mail that arrived since
    /// the folder was last looked at; the rest neutral (#343). Off by
    /// default.
    #[serde(default)]
    pub(crate) seen_counts: bool,
    /// Each folder's message total beside its unread count (#720). Off
    /// by default.
    #[serde(default)]
    pub(crate) message_totals: bool,
    /// Unread chips on Trash and Junk. Off by default: mail there is being
    /// thrown away, and its count is noise.
    #[serde(default)]
    pub(crate) trash_junk_unread: bool,
    /// Mark messages as read when they are moved to Trash (#850).
    /// Off by default.
    #[serde(default)]
    pub(crate) trash_mark_read: bool,
    /// The sidebar's New Message button (#750). Off, the + in the message
    /// list header stands in for it all the time. Off for a new install
    /// since 2.3; a file without the key is an older one's and keeps it on.
    #[serde(default = "default_on")]
    pub(crate) compose_button: bool,
    /// Refresh at the foot of the account rail, above Settings, rather than
    /// at the top of the sidebar (#780). The classic layout has it at the
    /// top either way.
    #[serde(default)]
    pub(crate) refresh_bottom: bool,
    /// A long press on an account rail item lists its folders (or, on the
    /// unified button, each inbox) under it in the strip, as the classic
    /// icon rail does. Off by default.
    #[serde(default)]
    pub(crate) rail_hold_lists: bool,
    /// Icon rail: the sections folded up by themselves when the sidebar
    /// collapses, one switch each.
    #[serde(default)]
    pub(crate) rail_fold: RailFold,
    /// The app chrome's theme: follow the system, or force light/dark.
    #[serde(default)]
    pub(crate) app_theme: AppTheme,
    /// The app's text size, in percent of the desktop's (#267).
    #[serde(default = "default_text_scale")]
    pub(crate) text_scale: u32,
    /// The appearance theme's id: a bundled palette (see `theme.rs`) painted
    /// over libadwaita's colors, or "system" for the stock GNOME look.
    /// Empty — a file written before themes existed — means the same.
    #[serde(default)]
    pub(crate) theme: String,
    /// Lines of message text shown under the subject in the list: 0 turns the
    /// preview off entirely, and stops it being fetched.
    #[serde(default = "default_preview_lines")]
    pub(crate) preview_lines: u32,
    /// How the message list lays out a message: as a card, on one line, or
    /// whichever the pane's width suits (#334). A new install starts on
    /// Automatic; a file without the key was written when Cards was all there
    /// was, so it keeps cards.
    #[serde(default)]
    pub(crate) list_layout: ListLayout,
    /// The columns a single-line list shows, in order, by name (#334).
    /// Names, not the enum, so a column a later version adds does not make
    /// an older one throw the whole file away.
    #[serde(default = "default_list_columns")]
    pub(crate) list_columns: Vec<String>,
    /// Headings over those columns, which sort the list when clicked.
    #[serde(default)]
    pub(crate) list_headings: bool,
    /// Columns keep their widths and a single line too wide for the pane
    /// scrolls sideways (#443). Off, the default and the way it was, the
    /// name columns narrow to fit.
    #[serde(default)]
    pub(crate) list_column_scroll: bool,
    /// A list sorted by date is divided under Today, Yesterday, Last 7 days,
    /// Last 14 days and Older (#435). On by default since 1.44, for
    /// existing installs too (see `date_groups_default_applied`).
    /// `list_group` overrides it, and it is kept for older versions.
    #[serde(default = "default_on")]
    pub(crate) list_group_by_date: bool,
    /// What the list is grouped by, by `ListGrouping`'s key (#900). Empty is
    /// whatever `list_group_by_date` says.
    #[serde(default)]
    pub(crate) list_group: String,
    /// The grouping a view keeps for itself, by the view's name as in
    /// `list_sorts`.
    #[serde(default)]
    pub(crate) list_groups: std::collections::BTreeMap<String, String>,
    /// A card's tags and Gmail labels go on a line of their own under its
    /// text, instead of at the end of the subject (#374).
    #[serde(default)]
    pub(crate) list_pills_below: bool,
    /// The list keeps its share of the window as the window resizes,
    /// instead of its width (#648). Off by default.
    #[serde(default)]
    pub(crate) list_follows_window: bool,
    /// The list's sort, by its key, and whether a heading turned it the
    /// other way (#574). Empty is newest first.
    #[serde(default)]
    pub(crate) list_sort: String,
    #[serde(default)]
    pub(crate) list_sort_reversed: bool,
    /// The sort a folder or other view keeps for itself, by the view's name.
    /// A view not named here uses `list_sort`.
    #[serde(default)]
    pub(crate) list_sorts: std::collections::BTreeMap<String, ListSort>,
    /// The views whose rows name the recipients (`true`) or the sender
    /// (`false`) against their default, by the view's name (#657).
    #[serde(default)]
    pub(crate) list_recipients: std::collections::BTreeMap<String, bool>,
    /// The date sections each view keeps folded (#659), by the view's name
    /// as in `list_sorts`. A view not named here has none folded.
    #[serde(default)]
    pub(crate) list_folded_days: std::collections::BTreeMap<String, Vec<String>>,
    /// The age mail may reach in a folder before it goes to Trash (#842), by
    /// "email\tpath". A folder not named here keeps its mail.
    #[serde(default)]
    pub(crate) mail_ages: std::collections::BTreeMap<String, MailAge>,
    /// Grouping by date was turned on once for an install from before it
    /// became the default: every save writes every key, so those files
    /// carry the old `false` without anyone having chosen it. A new
    /// install starts with this set, so switching grouping off sticks.
    #[serde(default)]
    pub(crate) date_groups_default_applied: bool,
    /// The search field stays above the list instead of hiding behind the
    /// search button (#446). Off by default.
    #[serde(default)]
    pub(crate) list_search_open: bool,
    /// A Recently Read button beside the list's search button (#824). Off
    /// by default.
    #[serde(default)]
    pub(crate) list_recent_button: bool,
    /// Contacts' own search field stays above its list, as
    /// `list_search_open` keeps the message list's. Off by default.
    #[serde(default)]
    pub(crate) contacts_search_open: bool,
    /// A saved contact goes by the name in the address book, not the one
    /// its mail gives (#541). Off by default.
    #[serde(default)]
    pub(crate) contact_names: bool,
    /// Mail is named by its first Reply-To mailbox, not From, when it has
    /// one (#641). Off by default.
    #[serde(default)]
    pub(crate) reply_to_sender: bool,
    /// A Duck Address relay (`brian_at_gmail.com_jane@duck.com`) shows the
    /// address behind it (#708). Off by default.
    #[serde(default)]
    pub(crate) duck_addresses: bool,
    /// The search field and the bulk bar open under the list instead of
    /// above it (#496). Off by default.
    #[serde(default)]
    pub(crate) list_search_bottom: bool,
    #[serde(default)]
    pub(crate) list_bulk_bar_bottom: bool,
    /// Where a search starts when a folder or view opens (#699).
    #[serde(default)]
    pub(crate) list_search_start: SearchStart,
    /// The reader toolbar's right group stays in the ⋯ menu at every
    /// width. On for a new install; a file from before the key keeps the
    /// group on the bar while it fits.
    #[serde(default)]
    pub(crate) toolbar_fold_right: bool,
    /// Whether a first run has given this file a new install's look (see
    /// `settle_privacy`). False in a file from before the key.
    #[serde(default)]
    pub(crate) new_install_look_applied: bool,
    /// The widths columns were dragged to, in pixels, by column name.
    #[serde(default)]
    pub(crate) list_column_widths: std::collections::BTreeMap<String, i32>,
    /// Single-key shortcuts (j/k, r, a, d…) without a modifier. On for a new
    /// install, so the menus' key hints name keys that work; a file from
    /// before the default changed keeps its own choice.
    #[serde(default)]
    pub(crate) single_key_shortcuts: bool,
    /// Gmail's keys in place of Hylki's own for the single-key shortcuts
    /// (#392): j/k move without opening, o opens, e archives, # deletes, g
    /// then a letter goes to a folder. Off by default.
    #[serde(default)]
    pub(crate) gmail_keys: bool,
    /// The single keys changed in Settings (#803), for each scheme.
    #[serde(default, skip_serializing_if = "KeyChanges::is_empty")]
    pub(crate) key_changes: KeyChanges,
    /// How many days downloaded mail (bodies and attachment files) is kept
    /// on this computer (#394); 0 keeps it. The message index always stays.
    #[serde(default)]
    pub(crate) keep_downloads_days: u32,
    /// Keep running after the window is closed, so new mail still arrives and
    /// notifies. Off by default: closing a window is expected to quit.
    #[serde(default)]
    pub(crate) run_in_background: bool,
    /// Start at login (only meaningful with `run_in_background`).
    #[serde(default)]
    pub(crate) autostart: bool,
    /// The main window opens fullscreen (#511).
    #[serde(default)]
    pub(crate) start_fullscreen: bool,
    /// Where the reader sits (#475): beside the list, below it, or off,
    /// the list then taking the whole window and messages opening in
    /// their own windows.
    #[serde(default)]
    pub(crate) reading_pane: ReadingPane,
    /// Publish a tray icon (StatusNotifierItem) for desktops that draw one
    /// (issue #116). Off by default: GNOME has no tray without an extension.
    #[serde(default)]
    pub(crate) tray: bool,
    /// Which icon the tray item shows.
    #[serde(default)]
    pub(crate) tray_icon: TrayIcon,
    /// Whether the tray menu lists unread inbox mail, each a row that opens
    /// the message.
    #[serde(default = "default_on")]
    pub(crate) tray_mail: bool,
    /// Whether the launcher icon in a dock or task manager shows the unread
    /// count (#271). Kept written so a version that predates
    /// `launcher_badge` still shows a badge when this one does.
    #[serde(default = "default_on")]
    pub(crate) launcher_count: bool,
    /// What that count counts (#431). Absent on installs that predate the
    /// choice, where `launcher_count` above says whether there is one.
    #[serde(default)]
    pub(crate) launcher_badge: Option<LauncherBadge>,
    /// Whether to say anything at all when remote content is blocked. Off hides
    /// the banner; it never changes what is blocked, only whether you're told.
    #[serde(default = "default_on")]
    pub(crate) show_remote_banner: bool,
    /// Whether a "Check this sender" verdict (the addressing points somewhere
    /// the From: line doesn't) puts the red banner over the message. The badge
    /// still shows the verdict, and a failed check always gets the banner.
    #[serde(default = "default_on")]
    pub(crate) show_spoof_banner: bool,
    /// Whether the sidebar offers the unified "All Inboxes" section at all
    /// (it only ever appears with more than one enabled account).
    #[serde(default = "default_on")]
    pub(crate) show_unified: bool,
    /// Whether the sidebar has a unified section at all (Settings →
    /// Sidebar → Unified): off, its rows are left out as with one account.
    #[serde(default = "default_on")]
    pub(crate) unified_enabled: bool,
    /// The old single switch for All Inboxes' unread chip, kept so a file
    /// written before `unified_chips` still reads as it was set.
    #[serde(default = "default_on")]
    pub(crate) unified_chip: bool,
    /// Which unified rows wear their total-unread chip while folded up
    /// (expanded, the rows beneath carry the counts and the total is never
    /// shown). One switch per row: All Inboxes, Starred, Drafts, Archive,
    /// Filtered Folders. Sent never counts.
    #[serde(default)]
    pub(crate) unified_chips: UnifiedChips,
    /// The unified section's Starred / Sent / Drafts rows, one switch each
    /// (All Inboxes is `show_unified` above).
    #[serde(default)]
    pub(crate) unified_kinds: UnifiedKinds,
    /// Whether the account sections are shown at all. Off leaves the unified
    /// section alone, for those who only ever work from it.
    #[serde(default = "default_on")]
    pub(crate) show_accounts: bool,
    /// The account rail: a fixed strip of account circles beside the
    /// sidebar, which then lists one account (or the unified views) at a
    /// time. Attachments, Calendars and Contacts move to the strip. The
    /// layout for everyone since it came (see `apply_new_defaults`).
    #[serde(default)]
    pub(crate) account_rail: bool,
    /// Whether the account rail has been turned on once for a file from
    /// before it. A new install starts with this set.
    #[serde(default)]
    pub(crate) account_rail_default_applied: bool,
    /// Whether the sidebar button's hover has been turned on once for a
    /// file from before it. A new install starts with this set.
    #[serde(default)]
    pub(crate) hover_button_default_applied: bool,
    /// How Filters, Tags, Favorites and Contacts are drawn wherever they sit.
    #[serde(default)]
    pub(crate) section_style: SectionStyle,
    /// Where the Filters section sits (#71 follow-up): above or below the
    /// accounts, or nowhere.
    #[serde(default)]
    pub(crate) filtered_placement: SectionPlacement,
    /// Where the Tags section sits, the same choices.
    #[serde(default)]
    pub(crate) tags_placement: SectionPlacement,
    /// Where Favorites sit, the same choices.
    #[serde(default)]
    pub(crate) favorites_placement: SectionPlacement,
    /// Whether Favorites, Filters and Tags are in the sidebar (Settings →
    /// Sidebar → Unified). Off was once a placement: a file from then is
    /// switched off here, its placement back above the accounts (see
    /// `apply_new_defaults`).
    #[serde(default = "default_on")]
    pub(crate) favorites_enabled: bool,
    #[serde(default = "default_on")]
    pub(crate) filters_enabled: bool,
    #[serde(default = "default_on")]
    pub(crate) tags_enabled: bool,
    /// Where Contacts sat, once a choice: always the footer now (a button
    /// of the sidebar's foot or the account rail's). Kept so a file from
    /// when it could be Off is read as Contacts switched off.
    #[serde(default)]
    pub(crate) contacts_placement: SectionPlacement,
    /// Whether Contacts is in the app at all (Settings → Contacts' switch).
    /// Off was once a placement: a file from then is switched off here,
    /// its placement back in the footer (see `apply_new_defaults`).
    #[serde(default = "default_on")]
    pub(crate) contacts_enabled: bool,
    /// Whether the footer, Contacts' default since 1.45, has been applied
    /// once to a file that placed it above the accounts without anyone
    /// choosing that. A new install starts with this set.
    #[serde(default)]
    pub(crate) contacts_footer_default_applied: bool,
    /// Whether the sidebar's disclosure chevrons (All Inboxes, account
    /// headers) LEAD their rows; off puts them back at the row's end.
    #[serde(default = "default_chevrons_left")]
    pub(crate) chevrons_left: bool,
    /// Whether a click anywhere on an account's header folds it, as it
    /// once did. Off (the default): its chevron, or a double click.
    #[serde(default)]
    pub(crate) account_click_folds: bool,
    /// Console mode (#status-bar): the verbose activity console is offered in
    /// the status bar. Off by default.
    #[serde(default)]
    pub(crate) console_mode: bool,
    /// The status bar at the top of the window rather than its foot (#433).
    /// Off by default, for everyone: the key is new in 1.44.
    #[serde(default)]
    pub(crate) status_bar_top: bool,
    /// Read-marking policy (#100).
    #[serde(default)]
    pub(crate) read_mark: ReadMark,
    /// Answering a request for a read receipt (#520).
    #[serde(default)]
    pub(crate) receipts: ReceiptPolicy,
    /// New messages ask for a read receipt (#520).
    #[serde(default)]
    pub(crate) request_receipts: bool,
    /// Where a receipt that comes back goes (#520).
    #[serde(default)]
    pub(crate) returned_receipts: ReturnedReceipts,
    /// A desktop notification when a receipt comes back (#520).
    #[serde(default = "default_on")]
    pub(crate) notify_receipts: bool,
    /// GNOME Files hand-off (#188 follow-up): what the files open into,
    /// what happens over the size limit, and the limit itself in MB.
    #[serde(default)]
    pub(crate) files_action: FilesAction,
    #[serde(default)]
    pub(crate) files_large: FilesLarge,
    #[serde(default = "default_files_limit_mb")]
    pub(crate) files_limit_mb: u32,
    /// Which browser a link in a message opens in (#232). Empty = whatever
    /// the desktop opens links with; `"ask"` = the system's app chooser,
    /// every time; anything else is a desktop entry id
    /// ("brave-browser.desktop") launched directly.
    #[serde(default)]
    pub(crate) link_browser: String,
    /// What the main window shows at launch (#256).
    #[serde(default)]
    pub(crate) start_view: StartView,
    /// How accounts' folders are sorted, unless an account chooses.
    #[serde(default)]
    pub(crate) folder_sort: FolderSort,
    /// What AI assistants may reach through the running app (`crate::mcp`).
    /// Nothing, until the user says.
    #[serde(default)]
    pub(crate) assistant: super::AssistantPolicy,
    /// What a printed page carries besides the message (#359).
    #[serde(default)]
    pub(crate) print: PrintOptions,
}

fn default_chevrons_left() -> bool {
    // Right for new installs (Jason, 2026-08-30): the classic trailing
    // placement; Left is the opt-in. Only a privacy.toml missing the key
    // sees this — every save writes all fields.
    false
}

fn default_fetch_interval() -> u64 {
    300
}

fn default_thread_expansion() -> bool {
    // Off for new installs (2026-08-30): conversations expand in the reading
    // pane's cards; the list keeps its count chip without in-list expansion.
    // Only a privacy.toml MISSING this key sees the default — every save
    // writes all fields, so an existing install's choice is pinned.
    false
}

fn default_single_message_card() -> bool {
    // On for new installs (Jason, 2026-08-31): lone messages get the same
    // inset card as conversations. Only a privacy.toml MISSING this key sees
    // the default — every save writes all fields, so an existing install's
    // choice is pinned.
    true
}

fn default_notification_buttons() -> Vec<String> {
    NotificationButtons::default().to_list()
}

fn default_preview_lines() -> u32 {
    1
}

impl PrivacyFile {
    /// What the list is grouped by where a view has no choice of its own.
    pub(crate) fn list_grouping(&self) -> ListGrouping {
        ListGrouping::from_key(&self.list_group).unwrap_or(if self.list_group_by_date {
            ListGrouping::Date
        } else {
            ListGrouping::None
        })
    }
}

impl Default for PrivacyFile {
    fn default() -> Self {
        Self {
            allowed_senders: Vec::new(),
            auto_remote_content: false,
            remote_ahead: false,
            clean_links: true,
            show_remote_banner: true,
            show_spoof_banner: true,
            show_unified: true,
            unified_enabled: true,
            unified_chip: true,
            unified_chips: UnifiedChips::default(),
            unified_kinds: UnifiedKinds::default(),
            show_accounts: true,
            account_rail: true,
            account_rail_default_applied: true,
            hover_button_default_applied: true,
            section_style: SectionStyle::default(),
            filtered_placement: SectionPlacement::AboveAccounts,
            tags_placement: SectionPlacement::AboveAccounts,
            favorites_placement: SectionPlacement::AboveAccounts,
            favorites_enabled: true,
            filters_enabled: true,
            tags_enabled: true,
            contacts_placement: SectionPlacement::Footer,
            contacts_enabled: true,
            contacts_footer_default_applied: true,
            chevrons_left: default_chevrons_left(),
            account_click_folds: false,
            console_mode: false,
            status_bar_top: false,
            read_mark: ReadMark::default(),
            receipts: ReceiptPolicy::default(),
            request_receipts: false,
            returned_receipts: ReturnedReceipts::default(),
            notify_receipts: true,
            files_action: FilesAction::default(),
            files_large: FilesLarge::default(),
            files_limit_mb: default_files_limit_mb(),
            link_browser: String::new(),
            start_view: StartView::default(),
            folder_sort: FolderSort::default(),
            assistant: Default::default(),
            gravatar: false,
            avatars: true,
            own_mailbox_face: true,
            tag_row_tint: true,
            contact_book: String::new(),
            sender_logos: false,
            date_style: DateStyle::default(),
            clock_style: ClockStyle::default(),
            fetch_interval_secs: default_fetch_interval(),
            push: true,
            metered_save_data: true,
            blacklist: Vec::new(),
            threading: true,
            threads_expanded: false,
            thread_expansion: default_thread_expansion(),
            thread_row_newest: false,
            thread_sort_replies: false,
            thread_senders: true,
            thread_tree: true,
            thread_newest_first: false,
            fold_messages: FoldMessages::Never,
            always_show_recipients: false,
            fit_wide_mail: true,
            pgp_labels: false,
            key_lookup: false,
            keyserver_lookup: false,
            reader_find_bottom: false,
            single_message_card: default_single_message_card(),
            reader_mode: false,
            reader_switch: true,
            theme_switch: true,
            account_chip: true,
            desktop_icons: false,
            reader_default: ReaderDefault::default(),
            reader_zoom: default_reader_zoom(),
            card_attachments: true,
            attached_messages: true,
            message_tabs: true,
            message_tabs_default_applied: true,
            attachment_drawer: true,
            previewer_pictures: false,
            confirm_thread_delete: true,
            message_theme: MessageTheme::default(),
            override_fonts: false,
            reader_font: String::new(),
            override_colors: false,
            plain_monospace: false,
            prefer_plain: false,
            plain_font: String::new(),
            notifications: true,
            notification_content: true,
            notification_buttons: default_notification_buttons(),
            verification_codes: VerificationCodes::default(),
            show_attachments: true,
            show_calendar: true,
            settings_open_accounts: false,
            swipe_enabled: true,
            hover_actions: true,
            hover_action_buttons: default_hover_actions(),
            actions_on_hover: true,
            actions_place: ActionsPlace::Right,
            swipe_reversed: false,
            swipe_sensitivity: default_swipe_sensitivity(),
            compose_inline: true,
            compose_window_above: true,
            reply_inline: true,
            reply_fields: false,
            compose_default_from: String::new(),
            single_card_default_applied: false,
            paste_plain: true,
            return_paragraph: false,
            toolbar_expanded: false,
            compose_font: String::new(),
            compose_font_size: 0,
            compose_zoom: 0,
            composer_theme: MessageTheme::default(),
            compose_plain: false,
            compose_format: None,
            follow_plain: false,
            ask_plain_switch: true,
            reply_position: ReplyPosition::default(),
            signature_position: SignaturePosition::default(),
            signature_dashes: false,
            fold_quote: true,
            reply_header: String::new(),
            undo_send_secs: default_undo_send_secs(),
            discard_notice: false,
            ask_empty_subject: true,
            attachment_keywords: None,
            spellcheck: true,
            spellcheck_langs: String::new(),
            sidebar_hover_expand: true,
            remember_sidebar: true,
            remember_rail: true,
            rail_dots: true,
            seen_counts: false,
            message_totals: false,
            trash_junk_unread: false,
            trash_mark_read: false,
            compose_button: false,
            refresh_bottom: false,
            rail_hold_lists: false,
            rail_fold: RailFold::default(),
            app_theme: AppTheme::default(),
            text_scale: default_text_scale(),
            theme: String::new(),
            preview_lines: default_preview_lines(),
            list_layout: ListLayout::Automatic,
            list_columns: default_list_columns(),
            list_headings: false,
            list_column_scroll: false,
            list_group_by_date: true,
            list_group: String::new(),
            list_groups: Default::default(),
            list_pills_below: false,
            list_follows_window: false,
            list_sort: String::new(),
            list_sort_reversed: false,
            list_sorts: Default::default(),
            list_recipients: Default::default(),
            list_folded_days: Default::default(),
            mail_ages: Default::default(),
            date_groups_default_applied: true,
            list_search_open: false,
            list_recent_button: false,
            contacts_search_open: false,
            contact_names: false,
            reply_to_sender: false,
            duck_addresses: false,
            list_search_bottom: false,
            list_bulk_bar_bottom: false,
            list_search_start: SearchStart::Everywhere,
            toolbar_fold_right: true,
            new_install_look_applied: true,
            list_column_widths: Default::default(),
            single_key_shortcuts: true,
            gmail_keys: false,
            key_changes: KeyChanges::default(),
            keep_downloads_days: 0,
            run_in_background: false,
            autostart: false,
            start_fullscreen: false,
            reading_pane: ReadingPane::Right,
            tray: false,
            tray_icon: TrayIcon::default(),
            tray_mail: true,
            launcher_count: true,
            launcher_badge: None,
            print: PrintOptions::default(),
        }
    }
}

pub(super) fn privacy_path() -> Option<PathBuf> {
    config_file("privacy.toml")
}

pub(crate) fn load_privacy() -> PrivacyFile {
    let Some(path) = privacy_path() else {
        return PrivacyFile::default();
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return PrivacyFile::default();
    };
    let mut file = toml::from_str::<PrivacyFile>(&text).unwrap_or_default();
    let moved = toml::from_str::<LegacySwitches>(&text).is_ok_and(|old| old.place(&mut file));
    if apply_new_defaults(&mut file) || moved {
        if let Ok(toml) = toml::to_string_pretty(&file) {
            let _ = write_private(&path, &toml);
        }
    }
    file
}

impl PrivacyFile {
    /// The launcher badge choice, falling back to the on/off switch it
    /// replaced.
    pub(crate) fn launcher_badge(&self) -> LauncherBadge {
        self.launcher_badge.unwrap_or(if self.launcher_count {
            LauncherBadge::AllUnread
        } else {
            LauncherBadge::Off
        })
    }
}

/// Persist all app settings together (so no field is clobbered).
pub(crate) fn save_privacy(file: PrivacyFile) {
    save_private_toml(privacy_path(), &file, "privacy settings", true);
}
