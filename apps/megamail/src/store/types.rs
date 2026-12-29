//! Public domain types shared across the mail store and GPUI views.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutMode {
    Full,
    #[default]
    Right,
    Below,
}

impl LayoutMode {
    pub fn next(self) -> Self {
        match self {
            LayoutMode::Full => LayoutMode::Right,
            LayoutMode::Right => LayoutMode::Below,
            LayoutMode::Below => LayoutMode::Full,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            LayoutMode::Full => "Full",
            LayoutMode::Right => "Right",
            LayoutMode::Below => "Below",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReaderMode {
    #[default]
    Original,
    Clean,
    Text,
}

impl ReaderMode {
    pub fn next(self) -> Self {
        match self {
            ReaderMode::Original => ReaderMode::Clean,
            ReaderMode::Clean => ReaderMode::Text,
            ReaderMode::Text => ReaderMode::Original,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            ReaderMode::Original => "Original",
            ReaderMode::Clean => "Clean",
            ReaderMode::Text => "Text",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SplitKind {
    #[default]
    All,
    People,
    Screener,
    Updates,
    Newsletters,
}

impl SplitKind {
    pub const ALL: [SplitKind; 5] = [
        SplitKind::All,
        SplitKind::People,
        SplitKind::Screener,
        SplitKind::Updates,
        SplitKind::Newsletters,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            SplitKind::All => "All",
            SplitKind::People => "People",
            SplitKind::Screener => "Screener",
            SplitKind::Updates => "Updates",
            SplitKind::Newsletters => "Lists",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FilterMode {
    #[default]
    All,
    Unread,
    Starred,
    Attachments,
}

impl FilterMode {
    pub const ALL: [FilterMode; 4] = [
        FilterMode::All,
        FilterMode::Unread,
        FilterMode::Starred,
        FilterMode::Attachments,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            FilterMode::All => "All",
            FilterMode::Unread => "Unread",
            FilterMode::Starred => "Starred",
            FilterMode::Attachments => "Attachments",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SortMode {
    #[default]
    Newest,
    UnreadFirst,
    GroupBySender,
}

/// Semantic email-type bundling mode for the thread list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GroupMode {
    #[default]
    None,
    ByTypeNewest,
    ByTypeCount,
}

/// Time-range filter for visible threads and bundle totals.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum TimeRange {
    #[default]
    AllTime,
    Today,
    Last24Hours,
    Last7Days,
    Last30Days,
    ThisMonth,
    Custom {
        start_ts: i64,
        end_ts: i64,
        label: String,
    },
}

impl TimeRange {
    pub const PRESETS: [TimeRangePreset; 6] = [
        TimeRangePreset::AllTime,
        TimeRangePreset::Today,
        TimeRangePreset::Last24Hours,
        TimeRangePreset::Last7Days,
        TimeRangePreset::Last30Days,
        TimeRangePreset::ThisMonth,
    ];

    pub fn is_active(&self) -> bool {
        !matches!(self, TimeRange::AllTime)
    }

    pub fn label(&self) -> String {
        match self {
            TimeRange::AllTime => "All time".to_owned(),
            TimeRange::Today => "Today".to_owned(),
            TimeRange::Last24Hours => "Last 24h".to_owned(),
            TimeRange::Last7Days => "Last 7d".to_owned(),
            TimeRange::Last30Days => "Last 30d".to_owned(),
            TimeRange::ThisMonth => "This month".to_owned(),
            TimeRange::Custom { label, .. } => label.clone(),
        }
    }
}

/// Fixed preset options for [`TimeRange`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeRangePreset {
    AllTime,
    Today,
    Last24Hours,
    Last7Days,
    Last30Days,
    ThisMonth,
}

impl TimeRangePreset {
    pub fn label(self) -> &'static str {
        match self {
            TimeRangePreset::AllTime => "All time",
            TimeRangePreset::Today => "Today",
            TimeRangePreset::Last24Hours => "Last 24 hours",
            TimeRangePreset::Last7Days => "Last 7 days",
            TimeRangePreset::Last30Days => "Last 30 days",
            TimeRangePreset::ThisMonth => "This month",
        }
    }

    pub fn to_range(self) -> TimeRange {
        match self {
            TimeRangePreset::AllTime => TimeRange::AllTime,
            TimeRangePreset::Today => TimeRange::Today,
            TimeRangePreset::Last24Hours => TimeRange::Last24Hours,
            TimeRangePreset::Last7Days => TimeRange::Last7Days,
            TimeRangePreset::Last30Days => TimeRange::Last30Days,
            TimeRangePreset::ThisMonth => TimeRange::ThisMonth,
        }
    }

    pub fn matches_range(self, range: &TimeRange) -> bool {
        matches!(
            (self, range),
            (TimeRangePreset::AllTime, TimeRange::AllTime)
                | (TimeRangePreset::Today, TimeRange::Today)
                | (TimeRangePreset::Last24Hours, TimeRange::Last24Hours)
                | (TimeRangePreset::Last7Days, TimeRange::Last7Days)
                | (TimeRangePreset::Last30Days, TimeRange::Last30Days)
                | (TimeRangePreset::ThisMonth, TimeRange::ThisMonth)
        )
    }
}

/// Placement mode for the email composer relative to the reading pane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ComposerDockMode {
    #[default]
    DockedBelow,
    DockedAbove,
    Floating,
}

impl ComposerDockMode {
    pub fn label(self) -> &'static str {
        match self {
            ComposerDockMode::DockedBelow => "Below email",
            ComposerDockMode::DockedAbove => "Above email",
            ComposerDockMode::Floating => "Floating",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ThemePreset {
    #[default]
    Spectrum,
    Superhuman,
    Paper,
    Midnight,
    Custom,
}

impl ThemePreset {
    pub const ALL: [ThemePreset; 5] = [
        ThemePreset::Spectrum,
        ThemePreset::Superhuman,
        ThemePreset::Paper,
        ThemePreset::Midnight,
        ThemePreset::Custom,
    ];

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            ThemePreset::Spectrum => "Spectrum",
            ThemePreset::Superhuman => "Superhuman",
            ThemePreset::Paper => "Paper",
            ThemePreset::Midnight => "Midnight",
            ThemePreset::Custom => "Custom",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            ThemePreset::Spectrum => "Adobe neutral · Blue",
            ThemePreset::Superhuman => "Obsidian · Violet",
            ThemePreset::Paper => "Warm linen · Teal",
            ThemePreset::Midnight => "Deep slate · Sky",
            ThemePreset::Custom => "Your own colors",
        }
    }
}

/// Minimum allowed UI corner radius (sharp corners, px).
pub const MIN_CORNER_RADIUS: u8 = 0;
/// Maximum allowed UI corner radius (soft rounded corners, px).
pub const MAX_CORNER_RADIUS: u8 = 24;
/// Default UI corner radius matching Spectrum 2 `RADIUS_MD` (`8px`).
pub const DEFAULT_CORNER_RADIUS: u8 = 8;

/// Clamp a user-supplied corner radius into `[MIN_CORNER_RADIUS, MAX_CORNER_RADIUS]`.
#[inline]
pub fn clamp_corner_radius(radius: u8) -> u8 {
    radius.clamp(MIN_CORNER_RADIUS, MAX_CORNER_RADIUS)
}

/// User-defined hex color palette used when [`ThemePreset::Custom`] is active.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomThemeColors {
    pub bg_canvas: String,
    pub bg_surface: String,
    pub accent: String,
    pub text_primary: String,
    pub border: String,
}

impl Default for CustomThemeColors {
    fn default() -> Self {
        Self {
            bg_canvas: "#14161F".into(),
            bg_surface: "#1C1F2B".into(),
            accent: "#7C6FFF".into(),
            text_primary: "#F3F4F8".into(),
            border: "#2E3347".into(),
        }
    }
}

/// Named, versioned appearance entry stored in the user's local theme library.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NamedTheme {
    pub version: u8,
    pub id: String,
    pub name: String,
    pub colors: CustomThemeColors,
    pub corner_radius: u8,
    pub density: Density,
    pub ui_scale: UiScale,
}

impl Default for NamedTheme {
    fn default() -> Self {
        Self {
            version: 1,
            id: String::new(),
            name: String::new(),
            colors: CustomThemeColors::default(),
            corner_radius: DEFAULT_CORNER_RADIUS,
            density: Density::Comfortable,
            ui_scale: UiScale::Default,
        }
    }
}

impl NamedTheme {
    /// Build a versioned [`NamedTheme`] with a normalized slug ID derived from `name`.
    pub fn new(
        id: String,
        name: String,
        colors: CustomThemeColors,
        corner_radius: u8,
        density: Density,
        ui_scale: UiScale,
    ) -> Self {
        Self {
            version: 1,
            id,
            name,
            colors,
            corner_radius: clamp_corner_radius(corner_radius),
            density,
            ui_scale,
        }
    }

    /// Generate a stable ASCII slug prefix for a theme display name.
    pub fn slug_for_name(name: &str) -> String {
        let mut slug = String::new();
        let mut prev_dash = false;
        for ch in name.trim().chars() {
            if ch.is_ascii_alphanumeric() {
                slug.push(ch.to_ascii_lowercase());
                prev_dash = false;
            } else if !prev_dash && !slug.is_empty() {
                slug.push('-');
                prev_dash = true;
            }
        }
        let trimmed = slug.trim_end_matches('-');
        if trimmed.is_empty() {
            "theme".to_owned()
        } else {
            trimmed.to_owned()
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Density {
    Compact,
    #[default]
    Comfortable,
    Spacious,
}

impl Density {
    #[allow(dead_code)]
    pub const ALL: [Density; 3] = [Density::Compact, Density::Comfortable, Density::Spacious];

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Density::Compact => "Compact",
            Density::Comfortable => "Comfortable",
            Density::Spacious => "Spacious",
        }
    }

    pub fn space_factor(self) -> f32 {
        match self {
            Density::Compact => 0.78,
            Density::Comfortable => 1.0,
            Density::Spacious => 1.24,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UiScale {
    Small,
    #[default]
    Default,
    Large,
}

impl UiScale {
    #[allow(dead_code)]
    pub const ALL: [UiScale; 3] = [UiScale::Small, UiScale::Default, UiScale::Large];

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            UiScale::Small => "Small (90%)",
            UiScale::Default => "Default (100%)",
            UiScale::Large => "Large (112%)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            UiScale::Small => "90%",
            UiScale::Default => "100%",
            UiScale::Large => "112%",
        }
    }

    pub fn factor(self) -> f32 {
        match self {
            UiScale::Small => 0.90,
            UiScale::Default => 1.0,
            UiScale::Large => 1.12,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum FolderKind {
    Inbox,
    Important,
    PaperTrail,
    Starred,
    Snoozed,
    Sent,
    Drafts,
    AllMail,
    Archive,
    Spam,
    Trash,
    Custom(String),
}

impl FolderKind {
    pub fn label(&self) -> String {
        match self {
            FolderKind::Inbox => "Inbox".into(),
            FolderKind::Important => "Important".into(),
            FolderKind::PaperTrail => "Paper Trail".into(),
            FolderKind::Starred => "Starred".into(),
            FolderKind::Snoozed => "Snoozed".into(),
            FolderKind::Sent => "Sent".into(),
            FolderKind::Drafts => "Drafts".into(),
            FolderKind::AllMail => "All Mail".into(),
            FolderKind::Archive => "Archive".into(),
            FolderKind::Spam => "Spam".into(),
            FolderKind::Trash => "Trash".into(),
            FolderKind::Custom(name) => name.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnoozePreset {
    LaterToday,
    TomorrowMorning,
    NextWeek,
    ThreeDays,
}

/// Target of a [`MailAction`]: an explicit thread ID, an explicit batch of thread IDs
/// (such as a collapsed semantic bundle), or the current selection.
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionTarget {
    Thread(String),
    Threads(Vec<String>),
    Selection,
}

/// Typed mailbox mutation routed through [`crate::store::MailStore::execute_action`].
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MailAction {
    Archive,
    Trash,
    ToggleStar,
    SetStar(bool),
    ToggleRead,
    SetRead(bool),
    TogglePin,
    Snooze(SnoozePreset),
    MoveTo(String),
    Unsubscribe,
    MarkSpam,
    ApproveSender,
    BlockSender,
    ToggleVip,
}

impl SnoozePreset {
    pub const ALL: [SnoozePreset; 4] = [
        SnoozePreset::LaterToday,
        SnoozePreset::TomorrowMorning,
        SnoozePreset::NextWeek,
        SnoozePreset::ThreeDays,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            SnoozePreset::LaterToday => "Later today",
            SnoozePreset::TomorrowMorning => "Tomorrow morning",
            SnoozePreset::NextWeek => "Next week",
            SnoozePreset::ThreeDays => "In 3 days",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SendLaterPreset {
    InOneHour,
    TomorrowMorning,
    NextMonday,
}

impl SendLaterPreset {
    pub const ALL: [SendLaterPreset; 3] = [
        SendLaterPreset::InOneHour,
        SendLaterPreset::TomorrowMorning,
        SendLaterPreset::NextMonday,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            SendLaterPreset::InOneHour => "In 1 hour",
            SendLaterPreset::TomorrowMorning => "Tomorrow morning",
            SendLaterPreset::NextMonday => "Next Monday",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DmarcStatus {
    Pass,
    #[default]
    Neutral,
    Fail,
    Suspicious,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct AccountSummary {
    pub aliases: Vec<String>,
    pub id: String,
    pub label: String,
    pub email: String,
    pub unread: usize,
    pub connected: bool,
    pub syncing: bool,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct FolderSummary {
    pub id: String,
    pub kind: FolderKind,
    pub name: String,
    pub unread: usize,
    pub total: usize,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct ThreadRow {
    pub id: String,
    pub account_id: String,
    pub folder_id: String,
    pub uid: u32,
    pub sender_name: String,
    pub sender_email: String,
    pub recipients_label: String,
    pub subject: String,
    pub snippet: String,
    pub timestamp: String,
    pub unread: bool,
    pub starred: bool,
    pub has_attachments: bool,
    pub message_count: usize,
    pub split: SplitKind,
    pub dmarc: DmarcStatus,
    pub snoozed_until: Option<String>,
    pub needs_reply: bool,
    pub avatar_path: Option<std::path::PathBuf>,
    pub date_group: String,
    pub timestamp_secs: i64,
    pub email_type_key: String,
    pub email_type_label: String,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileCategory {
    All,
    Pdf,
    Image,
    Doc,
    Audio,
    Other,
}

impl FileCategory {
    pub const ALL: [FileCategory; 6] = [
        FileCategory::All,
        FileCategory::Pdf,
        FileCategory::Image,
        FileCategory::Doc,
        FileCategory::Audio,
        FileCategory::Other,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FileCategory::All => "All",
            FileCategory::Pdf => "PDFs",
            FileCategory::Image => "Images",
            FileCategory::Doc => "Docs",
            FileCategory::Audio => "Audio",
            FileCategory::Other => "Other",
        }
    }

    pub fn classify(name: &str, mime: &str) -> Self {
        let lower = name.to_ascii_lowercase();
        let m = mime.to_ascii_lowercase();
        if m.contains("pdf") || lower.ends_with(".pdf") {
            Self::Pdf
        } else if m.starts_with("image/")
            || lower.ends_with(".png")
            || lower.ends_with(".jpg")
            || lower.ends_with(".jpeg")
            || lower.ends_with(".webp")
            || lower.ends_with(".gif")
            || lower.ends_with(".svg")
        {
            Self::Image
        } else if m.starts_with("audio/")
            || lower.ends_with(".wav")
            || lower.ends_with(".mp3")
            || lower.ends_with(".flac")
            || lower.ends_with(".aiff")
            || lower.ends_with(".m4a")
            || lower.ends_with(".ogg")
        {
            Self::Audio
        } else if lower.ends_with(".doc")
            || lower.ends_with(".docx")
            || lower.ends_with(".xls")
            || lower.ends_with(".xlsx")
            || lower.ends_with(".csv")
            || lower.ends_with(".txt")
            || lower.ends_with(".md")
            || lower.ends_with(".rtf")
            || lower.ends_with(".pptx")
            || lower.ends_with(".odt")
        {
            Self::Doc
        } else {
            Self::Other
        }
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct FileGalleryItem {
    pub thread_id: String,
    pub subject: String,
    pub sender_name: String,
    pub sender_email: String,
    pub date: String,
    pub sort_ts: i64,
    pub name: String,
    pub mime: String,
    pub size_bytes: usize,
    pub category: FileCategory,
    pub account_num: u32,
    pub folder_path: String,
    pub uid: u32,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct AttachmentMeta {
    pub name: String,
    pub mime: String,
    pub size_bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageSource {
    pub account_id: u32,
    pub folder: String,
    pub uid: u32,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct MessageItem {
    pub source: Option<MessageSource>,
    pub reply_to: String,
    pub references: String,
    pub body_loaded: bool,
    pub uid: u32,
    pub message_id: String,
    pub sender_name: String,
    pub sender_email: String,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub subject: String,
    pub date: String,
    pub html: Option<String>,
    pub text: String,
    pub clean_markdown: String,
    pub dmarc: DmarcStatus,
    pub is_junk: bool,
    pub attachments: Vec<AttachmentMeta>,
    pub unsubscribe_url: Option<String>,
    pub unsubscribe_mailto: Option<String>,
    pub one_click_unsubscribe: bool,
    pub collapsed: bool,
    pub avatar_path: Option<std::path::PathBuf>,
    /// Parsed RFC 5545 calendar invitation (`text/calendar`) when present on this message.
    pub invite: Option<megamail_core::models::Invite>,
    /// Current user RSVP verdict (`Accepted` / `Tentative` / `Declined`) if answered.
    pub rsvp_status: Option<megamail_core::models::Rsvp>,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct ThreadDetail {
    pub thread_id: String,
    pub subject: String,
    pub sender_name: String,
    pub sender_email: String,
    pub sender_domain: String,
    pub dmarc: DmarcStatus,
    pub messages: Vec<MessageItem>,
    pub recent_from_sender: Vec<String>,
    pub images_allowed: bool,
    pub avatar_path: Option<std::path::PathBuf>,
}

impl ThreadDetail {
    pub fn primary_index(&self) -> Option<usize> {
        self.messages
            .iter()
            .rposition(|m| !m.collapsed)
            .or_else(|| self.messages.len().checked_sub(1))
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComposeDraft {
    #[serde(default)]
    pub source: Option<MessageSource>,
    pub message_signature: Option<super::EmailSignature>,
    pub references: String,
    pub reply_target: Option<String>,
    pub reply_warning: Option<String>,
    pub id: String,
    pub account_id: String,
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub body: String,
    pub html_body: String,
    pub signature_id: Option<String>,
    pub align: crate::store::signatures::TextAlign,
    pub font: crate::store::signatures::ComposeFont,
    pub font_size_px: u16,
    pub text_color_hex: Option<String>,
    pub pacing: super::mass_mail::MassPacing,
    pub mass_recipients: Vec<crate::store::signatures::MassRecipient>,
    pub agent_draft_id: Option<String>,
    pub archive_after_send: bool,
    pub attachments: Vec<String>,
    pub in_reply_to: Option<String>,
    pub send_later: Option<SendLaterPreset>,
    pub remind_if_no_reply: bool,
    /// Optional exact Unix timestamp parsed from natural language (e.g. `"next tuesday 9am"`).
    pub remind_at_ts: Option<i64>,
}

/// Explicit primary unsubscribe route for a subscription.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubscriptionRoute {
    OneClickPost,
    Mailto,
    WebPage,
    None,
}

/// Truthful outcome of an unsubscribe request for one account- and List-ID-scoped subscription.
/// Never conflates opening a web page or queuing a `mailto:` request with server acceptance.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubscriptionRequestOutcome {
    #[default]
    Idle,
    InFlight {
        route: String,
    },
    WebOpened {
        url: String,
        at_ts: i64,
    },
    RequestQueued {
        route: String,
        at_ts: i64,
    },
    Accepted {
        route: String,
        at_ts: i64,
    },
    Failed {
        error: String,
        at_ts: i64,
    },
}

impl SubscriptionRequestOutcome {
    pub fn is_accepted(&self) -> bool {
        matches!(self, Self::Accepted { .. })
    }

    pub fn is_in_flight(&self) -> bool {
        matches!(self, Self::InFlight { .. } | Self::RequestQueued { .. })
    }
}

/// One frozen message identity belonging to a subscription in a single account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubscriptionMessageTarget {
    pub folder_path: String,
    pub uid: u32,
    pub message_id: String,
    pub is_protected_receipt: bool,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct SubscriptionItem {
    /// Persistent account- and list-scoped key (`acct:<id>:list:<id>` or `acct:<id>:from:<addr>`).
    pub key: String,
    pub account_id: u32,
    pub account_label: String,
    pub sender_email: String,
    pub sender_name: String,
    pub domain: String,
    /// Lowercased `List-Id` when declared by the list; `None` when keyed by sender address.
    pub list_id: Option<String>,
    pub count: usize,
    pub folders: Vec<String>,
    pub sample_subjects: Vec<String>,
    /// Receipts/invoices from this subscription or same sender in this account kept protected from cleanup.
    pub protected_receipt_count: usize,
    /// Timestamp of most recent Sent message from this account to this sender.
    pub last_human_interaction_ts: Option<i64>,
    pub last_message_ts: i64,
    pub one_click_url: Option<String>,
    pub mailto: Option<String>,
    pub web_url: Option<String>,
    /// Frozen cached message identities belonging to this `(account_id, list_key)`.
    pub message_targets: Vec<SubscriptionMessageTarget>,
    pub selected: bool,
    /// True ONLY when an unsubscribe request was genuinely confirmed accepted.
    pub unsubscribed: bool,
    pub outcome: SubscriptionRequestOutcome,
}

impl SubscriptionItem {
    pub fn primary_route(&self) -> SubscriptionRoute {
        if self.one_click_url.is_some() {
            SubscriptionRoute::OneClickPost
        } else if self.mailto.is_some() {
            SubscriptionRoute::Mailto
        } else if self.web_url.is_some() {
            SubscriptionRoute::WebPage
        } else {
            SubscriptionRoute::None
        }
    }

    pub fn has_route(&self) -> bool {
        self.primary_route() != SubscriptionRoute::None
    }
}

/// Action chosen for a reviewed, frozen subscription cleanup plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupAction {
    Archive,
    Trash,
}

/// One exact thread target frozen inside a subscription cleanup review plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanupTargetThread {
    pub thread_id: String,
    pub account_id: u32,
    pub folder_path: String,
    pub uids: Vec<u32>,
}

/// One frozen account- and List-ID-scoped target summary inside a cleanup plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanupScopeSummary {
    pub account_id: u32,
    pub account_label: String,
    pub sender_email: String,
    pub sender_name: String,
    pub list_id: Option<String>,
    pub folders: Vec<String>,
    pub sample_subjects: Vec<String>,
    pub target_threads: Vec<CleanupTargetThread>,
    pub excluded_protected_receipts: usize,
    pub excluded_other_accounts: usize,
    pub excluded_unmatched_list: usize,
}

/// Frozen snapshot of exact targets to inspect before any archive/trash move executes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubscriptionCleanupPlan {
    pub action: CleanupAction,
    pub scopes: Vec<CleanupScopeSummary>,
    pub total_threads: usize,
    pub total_messages: usize,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct UndoBanner {
    pub id: u64,
    pub label: String,
    pub seconds_left: u8,
    pub is_send: bool,
}

/// Visual tone for an explicit outgoing-send delivery confirmation or error notice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeliveryNoticeKind {
    Sending,
    Sent,
    Queued,
    Failed,
    Unconfirmed,
}

/// Persistent status toast for real SMTP delivery confirmation / failure recovery.
#[derive(Clone, Debug)]
pub struct DeliveryNotice {
    pub id: u64,
    pub kind: DeliveryNoticeKind,
    pub message: String,
    pub recoverable_draft: Option<ComposeDraft>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct UserPrefs {
    pub layout: LayoutMode,
    pub reader_mode: ReaderMode,
    pub composer_dock_mode: ComposerDockMode,
    pub group_mode: GroupMode,
    pub dark_mode: Option<bool>,
    pub theme_preset: ThemePreset,
    pub custom_theme: CustomThemeColors,
    pub corner_radius: u8,
    pub saved_themes: Vec<NamedTheme>,
    pub active_theme_id: Option<String>,
    /// User overrides mapping action/command ID (e.g. `"archive"`, `"compose"`) -> GPUI keystroke
    /// string (e.g. `"e"`, `"ctrl-k"`, `"shift-d"`).
    pub custom_keybinds: std::collections::BTreeMap<String, String>,
    pub density: Density,
    pub ui_scale: UiScale,
    pub nav_collapsed: bool,
    pub reduced_motion: bool,
    pub auto_load_images: bool,
    pub show_sender_panel: bool,
    pub auto_advance: bool,
}

impl Default for UserPrefs {
    fn default() -> Self {
        Self {
            layout: LayoutMode::Right,
            reader_mode: ReaderMode::Original,
            composer_dock_mode: ComposerDockMode::DockedBelow,
            group_mode: GroupMode::None,
            dark_mode: None,
            theme_preset: ThemePreset::Spectrum,
            custom_theme: CustomThemeColors::default(),
            corner_radius: DEFAULT_CORNER_RADIUS,
            saved_themes: Vec::new(),
            active_theme_id: None,
            custom_keybinds: std::collections::BTreeMap::new(),
            density: Density::Comfortable,
            ui_scale: UiScale::Default,
            nav_collapsed: false,
            reduced_motion: false,
            auto_load_images: true,
            show_sender_panel: false,
            auto_advance: true,
        }
    }
}

impl UserPrefs {
    /// Resolve the active shortcut string for a command ID (custom override or built-in default).
    pub fn effective_shortcut(&self, cmd_id: &str, default: Option<&str>) -> Option<String> {
        if let Some(custom) = self.custom_keybinds.get(cmd_id) {
            let trimmed = custom.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
        default.map(str::to_owned)
    }
}
