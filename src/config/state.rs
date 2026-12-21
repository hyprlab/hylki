//! state.toml: what the app remembers between runs that is not a
//! preference (pane sizes, the drawer and gallery, the last view, fetch
//! modes, recent fonts, one-time flags).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use super::{config_file, default_on, read_toml, save_plain_toml};

// ---------------------------------------------------------------------------
// Keyring health check + one-time setup-help flag
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize, Serialize)]
pub(super) struct StateFile {
    /// Set once the user dismisses the Linux Mint keyring setup tip.
    #[serde(default)]
    mint_keyring_help_dismissed: bool,
    /// In-message attachment drawer: collapsed (showing only its header).
    #[serde(default)]
    drawer_collapsed: bool,
    /// The way of asking for message summaries that worked for an account
    /// whose server rejects the default (#226), by email: "headers",
    /// "no-previews" or "headers-no-previews". Absent = the default. Written
    /// only once a stepped-to mode has actually loaded a folder, so a
    /// launch starts there instead of failing its way down the ladder.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    fetch_modes: std::collections::BTreeMap<String, String>,
    /// When each account's server last rejected the list-preview items, in
    /// seconds since the epoch, by email. A rejection is believed for
    /// [`PREVIEW_RECHECK_SECS`] and then tried again: one that came from a
    /// single odd message, or a server since fixed, otherwise cost the
    /// account its previews for good. A "no-previews" mode with no time
    /// here is from before this was kept, and is tried again too.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    previews_rejected_at: std::collections::BTreeMap<String, i64>,
    /// Expanded attachment-drawer height in px (the dragged split).
    #[serde(default = "default_drawer_height")]
    drawer_height: i32,
    /// Attachment drawer shows an alphabetical list instead of the thumbnail grid.
    #[serde(default)]
    drawer_list_view: bool,
    /// The drawer's list view sorts Z→A instead of A→Z.
    #[serde(default)]
    drawer_sort_desc: bool,
    /// Attachments gallery shows a table instead of the thumbnail grid.
    #[serde(default)]
    gallery_table_view: bool,
    /// How many thumbnails the attachments gallery puts in a row, at
    /// most (a narrow window fits fewer).
    #[serde(default = "default_gallery_columns")]
    pub(super) gallery_columns: u32,
    /// Attachments gallery sort criterion (the sort dropdown's row index).
    #[serde(default)]
    gallery_sort: u32,
    /// Attachments gallery: each file once, as its newest version in a
    /// conversation (#841).
    #[serde(default)]
    gallery_group_versions: bool,
    /// Attachments gallery: pull from Archive folders.
    #[serde(default = "default_on")]
    pub(super) gallery_archive: bool,
    /// Attachments gallery: pull from folders that are neither Inbox nor
    /// Archive (custom folders and Starred).
    #[serde(default = "default_on")]
    pub(super) gallery_other: bool,
    /// Attachments gallery: folders the user ticked or unticked by hand in the
    /// folder list, as "<account id>\t<path>\t<0|1>". Only folders that differ
    /// from their kind's default are stored, so a new folder on the server
    /// follows the default rather than an entry that predates it.
    #[serde(default)]
    gallery_folders: Vec<String>,
    /// Message-list pane width in px (#28 — it reset every launch).
    #[serde(default = "default_list_pane_width")]
    pub(super) list_pane_width: i32,
    /// The list's height with the reader below it (#475).
    #[serde(default = "default_list_pane_height")]
    list_pane_height: i32,
    /// The list's share of the window beside the reader and above it, for
    /// `list_follows_window` (#648). 0 until worked out from the size.
    #[serde(default)]
    list_pane_width_share: f64,
    #[serde(default)]
    list_pane_height_share: f64,
    /// Contacts view: the contact-list pane's width in px.
    #[serde(default = "default_contacts_pane_width")]
    contacts_pane_width: i32,
    /// What the docked sidebar's dragged edge adds to its usual width, in
    /// px (#769). 0 = never dragged.
    #[serde(default)]
    sidebar_extra_width: i32,
    /// The About window's height, remembering the user's vertical resize.
    /// (The settings window's is fixed since its two-pane layout, #141; an
    /// old `prefs_height` key in the file is ignored.)
    #[serde(default = "default_about_height")]
    about_height: i32,
    /// Split-reply panel height in px (the dragged divider). 0 = never
    /// dragged: the panel opens at its computed default.
    #[serde(default)]
    split_reply_height: i32,
    /// The welcome wizard has been completed once (Start Reading pressed),
    /// so an install with no accounts is not greeted with it again — a
    /// restart right after the wizard, for the app icon, must not loop.
    #[serde(default)]
    wizard_completed: bool,
    /// The Flatpak runtime commit under which WebKit hung on the host's
    /// fonts and was given the runtime's own instead (#296). Kept per
    /// commit, so a runtime update gets another try with every font.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    web_font_fallback: Option<String>,
    /// The mail view open last (#256): an account's folder, or All Inboxes
    /// when `email` is empty. Accounts are named by address, which stays
    /// true across launches where an account's number may not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_view: Option<LastView>,
    /// The account whose mail was open last, kept through a visit to All
    /// Inboxes so "the last account's inbox" still has an account to mean.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    last_account: String,
    /// The icon generation whose default has been asserted over the stored
    /// choice (see `app_icon::ICON_GENERATION`): a release that brings a new
    /// authoritative icon bumps the constant, and the first start on it puts
    /// that icon on every install once, whatever was chosen before.
    #[serde(default)]
    app_icon_generation: u32,
    /// The chosen app icon (an id from `app_icon::catalog`). Absent until
    /// the first start of a build that offers the choice settles it — see
    /// `app_icon::init_on_startup`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    app_icon: Option<String>,
    /// Each folder's unread count as of the last time it was looked at
    /// (#343), keyed "address␟folder path".
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    unread_seen: std::collections::BTreeMap<String, u32>,
    /// The fonts last picked with the composer's Other Font… (#358), the
    /// newest first, for the font menu to offer again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    recent_fonts: Vec<RecentFont>,
    /// The EDS calendar and task list a message was last made into an
    /// event or a task in (#564), by source UID: the dialog's first choice.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    last_calendar: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    last_task_list: String,
    /// The emoji choosers' last choice of One Color over Color (#821).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    emoji_one_color: bool,
    /// The alarms the last such event had, in minutes before its start.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    last_event_alarms: Vec<u32>,
    /// The CSV file last chosen for a mail merge (#447): the field palette
    /// offers its columns, and the merge starts from it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    merge_file: String,
    /// How fast a mail merge sends, as last set in its dialog.
    #[serde(default, skip_serializing_if = "MergeRate::is_default")]
    merge_rate: MergeRate,
}

/// A mail merge's sending rate (#447): at most `count` messages a minute,
/// or an hour, for a provider that limits how fast mail may go out. Off,
/// each message goes as soon as the one before it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct MergeRate {
    #[serde(default)]
    pub(crate) on: bool,
    #[serde(default = "default_merge_count")]
    pub(crate) count: u32,
    #[serde(default)]
    pub(crate) per_hour: bool,
}

fn default_merge_count() -> u32 {
    30
}

impl Default for MergeRate {
    fn default() -> Self {
        Self {
            on: false,
            count: default_merge_count(),
            per_hour: false,
        }
    }
}

impl MergeRate {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The wait from one message to the next, if the rate is limited.
    pub(crate) fn interval(&self) -> Option<std::time::Duration> {
        let period = if self.per_hour { 3600.0 } else { 60.0 };
        (self.on && self.count > 0)
            .then(|| std::time::Duration::from_secs_f64(period / f64::from(self.count)))
    }
}

/// A font family picked in the composer (#358), and whether it is
/// monospaced, which decides the generic family it falls back to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct RecentFont {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) mono: bool,
}

/// How many picked fonts the font menu keeps.
const RECENT_FONTS: usize = 5;

pub(crate) fn load_recent_fonts() -> Vec<RecentFont> {
    load_state().recent_fonts
}

/// Put `font` at the head of the recent fonts, once, and keep the newest
/// few.
pub(crate) fn note_recent_font(font: RecentFont) {
    update_state(|s| {
        s.recent_fonts
            .retain(|f| !f.name.eq_ignore_ascii_case(&font.name));
        s.recent_fonts.insert(0, font);
        s.recent_fonts.truncate(RECENT_FONTS);
    });
}

fn default_about_height() -> i32 {
    740
}

pub(super) fn default_list_pane_width() -> i32 {
    350
}

fn default_list_pane_height() -> i32 {
    320
}

fn default_contacts_pane_width() -> i32 {
    280
}

fn default_drawer_height() -> i32 {
    160
}

/// The size slider's middle: as many columns again to either side,
/// down to one.
pub(super) fn default_gallery_columns() -> u32 {
    6
}

/// The most thumbnails the attachments gallery puts in a row.
pub(crate) const GALLERY_COLUMNS_MAX: u32 = 11;

pub(super) fn state_path() -> Option<PathBuf> {
    config_file("state.toml")
}

/// Read the remembered UI state. A missing or unreadable file falls back to
/// deserializing an empty document, not to `StateFile::default()`: the derived
/// Default hands every field its type's zero, which is not what the
/// `#[serde(default = …)]` on each one says a first run should get (a pane
/// width of 0, a gallery that pulls from nothing). Every field carries a serde
/// default, so the empty document always parses.
fn load_state() -> StateFile {
    read_toml::<StateFile>(state_path())
        .or_else(|| toml::from_str::<StateFile>("").ok())
        .unwrap_or_default()
}

/// The calendar, or with `task` the task list, last picked for an item
/// made from a message (#564).
pub(crate) fn load_calendar_choice(task: bool) -> String {
    let s = load_state();
    if task {
        s.last_task_list
    } else {
        s.last_calendar
    }
}

pub(crate) fn save_calendar_choice(task: bool, uid: &str) {
    update_state(|s| {
        let slot = if task {
            &mut s.last_task_list
        } else {
            &mut s.last_calendar
        };
        *slot = uid.to_string();
    });
}

/// The CSV file last chosen for a mail merge (#447), while it is there.
pub(crate) fn load_merge_file() -> Option<std::path::PathBuf> {
    let path = std::path::PathBuf::from(load_state().merge_file);
    path.is_file().then_some(path)
}

pub(crate) fn save_merge_file(path: &std::path::Path) {
    update_state(|s| s.merge_file = path.to_string_lossy().to_string());
}

pub(crate) fn load_merge_rate() -> MergeRate {
    load_state().merge_rate
}

pub(crate) fn save_merge_rate(rate: MergeRate) {
    update_state(|s| s.merge_rate = rate);
}

/// Whether the emoji choosers last showed One Color (#821).
pub(crate) fn load_emoji_one_color() -> bool {
    load_state().emoji_one_color
}

pub(crate) fn save_emoji_one_color(one: bool) {
    update_state(|s| s.emoji_one_color = one);
}

/// The alarms the last event made from a message had (#564).
pub(crate) fn load_event_alarms() -> Vec<u32> {
    load_state().last_event_alarms
}

pub(crate) fn save_event_alarms(alarms: &[u32]) {
    update_state(|s| s.last_event_alarms = alarms.to_vec());
}

/// Each folder's unread count when it was last looked at (#343).
pub(crate) fn load_unread_seen() -> std::collections::BTreeMap<String, u32> {
    load_state().unread_seen
}

pub(crate) fn save_unread_seen(seen: &std::collections::BTreeMap<String, u32>) {
    update_state(|s| s.unread_seen = seen.clone());
}

/// Change one thing in state.toml.
fn update_state(change: impl FnOnce(&mut StateFile)) {
    edit_state(|s| {
        change(s);
        true
    });
}

/// Change state.toml when `change` says it changed something. One change
/// at a time: a worker thread saves here too (`save_fetch_mode`), and two
/// read-modify-writes that overlap would lose one of them (#642).
fn edit_state(change: impl FnOnce(&mut StateFile) -> bool) {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _held = LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut s = load_state();
    if change(&mut s) {
        save_state(&s);
    }
}

fn save_state(state: &StateFile) {
    save_plain_toml(state_path(), state);
}

/// A mail view to reopen at launch (#256).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct LastView {
    /// The account's address; empty for All Inboxes.
    #[serde(default)]
    pub(crate) email: String,
    /// The folder's path on the server.
    #[serde(default)]
    pub(crate) path: String,
}

/// The view open last and the account whose mail was open last.
pub(crate) fn load_last_view() -> (Option<LastView>, String) {
    let s = load_state();
    (s.last_view, s.last_account)
}

/// Record the view just opened, unless it is the one already recorded:
/// this runs on every folder switch.
pub(crate) fn save_last_view(view: LastView) {
    edit_state(|s| {
        let account = if view.email.is_empty() {
            s.last_account.clone()
        } else {
            view.email.clone()
        };
        if s.last_view.as_ref() == Some(&view) && s.last_account == account {
            return false;
        }
        s.last_view = Some(view);
        s.last_account = account;
        true
    });
}

/// Whether the welcome wizard has been completed before.
pub(crate) fn wizard_completed() -> bool {
    load_state().wizard_completed
}

pub(crate) fn mark_wizard_completed() {
    edit_state(|s| !std::mem::replace(&mut s.wizard_completed, true));
}

/// The runtime commit WebKit's font fallback was settled under (#296).
pub(crate) fn load_web_font_fallback() -> Option<String> {
    load_state().web_font_fallback.filter(|s| !s.is_empty())
}

pub(crate) fn save_web_font_fallback(runtime: Option<&str>) {
    let runtime = runtime.map(str::to_string);
    edit_state(|s| {
        if s.web_font_fallback == runtime {
            return false;
        }
        s.web_font_fallback = runtime;
        true
    });
}

/// The chosen app icon id, if one has been settled.
pub(crate) fn load_app_icon() -> Option<String> {
    load_state().app_icon.filter(|s| !s.is_empty())
}

pub(crate) fn load_app_icon_generation() -> u32 {
    load_state().app_icon_generation
}

pub(crate) fn save_app_icon_generation(generation: u32) {
    update_state(|s| s.app_icon_generation = generation);
}

pub(crate) fn save_app_icon(id: &str) {
    update_state(|s| s.app_icon = Some(id.to_string()));
}

/// Whether the one-time Mint keyring setup tip has already been dismissed.
pub(crate) fn mint_keyring_help_dismissed() -> bool {
    load_state().mint_keyring_help_dismissed
}

/// Persist that the user dismissed the Mint keyring setup tip ("Don't show again").
pub(crate) fn dismiss_mint_keyring_help() {
    update_state(|s| s.mint_keyring_help_dismissed = true);
}

/// Persisted state of the in-message attachment drawer.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DrawerState {
    /// Expanded content height in px.
    pub(crate) height: i32,
    /// Whether the drawer is collapsed to just its header.
    pub(crate) collapsed: bool,
    /// Thumbnail edge in px.
    pub(crate) thumb: i32,
    /// Show an alphabetical list instead of the thumbnail grid.
    pub(crate) list_view: bool,
    /// Sort the list Z→A instead of A→Z.
    pub(crate) sort_desc: bool,
}

impl Default for DrawerState {
    fn default() -> Self {
        Self {
            height: 160,
            collapsed: false,
            thumb: 56,
            list_view: false,
            sort_desc: false,
        }
    }
}

/// Load the attachment drawer's remembered state. The collapsed flag, view
/// settings and dragged height are persisted; thumbnail size always starts at
/// its default.
pub(crate) fn load_drawer_state() -> DrawerState {
    let s = load_state();
    DrawerState {
        collapsed: s.drawer_collapsed,
        list_view: s.drawer_list_view,
        sort_desc: s.drawer_sort_desc,
        height: s.drawer_height.clamp(96, 4000),
        ..DrawerState::default()
    }
}

/// The remembered summary-fetch mode for an account (#226), as
/// (use ENVELOPE, preview items rejected). The default when nothing is known.
/// A rejection older than [`PREVIEW_RECHECK_SECS`] is not reported, so the
/// next launch asks for previews again.
pub(crate) fn load_fetch_mode(email: &str) -> (bool, bool) {
    let s = load_state();
    let key = email.to_ascii_lowercase();
    let (envelope, rejected) = fetch_mode_from_name(s.fetch_modes.get(&key).map(String::as_str));
    let at = s.previews_rejected_at.get(&key).copied();
    (envelope, rejected && rejection_current(at, unix_now()))
}

/// How long a server's rejection of the preview items is believed: a week.
/// A server that still rejects them costs one unreadable fetch and a
/// reconnect a week, against a list without previews for good.
pub(super) const PREVIEW_RECHECK_SECS: i64 = 7 * 24 * 60 * 60;

/// Whether a rejection stamped at `at` still holds at `now`. A stamp from
/// the future (the clock set back) counts by its distance too, so it cannot
/// hold forever.
pub(super) fn rejection_current(at: Option<i64>, now: i64) -> bool {
    at.is_some_and(|t| now.abs_diff(t) < PREVIEW_RECHECK_SECS.unsigned_abs())
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// A fetch mode as state.toml names it, read back; the default for no name
/// or one this build does not know.
pub(super) fn fetch_mode_from_name(name: Option<&str>) -> (bool, bool) {
    match name {
        Some("headers") => (false, false),
        Some("no-previews") => (true, true),
        Some("headers-no-previews") => (false, true),
        _ => (true, false),
    }
}

/// The name state.toml keeps a fetch mode under; `None` for the default,
/// which is stored as no entry at all.
pub(super) fn fetch_mode_name(use_envelope: bool, previews_rejected: bool) -> Option<&'static str> {
    match (use_envelope, previews_rejected) {
        (true, false) => None,
        (false, false) => Some("headers"),
        (true, true) => Some("no-previews"),
        (false, true) => Some("headers-no-previews"),
    }
}

/// Remember the summary-fetch mode that worked for an account (#226); the
/// default is remembered by forgetting.
pub(crate) fn save_fetch_mode(email: &str, use_envelope: bool, previews_rejected: bool) {
    let mode = fetch_mode_name(use_envelope, previews_rejected);
    let key = email.to_ascii_lowercase();
    edit_state(|s| {
        // A rejection is saved only when a fetch has just failed on the
        // preview items, so its time is always now.
        let stamped = if previews_rejected {
            s.previews_rejected_at.insert(key.clone(), unix_now());
            true
        } else {
            s.previews_rejected_at.remove(&key).is_some()
        };
        if s.fetch_modes.get(&key).map(String::as_str) == mode {
            return stamped;
        }
        match mode {
            Some(m) => {
                s.fetch_modes.insert(key, m.to_string());
            }
            None => {
                s.fetch_modes.remove(&key);
            }
        }
        true
    });
}

/// Persist whether the attachment drawer is collapsed.
pub(crate) fn save_drawer_collapsed(collapsed: bool) {
    update_state(|s| s.drawer_collapsed = collapsed);
}

/// Persist the attachment drawer's expanded (dragged) height.
pub(crate) fn save_drawer_height(height: i32) {
    update_state(|s| s.drawer_height = height.clamp(96, 4000));
}

/// Persist the attachment drawer's view mode (list vs. thumbnail grid).
pub(crate) fn save_drawer_list_view(list_view: bool) {
    update_state(|s| s.drawer_list_view = list_view);
}

/// Persist the attachment drawer's list sort direction.
pub(crate) fn save_drawer_sort_desc(desc: bool) {
    update_state(|s| s.drawer_sort_desc = desc);
}

/// The attachments gallery's remembered view settings:
/// (table view, thumbnails a row, sort index).
pub(crate) fn load_gallery_view() -> (bool, u32, u32) {
    let s = load_state();
    (
        s.gallery_table_view,
        s.gallery_columns.clamp(1, GALLERY_COLUMNS_MAX),
        s.gallery_sort,
    )
}

/// Persist whether the attachments gallery shows the table view.
pub(crate) fn save_gallery_table_view(table: bool) {
    update_state(|s| s.gallery_table_view = table);
}

/// Persist how many thumbnails the attachments gallery puts in a row.
pub(crate) fn save_gallery_columns(columns: u32) {
    update_state(|s| s.gallery_columns = columns);
}

/// Persist the attachments gallery's sort criterion (dropdown row index).
pub(crate) fn save_gallery_sort(sort: u32) {
    update_state(|s| s.gallery_sort = sort);
}

/// Whether the attachments gallery groups the versions of a file.
pub(crate) fn load_gallery_group_versions() -> bool {
    load_state().gallery_group_versions
}

pub(crate) fn save_gallery_group_versions(on: bool) {
    update_state(|s| s.gallery_group_versions = on);
}

/// One per-folder gallery override as it is stored: "<account id>\t<path>\t<0|1>".
/// A mailbox path can hold almost any byte a server chooses, but never a tab.
pub(super) fn encode_gallery_folder(id: u32, path: &str, on: bool) -> String {
    format!("{id}\t{path}\t{}", u8::from(on))
}

/// Read back [`encode_gallery_folder`]; `None` for an entry that is not in that
/// shape, so a hand-edited or older file loses only the bad line.
pub(super) fn decode_gallery_folder(entry: &str) -> Option<(u32, String, bool)> {
    let mut parts = entry.splitn(3, '\t');
    let id: u32 = parts.next()?.parse().ok()?;
    let path = parts.next()?;
    let on = parts.next()?;
    if path.is_empty() {
        return None;
    }
    Some((id, path.to_string(), on == "1"))
}

/// The attachments gallery's remembered folder scope: (pull from Archive,
/// pull from other folders, per-folder overrides as (account id, path, on)).
pub(crate) fn load_gallery_scope() -> (bool, bool, Vec<(u32, String, bool)>) {
    let s = load_state();
    let folders = s
        .gallery_folders
        .iter()
        .filter_map(|e| decode_gallery_folder(e))
        .collect();
    (s.gallery_archive, s.gallery_other, folders)
}

/// Persist the attachments gallery's folder scope.
pub(crate) fn save_gallery_scope(archive: bool, other: bool, folders: &[(u32, String, bool)]) {
    update_state(|s| {
        s.gallery_archive = archive;
        s.gallery_other = other;
        s.gallery_folders = folders
            .iter()
            .map(|(id, path, on)| encode_gallery_folder(*id, path, *on))
            .collect();
    });
}

/// The split-reply panel's dragged height; 0 when it has never been dragged
/// (the caller computes an opening default from the pane).
pub(crate) fn load_split_reply_height() -> i32 {
    let h = load_state().split_reply_height;
    if h == 0 {
        0
    } else {
        h.clamp(220, 4000)
    }
}

pub(crate) fn save_split_reply_height(height: i32) {
    update_state(|s| s.split_reply_height = height.clamp(220, 4000));
}

/// What the docked sidebar's dragged edge adds to its usual width.
pub(crate) fn load_sidebar_extra_width() -> i32 {
    load_state().sidebar_extra_width.clamp(0, SIDEBAR_EXTRA_MAX)
}

pub(crate) fn save_sidebar_extra_width(extra: i32) {
    update_state(|s| s.sidebar_extra_width = extra.clamp(0, SIDEBAR_EXTRA_MAX));
}

/// A wider sidebar than any screen leaves room for is a broken file.
const SIDEBAR_EXTRA_MAX: i32 = 4000;

/// The About window's height: tall by default, remembering the user's own
/// vertical resize across restarts.
pub(crate) fn load_about_height() -> i32 {
    load_state().about_height.clamp(400, 4000)
}

pub(crate) fn save_about_height(height: i32) {
    update_state(|s| s.about_height = height.clamp(400, 4000));
}

/// The message-list pane's remembered width (clamped to something sane).
pub(crate) fn load_list_pane_width() -> i32 {
    load_state().list_pane_width.clamp(290, 4000)
}

/// The list's height with the reader below it (#475).
pub(crate) fn load_list_pane_height() -> i32 {
    load_state().list_pane_height.clamp(120, 4000)
}

/// The list's share of the split beside the reader and above it (#648).
pub(crate) fn load_list_pane_shares() -> (f64, f64) {
    let s = load_state();
    (
        list_share(s.list_pane_width_share),
        list_share(s.list_pane_height_share),
    )
}

/// A share the list can have: anything else is not worked out yet.
pub(super) fn list_share(value: f64) -> f64 {
    if (0.05..=0.95).contains(&value) {
        value
    } else {
        0.0
    }
}

/// The list's width and height as the user dragged them (#28, #475), and
/// the share of the window each was (#648).
pub(crate) fn save_list_split(width: i32, height: i32, width_share: f64, height_share: f64) {
    update_state(|s| {
        s.list_pane_width = width.clamp(290, 4000);
        s.list_pane_height = height.clamp(120, 4000);
        s.list_pane_width_share = list_share(width_share);
        s.list_pane_height_share = list_share(height_share);
    });
}

/// The contacts view's remembered list-pane width (280 is also its floor).
pub(crate) fn load_contacts_pane_width() -> i32 {
    load_state().contacts_pane_width.clamp(280, 4000)
}

pub(crate) fn save_contacts_pane_width(width: i32) {
    update_state(|s| s.contacts_pane_width = width.clamp(280, 4000));
}
