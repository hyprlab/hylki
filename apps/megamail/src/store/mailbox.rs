//! Lean `MailStore` wrapping `megamail-core` workers, cache, config, and demo mode.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use megamail_core::cache::{Cache, SubscriptionSender};
use megamail_core::config::{self, AccountConfig, ServerSecurity};
use megamail_core::discovery::{self, AuthMethod, TlsMode, UsernameTemplate};
use megamail_core::models::{
    Folder as CoreFolder, FolderKind as CoreFolderKind, Message as CoreMessage, Rsvp, SenderCheck,
    SenderTrust,
};
use megamail_core::worker::{
    self, CalendarPart, MailRequest, OutgoingMessage, SendOutcome, WorkerEvent,
};

use crate::store::agent_drafts::{AgentDraft, AgentDraftFields, AgentDraftStore};
use crate::store::avatars;
use crate::store::catch_up::{
    CatchUpMessageInput, CatchUpSnapshot, CatchUpThreadInput, build_catch_up_snapshot,
};
use crate::store::demo;
use crate::store::mass_mail::{
    CampaignJournal, MassCampaignRun, Progress, RecipientSendState, valid_email,
};
use crate::store::preferences::{self, ThemeEdit};
use crate::store::rules::{
    AutoRule, AutoRuleAction, RuleStore, is_high_priority_alert, is_noisy_ci_bot,
};
use crate::store::search::{BodySource, ParsedQuery, SearchDocument, matches_desktop};
use crate::store::signatures::{
    ComposeFont, EmailSignature, QuickSnippet, RichComposeOptions, SignatureStore, SnippetStore,
    TextAlign, compose_body_to_plain, compose_rich_to_html,
};
use crate::store::triage::{
    DateGroupCutoffs, MAX_WEB_OPEN_BATCH, SelectedUnsubscribeRoute, TriageState,
    app_password_guide, classify_email_type, clean_app_password, clean_markdown_from_html,
    date_group_label, domain_of, is_paper_trail_email, normalize_email, open_external_url,
    parse_natural_datetime, plain_reader_text, select_unsubscribe_route, send_later_ts,
    snooze_until_ts, subscription_list_key, subscription_storage_key, subscriptions_from_cache,
    time_range_bounds, unix_now,
};
use crate::store::types::{
    AccountSummary, ActionTarget, AttachmentMeta, CleanupAction, CleanupScopeSummary,
    CleanupTargetThread, ComposeDraft, ComposerDockMode, DeliveryNotice, DeliveryNoticeKind,
    Density, DmarcStatus, FileCategory, FileGalleryItem, FilterMode, FolderKind, FolderSummary,
    GroupMode, LayoutMode, MailAction, MessageItem, ReaderMode, SnoozePreset, SortMode, SplitKind,
    SubscriptionCleanupPlan, SubscriptionItem, SubscriptionRequestOutcome, ThemePreset,
    ThreadDetail, ThreadRow, TimeRange, UiScale, UndoBanner, UserPrefs,
};

const UNDO_SEND_SECS: u8 = 5;
const UNDO_ACTION_SECS: u8 = 6;
const DELIVERY_NOTICE_TTL_SECS: u64 = 5;
const SUBSCRIPTION_WINDOW_DAYS: i64 = 90;
/// Initial SQLite header hydration cap for primary interactive folders
/// (`Inbox`, `Important`, `Sent`, `Drafts`, `Starred`, custom folders).
const INBOX_CACHE_LIMIT: usize = 600;
/// Tighter initial SQLite hydration cap for high-volume archive folders
/// (`AllMail`, `Archive`, `Trash`, `Spam`) so multi-account switches stay fast.
const ARCHIVE_CACHE_LIMIT: usize = 400;
/// Minimum PNG size in bytes matching `avatars::MIN_PNG_BYTES` for disk-index validation.
const AVATAR_MIN_BYTES: u64 = 64;

#[inline]
fn cache_limit_for_folder(kind: &FolderKind) -> usize {
    match kind {
        FolderKind::AllMail | FolderKind::Archive | FolderKind::Trash | FolderKind::Spam => {
            ARCHIVE_CACHE_LIMIT
        }
        _ => INBOX_CACHE_LIMIT,
    }
}

/// One-shot directory index of already-cached avatar PNGs so rebuilding thousands of
/// threads performs zero per-sender `stat()` syscalls on the UI thread.
#[derive(Default)]
struct DiskAvatarIndex {
    logos: HashMap<String, avatars::CachedLogoState>,
    gravatars: HashSet<PathBuf>,
}

impl DiskAvatarIndex {
    fn load() -> Self {
        let mut index = Self::default();
        index.logos = avatars::scan_cached_logos();
        let Some(base) = config::data_base() else {
            return index;
        };
        let avatar_root = base.join("avatars.v2");
        Self::scan_dir(&avatar_root.join("gravatar"), &mut index.gravatars);
        index
    }

    fn logo_path(&self, org: &str) -> Option<PathBuf> {
        self.logos.get(org).and_then(|entry| entry.path.clone())
    }

    fn logo_needs_refresh(&self, org: &str) -> bool {
        self.logos.get(org).is_none_or(|entry| entry.needs_refresh)
    }

    fn record_logo(&mut self, org: String, path: Option<PathBuf>) {
        self.logos.insert(
            org,
            avatars::CachedLogoState {
                path,
                needs_refresh: false,
            },
        );
    }

    fn scan_dir(dir: &std::path::Path, out: &mut HashSet<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_file() && meta.len() > AVATAR_MIN_BYTES {
                out.insert(entry.path());
            }
        }
    }
}

// HTML parsing runs once on the cache worker. The original stays available to
// the reader while desktop search uses the same readable text as MCP.
struct LoadedBody {
    raw: String,
    text: std::sync::OnceLock<String>,
}

impl LoadedBody {
    fn receive(raw: String, worker: Option<&Sender<CacheRequest>>) -> Arc<Self> {
        let body = Arc::new(Self {
            raw,
            text: Default::default(),
        });
        if body.raw.contains('<')
            && let Some(tx) = worker
        {
            let _ = tx.send(CacheRequest::ReadText(body.clone()));
        }
        body
    }

    fn searchable(&self) -> Option<&str> {
        self.text
            .get()
            .map(String::as_str)
            .or_else(|| (!self.raw.contains('<')).then_some(&self.raw))
    }
}

enum CacheRequest {
    ReadText(Arc<LoadedBody>),
    LoadFolder {
        account_id: u32,
        folder_id: u32,
        folder_path: String,
        limit: usize,
    },
    LoadBodies {
        account_id: u32,
        thread_id: String,
        selection_gen: u64,
        /// Per-member `(folder_path, uid)` so cross-folder threads resolve every message accurately.
        items: Vec<(String, u32)>,
    },
}

enum CacheEvent {
    TextReady,
    AccountInbox {
        account_id: u32,
        folders: Vec<CoreFolder>,
        inbox_folder_id: Option<u32>,
        messages: Vec<CoreMessage>,
        checks: HashMap<(String, u32), SenderCheck>,
    },
    FolderMessages {
        account_id: u32,
        folder_id: u32,
        messages: Vec<CoreMessage>,
        checks: HashMap<(String, u32), SenderCheck>,
    },
    BodiesLoaded {
        account_id: u32,
        thread_id: String,
        selection_gen: u64,
        bodies: Vec<(String, u32, String)>,
        checks: Vec<(String, u32, SenderCheck)>,
        /// Members that missed SQLite cache and need network `LoadBodies`, per `(folder_path, uid)`.
        missing: Vec<(String, u32)>,
    },
    Enrichment {
        known_senders: HashSet<String>,
        subscriptions: Vec<SubscriptionSender>,
    },
}

#[derive(Clone, Debug)]
struct StoredThread {
    row: Arc<ThreadRow>,
    /// Populated in demo mode (and standalone local drafts); `None` in live mode
    /// so `rebuild_live_threads()` never runs `html2text` across the whole mailbox.
    detail: Option<ThreadDetail>,
    /// Chronological (oldest -> newest) member references `(folder_id, folder_path, uid)`.
    members: Vec<(u32, String, u32)>,
    /// Per-thread collapsed overrides in live mode keyed by message UID.
    collapsed_overrides: HashMap<u32, bool>,
    folder_kind: FolderKind,
    sort_ts: i64,
    has_list_hint: bool,
    account_num: u32,
    folder_path: String,
    is_junk: bool,
    /// Precomputed normalized lowercase sender email for O(1) lookups without allocation.
    sender_email_lower: String,
    /// Precomputed lowercase `"sender_name sender_email"` for zero-allocation search & sweep.
    sender_lower: String,
    /// Precomputed lowercase `"sender_name sender_email recipients subject snippet"` for instant search.
    search_haystack: String,
    /// Precomputed Hey-style Paper Trail flag (receipts, invoices, orders, shipping, billing).
    is_paper_trail: bool,
    /// Precomputed noisy CI/code bot flag (never shown inside `Important`).
    is_noisy_bot: bool,
    /// Precomputed security/2FA/failed-payment alert flag (always surfaced in `Important`).
    is_priority_alert: bool,
}

impl StoredThread {
    fn compute_indices(&mut self) {
        let sender_email_l = normalize_email(&self.row.sender_email);
        let sender_name_l = self.row.sender_name.to_ascii_lowercase();
        let subject_l = self.row.subject.to_ascii_lowercase();
        let snippet_l = self.row.snippet.to_ascii_lowercase();
        self.is_paper_trail = is_paper_trail_email(&sender_email_l, &subject_l, &snippet_l)
            || self.detail.as_ref().is_some_and(|d| {
                d.messages.iter().any(|m| {
                    let s_l = normalize_email(&m.sender_email);
                    let subj_l = m.subject.to_ascii_lowercase();
                    let body_l = m.text.to_ascii_lowercase();
                    is_paper_trail_email(&s_l, &subj_l, &body_l)
                })
            });
        self.is_noisy_bot = is_noisy_ci_bot(&sender_email_l, &sender_name_l);
        self.is_priority_alert = is_high_priority_alert(&sender_email_l, &subject_l);
        self.sender_lower = format!("{sender_name_l} {sender_email_l}");
        self.search_haystack = format!(
            "{} {} {} {} {}",
            sender_name_l,
            sender_email_l,
            self.row.recipients_label.to_ascii_lowercase(),
            subject_l,
            snippet_l
        );
        self.sender_email_lower = sender_email_l;
        let (type_key, type_label) = classify_email_type(
            &self.row.sender_email,
            &self.row.sender_name,
            &self.row.subject,
        );
        if self.row.email_type_key != type_key || self.row.email_type_label != type_label {
            let row = Arc::make_mut(&mut self.row);
            row.email_type_key = type_key;
            row.email_type_label = type_label;
        }
    }

    #[inline]
    fn is_smart_important(&self, triage: &TriageState) -> bool {
        if self.is_noisy_bot || matches!(self.folder_kind, FolderKind::Trash | FolderKind::Spam) {
            return false;
        }
        self.folder_kind == FolderKind::Important
            || self.is_priority_alert
            || triage.is_vip(&self.sender_email_lower)
            || triage.is_pinned(&self.row.id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ThreadFlag {
    Starred,
    Read,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FlagOp {
    Set(bool),
    Toggle,
}

struct MoveUndoItem {
    thread_id: String,
    previous_folder: FolderKind,
    previous_folder_id: String,
    previous_folder_path: String,
    dest_path: String,
    account_num: u32,
    message_ids: Vec<String>,
    uids: Vec<u32>,
    /// True when archiving automatically cleared `unread` (Spark "Done" semantics)
    /// so Undo restores both the previous folder and the unread flag.
    marked_read_on_archive: bool,
}

struct FlagUndoItem {
    thread_id: String,
    account_num: u32,
    folder_path: String,
    uids: Vec<u32>,
    /// Previous boolean state (`starred` for `Starred`, `unread` for `Read`).
    previous: bool,
}

struct ScreenerUndoItem {
    email: String,
    previous_allowed: bool,
    previous_blocked: bool,
    previous_known: bool,
}

struct UnsubscribeNetworkResult {
    storage_key: String,
    sender_email: String,
    result: Result<(), String>,
}

enum PendingUndo {
    Send {
        draft: ComposeDraft,
        thread_id: String,
        message_uid: u32,
        previous_snippet: String,
        previous_needs_reply: bool,
        previous_count: usize,
        created_thread: bool,
        reminder_tid: Option<String>,
        previous_reminder: Option<i64>,
    },
    Move {
        items: Vec<MoveUndoItem>,
    },
    Flag {
        flag: ThreadFlag,
        items: Vec<FlagUndoItem>,
    },
    Snooze {
        items: Vec<(String, Option<i64>)>,
    },
    Screener {
        items: Vec<ScreenerUndoItem>,
    },
}

#[derive(Clone, Debug)]
enum InFlightSendState {
    Sending,
    Sent,
    Queued,
    Failed(String),
    Unconfirmed(String),
}

#[derive(Clone, Debug)]
struct InFlightSend {
    request_id: u64,
    account_id: u32,
    draft: ComposeDraft,
    thread_id: String,
    message_uid: u32,
    sender_email: String,
    state: InFlightSendState,
}

struct WorkerHandle {
    account_id: u32,
    account_key: String,
    tx: tokio::sync::mpsc::UnboundedSender<MailRequest>,
    rx: Receiver<WorkerEvent>,
    folders: Vec<CoreFolder>,
    messages: HashMap<(u32, u32), CoreMessage>, // (folder_id, uid)
    bodies: HashMap<(String, u32), Arc<LoadedBody>>, // (folder_path, uid)
    checks: HashMap<(String, u32), SenderCheck>,
    attachments: HashMap<(String, u32), Vec<AttachmentMeta>>,
    syncing: bool,
    connected: bool,
}

impl WorkerHandle {
    fn folder_by_core_kind(&self, kind: CoreFolderKind) -> Option<&CoreFolder> {
        self.folders.iter().find(|f| f.kind == kind)
    }

    fn folder_by_store_kind(&self, kind: &FolderKind) -> Option<&CoreFolder> {
        match kind {
            FolderKind::Inbox => self.folder_by_core_kind(CoreFolderKind::Inbox),
            FolderKind::Important => self.folders.iter().find(|f| is_important_folder(f)),
            FolderKind::Starred => self.folder_by_core_kind(CoreFolderKind::Starred),
            FolderKind::Sent => self.folder_by_core_kind(CoreFolderKind::Sent),
            FolderKind::Drafts => self.folder_by_core_kind(CoreFolderKind::Drafts),
            FolderKind::AllMail => self
                .folders
                .iter()
                .find(|f| is_all_mail_folder(f))
                .or_else(|| self.folder_by_core_kind(CoreFolderKind::Archive)),
            FolderKind::Archive => self
                .folders
                .iter()
                .find(|f| f.kind == CoreFolderKind::Archive && !is_all_mail_folder(f))
                .or_else(|| self.folder_by_core_kind(CoreFolderKind::Archive)),
            FolderKind::Spam => self.folder_by_core_kind(CoreFolderKind::Junk),
            FolderKind::Trash => self.folder_by_core_kind(CoreFolderKind::Trash),
            FolderKind::Snoozed | FolderKind::PaperTrail => None,
            FolderKind::Custom(name) => self
                .folders
                .iter()
                .find(|f| f.path == *name || f.name.eq_ignore_ascii_case(name)),
        }
    }

    fn uid_for_message(&self, path: &str, message_id: u32) -> Option<u32> {
        let fid = self.folders.iter().find(|f| f.path == path)?.id;
        self.messages
            .get(&(fid, message_id))
            .filter(|m| m.id == message_id)
            .or_else(|| {
                self.messages
                    .values()
                    .find(|m| m.folder_id == fid && m.id == message_id)
            })
            .map(|m| m.uid)
    }

    fn send(&self, req: MailRequest) {
        let _ = self.tx.send(req);
    }
}

/// Count actual events, not empty channel probes. Check the deadline between handlers
/// so the unread tail stays in its channel and the next frame can resume it.
struct EventBudget {
    deadline: Instant,
    remaining: usize,
}

impl EventBudget {
    fn exhausted(&self) -> bool {
        self.remaining == 0 || Instant::now() >= self.deadline
    }

    fn take<T>(&mut self, rx: &Receiver<T>) -> Option<T> {
        if self.exhausted() {
            return None;
        }
        let event = rx.try_recv().ok()?;
        self.remaining -= 1;
        Some(event)
    }
}

pub struct MailStore {
    demo: bool,
    prefs: UserPrefs,
    triage: TriageState,
    triage_error: Option<String>,
    signatures: SignatureStore,
    snippets: SnippetStore,
    agent_drafts: AgentDraftStore,
    agent_drafts_mtime: u128,
    pub active_campaign: Option<MassCampaignRun>,
    campaign_req_map: HashMap<u64, usize>,
    campaign_journal: Result<Option<CampaignJournal>, String>,
    pub campaign_version: u64,
    compose_revision: u64,
    nav_revision: u64,
    pub more_events: bool,
    poll_cursor: usize,
    wakeup_tx: futures::channel::mpsc::UnboundedSender<()>,
    wakeup_rx: Option<futures::channel::mpsc::UnboundedReceiver<()>>,
    accounts: Vec<AccountSummary>,
    workers: HashMap<u32, WorkerHandle>,
    folders: Vec<FolderSummary>,
    all_threads: Vec<StoredThread>,
    /// O(1) index from `thread_id` -> slot in `all_threads`.
    thread_index: HashMap<String, usize>,
    /// Precomputed split counts for `[All, People, Screener, Updates, Newsletters]`.
    split_counts: [usize; 5],
    /// Precomputed active (non-Archive/Trash/Spam) thread count per normalized sender email.
    sender_thread_counts: HashMap<String, usize>,
    visible_threads: Vec<Arc<ThreadRow>>,
    // Indices from the displayed list, invalidated whenever visible_threads changes.
    visual_order: std::cell::RefCell<Vec<usize>>,
    active_account_id: Option<String>,
    active_folder: FolderKind,
    active_split: SplitKind,
    filter_mode: FilterMode,
    sort_mode: SortMode,
    group_mode: GroupMode,
    time_range: TimeRange,
    search_query: String,
    selected_thread_id: Option<String>,
    checked_threads: HashSet<String>,
    last_checked_thread: Option<String>,
    active_detail: Option<Arc<ThreadDetail>>,
    /// Ephemeral per-session image allowlist keyed by `(thread_id, message_uid)` (never persisted).
    #[allow(dead_code)]
    session_allowed_images: HashSet<(String, u32)>,
    subscriptions: Vec<SubscriptionItem>,
    unsub_tx: Sender<UnsubscribeNetworkResult>,
    unsub_rx: Receiver<UnsubscribeNetworkResult>,
    pending_unsub_sends: HashMap<u64, (String, String)>,
    known_senders: HashSet<String>,
    cache_req_tx: Option<Sender<CacheRequest>>,
    cache_rx: Option<Receiver<CacheEvent>>,
    /// Monotonic generation bumped on every selection change so stale async body loads are dropped.
    selection_gen: u64,
    /// In-flight `(account_id, folder_path, uid)` body requests to deduplicate cache/network misses.
    pending_body_requests: HashSet<(u32, String, u32)>,
    avatar_path_cache: HashMap<String, Option<PathBuf>>,
    domain_logo_cache: HashMap<String, Option<PathBuf>>,
    disk_avatar_index: Option<DiskAvatarIndex>,
    /// Memoized `triage.classify_split` results keyed by normalized sender email ->
    /// `(sender_name, has_list_hint, split)`, cleared whenever `known_senders`/`allowed`/`blocked` changes.
    split_cache: HashMap<String, Vec<(String, bool, SplitKind)>>,
    logo_fetch_queued: HashSet<String>,
    logo_fetch_tx: Option<Sender<(String, avatars::LogoRefreshMode)>>,
    logo_fetch_rx: Option<Receiver<avatars::LogoFetchOutcome>>,
    rules: RuleStore,
    /// `(account_id, folder_id, uid)` already processed by live auto-rules (prevents re-firing).
    auto_ruled_uids: HashSet<(u32, u32, u32)>,
    organize_rx: Option<Receiver<String>>,
    organizing: bool,
    undo_banner: Option<UndoBanner>,
    undo_deadline: Option<Instant>,
    pending_undo: Option<(u64, PendingUndo)>,
    deferred_undo: Option<(String, u8, PendingUndo)>,
    in_flight_sends: Vec<InFlightSend>,
    delivery_notice: Option<DeliveryNotice>,
    delivery_notice_deadline: Option<Instant>,
    next_delivery_notice_id: u64,
    next_undo_id: u64,
    next_draft_id: u64,
    next_send_req_id: u64,
    next_local_uid: u32,
    list_version: u64,
    detail_version: u64,
    selection_version: u64,
    prefs_version: u64,
    status_version: u64,
    status_line: String,
}

impl MailStore {
    pub fn new(demo: bool) -> Self {
        let prefs = if cfg!(test) {
            UserPrefs::default()
        } else {
            preferences::load()
        };
        let triage = if cfg!(test) || demo {
            TriageState::default()
        } else {
            TriageState::load()
        };
        let (wakeup_tx, wakeup_rx) = futures::channel::mpsc::unbounded();
        let (unsub_tx, unsub_rx) = channel();

        let mut store = Self {
            demo,
            prefs,
            triage_error: triage.load_error.clone(),
            triage,
            signatures: SignatureStore::default(),
            snippets: SnippetStore::default(),
            agent_drafts: AgentDraftStore::default(),
            agent_drafts_mtime: 0,
            active_campaign: None,
            campaign_req_map: HashMap::new(),
            campaign_journal: Ok(None),
            campaign_version: 0,
            compose_revision: 0,
            nav_revision: 0,
            more_events: false,
            poll_cursor: 0,
            wakeup_tx,
            wakeup_rx: Some(wakeup_rx),
            accounts: Vec::new(),
            workers: HashMap::new(),
            folders: Vec::new(),
            all_threads: Vec::new(),
            thread_index: HashMap::new(),
            split_counts: [0; 5],
            sender_thread_counts: HashMap::new(),
            visible_threads: Vec::new(),
            visual_order: Default::default(),
            active_account_id: None,
            active_folder: FolderKind::Inbox,
            active_split: SplitKind::All,
            filter_mode: FilterMode::All,
            sort_mode: SortMode::Newest,
            group_mode: GroupMode::None,
            time_range: TimeRange::AllTime,
            search_query: String::new(),
            selected_thread_id: None,
            checked_threads: HashSet::new(),
            last_checked_thread: None,
            active_detail: None,
            session_allowed_images: HashSet::new(),
            subscriptions: Vec::new(),
            unsub_tx,
            unsub_rx,
            pending_unsub_sends: HashMap::new(),
            known_senders: HashSet::new(),
            cache_req_tx: None,
            cache_rx: None,
            selection_gen: 0,
            pending_body_requests: HashSet::new(),
            avatar_path_cache: HashMap::new(),
            domain_logo_cache: HashMap::new(),
            disk_avatar_index: None,
            split_cache: HashMap::new(),
            logo_fetch_queued: HashSet::new(),
            logo_fetch_tx: None,
            logo_fetch_rx: None,
            rules: if cfg!(test) || demo {
                RuleStore::seeded()
            } else {
                RuleStore::load_or_seed()
            },
            auto_ruled_uids: HashSet::new(),
            organize_rx: None,
            organizing: false,
            undo_banner: None,
            undo_deadline: None,
            pending_undo: None,
            deferred_undo: None,
            in_flight_sends: Vec::new(),
            delivery_notice: None,
            delivery_notice_deadline: None,
            next_delivery_notice_id: 1,
            next_undo_id: 1,
            next_draft_id: 1,
            next_send_req_id: 1,
            next_local_uid: 900_000,
            list_version: 0,
            detail_version: 0,
            selection_version: 0,
            prefs_version: 0,
            status_version: 0,
            status_line: if demo {
                "Demo mode — offline sample mailbox".into()
            } else {
                "Ready".into()
            },
        };

        store.group_mode = store.prefs.group_mode;

        if demo {
            store.load_demo();
        } else if !cfg!(test) {
            store.load_live();
        }

        let (sig_name, sig_domain) = store
            .accounts
            .first()
            .map(|a| (a.label.clone(), domain_of(&a.email)))
            .unwrap_or_default();
        store.signatures = if cfg!(test) || demo {
            SignatureStore::seeded(&sig_name, &sig_domain)
        } else {
            SignatureStore::load_or_seed(&sig_name, &sig_domain)
        };
        store.snippets = SnippetStore::load_or_seed();
        if !cfg!(test) && !demo {
            store.agent_drafts_mtime = AgentDraftStore::mtime_token();
            store.agent_drafts = AgentDraftStore::load();
            store.recover_campaign();
        }

        store.recompute_views();
        if let Some(first_id) = store.visible_threads.first().map(|t| t.id.clone()) {
            store.select_thread(Some(first_id));
        }
        store
    }

    fn load_demo(&mut self) {
        self.accounts = demo::demo_accounts();
        for email in demo::demo_known_senders() {
            self.known_senders.insert(normalize_email(&email));
        }
        self.all_threads = demo::demo_threads()
            .into_iter()
            .map(|dt| {
                let mut st = StoredThread {
                    account_num: if dt.row.account_id == "studio" { 2 } else { 1 },
                    folder_path: dt.row.folder_id.clone(),
                    is_junk: dt.folder_kind == FolderKind::Spam,
                    members: Vec::new(),
                    collapsed_overrides: HashMap::new(),
                    row: Arc::new(dt.row),
                    detail: Some(dt.detail),
                    folder_kind: dt.folder_kind,
                    sort_ts: dt.sort_ts,
                    has_list_hint: dt.has_list_hint,
                    sender_email_lower: String::new(),
                    sender_lower: String::new(),
                    search_haystack: String::new(),
                    is_paper_trail: false,
                    is_noisy_bot: false,
                    is_priority_alert: false,
                };
                st.compute_indices();
                st
            })
            .collect();
        self.rebuild_thread_index();
        self.subscriptions = demo::demo_subscriptions();
        self.reclassify_all_threads();
    }

    fn load_live(&mut self) {
        let profiles = match config::load_profiles_existing() {
            Ok(list) => list,
            Err(err) => {
                self.status_line = format!("Could not load accounts: {err}");
                Vec::new()
            }
        };

        let enabled: Vec<(u32, AccountConfig)> = profiles
            .into_iter()
            .filter(|(_, cfg)| cfg.enabled)
            .collect();

        if enabled.is_empty() {
            self.status_line =
                "No accounts configured — add an account or launch with --demo".into();
            return;
        }

        // Background single-thread logo fetcher for DMARC-Pass non-shared domains.
        let (logo_req_tx, logo_req_rx) = channel::<(String, avatars::LogoRefreshMode)>();
        let (logo_res_tx, logo_res_rx) = channel::<avatars::LogoFetchOutcome>();
        let logo_wake = self.wakeup_tx.clone();
        let _ = std::thread::Builder::new()
            .name("megamail-logos".into())
            .spawn(move || {
                while let Ok((email, mode)) = logo_req_rx.recv() {
                    let Some(outcome) = avatars::fetch_or_refresh_brand_logo(&email, mode) else {
                        continue;
                    };
                    if logo_res_tx.send(outcome).is_err() {
                        break;
                    }
                    let _ = logo_wake.unbounded_send(());
                }
            });
        self.logo_fetch_tx = Some(logo_req_tx);
        self.logo_fetch_rx = Some(logo_res_rx);

        // Fast non-blocking SQLite cache hydrator + dedicated interactive reader thread
        // (ZERO synchronous SQLite I/O on the UI thread!).
        let (cache_tx, cache_rx) = channel::<CacheEvent>();
        let (cache_req_tx, cache_req_rx) = channel::<CacheRequest>();
        let hydrator_tx = cache_tx.clone();
        let cache_wake = self.wakeup_tx.clone();
        let enabled_ids: Vec<u32> = enabled.iter().map(|(id, _)| *id).collect();
        let _ = std::thread::Builder::new()
            .name("megamail-hydrate".into())
            .spawn(move || {
                let Ok(cache) = Cache::open() else {
                    return;
                };
                // Spawn a dedicated interactive reader worker immediately so folder switches
                // and thread body loads never wait behind Step B enrichment scans.
                if let Ok(reader) = cache.read_connection() {
                    let reader_tx = hydrator_tx.clone();
                    let reader_wake = cache_wake.clone();
                    let _ = std::thread::Builder::new()
                        .name("megamail-cache-read".into())
                        .spawn(move || {
                            run_cache_reader_loop(reader, cache_req_rx, reader_tx, reader_wake);
                        });
                }
                // Step A: hydrate each account's folders + latest Inbox slice via indexed query
                // + batched sender_checks immediately.
                for id in enabled_ids {
                    let folders = cache.load_folders(id);
                    let inbox = folders.iter().find(|f| f.kind == CoreFolderKind::Inbox);
                    let (inbox_folder_id, messages, checks) = if let Some(inbox) = inbox {
                        let (msgs, checks) = load_cached_folder_slice(
                            &cache,
                            id,
                            &inbox.path,
                            inbox.id,
                            INBOX_CACHE_LIMIT,
                        );
                        (Some(inbox.id), msgs, checks)
                    } else {
                        (None, Vec::new(), HashMap::new())
                    };
                    if hydrator_tx
                        .send(CacheEvent::AccountInbox {
                            account_id: id,
                            folders,
                            inbox_folder_id,
                            messages,
                            checks,
                        })
                        .is_err()
                    {
                        return;
                    }
                    let _ = cache_wake.unbounded_send(());
                }
                // Step B: run heavier scans strictly AFTER all Inboxes have been sent.
                let mut known_senders = HashSet::new();
                for (_, email, _) in cache.address_history() {
                    let norm = normalize_email(&email);
                    if !norm.is_empty() {
                        known_senders.insert(norm);
                    }
                }
                let since = unix_now() - SUBSCRIPTION_WINDOW_DAYS * 86_400;
                let subscriptions = cache.subscription_senders(since);
                let _ = hydrator_tx.send(CacheEvent::Enrichment {
                    known_senders,
                    subscriptions,
                });
                let _ = cache_wake.unbounded_send(());
            });
        self.cache_req_tx = Some(cache_req_tx);
        self.cache_rx = Some(cache_rx);

        // Spawn mail workers AFTER kicking off the cache hydrator so cached rows paint first.
        for (id, cfg) in enabled {
            self.spawn_account_worker(id, cfg);
        }
        self.status_line = format!("Syncing {} account(s)…", self.accounts.len());
    }

    fn spawn_account_worker(&mut self, id: u32, cfg: AccountConfig) {
        self.compose_revision += 1;
        let key = id.to_string();
        let label = cfg.display_label();
        let email = cfg.email.clone();
        let (event_tx, event_rx) = channel();
        let wake_tx = self.wakeup_tx.clone();
        let tx = worker::spawn(id, Some(cfg.clone()), move |event| {
            let _ = event_tx.send(event);
            let _ = wake_tx.unbounded_send(());
        });
        self.workers.insert(
            id,
            WorkerHandle {
                account_id: id,
                account_key: key.clone(),
                tx,
                rx: event_rx,
                folders: Vec::new(),
                messages: HashMap::new(),
                bodies: HashMap::new(),
                checks: HashMap::new(),
                attachments: HashMap::new(),
                syncing: true,
                connected: false,
            },
        );
        self.accounts.retain(|a| a.id != key);
        self.accounts.push(AccountSummary {
            aliases: cfg.aliases.iter().map(|a| a.address()).collect(),
            id: key,
            label,
            email,
            unread: 0,
            connected: false,
            syncing: true,
        });
    }

    pub fn is_demo(&self) -> bool {
        self.demo
    }

    /// Take the instant event-driven wakeup receiver fired by IMAP IDLE push workers,
    /// SQLite hydrators, and logo fetchers so `WorkspaceView` wakes in <1ms on new mail.
    pub fn take_event_wakeup(&mut self) -> Option<futures::channel::mpsc::UnboundedReceiver<()>> {
        self.wakeup_rx.take()
    }

    pub fn is_syncing(&self) -> bool {
        if self.demo {
            return false;
        }
        self.workers.values().any(|w| {
            self.active_account_id
                .as_deref()
                .is_none_or(|a| w.account_key == a)
                && w.syncing
        })
    }

    pub fn signatures(&self) -> &[EmailSignature] {
        &self.signatures.signatures
    }

    pub fn default_signature_for(&self, account_id: &str) -> Option<&EmailSignature> {
        self.signatures.default_for(account_id)
    }

    pub fn save_signature(&mut self, sig: EmailSignature) {
        self.compose_revision += 1;
        self.signatures.upsert(sig);
        if !self.demo && !cfg!(test) {
            let _ = self.signatures.save();
        }
    }

    pub fn delete_signature(&mut self, id: &str) {
        self.compose_revision += 1;
        self.signatures.delete(id);
        if !self.demo && !cfg!(test) {
            let _ = self.signatures.save();
        }
    }

    pub fn set_default_signature(&mut self, account_id: &str, sig_id: Option<String>) {
        self.compose_revision += 1;
        self.signatures
            .default_for_account
            .insert(account_id.to_owned(), sig_id.unwrap_or_default());
        if !self.demo && !cfg!(test) {
            let _ = self.signatures.save();
        }
    }

    pub fn default_snippet_for(&self, account_id: &str) -> Option<&QuickSnippet> {
        self.snippets.default_for(account_id)
    }

    fn update_snippets(&mut self, edit: impl FnOnce(&mut SnippetStore)) -> Result<(), String> {
        let mut next = self.snippets.clone();
        edit(&mut next);
        if !self.demo && !cfg!(test) {
            next.save()?;
        }
        self.snippets = next;
        self.compose_revision += 1;
        Ok(())
    }

    pub fn save_snippet(
        &mut self,
        snippet: QuickSnippet,
        default_for: Option<&str>,
    ) -> Result<(), String> {
        self.update_snippets(|next| {
            if let Some(account) = default_for {
                next.default_for_account
                    .insert(account.into(), snippet.id.clone());
            }
            next.upsert(snippet);
        })
    }

    pub fn delete_snippet(&mut self, id: &str) -> Result<(), String> {
        self.update_snippets(|next| next.delete(id))
    }

    pub fn set_default_snippet(&mut self, account: &str, id: Option<String>) -> Result<(), String> {
        self.update_snippets(|next| {
            next.default_for_account
                .insert(account.into(), id.unwrap_or_default());
        })
    }

    pub fn poll_events(&mut self) -> bool {
        if self.demo {
            let woke = self.triage.expire_due_snoozes(unix_now());
            if !woke.is_empty() {
                self.recompute_views();
                return true;
            }
            return false;
        }

        let mut changed = false;
        // Detect any new review drafts staged by AI agents via `megamail mcp`.
        let mtime = if cfg!(test) {
            self.agent_drafts_mtime
        } else {
            AgentDraftStore::mtime_token()
        };
        if mtime != self.agent_drafts_mtime && self.agent_drafts.reload() {
            self.agent_drafts_mtime = mtime;
            changed = true;
        }
        let mut ids: Vec<u32> = self.workers.keys().copied().collect();
        if !ids.is_empty() {
            let offset = self.poll_cursor % ids.len();
            ids.rotate_left(offset);
            self.poll_cursor = offset + 1;
        }
        let mut budget = EventBudget {
            deadline: Instant::now() + Duration::from_millis(4),
            remaining: 64,
        };
        while let Ok(Some(journal)) = &self.campaign_journal
            && let Some(event) = budget.take(&journal.ready)
        {
            changed = true;
            match event {
                Ok(request_id) => self.deliver_campaign_row(request_id),
                Err(error) => self.campaign_error(error),
            }
        }
        let mut to_load_messages: Vec<(u32, u32, String)> = Vec::new();
        let mut dirty_workers: HashSet<u32> = HashSet::new();
        let mut view_dirty = false;
        let mut detail_dirty = false;
        let mut triage_dirty = false;
        let mut dirty_body_keys: Vec<(u32, String, u32)> = Vec::new();
        let mut dirty_checks: Vec<(u32, String, u32, DmarcStatus)> = Vec::new();

        // 1. Drain instant SQLite cache hydrator & async reader messages.
        while let Some(ev) = self.cache_rx.as_ref().and_then(|rx| budget.take(rx)) {
            changed = true;
            match ev {
                CacheEvent::TextReady => view_dirty |= !self.search_query.is_empty(),
                CacheEvent::AccountInbox {
                    account_id,
                    folders,
                    inbox_folder_id,
                    messages,
                    checks,
                } => {
                    if let Some(w) = self.workers.get_mut(&account_id) {
                        if w.folders.is_empty() {
                            w.folders = folders;
                        }
                        if let Some(fid) = inbox_folder_id {
                            let has_live = w.messages.keys().any(|(f, _)| *f == fid);
                            if !has_live {
                                for m in messages {
                                    w.messages.entry((fid, m.uid)).or_insert(m);
                                }
                            }
                        }
                        for (k, check) in checks {
                            w.checks.entry(k).or_insert(check);
                        }
                        dirty_workers.insert(account_id);
                    }
                }
                CacheEvent::FolderMessages {
                    account_id,
                    folder_id,
                    messages,
                    checks,
                } => {
                    if let Some(w) = self.workers.get_mut(&account_id) {
                        for m in messages {
                            w.messages.entry((folder_id, m.uid)).or_insert(m);
                        }
                        for (k, check) in checks {
                            w.checks.entry(k).or_insert(check);
                        }
                        dirty_workers.insert(account_id);
                    }
                }
                CacheEvent::BodiesLoaded {
                    account_id,
                    thread_id,
                    selection_gen,
                    bodies,
                    checks,
                    missing,
                } => {
                    let mut loaded_any = false;
                    if let Some(w) = self.workers.get_mut(&account_id) {
                        for (path, uid, body) in bodies {
                            self.pending_body_requests
                                .remove(&(account_id, path.clone(), uid));
                            w.bodies.insert(
                                (path, uid),
                                LoadedBody::receive(body, self.cache_req_tx.as_ref()),
                            );
                            loaded_any = true;
                        }
                        for (path, uid, check) in checks {
                            let dmarc = map_trust(Some(check.trust));
                            w.checks.insert((path.clone(), uid), check);
                            dirty_checks.push((account_id, path, uid, dmarc));
                            loaded_any = true;
                        }
                    }

                    view_dirty |= loaded_any && !self.search_query.is_empty();
                    // Discard stale async completions when selection has moved on.
                    let is_current = selection_gen == self.selection_gen
                        && self.selected_thread_id.as_deref() == Some(thread_id.as_str());
                    if !is_current {
                        for (path, uid) in missing {
                            self.pending_body_requests.remove(&(account_id, path, uid));
                        }
                        continue;
                    }

                    if loaded_any {
                        detail_dirty = true;
                    }

                    // Dispatch network `LoadBodies` grouped by each member's true folder path
                    // so cross-folder threads (e.g. Inbox + Sent) fetch every message accurately.
                    self.send_network_load_bodies(account_id, missing);
                }
                CacheEvent::Enrichment {
                    known_senders,
                    subscriptions,
                } => {
                    self.known_senders.extend(known_senders);
                    self.split_cache.clear();
                    let account_labels: HashMap<u32, String> = self
                        .accounts
                        .iter()
                        .filter_map(|a| a.id.parse::<u32>().ok().map(|id| (id, a.label.clone())))
                        .collect();
                    self.subscriptions =
                        subscriptions_from_cache(subscriptions, &self.triage, &account_labels);
                    dirty_workers.extend(self.workers.keys().copied());
                }
            }
        }

        // 2. Drain background brand-logo fetches and conditional refreshes.
        while let Some(outcome) = self.logo_fetch_rx.as_ref().and_then(|rx| budget.take(rx)) {
            let org_domain = outcome.domain;
            let prev_path = self.domain_logo_cache.get(&org_domain).cloned().flatten();
            if let Some(index) = self.disk_avatar_index.as_mut() {
                index.record_logo(org_domain.clone(), outcome.path.clone());
            }
            if let Some(path) = outcome.path {
                let path_changed = outcome.updated || prev_path.as_ref() != Some(&path);
                self.domain_logo_cache
                    .insert(org_domain.clone(), Some(path.clone()));
                for (email, cached) in &mut self.avatar_path_cache {
                    if avatars::organization_domain(email).as_deref() == Some(org_domain.as_str()) {
                        *cached = Some(path.clone());
                    }
                }
                if path_changed {
                    for t in &mut self.all_threads {
                        if avatars::organization_domain(&t.row.sender_email).as_deref()
                            == Some(org_domain.as_str())
                        {
                            Arc::make_mut(&mut t.row).avatar_path = Some(path.clone());
                        }
                    }
                    if let Some(detail_arc) = self.active_detail.as_mut() {
                        let matches_header = avatars::organization_domain(&detail_arc.sender_email)
                            .as_deref()
                            == Some(org_domain.as_str());
                        let matches_msg = detail_arc.messages.iter().any(|m| {
                            avatars::organization_domain(&m.sender_email).as_deref()
                                == Some(org_domain.as_str())
                        });
                        if matches_header || matches_msg {
                            let detail = Arc::make_mut(detail_arc);
                            if matches_header {
                                detail.avatar_path = Some(path.clone());
                            }
                            for msg in &mut detail.messages {
                                if avatars::organization_domain(&msg.sender_email).as_deref()
                                    == Some(org_domain.as_str())
                                {
                                    msg.avatar_path = Some(path.clone());
                                }
                            }
                            self.detail_version = self.detail_version.wrapping_add(1);
                        }
                    }
                    view_dirty = true;
                    changed = true;
                }
            }
        }

        // 3. Drain live IMAP/JMAP/Graph worker events.
        let self_emails = self.self_emails_list();
        for id in ids {
            while let Some(ev) = self.workers.get(&id).and_then(|w| budget.take(&w.rx)) {
                changed = true;
                if let Some(w) = self.workers.get_mut(&id) {
                    match ev {
                        WorkerEvent::Folders(folders) => {
                            w.connected = true;
                            w.folders = folders;
                            if let Some(inbox) = w.folder_by_core_kind(CoreFolderKind::Inbox) {
                                to_load_messages.push((id, inbox.id, inbox.path.clone()));
                            }
                            dirty_workers.insert(id);
                        }
                        WorkerEvent::Messages {
                            folder_id,
                            messages,
                        } => {
                            w.connected = true;
                            w.syncing = false;
                            let prev_max_ts = w
                                .messages
                                .iter()
                                .filter(|((fid, _), _)| *fid == folder_id)
                                .map(|(_, m)| m.timestamp)
                                .max()
                                .unwrap_or(0);
                            let is_inbound_folder = w
                                .folders
                                .iter()
                                .find(|f| f.id == folder_id)
                                .is_none_or(|f| {
                                    !matches!(f.kind, CoreFolderKind::Sent | CoreFolderKind::Drafts)
                                });
                            w.messages.retain(|(fid, _), _| *fid != folder_id);
                            for m in messages {
                                if is_inbound_folder && m.timestamp > prev_max_ts {
                                    let tid = thread_key_for_message(id, &m);
                                    if self.triage.on_inbound_message(
                                        &tid,
                                        &m.from_addr,
                                        &m.subject,
                                        &m.preview,
                                        m.timestamp,
                                        &self_emails,
                                    ) {
                                        triage_dirty = true;
                                    }
                                    if !m.message_id.is_empty()
                                        && self.triage.on_inbound_message(
                                            &m.message_id,
                                            &m.from_addr,
                                            &m.subject,
                                            &m.preview,
                                            m.timestamp,
                                            &self_emails,
                                        )
                                    {
                                        triage_dirty = true;
                                    }
                                }
                                w.messages.insert((folder_id, m.uid), m);
                            }
                            dirty_workers.insert(id);
                        }
                        WorkerEvent::MessagesAppend {
                            folder_id,
                            messages,
                        } => {
                            let is_inbound_folder = w
                                .folders
                                .iter()
                                .find(|f| f.id == folder_id)
                                .is_none_or(|f| {
                                    !matches!(f.kind, CoreFolderKind::Sent | CoreFolderKind::Drafts)
                                });
                            for m in messages {
                                if is_inbound_folder {
                                    let tid = thread_key_for_message(id, &m);
                                    if self.triage.on_inbound_message(
                                        &tid,
                                        &m.from_addr,
                                        &m.subject,
                                        &m.preview,
                                        m.timestamp,
                                        &self_emails,
                                    ) {
                                        triage_dirty = true;
                                    }
                                    if !m.message_id.is_empty()
                                        && self.triage.on_inbound_message(
                                            &m.message_id,
                                            &m.from_addr,
                                            &m.subject,
                                            &m.preview,
                                            m.timestamp,
                                            &self_emails,
                                        )
                                    {
                                        triage_dirty = true;
                                    }
                                }
                                w.messages.insert((folder_id, m.uid), m);
                            }
                            dirty_workers.insert(id);
                        }
                        WorkerEvent::FolderSynced { .. } => {
                            if w.syncing || self.status_line != "Up to date" {
                                w.syncing = false;
                                self.status_line = "Up to date".into();
                                self.status_version = self.status_version.wrapping_add(1);
                                changed = true;
                            }
                        }
                        WorkerEvent::FolderUnread { folder_id, unread } => {
                            let active_f = self.active_folder.clone();
                            if let Some(f) = w.folders.iter_mut().find(|f| f.id == folder_id)
                                && f.unread != unread
                            {
                                let grew = unread > f.unread;
                                let is_live_watch = f.kind == CoreFolderKind::Inbox
                                    || map_core_folder_kind(f.kind, &f.name, &f.path) == active_f;
                                f.unread = unread;
                                if grew && is_live_watch {
                                    to_load_messages.push((id, f.id, f.path.clone()));
                                }
                                view_dirty = true;
                            }
                        }
                        WorkerEvent::FolderUnreadByPath { path, unread } => {
                            let active_f = self.active_folder.clone();
                            if let Some(f) = w.folders.iter_mut().find(|f| f.path == path)
                                && f.unread != unread
                            {
                                let grew = unread > f.unread;
                                let is_live_watch = f.kind == CoreFolderKind::Inbox
                                    || map_core_folder_kind(f.kind, &f.name, &f.path) == active_f;
                                f.unread = unread;
                                if grew && is_live_watch {
                                    to_load_messages.push((id, f.id, f.path.clone()));
                                }
                                view_dirty = true;
                            }
                        }
                        WorkerEvent::Body {
                            message_id,
                            path,
                            body,
                        } => {
                            let uid = w.uid_for_message(&path, message_id);
                            if let Some(uid) = uid {
                                self.pending_body_requests.remove(&(id, path.clone(), uid));
                                w.bodies.insert(
                                    (path.clone(), uid),
                                    LoadedBody::receive(body, self.cache_req_tx.as_ref()),
                                );
                                dirty_body_keys.push((id, path, uid));
                            }
                        }
                        WorkerEvent::BodyAtEpoch {
                            path,
                            uid,
                            body,
                            check,
                            ..
                        } => {
                            self.pending_body_requests.remove(&(id, path.clone(), uid));
                            w.bodies.insert(
                                (path.clone(), uid),
                                LoadedBody::receive(body, self.cache_req_tx.as_ref()),
                            );
                            if let Some(check) = check {
                                let dmarc = map_trust(Some(check.trust));
                                w.checks.insert((path.clone(), uid), check);
                                dirty_checks.push((id, path.clone(), uid, dmarc));
                            }
                            dirty_body_keys.push((id, path, uid));
                        }
                        WorkerEvent::SenderChecked {
                            path,
                            message_id,
                            check,
                        } => {
                            let uid = w.uid_for_message(&path, message_id);
                            if let Some(uid) = uid {
                                let dmarc = map_trust(Some(check.trust));
                                w.checks.insert((path.clone(), uid), check);
                                dirty_checks.push((id, path, uid, dmarc));
                            }
                        }
                        WorkerEvent::Attachments {
                            path,
                            message_id,
                            items,
                        } => {
                            let uid = w.uid_for_message(&path, message_id);
                            if let Some(uid) = uid {
                                let mapped = items
                                    .into_iter()
                                    .map(|a| AttachmentMeta {
                                        name: a.name,
                                        mime: "application/octet-stream".into(),
                                        size_bytes: a.data.len(),
                                    })
                                    .collect();
                                w.attachments.insert((path.clone(), uid), mapped);
                                dirty_body_keys.push((id, path, uid));
                            }
                        }
                        WorkerEvent::MailboxEpochChanged { path, .. } => {
                            if let Some(fid) =
                                w.folders.iter().find(|f| f.path == path).map(|f| f.id)
                            {
                                w.messages.retain(|(f, _), _| *f != fid);
                                to_load_messages.push((id, fid, path.clone()));
                            }
                            self.pending_body_requests
                                .retain(|(acc, p, _)| *acc != id || p != &path);
                            w.bodies.retain(|(p, _), _| *p != path);
                            w.checks.retain(|(p, _), _| *p != path);
                            w.attachments.retain(|(p, _), _| *p != path);
                            dirty_workers.insert(id);
                        }
                        WorkerEvent::Gone { path, uid, .. } => {
                            self.pending_body_requests.remove(&(id, path.clone(), uid));
                            let key = (path.clone(), uid);
                            w.bodies.remove(&key);
                            w.checks.remove(&key);
                            w.attachments.remove(&key);
                            let target_fid =
                                w.folders.iter().find(|f| f.path == path).map(|f| f.id);
                            w.messages.retain(|(fid, muid), _| {
                                !(Some(*fid) == target_fid && *muid == uid)
                            });
                            dirty_workers.insert(id);
                        }
                        WorkerEvent::SendFinished {
                            request_id,
                            outcome,
                        } => {
                            if self.campaign_result(
                                request_id,
                                match outcome {
                                    SendOutcome::Sent => RecipientSendState::Sent,
                                    SendOutcome::Queued => RecipientSendState::Outbox,
                                    SendOutcome::Failed => {
                                        RecipientSendState::Failed("Send failed".into())
                                    }
                                },
                            ) {
                                continue;
                            }
                            if self.handle_unsub_send_finished(request_id, outcome) {
                                triage_dirty = true;
                                continue;
                            }
                            let matched = self
                                .in_flight_sends
                                .iter_mut()
                                .find(|s| s.request_id == request_id);
                            let mut archive = None;
                            let mut completed_review = None;
                            let (recipient, draft_for_retry, acc_for_sync) =
                                if let Some(send) = matched {
                                    let to = send.draft.to.clone();
                                    let acc = send.account_id;
                                    if matches!(outcome, SendOutcome::Sent | SendOutcome::Queued) {
                                        completed_review = send.draft.agent_draft_id.clone();
                                    }
                                    match outcome {
                                        SendOutcome::Sent => {
                                            if send.draft.archive_after_send {
                                                archive = send
                                                    .draft
                                                    .reply_target
                                                    .clone()
                                                    .filter(|id| id == &send.thread_id);
                                            }
                                            send.state = InFlightSendState::Sent;
                                            (to, None, Some(acc))
                                        }
                                        SendOutcome::Queued => {
                                            send.state = InFlightSendState::Queued;
                                            (to, None, None)
                                        }
                                        SendOutcome::Failed => {
                                            send.state = InFlightSendState::Failed(
                                                "SMTP server rejected or could not send message."
                                                    .into(),
                                            );
                                            (to, Some(send.draft.clone()), None)
                                        }
                                    }
                                } else {
                                    (String::new(), None, None)
                                };
                            if let Some(send) = self.in_flight_sends.iter().find(|s| {
                                s.request_id == request_id
                                    && s.draft.remind_if_no_reply
                                    && matches!(s.state, InFlightSendState::Sent)
                            }) {
                                let due = self.triage.reminders.get(&send.thread_id).copied();
                                self.triage
                                    .mark_waiting(&send.thread_id, None, unix_now(), due);
                                self.save_triage();
                            }
                            if let Some(thread) = archive {
                                let unchanged = self
                                    .in_flight_sends
                                    .iter()
                                    .find(|s| s.request_id == request_id)
                                    .is_some_and(|s| self.source_still_matches(&s.draft, &thread));
                                if unchanged {
                                    self.execute_action(
                                        MailAction::Archive,
                                        ActionTarget::Thread(thread),
                                    );
                                } else {
                                    self.set_status(
                                        "Sent. Source changed, so no conversation was archived.",
                                    );
                                }
                            }
                            let to_suffix = if recipient.is_empty() {
                                String::new()
                            } else {
                                format!(" to {recipient}")
                            };
                            match outcome {
                                SendOutcome::Sent => {
                                    let msg = format!("Sent{to_suffix}");
                                    self.status_line = msg.clone();
                                    self.set_delivery_notice(
                                        DeliveryNoticeKind::Sent,
                                        msg,
                                        None,
                                        Some(DELIVERY_NOTICE_TTL_SECS),
                                    );
                                    // Refresh Sent folder so the server copy replaces the optimistic bubble.
                                    if let Some(acc_id) = acc_for_sync
                                        && let Some(worker) = self.workers.get(&acc_id)
                                        && let Some(sent_f) =
                                            worker.folder_by_core_kind(CoreFolderKind::Sent)
                                    {
                                        worker.send(MailRequest::LoadMessages {
                                            folder_id: sent_f.id,
                                            path: sent_f.path.clone(),
                                        });
                                    }
                                }
                                SendOutcome::Queued => {
                                    let msg = format!("Queued in Outbox{to_suffix}");
                                    self.status_line = msg.clone();
                                    self.set_delivery_notice(
                                        DeliveryNoticeKind::Queued,
                                        msg,
                                        None,
                                        Some(8),
                                    );
                                }
                                SendOutcome::Failed => {
                                    let existing_recovery = self
                                        .delivery_notice
                                        .as_ref()
                                        .filter(|n| n.kind == DeliveryNoticeKind::Failed)
                                        .and_then(|n| n.recoverable_draft.clone());
                                    let preserved_msg = self
                                        .delivery_notice
                                        .as_ref()
                                        .filter(|n| {
                                            n.kind == DeliveryNoticeKind::Failed
                                                && n.recoverable_draft.is_some()
                                        })
                                        .map(|n| n.message.clone());
                                    let msg = preserved_msg
                                        .unwrap_or_else(|| format!("Send failed{to_suffix}"));
                                    let recovery = draft_for_retry.or(existing_recovery);
                                    self.status_line = msg.clone();
                                    self.set_delivery_notice(
                                        DeliveryNoticeKind::Failed,
                                        msg,
                                        recovery,
                                        None,
                                    );
                                }
                            }
                            self.status_version = self.status_version.wrapping_add(1);
                            detail_dirty = true;
                            changed = true;
                            if let Some(id) = completed_review
                                && let Err(err) = self.remove_review_draft(&id)
                            {
                                self.set_delivery_notice(
                                    DeliveryNoticeKind::Unconfirmed,
                                    format!(
                                        "Already submitted. Review queue cleanup failed: {err}"
                                    ),
                                    None,
                                    None,
                                );
                            }
                        }
                        WorkerEvent::SendUnknown { request_id, reason } => {
                            if self.campaign_result(
                                request_id,
                                RecipientSendState::Unconfirmed(reason.clone()),
                            ) {
                                continue;
                            }
                            if self.handle_unsub_send_unknown(request_id, &reason) {
                                triage_dirty = true;
                                continue;
                            }
                            if let Some(send) = self
                                .in_flight_sends
                                .iter_mut()
                                .find(|s| s.request_id == request_id)
                            {
                                send.state = InFlightSendState::Unconfirmed(reason.clone());
                            }
                            let msg = format!("Send unconfirmed: {reason}");
                            self.status_line = msg.clone();
                            self.set_delivery_notice(
                                DeliveryNoticeKind::Unconfirmed,
                                msg,
                                None,
                                None,
                            );
                            self.status_version = self.status_version.wrapping_add(1);
                            detail_dirty = true;
                            changed = true;
                        }
                        WorkerEvent::Unsent(out) => {
                            // Only consume campaign recovery copies. A simultaneous one-off
                            // to the same address still needs its normal recovery notice.
                            if out
                                .client_message_id
                                .as_deref()
                                .is_some_and(|id| id.starts_with("megamail-campaign-"))
                            {
                                continue;
                            }
                            let recovered = ComposeDraft {
                                source: None,
                                message_signature: None,
                                references: out.references.clone(),
                                reply_warning: None,
                                reply_target: None,
                                id: format!("recovered-{}", self.next_draft_id),
                                account_id: out.from_account_id.to_string(),
                                to: out.to.clone(),
                                cc: out.cc.clone(),
                                bcc: out.bcc.clone(),
                                subject: out.subject.clone(),
                                body: out.body.clone(),
                                html_body: out.html.clone(),
                                signature_id: None,
                                align: TextAlign::Left,
                                font: ComposeFont::Sans,
                                font_size_px: 15,
                                text_color_hex: None,
                                pacing: Default::default(),
                                mass_recipients: Vec::new(),
                                agent_draft_id: None,
                                archive_after_send: false,
                                attachments: out.attachments.clone(),
                                in_reply_to: (!out.in_reply_to.trim().is_empty())
                                    .then(|| out.in_reply_to.clone()),
                                send_later: None,
                                remind_if_no_reply: false,
                                remind_at_ts: None,
                            };
                            self.next_draft_id += 1;
                            let msg = format!("Message to {} could not be sent", out.to);
                            self.status_line = msg.clone();
                            self.set_delivery_notice(
                                DeliveryNoticeKind::Failed,
                                msg,
                                Some(recovered),
                                None,
                            );
                            self.status_version = self.status_version.wrapping_add(1);
                            changed = true;
                        }
                        WorkerEvent::Status(text) | WorkerEvent::Notice(text) => {
                            if self.status_line != text {
                                self.status_line = text;
                                self.status_version = self.status_version.wrapping_add(1);
                                changed = true;
                            }
                        }
                        WorkerEvent::Error { text, .. } => {
                            w.syncing = false;
                            self.status_line = text;
                            self.status_version = self.status_version.wrapping_add(1);
                            changed = true;
                        }
                        _ => {}
                    }
                }
            }
        }

        // Apply in-place DMARC updates without triggering full mailbox rebuilds.
        // Only the thread's latest message updates `row.dmarc`, while ANY member
        // check refreshes the active reader so per-message `MessageItem.dmarc` stays exact.
        if !dirty_checks.is_empty() {
            for (acc_id, path, uid, dmarc) in &dirty_checks {
                for t in &mut self.all_threads {
                    if t.account_num == *acc_id
                        && t.members.iter().any(|(_, p, u)| p == path && *u == *uid)
                    {
                        if t.folder_path == *path && t.row.uid == *uid && t.row.dmarc != *dmarc {
                            Arc::make_mut(&mut t.row).dmarc = *dmarc;
                            view_dirty = true;
                        }
                        if self.selected_thread_id.as_deref() == Some(t.row.id.as_str()) {
                            detail_dirty = true;
                        }
                    }
                }
            }
        }

        view_dirty |= !self.search_query.is_empty()
            && (!dirty_body_keys.is_empty() || !dirty_checks.is_empty());
        // Only refresh the active reader detail when an arrived body/attachment matches it.
        if !dirty_body_keys.is_empty()
            && let Some(sel_id) = self.selected_thread_id.as_deref()
            && let Some(&idx) = self.thread_index.get(sel_id)
            && let Some(t) = self.all_threads.get(idx)
            && dirty_body_keys.iter().any(|(acc_id, path, uid)| {
                t.account_num == *acc_id
                    && t.members.iter().any(|(_, p, u)| p == path && *u == *uid)
            })
        {
            detail_dirty = true;
        }

        for (id, folder_id, path) in to_load_messages {
            if let Some(w) = self.workers.get(&id) {
                w.send(MailRequest::LoadMessages { folder_id, path });
            }
        }

        // Drain off-UI-thread RFC 8058 one-click unsubscribe POST completions.
        while let Some(res) = budget.take(&self.unsub_rx) {
            let msg = self.apply_unsubscribe_network_result(
                &res.storage_key,
                &res.sender_email,
                res.result,
            );
            self.set_status(msg);
            triage_dirty = true;
            changed = true;
        }

        let woke = self.triage.expire_due_snoozes(unix_now());
        if !woke.is_empty() {
            triage_dirty = true;
            view_dirty = true;
            changed = true;
        }
        if triage_dirty {
            self.save_triage();
        }

        // Drain server-wide Auto-Organize completion messages.
        if let Some(rx) = &self.organize_rx {
            while let Some(summary) = budget.take(rx) {
                self.organizing = false;
                self.status_line = summary;
                self.status_version = self.status_version.wrapping_add(1);
                changed = true;
            }
        }

        self.more_events = budget.exhausted();
        if !dirty_workers.is_empty() {
            if !self.demo {
                self.apply_live_rules_for_workers(&dirty_workers);
            }
            self.rebuild_threads_for_workers(&dirty_workers);
            self.recompute_views();
            if self.selected_thread_id.is_none()
                && let Some(first_id) = self.visible_threads.first().map(|t| t.id.clone())
            {
                self.select_thread(Some(first_id));
            } else if detail_dirty || self.active_detail.is_none() {
                self.refresh_active_detail();
            }
            changed = true;
        } else {
            if view_dirty {
                self.recompute_views();
                changed = true;
            }
            if detail_dirty {
                self.refresh_active_detail();
                changed = true;
            }
        }
        changed
    }

    #[cfg(test)]
    fn rebuild_live_threads(&mut self) {
        let all_ids: HashSet<u32> = self.workers.keys().copied().collect();
        self.rebuild_threads_for_workers(&all_ids);
    }

    /// Incrementally rebuild threads ONLY for workers listed in `dirty`, retaining all
    /// clean workers' `StoredThread`s in-place with zero cloning and preserving their
    /// optimistic local edits.
    fn rebuild_threads_for_workers(&mut self, dirty: &HashSet<u32>) {
        if dirty.is_empty() {
            return;
        }
        let now = unix_now();
        let cutoffs = DateGroupCutoffs::from_now(now);
        let mut rebuilt = Vec::new();
        let mut logo_candidates: Vec<String> = Vec::new();

        // Snapshot collapsed overrides ONLY for workers being rebuilt.
        let prev_collapsed: HashMap<String, HashMap<u32, bool>> = self
            .all_threads
            .iter()
            .filter(|t| dirty.contains(&t.account_num) && !t.collapsed_overrides.is_empty())
            .map(|t| (t.row.id.clone(), t.collapsed_overrides.clone()))
            .collect();

        // Preserve any optimistic newly-created outgoing thread still in Undo Send.
        let preserve_created_tid: Option<String> = match &self.pending_undo {
            Some((
                _,
                PendingUndo::Send {
                    thread_id,
                    created_thread: true,
                    ..
                },
            )) => Some(thread_id.clone()),
            _ => None,
        };

        let mut dirty_ids: Vec<u32> = dirty.iter().copied().collect();
        dirty_ids.sort_unstable();

        for wid in dirty_ids {
            let (account_key, connected, syncing, inbox_unread, grouped) = {
                let Some(w) = self.workers.get(&wid) else {
                    continue;
                };
                let inbox_unread: usize = w
                    .folders
                    .iter()
                    .filter(|f| f.kind == CoreFolderKind::Inbox)
                    .map(|f| f.unread as usize)
                    .sum();
                let folder_meta: HashMap<u32, (FolderKind, &str)> = w
                    .folders
                    .iter()
                    .map(|f| {
                        (
                            f.id,
                            (
                                map_core_folder_kind(f.kind, &f.name, &f.path),
                                f.path.as_str(),
                            ),
                        )
                    })
                    .collect();
                let mut groups: HashMap<String, Vec<(u32, &FolderKind, &str, &CoreMessage)>> =
                    HashMap::with_capacity(w.messages.len());
                for ((fid, _), m) in &w.messages {
                    let Some((fkind, fpath)) = folder_meta.get(fid) else {
                        continue;
                    };
                    let key = thread_key_for_message(w.account_id, m);
                    groups
                        .entry(key)
                        .or_default()
                        .push((*fid, fkind, *fpath, m));
                }
                let has_any_bodies = !w.bodies.is_empty();
                let has_any_checks = !w.checks.is_empty();
                let mut lookup_key = (String::new(), 0u32);
                let mut built = Vec::with_capacity(groups.len());
                for (key, msgs) in groups {
                    if msgs.len() == 1 {
                        // Fast path for single-message threads (~75-85% of archive/All Mail):
                        // zero HashMap, dedup-key, or Vec allocations.
                        let (fid, fkind, fpath, latest) = msgs[0];
                        let latest_check = if has_any_checks {
                            lookup_key.0.clear();
                            lookup_key.0.push_str(fpath);
                            lookup_key.1 = latest.uid;
                            w.checks.get(&lookup_key)
                        } else {
                            None
                        };
                        let latest_dmarc = map_trust(latest_check.map(|c| c.trust));
                        let has_list_hint = latest_check.is_some_and(|c| c.unsubscribe.is_some());
                        let latest_path = fpath.to_owned();
                        let members = vec![(fid, latest_path.clone(), latest.uid)];
                        built.push((
                            key,
                            fkind.clone(),
                            latest_path,
                            latest.uid,
                            latest.from_name.clone(),
                            latest.from_addr.clone(),
                            latest.to.clone(),
                            latest.subject.clone(),
                            latest.preview.clone(),
                            latest.date.clone(),
                            latest.timestamp,
                            latest.unread,
                            latest.starred,
                            latest.has_attachment,
                            latest_dmarc,
                            has_list_hint,
                            members,
                        ));
                        continue;
                    }

                    // Deduplicate Gmail multi-folder copies (e.g. INBOX + [Gmail]/All Mail +
                    // [Gmail]/Important) by canonical message_id (or sender/subject/ts fallback).
                    // For each deduplicated message:
                    //  - Keep the copy with a cached body (never show an empty box when a filled
                    //    copy exists); break ties by folder priority (Inbox/Sent > All Mail).
                    //  - Separately track the highest-priority folder placement of each message so
                    //    the thread stays in Inbox even if the cached body currently lives in All Mail.
                    let mut dedup_slots: HashMap<String, usize> =
                        HashMap::with_capacity(msgs.len());
                    let mut deduped: Vec<(
                        u32,
                        &FolderKind,
                        &str,
                        &CoreMessage,
                        bool,
                        bool,
                        &FolderKind,
                        &str,
                        u32,
                    )> = Vec::with_capacity(msgs.len());
                    for (fid, fkind, fpath, m) in msgs {
                        let dkey =
                            message_dedup_key(&m.message_id, &m.from_addr, &m.subject, m.timestamp);
                        let has_body = !m.body.trim().is_empty()
                            || (has_any_bodies && {
                                lookup_key.0.clear();
                                lookup_key.0.push_str(fpath);
                                lookup_key.1 = m.uid;
                                w.bodies
                                    .get(&lookup_key)
                                    .is_some_and(|b| !b.raw.trim().is_empty())
                            });
                        let has_check = has_any_checks && {
                            lookup_key.0.clear();
                            lookup_key.0.push_str(fpath);
                            lookup_key.1 = m.uid;
                            w.checks.contains_key(&lookup_key)
                        };
                        let prio = folder_copy_priority(fkind);
                        if let Some(&slot) = dedup_slots.get(&dkey) {
                            let cur = &mut deduped[slot];
                            let cur_prio = folder_copy_priority(cur.1);
                            // Body availability ALWAYS wins; tie-break by folder priority then check.
                            if (has_body, prio, has_check, m.uid)
                                > (cur.4, cur_prio, cur.5, cur.3.uid)
                            {
                                cur.0 = fid;
                                cur.1 = fkind;
                                cur.2 = fpath;
                                cur.3 = m;
                                cur.4 = has_body;
                                cur.5 = has_check;
                            }
                            // Preserve best folder placement (e.g. Inbox over [Gmail]/All Mail).
                            if prio > folder_copy_priority(cur.6) {
                                cur.6 = fkind;
                                cur.7 = fpath;
                                cur.8 = m.uid;
                            }
                        } else {
                            let slot = deduped.len();
                            dedup_slots.insert(dkey, slot);
                            deduped.push((
                                fid, fkind, fpath, m, has_body, has_check, fkind, fpath, m.uid,
                            ));
                        }
                    }

                    deduped.sort_by_key(|entry| (entry.3.timestamp, entry.3.uid));
                    let Some(&(
                        _,
                        _,
                        body_path_str,
                        latest,
                        _,
                        _,
                        place_kind,
                        place_path_str,
                        place_uid,
                    )) = deduped.last()
                    else {
                        continue;
                    };
                    let latest_check = if has_any_checks {
                        lookup_key.0.clear();
                        lookup_key.0.push_str(body_path_str);
                        lookup_key.1 = latest.uid;
                        w.checks.get(&lookup_key).or_else(|| {
                            lookup_key.0.clear();
                            lookup_key.0.push_str(place_path_str);
                            lookup_key.1 = place_uid;
                            w.checks.get(&lookup_key)
                        })
                    } else {
                        None
                    };
                    let latest_path = place_path_str.to_owned();
                    let latest_dmarc = map_trust(latest_check.map(|c| c.trust));
                    let has_list_hint = latest_check.is_some_and(|c| c.unsubscribe.is_some());
                    let unread = deduped.iter().any(|e| e.3.unread);
                    let starred = deduped.iter().any(|e| e.3.starred);
                    let has_attachments = deduped.iter().any(|e| e.3.has_attachment);
                    let members: Vec<(u32, String, u32)> = deduped
                        .iter()
                        .map(|e| (e.0, e.2.to_owned(), e.3.uid))
                        .collect();
                    built.push((
                        key,
                        place_kind.clone(),
                        latest_path,
                        place_uid,
                        latest.from_name.clone(),
                        latest.from_addr.clone(),
                        latest.to.clone(),
                        latest.subject.clone(),
                        latest.preview.clone(),
                        latest.date.clone(),
                        latest.timestamp,
                        unread,
                        starred,
                        has_attachments,
                        latest_dmarc,
                        has_list_hint,
                        members,
                    ));
                }
                (
                    w.account_key.clone(),
                    w.connected,
                    w.syncing,
                    inbox_unread,
                    built,
                )
            };

            if let Some(acc) = self.accounts.iter_mut().find(|a| a.id == account_key) {
                acc.connected = connected;
                acc.syncing = syncing;
                acc.unread = inbox_unread;
            }

            rebuilt.reserve(grouped.len());
            for (
                key,
                latest_kind,
                latest_path,
                latest_uid,
                from_name,
                from_addr,
                to_raw,
                subject_raw,
                preview,
                date,
                timestamp,
                unread,
                starred,
                has_attachments,
                latest_dmarc,
                has_list_hint,
                members,
            ) in grouped
            {
                let is_junk = latest_kind == FolderKind::Spam;
                let norm_email = normalize_email(&from_addr);
                let split =
                    self.classify_split_cached(&norm_email, &from_addr, &from_name, has_list_hint);
                let avatar_path = self.avatar_path_for(&from_addr);
                if latest_dmarc == DmarcStatus::Pass
                    && (avatar_path.is_none() || self.is_domain_logo_stale(&from_addr))
                {
                    logo_candidates.push(from_addr.clone());
                }
                let sender_name = if from_name.is_empty() {
                    from_addr.clone()
                } else {
                    from_name
                };
                let row = Arc::new(ThreadRow {
                    id: key.clone(),
                    account_id: account_key.clone(),
                    folder_id: latest_path.clone(),
                    uid: latest_uid,
                    sender_name,
                    sender_email: from_addr,
                    recipients_label: if to_raw.trim().is_empty() {
                        "Me".into()
                    } else {
                        to_raw
                    },
                    subject: if subject_raw.trim().is_empty() {
                        "(no subject)".into()
                    } else {
                        subject_raw
                    },
                    snippet: preview,
                    timestamp: date,
                    unread,
                    starred,
                    has_attachments,
                    message_count: members.len(),
                    split,
                    dmarc: latest_dmarc,
                    snoozed_until: self.triage.snoozed_label(&key, now),
                    needs_reply: unread && split == SplitKind::People,
                    avatar_path,
                    date_group: cutoffs.label(timestamp).to_owned(),
                    timestamp_secs: timestamp,
                    email_type_key: String::new(),
                    email_type_label: String::new(),
                });
                let collapsed_overrides = prev_collapsed.get(&key).cloned().unwrap_or_default();
                let mut st = StoredThread {
                    row,
                    detail: None,
                    members,
                    collapsed_overrides,
                    folder_kind: latest_kind,
                    sort_ts: timestamp,
                    has_list_hint,
                    account_num: wid,
                    folder_path: latest_path,
                    is_junk,
                    sender_email_lower: String::new(),
                    sender_lower: String::new(),
                    search_haystack: String::new(),
                    is_paper_trail: false,
                    is_noisy_bot: false,
                    is_priority_alert: false,
                };
                st.compute_indices();
                if !st.is_paper_trail
                    && st.members.len() > 1
                    && let Some(w) = self.workers.get(&wid)
                {
                    st.is_paper_trail = st.members.iter().any(|(fid, _, uid)| {
                        w.messages.get(&(*fid, *uid)).is_some_and(|m| {
                            let s_l = normalize_email(&m.from_addr);
                            let subj_l = m.subject.to_ascii_lowercase();
                            let prev_l = m.preview.to_ascii_lowercase();
                            is_paper_trail_email(&s_l, &subj_l, &prev_l)
                        })
                    });
                }
                rebuilt.push(st);
            }
        }

        for email in logo_candidates {
            self.queue_logo_fetch_if_needed(&email);
        }

        // Update `self.all_threads` in-place: keep clean workers' threads without cloning,
        // drop only the rebuilt dirty workers' stale entries (and any removed workers).
        self.all_threads.retain(|t| {
            let is_preserved_send = preserve_created_tid.as_deref() == Some(t.row.id.as_str());
            is_preserved_send
                || (!dirty.contains(&t.account_num) && self.workers.contains_key(&t.account_num))
        });
        self.all_threads.extend(rebuilt);

        // Preserve any optimistic outgoing send metadata still waiting on Undo Send.
        if let Some((
            _,
            PendingUndo::Send {
                draft,
                thread_id,
                created_thread,
                ..
            },
        )) = &self.pending_undo
        {
            if !*created_thread
                && let Some(t) = self.all_threads.iter_mut().find(|t| t.row.id == *thread_id)
            {
                let count = t.members.len() + 1;
                let row = Arc::make_mut(&mut t.row);
                row.message_count = count;
                row.snippet = snippet_of(&draft.body);
                row.needs_reply = false;
            }
        }

        self.all_threads.sort_by(|a, b| b.sort_ts.cmp(&a.sort_ts));
        self.rebuild_thread_index();
    }

    fn rebuild_thread_index(&mut self) {
        self.thread_index.clear();
        self.thread_index.reserve(self.all_threads.len());
        for (idx, t) in self.all_threads.iter().enumerate() {
            self.thread_index.insert(t.row.id.clone(), idx);
        }
    }

    pub fn avatar_path_for(&mut self, email: &str) -> Option<PathBuf> {
        let key = normalize_email(email);
        if key.is_empty() {
            return None;
        }
        if let Some(cached) = self.avatar_path_cache.get(&key) {
            return cached.clone();
        }
        let index = self
            .disk_avatar_index
            .get_or_insert_with(DiskAvatarIndex::load);

        // 1. Check non-shared organization domain logo via in-memory index (zero `stat()` calls).
        if let Some(org) = avatars::organization_domain(&key)
            && !avatars::is_shared_domain(&org)
        {
            let domain_hit = if let Some(cached_dom) = self.domain_logo_cache.get(&org) {
                cached_dom.clone()
            } else {
                let path = index.logo_path(&org);
                self.domain_logo_cache.insert(org, path.clone());
                path
            };
            if let Some(path) = domain_hit {
                self.avatar_path_cache.insert(key, Some(path.clone()));
                return Some(path);
            }
        }

        // 2. Check Gravatar cache only when at least one Gravatar file exists on disk.
        let found = if index.gravatars.is_empty() {
            None
        } else {
            avatars::gravatar_cache_path(&key).filter(|p| index.gravatars.contains(p))
        };
        self.avatar_path_cache.insert(key, found.clone());
        found
    }

    fn is_domain_logo_stale(&mut self, email: &str) -> bool {
        let Some(org) = avatars::organization_domain(email) else {
            return false;
        };
        if avatars::is_shared_domain(&org) {
            return false;
        }
        let index = self
            .disk_avatar_index
            .get_or_insert_with(DiskAvatarIndex::load);
        index.logo_needs_refresh(&org)
    }

    fn domain_has_dmarc_pass(&self, org: &str) -> bool {
        let active_pass = self.active_detail.as_ref().is_some_and(|d| {
            (d.dmarc == DmarcStatus::Pass
                && avatars::organization_domain(&d.sender_email).as_deref() == Some(org))
                || d.messages.iter().any(|m| {
                    m.dmarc == DmarcStatus::Pass
                        && avatars::organization_domain(&m.sender_email).as_deref() == Some(org)
                })
        });
        active_pass
            || self.all_threads.iter().any(|t| {
                t.row.dmarc == DmarcStatus::Pass
                    && avatars::organization_domain(&t.row.sender_email).as_deref() == Some(org)
            })
    }

    /// True when `email` belongs to a non-shared domain eligible for background logo refresh
    /// under current DMARC-`Pass` trust rules.
    pub fn can_refresh_brand_logo(&self, email: &str) -> bool {
        let Some(org) = avatars::organization_domain(email) else {
            return false;
        };
        !avatars::is_shared_domain(&org)
            && self.logo_fetch_tx.is_some()
            && self.domain_has_dmarc_pass(&org)
    }

    /// Trigger an immediate background brand-logo refresh for `email` under current trust rules.
    /// Updated logos write to a new content-hashed path so GPUI decodes the fresh image.
    pub fn refresh_brand_logo(&mut self, email: &str) -> bool {
        if !self.can_refresh_brand_logo(email) {
            return false;
        }
        let Some(org) = avatars::organization_domain(email) else {
            return false;
        };
        let Some(tx) = &self.logo_fetch_tx else {
            return false;
        };
        self.logo_fetch_queued.insert(org.clone());
        let _ = tx.send((email.to_owned(), avatars::LogoRefreshMode::Force));
        self.set_status(format!("Refreshing brand logo for {org}…"));
        true
    }

    fn queue_logo_fetch_if_needed(&mut self, email: &str) {
        let Some(tx) = &self.logo_fetch_tx else {
            return;
        };
        let Some(org) = avatars::organization_domain(email) else {
            return;
        };
        if avatars::is_shared_domain(&org) || !self.logo_fetch_queued.insert(org) {
            return;
        }
        let _ = tx.send((email.to_owned(), avatars::LogoRefreshMode::IfStale));
    }

    fn classify_split_cached(
        &mut self,
        norm_email: &str,
        raw_email: &str,
        sender_name: &str,
        has_list_hint: bool,
    ) -> SplitKind {
        if let Some(entries) = self.split_cache.get(norm_email)
            && let Some(&(_, _, split)) = entries
                .iter()
                .find(|(name, list_hint, _)| name == sender_name && *list_hint == has_list_hint)
        {
            return split;
        }
        let known = self.known_senders.contains(norm_email);
        let split = self
            .triage
            .classify_split(raw_email, sender_name, known, has_list_hint)
            .unwrap_or(SplitKind::All);
        self.split_cache
            .entry(norm_email.to_owned())
            .or_default()
            .push((sender_name.to_owned(), has_list_hint, split));
        split
    }

    fn reclassify_all_threads(&mut self) {
        let now = unix_now();
        let due_reminders: HashSet<String> = self.triage.due_reminders(now).into_iter().collect();
        self.reclassify_all_threads_with_due(now, &due_reminders);
    }

    fn reclassify_all_threads_with_due(&mut self, now: i64, due_reminders: &HashSet<String>) {
        let has_due = !due_reminders.is_empty();
        let has_snoozed = !self.triage.snoozed.is_empty();
        for t in &mut self.all_threads {
            let split = if let Some(entries) = self.split_cache.get(&t.sender_email_lower)
                && let Some(&(_, _, cached)) = entries.iter().find(|(name, list_hint, _)| {
                    name == &t.row.sender_name && *list_hint == t.has_list_hint
                }) {
                cached
            } else {
                let known = self.known_senders.contains(&t.sender_email_lower);
                let computed = self
                    .triage
                    .classify_split(
                        &t.row.sender_email,
                        &t.row.sender_name,
                        known,
                        t.has_list_hint,
                    )
                    .unwrap_or(SplitKind::All);
                self.split_cache
                    .entry(t.sender_email_lower.clone())
                    .or_default()
                    .push((t.row.sender_name.clone(), t.has_list_hint, computed));
                computed
            };
            let snoozed_until = if has_snoozed {
                self.triage.snoozed_label(&t.row.id, now)
            } else {
                None
            };
            let needs_reply = t.row.needs_reply || (has_due && due_reminders.contains(&t.row.id));
            if t.row.split != split
                || t.row.snoozed_until != snoozed_until
                || t.row.needs_reply != needs_reply
            {
                let row = Arc::make_mut(&mut t.row);
                row.split = split;
                row.snoozed_until = snoozed_until;
                row.needs_reply = needs_reply;
            }
            if let Some(detail) = t.detail.as_mut() {
                detail.images_allowed = self.triage.images_allowed(
                    &t.row.sender_email,
                    t.row.dmarc,
                    t.is_junk,
                    self.prefs.auto_load_images,
                );
            }
        }
    }

    fn matches_account(&self, t: &StoredThread) -> bool {
        match self.active_account_id.as_deref() {
            Some(id) => t.row.account_id == id,
            None => true,
        }
    }

    fn matches_folder(
        &self,
        t: &StoredThread,
        folder: &FolderKind,
        now: i64,
        due_reminders: &HashSet<String>,
    ) -> bool {
        let snoozed = self.triage.is_snoozed(&t.row.id, now);
        let reminded = due_reminders.contains(&t.row.id);
        match folder {
            FolderKind::Inbox => (t.folder_kind == FolderKind::Inbox || reminded) && !snoozed,
            FolderKind::Important => t.is_smart_important(&self.triage),
            FolderKind::PaperTrail => {
                t.is_paper_trail && !matches!(t.folder_kind, FolderKind::Trash | FolderKind::Spam)
            }
            FolderKind::Starred => t.row.starred,
            FolderKind::Snoozed => snoozed,
            FolderKind::AllMail => {
                if t.folder_kind == FolderKind::AllMail {
                    true
                } else {
                    let worker_has_all_mail = !self.demo
                        && self
                            .workers
                            .get(&t.account_num)
                            .is_some_and(|w| w.folders.iter().any(is_all_mail_folder));
                    !worker_has_all_mail
                        && !matches!(t.folder_kind, FolderKind::Trash | FolderKind::Spam)
                }
            }
            other => t.folder_kind == *other,
        }
    }

    // Match before grouping, including folder copies whose UID or loaded parts differ.
    fn parse_search_terms(&self) -> (ParsedQuery, HashSet<String>) {
        let query = ParsedQuery::parse_desktop(&self.search_query);
        let mut hits = HashSet::new();
        if query.is_empty() {
            return (query, hits);
        }
        for w in self.workers.values() {
            if self
                .active_account_id
                .as_ref()
                .is_some_and(|a| a != &w.account_key)
            {
                continue;
            }
            let mut names = Vec::new();
            let mut keys: HashMap<_, _> = w
                .folders
                .iter()
                .map(|f| (f.id, (f.path.clone(), 0)))
                .collect();
            for ((fid, _), m) in &w.messages {
                let Some(key) = keys.get_mut(fid) else {
                    continue;
                };
                key.1 = m.uid;
                let body = if megamail_core::models::preview_is_encrypted(&m.preview)
                    || w.checks
                        .get(&*key)
                        .and_then(|c| c.pgp.as_ref())
                        .is_some_and(|p| p.encrypted)
                {
                    BodySource::Excluded
                } else {
                    w.bodies
                        .get(&*key)
                        .and_then(|b| b.searchable())
                        .or_else(|| (!m.body.contains('<')).then_some(m.body.as_str()))
                        .filter(|text| !text.is_empty())
                        .map_or(BodySource::NotLoaded, BodySource::Available)
                };
                names.clear();
                if let Some(atts) = w.attachments.get(&*key) {
                    names.extend(atts.iter().map(|a| a.name.clone()));
                }
                if matches_desktop(&query, &SearchDocument::from_message(m, body, &names)) {
                    hits.insert(thread_key_for_message(w.account_id, m));
                }
            }
        }
        (query, hits)
    }

    fn matches_query_terms(
        t: &StoredThread,
        (query, hits): &(ParsedQuery, HashSet<String>),
    ) -> bool {
        if query.is_empty() || hits.contains(&t.row.id) {
            return true;
        }
        if !t.members.is_empty() {
            return false;
        }
        let row = &t.row;
        let encrypted = megamail_core::models::preview_is_encrypted(&row.snippet);
        let summary = SearchDocument {
            uid: row.uid,
            from_name: &row.sender_name,
            from_addr: &row.sender_email,
            to: &row.recipients_label,
            cc: "",
            subject: &row.subject,
            preview: &row.snippet,
            body: if encrypted {
                BodySource::Excluded
            } else {
                BodySource::NotLoaded
            },
            message_id: "",
            references: "",
            attachment_names: &[],
            timestamp: row.timestamp_secs,
            unread: row.unread,
            starred: row.starred,
            has_attachment: row.has_attachments,
            precomputed_sender: Some(&t.sender_lower),
            precomputed_haystack: (!encrypted).then_some(&t.search_haystack),
        };
        let Some(detail) = &t.detail else {
            return matches_desktop(query, &summary);
        };
        detail.messages.iter().any(|m| {
            let names: Vec<_> = m.attachments.iter().map(|a| a.name.clone()).collect();
            matches_desktop(
                query,
                &SearchDocument {
                    uid: m.uid,
                    from_name: &m.sender_name,
                    from_addr: &m.sender_email,
                    to: &m.to.join(", "),
                    cc: &m.cc.join(", "),
                    subject: &m.subject,
                    preview: if row.uid == m.uid { &row.snippet } else { "" },
                    body: if encrypted || !m.body_loaded {
                        summary.body
                    } else {
                        BodySource::Available(&m.text)
                    },
                    message_id: &m.message_id,
                    references: &m.references,
                    attachment_names: &names,
                    has_attachment: !names.is_empty(),
                    precomputed_sender: None,
                    precomputed_haystack: None,
                    ..summary
                },
            )
        })
    }

    fn recompute_views(&mut self) {
        let now = unix_now();
        let woke = self.triage.expire_due_snoozes(now);
        if !woke.is_empty() {
            self.save_triage();
        }
        let due_reminders: HashSet<String> = self.triage.due_reminders(now).into_iter().collect();
        self.reclassify_all_threads_with_due(now, &due_reminders);

        // Single-pass O(N) folder & demo-account unread counters (zero intermediate Vecs!).
        let standard = [
            FolderKind::Inbox,
            FolderKind::Important,
            FolderKind::PaperTrail,
            FolderKind::Starred,
            FolderKind::Snoozed,
            FolderKind::Sent,
            FolderKind::Drafts,
            FolderKind::AllMail,
            FolderKind::Archive,
            FolderKind::Spam,
            FolderKind::Trash,
        ];
        let mut std_total = [0usize; 11];
        let mut std_unread = [0usize; 11];
        let mut custom_counts: HashMap<String, usize> = HashMap::new();
        let mut demo_unread: HashMap<&str, usize> = HashMap::new();
        self.sender_thread_counts.clear();

        // Precompute which workers have a dedicated All Mail IMAP folder (O(accounts) once!).
        let all_mail_workers: HashSet<u32> = if self.demo {
            HashSet::new()
        } else {
            self.workers
                .iter()
                .filter(|(_, w)| w.folders.iter().any(is_all_mail_folder))
                .map(|(id, _)| *id)
                .collect()
        };

        for t in &self.all_threads {
            let snoozed = self.triage.is_snoozed(&t.row.id, now);
            let reminded = due_reminders.contains(&t.row.id);
            if self.demo && t.folder_kind == FolderKind::Inbox && !snoozed && t.row.unread {
                *demo_unread.entry(t.row.account_id.as_str()).or_insert(0) += 1;
            }
            if !self.matches_account(t) {
                continue;
            }
            if !matches!(
                t.folder_kind,
                FolderKind::Archive | FolderKind::Trash | FolderKind::Spam
            ) && !t.sender_email_lower.is_empty()
            {
                *self
                    .sender_thread_counts
                    .entry(t.sender_email_lower.clone())
                    .or_insert(0) += 1;
            }
            let u = usize::from(t.row.unread);
            if (t.folder_kind == FolderKind::Inbox || reminded) && !snoozed {
                std_total[0] += 1;
                std_unread[0] += u;
            }
            if t.is_smart_important(&self.triage) {
                std_total[1] += 1;
                std_unread[1] += u;
            }
            if t.is_paper_trail && !matches!(t.folder_kind, FolderKind::Trash | FolderKind::Spam) {
                std_total[2] += 1;
                std_unread[2] += u;
            }
            if t.row.starred {
                std_total[3] += 1;
                std_unread[3] += u;
            }
            if snoozed {
                std_total[4] += 1;
                std_unread[4] += u;
            }
            match &t.folder_kind {
                FolderKind::Sent => {
                    std_total[5] += 1;
                    std_unread[5] += u;
                }
                FolderKind::Drafts => {
                    std_total[6] += 1;
                    std_unread[6] += u;
                }
                FolderKind::Archive => {
                    std_total[8] += 1;
                    std_unread[8] += u;
                }
                FolderKind::Spam => {
                    std_total[9] += 1;
                    std_unread[9] += u;
                }
                FolderKind::Trash => {
                    std_total[10] += 1;
                    std_unread[10] += u;
                }
                FolderKind::Custom(path) => {
                    *custom_counts.entry(path.clone()).or_insert(0) += 1;
                }
                _ => {}
            }
            let in_all_mail = t.folder_kind == FolderKind::AllMail
                || (!all_mail_workers.contains(&t.account_num)
                    && !matches!(t.folder_kind, FolderKind::Trash | FolderKind::Spam));
            if in_all_mail {
                std_total[7] += 1;
                std_unread[7] += u;
            }
        }

        if self.demo {
            for acc in &mut self.accounts {
                acc.unread = demo_unread.get(acc.id.as_str()).copied().unwrap_or(0);
            }
        }

        self.folders = standard
            .into_iter()
            .enumerate()
            .map(|(i, kind)| {
                let id = kind.label().to_ascii_lowercase();
                let name = kind.label();
                let total = std_total[i];
                let mut unread = std_unread[i];
                if total == 0 && !self.demo {
                    let server_unread: usize = self
                        .workers
                        .values()
                        .filter(|w| {
                            self.active_account_id
                                .as_deref()
                                .is_none_or(|a| w.account_key == a)
                        })
                        .filter_map(|w| w.folder_by_store_kind(&kind))
                        .map(|f| f.unread as usize)
                        .sum();
                    if server_unread > 0 {
                        unread = server_unread;
                    }
                }
                FolderSummary {
                    id,
                    kind,
                    name,
                    unread,
                    total,
                }
            })
            .collect();

        // Include custom folders from live workers (excluding Important / All Mail, which are first-class).
        let mut seen_custom = HashSet::new();
        for w in self.workers.values() {
            if let Some(active) = self.active_account_id.as_deref()
                && w.account_key != active
            {
                continue;
            }
            for f in &w.folders {
                if f.kind == CoreFolderKind::Custom
                    && !is_important_folder(f)
                    && !is_all_mail_folder(f)
                    && seen_custom.insert(f.path.clone())
                {
                    let total = custom_counts.get(&f.path).copied().unwrap_or(0);
                    let kind = FolderKind::Custom(f.path.clone());
                    self.folders.push(FolderSummary {
                        id: f.path.clone(),
                        kind,
                        name: f.name.clone(),
                        unread: f.unread as usize,
                        total,
                    });
                }
            }
        }

        self.rebuild_visible_threads(now, &due_reminders);
    }

    /// Ultra-fast search / filter / split / sort path: skips redundant folder summary scans
    /// and triage re-classification (`< 0.5ms` on 5,000 threads!).
    fn recompute_visible_only(&mut self) {
        let now = unix_now();
        let due_reminders: HashSet<String> = self.triage.due_reminders(now).into_iter().collect();
        self.rebuild_visible_threads(now, &due_reminders);
    }

    fn rebuild_visible_threads(&mut self, now: i64, due_reminders: &HashSet<String>) {
        #[derive(Clone, Copy)]
        struct VisibleSortEntry {
            idx: usize,
            pinned: bool,
            unread: bool,
            sort_ts: i64,
            sender_latest_ts: i64,
        }

        let cutoffs = DateGroupCutoffs::from_now(now);
        let time_bounds = time_range_bounds(&self.time_range, now);
        let parsed_search = self.parse_search_terms();
        let group_by_sender = self.sort_mode == SortMode::GroupBySender;
        let is_inbox = self.active_folder == FolderKind::Inbox;
        let has_snoozed = !self.triage.snoozed.is_empty();
        let has_pinned = !self.triage.pinned_threads.is_empty();
        let has_blocked = !self.triage.blocked.is_empty();
        let has_due = !due_reminders.is_empty();

        // Precompute once which live workers own a dedicated All Mail IMAP folder
        // instead of scanning `w.folders` + `to_ascii_lowercase()` per thread.
        let all_mail_workers: HashSet<u32> =
            if !self.demo && self.active_folder == FolderKind::AllMail {
                self.workers
                    .iter()
                    .filter(|(_, w)| w.folders.iter().any(is_all_mail_folder))
                    .map(|(id, _)| *id)
                    .collect()
            } else {
                HashSet::new()
            };

        // Drop old Arc references first (preserving Vec capacity) so any rare `date_group`
        // update via `Arc::make_mut` mutates in-place with refcount == 1 (zero cloning).
        self.visible_threads.clear();
        self.visual_order.get_mut().clear();

        let active_account = self.active_account_id.as_deref();
        let active_folder = &self.active_folder;
        let active_split = self.active_split;
        let filter_mode = self.filter_mode;
        let triage = &self.triage;

        let mut split_counts = [0usize; 5];
        let mut sender_latest_ts: HashMap<String, i64> = if group_by_sender {
            HashMap::with_capacity(64)
        } else {
            HashMap::new()
        };
        let mut entries: Vec<VisibleSortEntry> =
            Vec::with_capacity(self.all_threads.len().min(1024));
        let mut any_pinned = false;
        let mut already_newest_sorted = true;
        let mut prev_sort_ts = i64::MAX;

        for (idx, t) in self.all_threads.iter_mut().enumerate() {
            if let Some(acc) = active_account
                && t.row.account_id != acc
            {
                continue;
            }
            let snoozed = has_snoozed && triage.is_snoozed(&t.row.id, now);
            let folder_match = match active_folder {
                FolderKind::Inbox => {
                    let reminded = has_due && due_reminders.contains(&t.row.id);
                    (t.folder_kind == FolderKind::Inbox || reminded) && !snoozed
                }
                FolderKind::Important => t.is_smart_important(triage),
                FolderKind::PaperTrail => {
                    t.is_paper_trail
                        && !matches!(t.folder_kind, FolderKind::Trash | FolderKind::Spam)
                }
                FolderKind::Starred => t.row.starred,
                FolderKind::Snoozed => snoozed,
                FolderKind::AllMail => {
                    t.folder_kind == FolderKind::AllMail
                        || (!all_mail_workers.contains(&t.account_num)
                            && !matches!(t.folder_kind, FolderKind::Trash | FolderKind::Spam))
                }
                other => t.folder_kind == *other,
            };
            if !folder_match || !Self::matches_query_terms(t, &parsed_search) {
                continue;
            }
            if let Some((start_ts, end_ts)) = time_bounds
                && (t.row.timestamp_secs < start_ts || t.row.timestamp_secs > end_ts)
            {
                continue;
            }

            // Only compute Inbox split counts when viewing Inbox.
            let blocked = if is_inbox {
                let b = has_blocked && triage.blocked.contains(&t.sender_email_lower);
                split_counts[SplitKind::All as usize] += 1;
                if !b && t.row.split != SplitKind::All {
                    split_counts[t.row.split as usize] += 1;
                }
                b
            } else {
                false
            };

            let filter_match = match filter_mode {
                FilterMode::All => true,
                FilterMode::Unread => t.row.unread,
                FilterMode::Starred => t.row.starred,
                FilterMode::Attachments => t.row.has_attachments,
            };
            if !filter_match {
                continue;
            }
            if active_split != SplitKind::All
                && !(is_inbox && t.row.split == active_split && !blocked)
            {
                continue;
            }

            let pinned = has_pinned && triage.is_pinned(&t.row.id);
            if pinned {
                any_pinned = true;
            }
            if group_by_sender {
                let entry = sender_latest_ts
                    .entry(t.sender_email_lower.clone())
                    .or_insert(i64::MIN);
                if t.sort_ts > *entry {
                    *entry = t.sort_ts;
                }
            }

            // Update `date_group` ONLY when it actually differs (zero allocs on steady-state switches).
            if pinned {
                if t.row.date_group != "Pinned" {
                    Arc::make_mut(&mut t.row).date_group = "Pinned".to_owned();
                }
            } else if group_by_sender {
                let desired_group = if t.row.sender_name.is_empty()
                    || t.row.sender_name.eq_ignore_ascii_case(&t.row.sender_email)
                {
                    t.row.sender_email.clone()
                } else {
                    format!("{} · {}", t.row.sender_name, t.row.sender_email)
                };
                if t.row.date_group != desired_group {
                    Arc::make_mut(&mut t.row).date_group = desired_group;
                }
            } else {
                let expected = cutoffs.label(t.row.timestamp_secs);
                if t.row.date_group != expected {
                    Arc::make_mut(&mut t.row).date_group = expected.to_owned();
                }
            }

            if t.sort_ts > prev_sort_ts {
                already_newest_sorted = false;
            }
            prev_sort_ts = t.sort_ts;
            entries.push(VisibleSortEntry {
                idx,
                pinned,
                unread: t.row.unread,
                sort_ts: t.sort_ts,
                sender_latest_ts: t.sort_ts,
            });
        }

        if group_by_sender {
            for e in &mut entries {
                if let Some(&latest) =
                    sender_latest_ts.get(&self.all_threads[e.idx].sender_email_lower)
                {
                    e.sender_latest_ts = latest;
                }
            }
        }

        match self.sort_mode {
            SortMode::Newest => {
                if any_pinned || !already_newest_sorted {
                    entries.sort_by(|a, b| b.pinned.cmp(&a.pinned).then(b.sort_ts.cmp(&a.sort_ts)));
                }
            }
            SortMode::UnreadFirst => {
                entries.sort_by(|a, b| {
                    b.pinned
                        .cmp(&a.pinned)
                        .then(b.unread.cmp(&a.unread))
                        .then(b.sort_ts.cmp(&a.sort_ts))
                });
            }
            SortMode::GroupBySender => {
                let all_threads = &self.all_threads;
                entries.sort_by(|a, b| {
                    b.pinned
                        .cmp(&a.pinned)
                        .then(b.sender_latest_ts.cmp(&a.sender_latest_ts))
                        .then_with(|| {
                            all_threads[a.idx]
                                .sender_email_lower
                                .cmp(&all_threads[b.idx].sender_email_lower)
                        })
                        .then(b.sort_ts.cmp(&a.sort_ts))
                });
            }
        }
        self.split_counts = split_counts;
        self.visible_threads.reserve(entries.len());
        for e in entries {
            self.visible_threads
                .push(Arc::clone(&self.all_threads[e.idx].row));
        }
        self.list_version = self.list_version.wrapping_add(1);
    }

    fn refresh_active_detail(&mut self) {
        self.detail_version = self.detail_version.wrapping_add(1);
        let Some(id) = self.selected_thread_id.clone() else {
            self.active_detail = None;
            return;
        };

        let Some(&idx) = self.thread_index.get(&id) else {
            self.active_detail = None;
            return;
        };

        // Demo / pre-built threads keep `detail: Some(...)`.
        if let Some(mut detail) = self.all_threads[idx].detail.clone() {
            let is_junk = self.all_threads[idx].is_junk;
            detail.images_allowed = self.triage.images_allowed(
                &detail.sender_email,
                detail.dmarc,
                is_junk,
                self.prefs.auto_load_images,
            );
            detail.avatar_path = self.avatar_path_for(&detail.sender_email);
            detail.messages = deduplicate_detail_messages(detail.messages);
            for msg in &mut detail.messages {
                msg.avatar_path = self.avatar_path_for(&msg.sender_email);
                if let Some(inv) = &msg.invite {
                    msg.rsvp_status = self
                        .triage
                        .get_rsvp(&inv.key())
                        .and_then(Rsvp::from_partstat)
                        .or(msg.rsvp_status);
                }
                // Keep optimistic send countdown & live SMTP status fresh on pre-built threads
                // (both demo replies and newly-composed live standalone threads).
                if let Some((
                    _,
                    PendingUndo::Send {
                        draft,
                        thread_id,
                        message_uid,
                        ..
                    },
                )) = &self.pending_undo
                    && *thread_id == id
                    && msg.uid == *message_uid
                {
                    let secs = self
                        .undo_banner
                        .as_ref()
                        .map(|b| b.seconds_left)
                        .unwrap_or(UNDO_SEND_SECS);
                    msg.date = match draft.send_later {
                        Some(preset) => format!("Scheduled for {} (undo {secs}s)", preset.label()),
                        None => format!("Sending in {secs}s…"),
                    };
                }
                if let Some(send) = self
                    .in_flight_sends
                    .iter()
                    .find(|s| s.thread_id == id && s.message_uid == msg.uid)
                {
                    msg.date = match &send.state {
                        InFlightSendState::Sending => "Sending via SMTP…".to_owned(),
                        InFlightSendState::Sent => match send.draft.send_later {
                            Some(preset) => format!("Scheduled for {}", preset.label()),
                            None => "Sent · Just now".to_owned(),
                        },
                        InFlightSendState::Queued => "Queued in Outbox".to_owned(),
                        InFlightSendState::Failed(reason) => format!("Send failed: {reason}"),
                        InFlightSendState::Unconfirmed(reason) => {
                            format!("Send unconfirmed: {reason}")
                        }
                    };
                }
            }
            self.active_detail = Some(Arc::new(detail));
            return;
        }

        // Live mode: lazily build ThreadDetail ONLY for this single open thread from
        // in-memory worker caches (zero synchronous SQLite I/O on the UI thread).
        let (acc_num, subject, sender_name, sender_email, dmarc, is_junk, members, collapsed_ov) = {
            let t = &self.all_threads[idx];
            (
                t.account_num,
                t.row.subject.clone(),
                t.row.sender_name.clone(),
                t.row.sender_email.clone(),
                t.row.dmarc,
                t.is_junk,
                t.members.clone(),
                t.collapsed_overrides.clone(),
            )
        };

        let folder_kinds: HashMap<u32, FolderKind> = self
            .workers
            .get(&acc_num)
            .map(|w| {
                w.folders
                    .iter()
                    .map(|f| (f.id, map_core_folder_kind(f.kind, &f.name, &f.path)))
                    .collect()
            })
            .unwrap_or_default();

        // Deduplicate rendered cards by canonical message_id (or sender/subject/ts fallback),
        // always preferring copies with a loaded body and Inbox/Sent over All Mail/Important.
        let mut dedup_slots: HashMap<String, usize> = HashMap::new();
        let mut raw_items: Vec<(MessageItem, String, bool, u8)> = Vec::with_capacity(members.len());

        for (fid, path, uid) in members.iter() {
            let (msg_opt, cached_body, check, atts) = {
                let Some(w) = self.workers.get(&acc_num) else {
                    continue;
                };
                let msg_opt = w.messages.get(&(*fid, *uid)).cloned();
                let cached_body = w.bodies.get(&(path.clone(), *uid)).map(|b| b.raw.clone());
                let cached_check = w.checks.get(&(path.clone(), *uid)).cloned();
                let atts = w
                    .attachments
                    .get(&(path.clone(), *uid))
                    .cloned()
                    .unwrap_or_default();
                (msg_opt, cached_body, cached_check, atts)
            };
            let Some(m) = msg_opt else {
                continue;
            };
            let body_str = cached_body.unwrap_or_else(|| m.body.clone());
            let has_loaded_body = !body_str.trim().is_empty();
            let unsub = check.as_ref().and_then(|c| c.unsubscribe.as_ref());
            let invite = check.as_ref().and_then(|c| c.invite.as_deref().cloned());
            let rsvp_status = invite.as_ref().and_then(|inv| {
                self.triage
                    .get_rsvp(&inv.key())
                    .and_then(Rsvp::from_partstat)
                    .or_else(|| {
                        let own: Vec<String> =
                            self.accounts.iter().map(|a| a.email.clone()).collect();
                        inv.me(&own).and_then(|me| Rsvp::from_partstat(&me.status))
                    })
            });
            // Lazy HTML-to-text/markdown: skip both expensive `html2text` passes when
            // viewing in Original (Blitz) mode! Saves 5-40ms per email switch.
            let need_text = self.prefs.reader_mode == ReaderMode::Text;
            let need_clean = self.prefs.reader_mode == ReaderMode::Clean;
            let (html, text, clean_markdown) = if body_str.contains('<') {
                (
                    Some(body_str.clone()),
                    if need_text {
                        plain_reader_text(&body_str)
                    } else {
                        m.preview.clone()
                    },
                    if need_clean {
                        clean_markdown_from_html(&body_str)
                    } else {
                        m.preview.clone()
                    },
                )
            } else if !body_str.trim().is_empty() {
                (None, body_str.clone(), body_str)
            } else {
                (None, m.preview.clone(), m.preview.clone())
            };
            let dkey = message_dedup_key(&m.message_id, &m.from_addr, &m.subject, m.timestamp);
            let prio = folder_kinds.get(fid).map(folder_copy_priority).unwrap_or(0);
            let msg_sender = m.from_addr.clone();
            let item = MessageItem {
                source: Some(super::MessageSource {
                    account_id: acc_num,
                    folder: path.clone(),
                    uid: *uid,
                }),
                reply_to: m.reply_to,
                references: m.references,
                body_loaded: has_loaded_body
                    && !megamail_core::models::preview_is_encrypted(&m.preview)
                    && !check
                        .as_ref()
                        .and_then(|c| c.pgp.as_ref())
                        .is_some_and(|p| p.encrypted),
                uid: m.uid,
                message_id: m.message_id,
                sender_name: if m.from_name.is_empty() {
                    m.from_addr.clone()
                } else {
                    m.from_name
                },
                sender_email: m.from_addr,
                to: split_addrs(&m.to),
                cc: split_addrs(&m.cc),
                subject: m.subject,
                date: m.date,
                html,
                text,
                clean_markdown,
                dmarc: map_trust(check.as_ref().map(|c| c.trust)),
                is_junk,
                attachments: atts,
                unsubscribe_url: unsub.and_then(|u| u.one_click.clone().or_else(|| u.web.clone())),
                unsubscribe_mailto: unsub.and_then(|u| u.mailto.clone()),
                one_click_unsubscribe: unsub.is_some_and(|u| u.one_click.is_some()),
                collapsed: false,
                avatar_path: None,
                invite,
                rsvp_status,
            };
            if let Some(&slot) = dedup_slots.get(&dkey) {
                let cur = &raw_items[slot];
                let item_has_content =
                    has_loaded_body || item.html.is_some() || !item.text.trim().is_empty();
                let cur_has_content =
                    cur.2 || cur.0.html.is_some() || !cur.0.text.trim().is_empty();
                if (has_loaded_body, item_has_content, prio) > (cur.2, cur_has_content, cur.3) {
                    raw_items[slot] = (item, msg_sender, has_loaded_body, prio);
                }
            } else {
                let slot = raw_items.len();
                dedup_slots.insert(dkey, slot);
                raw_items.push((item, msg_sender, has_loaded_body, prio));
            }
        }

        let last_idx = raw_items.len().saturating_sub(1);
        let mut items: Vec<MessageItem> = Vec::with_capacity(raw_items.len());
        for (i, (mut item, msg_sender, _, _)) in raw_items.into_iter().enumerate() {
            item.collapsed = collapsed_ov
                .get(&item.uid)
                .copied()
                .unwrap_or(i != last_idx);
            item.avatar_path = self.avatar_path_for(&msg_sender);
            items.push(item);
        }

        // Include any optimistic outgoing reply waiting on Undo Send.
        if let Some((
            _,
            PendingUndo::Send {
                draft,
                thread_id,
                message_uid,
                ..
            },
        )) = &self.pending_undo
            && *thread_id == id
            && !items.iter().any(|m| m.uid == *message_uid)
        {
            for m in &mut items {
                m.collapsed = true;
            }
            let secs = self
                .undo_banner
                .as_ref()
                .map(|b| b.seconds_left)
                .unwrap_or(UNDO_SEND_SECS);
            let status_date = match draft.send_later {
                Some(preset) => format!("Scheduled for {} (undo {secs}s)", preset.label()),
                None => format!("Sending in {secs}s…"),
            };
            let acc_email = self.account_email_for(&draft.account_id);
            items.push(optimistic_message(
                draft,
                *message_uid,
                &acc_email,
                &status_date,
            ));
        }

        // Keep in-flight / just-sent replies visible in the thread until the real server
        // Sent copy arrives, so replies never vanish mid-SMTP.
        for send in &self.in_flight_sends {
            if send.thread_id != id || items.iter().any(|m| m.uid == send.message_uid) {
                continue;
            }
            // If the server's real Sent message has already synced into this thread, skip duplicate.
            let body_prefix = snippet_of(&send.draft.body);
            let needle: String = body_prefix.chars().take(20).collect();
            let already_synced = items.iter().any(|m| {
                m.uid != send.message_uid
                    && m.sender_email.eq_ignore_ascii_case(&send.sender_email)
                    && m.subject.trim() == send.draft.subject.trim()
                    && (needle.is_empty()
                        || m.text.contains(&needle)
                        || m.html.as_deref().is_some_and(|h| h.contains(&needle)))
            });
            if already_synced {
                continue;
            }
            if collapsed_ov.is_empty() {
                for m in &mut items {
                    m.collapsed = true;
                }
            }
            let status_date = match &send.state {
                InFlightSendState::Sending => "Sending via SMTP…".to_owned(),
                InFlightSendState::Sent => match send.draft.send_later {
                    Some(preset) => format!("Scheduled for {}", preset.label()),
                    None => "Sent · Just now".to_owned(),
                },
                InFlightSendState::Queued => "Queued in Outbox".to_owned(),
                InFlightSendState::Failed(reason) => format!("Send failed: {reason}"),
                InFlightSendState::Unconfirmed(reason) => format!("Send unconfirmed: {reason}"),
            };
            items.push(optimistic_message(
                &send.draft,
                send.message_uid,
                &send.sender_email,
                &status_date,
            ));
        }

        let norm_sender = normalize_email(&sender_email);
        let recent_from_sender: Vec<String> = if norm_sender.is_empty() {
            Vec::new()
        } else {
            self.all_threads
                .iter()
                .filter(|t| t.row.id != id && t.sender_email_lower == norm_sender)
                .take(4)
                .map(|t| t.row.subject.clone())
                .collect()
        };

        let images_allowed =
            self.triage
                .images_allowed(&sender_email, dmarc, is_junk, self.prefs.auto_load_images);
        let avatar_path = self.avatar_path_for(&sender_email);
        self.active_detail = Some(Arc::new(ThreadDetail {
            thread_id: id,
            subject,
            sender_name,
            sender_email: sender_email.clone(),
            sender_domain: domain_of(&sender_email),
            dmarc,
            messages: items,
            recent_from_sender,
            images_allowed,
            avatar_path,
        }));
    }

    fn send_network_load_bodies(&self, account_id: u32, missing: Vec<(String, u32)>) {
        if missing.is_empty() {
            return;
        }
        let Some(w) = self.workers.get(&account_id) else {
            return;
        };
        let folder_ids: HashMap<&str, u32> =
            w.folders.iter().map(|f| (f.path.as_str(), f.id)).collect();
        let mut by_folder: HashMap<String, Vec<(u32, u32)>> = HashMap::new();
        for (path, uid) in missing {
            let msg_id = folder_ids
                .get(path.as_str())
                .and_then(|&fid| w.messages.get(&(fid, uid)))
                .map(|m| m.id)
                .unwrap_or(uid);
            by_folder.entry(path).or_default().push((msg_id, uid));
        }
        for (path, items) in by_folder {
            w.send(MailRequest::LoadBodies { items, path });
        }
    }

    fn set_status(&mut self, text: impl Into<String>) {
        let next = text.into();
        if self.status_line != next {
            self.status_line = next;
            self.status_version = self.status_version.wrapping_add(1);
        }
    }

    fn bump_selection_version(&mut self) {
        self.selection_version = self.selection_version.wrapping_add(1);
    }

    fn commit_prefs(&mut self) {
        self.prefs_version = self.prefs_version.wrapping_add(1);
        self.save_prefs();
    }

    fn save_triage(&mut self) {
        if !self.demo && !cfg!(test) {
            self.triage_error = self.triage.save().err();
            self.status_version = self.status_version.wrapping_add(1);
        }
    }

    fn save_prefs(&self) {
        if !cfg!(test) && !self.demo {
            let _ = preferences::save(&self.prefs);
        }
    }

    fn save_rules(&self) {
        if !cfg!(test) && !self.demo {
            let _ = self.rules.save();
        }
    }

    pub fn rules(&self) -> &[AutoRule] {
        &self.rules.rules
    }

    pub fn is_organizing(&self) -> bool {
        self.organizing
    }

    pub fn toggle_rule(&mut self, id: &str) {
        self.rules.toggle(id);
        self.save_rules();
        self.prefs_version = self.prefs_version.wrapping_add(1);
    }

    pub fn save_rule(&mut self, rule: AutoRule) {
        self.rules.upsert(rule);
        self.save_rules();
        self.prefs_version = self.prefs_version.wrapping_add(1);
    }

    pub fn delete_rule(&mut self, id: &str) {
        self.rules.delete(id);
        self.save_rules();
        self.prefs_version = self.prefs_version.wrapping_add(1);
    }

    /// Live event-driven rule execution: evaluates newly arrived messages across dirty
    /// workers and fires real IMAP `MoveMessages` / `RemoveGmailImportant` / `CopyMessages`
    /// commands once per `(account_id, folder_id, uid)`.
    fn apply_live_rules_for_workers(&mut self, dirty: &HashSet<u32>) {
        let enabled_rules: Vec<AutoRule> = self
            .rules
            .rules
            .iter()
            .filter(|r| r.enabled)
            .cloned()
            .collect();
        if enabled_rules.is_empty() {
            return;
        }

        let mut total_trashed = 0usize;
        let mut total_stripped = 0usize;
        let worker_ids: Vec<u32> = dirty.iter().copied().collect();
        for acc_id in worker_ids {
            let Some(w) = self.workers.get_mut(&acc_id) else {
                continue;
            };
            let is_gmail = w
                .folders
                .iter()
                .any(|f| f.path.to_ascii_lowercase().starts_with("[gmail]/"));
            let trash_path = w
                .folder_by_core_kind(CoreFolderKind::Trash)
                .map(|f| f.path.clone());
            let archive_path = w
                .folder_by_core_kind(CoreFolderKind::Archive)
                .map(|f| f.path.clone());
            let folder_info: HashMap<u32, (FolderKind, String)> = w
                .folders
                .iter()
                .map(|f| {
                    (
                        f.id,
                        (
                            map_core_folder_kind(f.kind, &f.name, &f.path),
                            f.path.clone(),
                        ),
                    )
                })
                .collect();

            let mut to_trash: HashMap<String, Vec<(u32, u32)>> = HashMap::new();
            let mut to_archive: HashMap<String, Vec<(u32, u32)>> = HashMap::new();
            let mut to_strip_imp: HashMap<String, Vec<(u32, u32)>> = HashMap::new();
            let mut to_copy: HashMap<(String, String), Vec<u32>> = HashMap::new();

            for (&(fid, uid), msg) in &w.messages {
                if !self.auto_ruled_uids.insert((acc_id, fid, uid)) {
                    continue;
                }
                let Some((fkind, fpath)) = folder_info.get(&fid) else {
                    continue;
                };
                if matches!(
                    fkind,
                    FolderKind::Trash | FolderKind::Spam | FolderKind::Sent | FolderKind::Drafts
                ) {
                    continue;
                }

                for rule in &enabled_rules {
                    if rule.gmail_only && !is_gmail {
                        continue;
                    }
                    if !rule.matches(&msg.from_addr, &msg.from_name, &msg.subject) {
                        continue;
                    }
                    match &rule.action {
                        AutoRuleAction::Trash => {
                            to_trash.entry(fpath.clone()).or_default().push((fid, uid));
                            break;
                        }
                        AutoRuleAction::Archive => {
                            if *fkind == FolderKind::Inbox {
                                to_archive
                                    .entry(fpath.clone())
                                    .or_default()
                                    .push((fid, uid));
                            }
                        }
                        AutoRuleAction::StripGmailImportant => {
                            if *fkind == FolderKind::Important && is_gmail {
                                to_strip_imp
                                    .entry(fpath.clone())
                                    .or_default()
                                    .push((fid, uid));
                            }
                        }
                        AutoRuleAction::CopyLabel(label) => {
                            if *fkind == FolderKind::Inbox {
                                to_copy
                                    .entry((fpath.clone(), label.clone()))
                                    .or_default()
                                    .push(uid);
                            }
                        }
                    }
                }
            }

            if let Some(trash) = trash_path {
                for (path, pairs) in to_trash {
                    let uids: Vec<u32> = pairs.iter().map(|&(_, u)| u).collect();
                    total_trashed += uids.len();
                    for &(fid, uid) in &pairs {
                        w.messages.remove(&(fid, uid));
                    }
                    for &uid in &uids {
                        w.send(MailRequest::SetSeen {
                            path: path.clone(),
                            uid,
                            seen: true,
                        });
                    }
                    w.send(MailRequest::MoveMessages {
                        path,
                        uids,
                        dest: trash.clone(),
                    });
                }
            }
            if let Some(arch) = archive_path {
                for (path, pairs) in to_archive {
                    let uids: Vec<u32> = pairs.iter().map(|&(_, u)| u).collect();
                    for &(fid, uid) in &pairs {
                        w.messages.remove(&(fid, uid));
                    }
                    w.send(MailRequest::MoveMessages {
                        path,
                        uids,
                        dest: arch.clone(),
                    });
                }
            }
            for (path, pairs) in to_strip_imp {
                let uids: Vec<u32> = pairs.iter().map(|&(_, u)| u).collect();
                total_stripped += uids.len();
                for &(fid, uid) in &pairs {
                    w.messages.remove(&(fid, uid));
                }
                w.send(MailRequest::RemoveGmailImportant { path, uids });
            }
            for ((path, label), uids) in to_copy {
                w.send(MailRequest::CopyMessages {
                    path,
                    uids,
                    dest: label,
                });
            }
        }

        if total_trashed > 0 || total_stripped > 0 {
            self.status_line = format!(
                "Auto-Rules: trashed {total_trashed} bot msgs, cleaned {total_stripped} Gmail Important"
            );
            self.status_version = self.status_version.wrapping_add(1);
        }
    }

    /// Run all enabled server-side Auto-Rules across every configured IMAP account in the
    /// background (wipes full bot backlogs, strips Gmail `\Important` off automated noise,
    /// and applies category labels on the real servers).
    pub fn run_auto_organize_now(&mut self) {
        if self.demo {
            self.status_line = "Auto-Organize runs against live IMAP accounts".into();
            self.status_version = self.status_version.wrapping_add(1);
            return;
        }
        if self.organizing {
            return;
        }
        let server_rules = self.rules.to_server_rules();
        if server_rules.is_empty() {
            self.status_line = "No enabled server rules to run".into();
            self.status_version = self.status_version.wrapping_add(1);
            return;
        }
        let accounts = config::load_profiles_existing().unwrap_or_default();
        if accounts.is_empty() {
            self.status_line = "No configured accounts found".into();
            self.status_version = self.status_version.wrapping_add(1);
            return;
        }

        self.organizing = true;
        self.status_line = format!(
            "Auto-Organizing {} account(s) on live IMAP servers…",
            accounts.len()
        );
        self.status_version = self.status_version.wrapping_add(1);

        let (tx, rx) = channel();
        self.organize_rx = Some(rx);
        let wake = self.wakeup_tx.clone();

        std::thread::Builder::new()
            .name("megamail-organize".into())
            .spawn(move || {
                let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    let _ = tx.send("Auto-Organize failed to start async runtime".into());
                    let _ = wake.unbounded_send(());
                    return;
                };
                let summary = rt.block_on(async move {
                    let mut trashed = 0usize;
                    let mut de_imp = 0usize;
                    let mut labeled = 0usize;
                    let mut ok_accts = 0usize;
                    for (acc_id, acct) in accounts {
                        if let Ok(rep) =
                            worker::organize_account_imap(acc_id, &acct, &server_rules, true).await
                        {
                            ok_accts += 1;
                            trashed += rep.total_trashed;
                            de_imp += rep.total_de_importanted;
                            labeled += rep.total_labeled;
                        }
                    }
                    format!(
                        "Auto-Organize complete ({ok_accts} accounts): trashed {trashed} bots, cleaned {de_imp} Important, labeled {labeled}"
                    )
                });
                let _ = tx.send(summary);
                let _ = wake.unbounded_send(());
            })
            .ok();
    }

    fn account_email_for(&self, account_id: &str) -> String {
        self.accounts
            .iter()
            .find(|a| a.id == account_id)
            .or_else(|| self.accounts.first())
            .map(|a| a.email.clone())
            .unwrap_or_else(|| "me@local".to_owned())
    }

    fn set_delivery_notice(
        &mut self,
        kind: DeliveryNoticeKind,
        message: impl Into<String>,
        recoverable_draft: Option<ComposeDraft>,
        ttl_secs: Option<u64>,
    ) {
        let id = self.next_delivery_notice_id;
        self.next_delivery_notice_id += 1;
        self.delivery_notice = Some(DeliveryNotice {
            id,
            kind,
            message: message.into(),
            recoverable_draft,
        });
        self.delivery_notice_deadline = ttl_secs.map(|s| Instant::now() + Duration::from_secs(s));
        self.status_version = self.status_version.wrapping_add(1);
    }

    pub(crate) fn compose_error(&mut self, message: impl Into<String>) {
        self.set_delivery_notice(DeliveryNoticeKind::Failed, message, None, Some(8));
    }

    pub fn delivery_notice(&self) -> Option<&DeliveryNotice> {
        self.delivery_notice.as_ref()
    }

    pub fn dismiss_delivery_notice(&mut self) {
        if self.delivery_notice.is_some() {
            self.delivery_notice = None;
            self.delivery_notice_deadline = None;
            self.status_version = self.status_version.wrapping_add(1);
        }
    }

    pub fn take_recoverable_draft(&mut self) -> Option<ComposeDraft> {
        let draft = self
            .delivery_notice
            .as_mut()
            .and_then(|n| n.recoverable_draft.take());
        if let Some(ref recovered) = draft {
            self.delivery_notice = None;
            self.delivery_notice_deadline = None;
            self.in_flight_sends.retain(|s| {
                !(matches!(s.state, InFlightSendState::Failed(_))
                    && s.draft.to == recovered.to
                    && s.draft.subject == recovered.subject)
            });
            self.status_version = self.status_version.wrapping_add(1);
            self.refresh_active_detail();
        }
        draft
    }

    /// Immediately commit any outgoing email waiting in the Undo Send countdown.
    pub fn send_pending_now(&mut self) {
        self.flush_pending_send_if_any();
        self.refresh_active_detail();
    }

    fn flush_pending_send_if_any(&mut self) {
        if matches!(&self.pending_undo, Some((_, PendingUndo::Send { .. }))) {
            let (_, pending) = self.pending_undo.take().unwrap();
            self.undo_banner = None;
            self.undo_deadline = None;
            self.status_version = self.status_version.wrapping_add(1);
            if let PendingUndo::Send {
                draft,
                thread_id,
                message_uid,
                ..
            } = pending
            {
                self.commit_send_now(draft, Some((thread_id, message_uid)));
            }
        }
    }

    fn set_undo(&mut self, label: impl Into<String>, seconds: u8, action: PendingUndo) {
        // A move (including a previous send's archive) cannot end a send countdown.
        let is_send = matches!(action, PendingUndo::Send { .. });
        if !is_send && matches!(self.pending_undo, Some((_, PendingUndo::Send { .. }))) {
            self.deferred_undo = Some((label.into(), seconds, action));
            return;
        }
        let id = self.next_undo_id;
        self.next_undo_id += 1;
        self.undo_banner = Some(UndoBanner {
            id,
            label: label.into(),
            seconds_left: seconds,
            is_send,
        });
        self.undo_deadline = Some(Instant::now() + Duration::from_secs(u64::from(seconds)));
        self.pending_undo = Some((id, action));
        self.status_version = self.status_version.wrapping_add(1);
    }

    pub fn composer_version(&self) -> (u64, u64, u128) {
        (
            self.prefs_version,
            self.compose_revision,
            self.agent_drafts_mtime,
        )
    }

    pub fn nav_version(&self) -> (u128, u64) {
        (self.agent_drafts_mtime, self.nav_revision)
    }

    pub fn pending_review_id(&self) -> Option<&str> {
        match &self.pending_undo {
            Some((_, PendingUndo::Send { draft, .. })) => draft.agent_draft_id.as_deref(),
            _ => None,
        }
    }

    pub fn draft_submitted(&self, id: &str) -> bool {
        self.delivery_pending(id)
            || self
                .active_campaign
                .as_ref()
                .is_some_and(|run| run.draft.agent_draft_id.as_deref() == Some(id))
    }

    fn delivery_pending(&self, id: &str) -> bool {
        self.pending_review_id() == Some(id)
            || self.in_flight_sends.iter().any(|send| {
                send.draft.agent_draft_id.as_deref() == Some(id)
                    && !matches!(send.state, InFlightSendState::Failed(_))
            })
    }

    pub fn validate_sender(&self, draft: &ComposeDraft) -> Result<u32, String> {
        if matches!(self.pending_undo, Some((_, PendingUndo::Send { .. }))) {
            return Err("Another message is counting down. Send it now or undo it first.".into());
        }
        if draft
            .agent_draft_id
            .as_deref()
            .is_some_and(|id| self.delivery_pending(id))
        {
            return Err(
                "This draft is already awaiting delivery. Undo the pending send to edit it.".into(),
            );
        }
        if !self.accounts.iter().any(|a| a.id == draft.account_id) {
            return Err("Choose an available sending account".into());
        }
        if self.demo {
            return Ok(0);
        }
        draft
            .account_id
            .parse::<u32>()
            .ok()
            .filter(|id| self.workers.get(id).is_some_and(|w| !w.tx.is_closed()))
            .ok_or_else(|| "Account worker not running".into())
    }

    fn recover_campaign(&mut self) {
        let opened = config::config_base()
            .ok_or_else(|| "Private configuration unavailable".to_string())
            .and_then(|dir| {
                CampaignJournal::open(dir.join("campaign.jsonl"), self.wakeup_tx.clone())
            });
        match opened {
            Ok((journal, run)) => {
                self.campaign_journal = Ok(Some(journal));
                // A crash before the review queue handoff leaves the draft in Review.
                self.active_campaign = run.filter(|r| {
                    !r.draft
                        .agent_draft_id
                        .as_deref()
                        .is_some_and(|id| self.agent_drafts.get(id).is_some())
                        || r.statuses.iter().any(|s| {
                            !matches!(s, RecipientSendState::Queued | RecipientSendState::Skipped)
                        })
                });
                self.campaign_changed();
            }
            Err(e) => self.campaign_error(e),
        }
    }

    fn campaign_error(&mut self, error: String) {
        let message = format!("Campaign delivery stopped: {error}");
        self.campaign_journal = Err(message.clone());
        if let Some(run) = &mut self.active_campaign {
            run.paused = true;
            self.campaign_version += 1;
        }
        self.set_delivery_notice(DeliveryNoticeKind::Unconfirmed, message.clone(), None, None);
        self.set_status(message);
    }

    fn campaign_changed(&mut self) {
        self.campaign_version += 1;
        if let Some(run) = &self.active_campaign {
            let summary = run.summary();
            self.set_status(if self.demo {
                format!("Demo · {summary}")
            } else {
                summary
            });
        }
    }

    pub fn start_mass_campaign(&mut self, draft: ComposeDraft) -> Result<u64, String> {
        if draft.source.is_some() || draft.reply_target.is_some() || draft.in_reply_to.is_some() {
            return Err(
                "Use a new message for a campaign. Replies and forwards stay private.".into(),
            );
        }
        if self.active_campaign.as_ref().is_some_and(|r| {
            r.pending()
                || r.draft.id == draft.id
                || (draft.agent_draft_id.is_some()
                    && r.draft.agent_draft_id == draft.agent_draft_id)
        }) {
            return Err("This campaign already started or another campaign is pending".into());
        }
        let account_id = self.validate_sender(&draft)?;
        let mut seen = HashSet::new();
        for recipient in draft.mass_recipients.iter().filter(|r| !r.excluded) {
            if !valid_email(&recipient.email) || !seen.insert(recipient.email.to_ascii_lowercase())
            {
                return Err(format!(
                    "Invalid or duplicate recipient: {}",
                    recipient.email
                ));
            }
        }
        if seen.is_empty() {
            return Err("Add at least one active recipient".into());
        }
        let statuses = draft
            .mass_recipients
            .iter()
            .map(|r| {
                if r.excluded {
                    RecipientSendState::Skipped
                } else {
                    RecipientSendState::Queued
                }
            })
            .collect();
        let signature = self.campaign_signature(&draft)?.cloned();
        let id = self.campaign_version + 1;
        let run = MassCampaignRun {
            sender: self.account_email_for(&draft.account_id),
            started_at: unix_now(),
            nonce: megamail_core::rng::nonce(24).map_err(|e| e.to_string())?,
            id,
            account_id,
            draft,
            signature,
            statuses,
            paused: false,
            cancelled: false,
            next_idx: 0,
        };
        if !self.demo
            && !megamail_core::worker::valid_client_message_id(&run.message_id(run.statuses.len()))
        {
            return Err("Invalid campaign sender domain".into());
        }
        if let Some(journal) = self.campaign_journal.as_mut().map_err(|e| e.clone())? {
            journal.begin(&run, self.wakeup_tx.clone())?;
        }
        if let Some(id) = run.draft.agent_draft_id.as_deref()
            && let Err(e) = self.remove_review_draft(id)
        {
            // The new snapshot superseded the old writer. Never allow a
            // previous campaign's Retry to journal changes against it.
            self.active_campaign = None;
            self.campaign_version += 1;
            return Err(e);
        }
        self.active_campaign = Some(run);
        self.campaign_changed();
        Ok(id)
    }

    fn campaign_signature<'a>(
        &'a self,
        draft: &'a ComposeDraft,
    ) -> Result<Option<&'a EmailSignature>, String> {
        if let Some(signature) = &draft.message_signature {
            return Ok(Some(signature));
        }
        draft
            .signature_id
            .as_deref()
            .map(|id| {
                self.signatures
                    .get(id)
                    .ok_or_else(|| "Selected signature no longer exists".to_string())
            })
            .transpose()
    }

    /// One private envelope per row. Never copy Cc/Bcc, including on a self-test.
    fn merged_message(
        draft: &ComposeDraft,
        idx: usize,
        account_id: u32,
        signature: Option<&EmailSignature>,
    ) -> OutgoingMessage {
        let rec = &draft.mass_recipients[idx];
        let (subject, body) = rec.render(&draft.subject, &draft.body);
        let options = RichComposeOptions {
            align: draft.align,
            font: draft.font,
            font_size_px: draft.font_size_px,
            text_color_hex: draft.text_color_hex.clone(),
        };
        OutgoingMessage {
            client_message_id: None,
            from_account_id: account_id,
            from_alias: None,
            to: rec.email.clone(),
            cc: String::new(),
            bcc: String::new(),
            reply_to: String::new(),
            subject: subject.text.replace(['\r', '\n'], " "),
            body: compose_body_to_plain(&body.text, signature),
            html: compose_rich_to_html(&body.text, &options, signature),
            attachments: draft.attachments.clone(),
            in_reply_to: String::new(),
            references: String::new(),
            draft_origin: None,
            outbox_origin: None,
            sign: false,
            encrypt: false,
            send_at: draft.send_later.map(|p| send_later_ts(p, unix_now())),
            calendar: None,
        }
    }

    fn queue_message(&mut self, message: OutgoingMessage) -> Result<u64, String> {
        let id = self.next_send_req_id;
        self.next_send_req_id += 1;
        self.queue_message_with_id(message, id)?;
        Ok(id)
    }

    fn queue_message_with_id(&self, message: OutgoingMessage, id: u64) -> Result<(), String> {
        let w = self
            .workers
            .get(&message.from_account_id)
            .ok_or("Account worker not running")?;
        let sent_path = w
            .folder_by_core_kind(CoreFolderKind::Sent)
            .map(|f| f.path.clone());
        w.tx.send(MailRequest::Send {
            message: Box::new(message),
            sent_path,
            request_id: Some(id),
        })
        .map_err(|_| "Account worker disconnected".into())
    }

    pub fn send_test_to_self(
        &mut self,
        draft: &ComposeDraft,
        preview_idx: usize,
    ) -> Result<String, String> {
        let account_id = self.validate_sender(draft)?;
        if self.demo {
            return Err("Demo mode cannot send test mail".into());
        }
        if preview_idx >= draft.mass_recipients.len() {
            return Err("Choose a recipient to preview".into());
        }
        let to = self.account_email_for(&draft.account_id);
        if !valid_email(&to) {
            return Err("Invalid sender address".into());
        }
        let sig = self.campaign_signature(draft)?;
        let mut msg = Self::merged_message(draft, preview_idx, account_id, sig);
        msg.to.clone_from(&to);
        msg.subject.insert_str(0, "[TEST] ");
        msg.send_at = None;
        self.queue_message(msg)?;
        Ok(format!("Test queued for {to}"))
    }

    pub fn dispatch_next_campaign_recipient(&mut self) -> Option<Duration> {
        use RecipientSendState::*;
        let run = self.active_campaign.as_mut()?;
        if run.paused || run.cancelled {
            return None;
        }
        let idx =
            (run.next_idx..run.statuses.len()).find(|&i| matches!(run.statuses[i], Queued))?;
        run.next_idx = idx + 1;
        let delay = if self.demo {
            Duration::from_millis(350)
        } else {
            run.draft.pacing.delay()
        };
        if self.demo {
            run.statuses[idx] = Sent;
            self.campaign_changed();
        } else {
            let request_id = self.next_send_req_id;
            self.next_send_req_id += 1;
            self.campaign_req_map.insert(request_id, idx);
            self.campaign_progress(Progress::Row(idx, Sending { request_id }));
            if matches!(self.campaign_journal, Ok(None)) {
                self.deliver_campaign_row(request_id);
            }
        }
        Some(delay)
    }

    fn deliver_campaign_row(&mut self, request_id: u64) {
        let Some(&idx) = self.campaign_req_map.get(&request_id) else {
            return;
        };
        let Some(run) = &self.active_campaign else {
            return;
        };
        if run.cancelled {
            self.campaign_result(request_id, RecipientSendState::Skipped);
            return;
        }
        if run.paused {
            // The write completed after Pause. No envelope has left the app.
            self.campaign_result(request_id, RecipientSendState::Queued);
            return;
        }
        if !self
            .accounts
            .iter()
            .any(|a| a.id == run.draft.account_id && a.email == run.sender)
        {
            self.campaign_result(
                request_id,
                RecipientSendState::Failed("Sender changed".into()),
            );
            self.pause_campaign();
            return;
        }
        let mut msg = Self::merged_message(&run.draft, idx, run.account_id, run.signature.as_ref());
        msg.client_message_id = Some(run.message_id(idx));
        if let Err(e) = self.queue_message_with_id(msg, request_id) {
            self.campaign_result(request_id, RecipientSendState::Failed(e));
        }
    }

    fn campaign_progress(&mut self, change: Progress) {
        let Some(run) = &mut self.active_campaign else {
            return;
        };
        if let Err(e) = run.apply(&change) {
            self.campaign_error(e);
            return;
        }
        if let Ok(Some(journal)) = &self.campaign_journal
            && let Err(e) = journal.record(change)
        {
            self.campaign_error(e);
            return;
        }
        self.campaign_changed();
    }

    fn campaign_result(&mut self, request_id: u64, state: RecipientSendState) -> bool {
        let Some(idx) = self.campaign_req_map.remove(&request_id) else {
            return false;
        };
        self.campaign_progress(Progress::Row(idx, state));
        true
    }

    pub fn pause_campaign(&mut self) {
        if let Some(run) = &mut self.active_campaign {
            run.paused = true;
            self.campaign_changed();
        }
    }

    fn can_resume_campaign(&mut self) -> bool {
        let Some(run) = &self.active_campaign else {
            return false;
        };
        let error = self
            .campaign_journal
            .as_ref()
            .err()
            .cloned()
            .or_else(|| self.validate_sender(&run.draft).err())
            .or_else(|| {
                (self.account_email_for(&run.draft.account_id) != run.sender)
                    .then(|| "Campaign sender changed".to_string())
            });
        if let Some(error) = error {
            self.set_status(error);
            return false;
        }
        true
    }

    pub fn resume_campaign(&mut self) {
        if self.can_resume_campaign()
            && let Some(run) = &mut self.active_campaign
        {
            run.paused = false;
            self.campaign_changed();
        }
    }

    pub fn cancel_campaign(&mut self) {
        self.campaign_progress(Progress::Cancel);
    }

    pub fn retry_failed_campaign(&mut self) {
        if self
            .active_campaign
            .as_ref()
            .is_some_and(|run| !run.pending())
            && self.can_resume_campaign()
        {
            self.campaign_progress(Progress::RetryFailed);
        }
    }

    pub fn update_agent_draft_from_compose(
        &mut self,
        draft: &ComposeDraft,
    ) -> Result<String, String> {
        let fields = AgentDraftFields {
            context: Some(draft.into()),
            account: Some(draft.account_id.clone()),
            to: Some(draft.to.clone()),
            cc: Some(draft.cc.clone()),
            bcc: Some(draft.bcc.clone()),
            subject: Some(draft.subject.clone()),
            body: Some(draft.body.clone()),
            align: Some(draft.align),
            font: Some(draft.font),
            font_size_px: Some(draft.font_size_px),
            text_color_hex: Some(draft.text_color_hex.clone()),
            signature_id: Some(draft.signature_id.clone()),
            attachments: Some(draft.attachments.clone()),
            mass_recipients: Some(draft.mass_recipients.clone()),
            note: None,
        };
        let Some(id) = &draft.agent_draft_id else {
            let mut local = AgentDraft {
                id: format!("local-{}-{}-{}", std::process::id(), unix_now(), draft.id),
                note: "Saved locally · Review before sending".into(),
                created_at: unix_now(),
                ..Default::default()
            };
            fields.apply_to(&mut local);
            let local_id = local.id.clone();
            if self.demo || cfg!(test) {
                self.agent_drafts.stage(local);
            } else {
                let mut queue = AgentDraftStore::default();
                queue.stage(local);
                queue.save()?;
                self.agent_drafts.reload();
            }
            self.agent_drafts_mtime = self.agent_drafts_mtime.wrapping_add(1);
            self.nav_revision += 1;
            self.set_status("Draft saved in Review Queue");
            return Ok(local_id);
        };
        if self.demo || cfg!(test) {
            let ad = self
                .agent_drafts
                .drafts
                .iter_mut()
                .find(|a| a.id == *id)
                .ok_or("Draft no longer staged")?;
            fields.apply_to(ad);
        } else if !self.agent_drafts.update_draft_fields(id, &fields)? {
            return Err("Draft no longer staged".into());
        }
        // Let the next poll reconcile any MCP write immediately after our commit.
        self.agent_drafts_mtime = self.agent_drafts_mtime.wrapping_add(1);
        Ok(id.clone())
    }

    fn remove_review_draft(&mut self, id: &str) -> Result<(), String> {
        let removed = if self.demo || cfg!(test) {
            self.agent_drafts.remove(id)
        } else {
            self.agent_drafts.remove_saved(id)?
        };
        if !removed {
            return Err("Draft no longer staged".into());
        }
        self.agent_drafts_mtime = self.agent_drafts_mtime.wrapping_add(1);
        Ok(())
    }

    fn commit_send_now(&mut self, draft: ComposeDraft, optimistic_target: Option<(String, u32)>) {
        if !draft.mass_recipients.is_empty() {
            if let Err(e) = self.start_mass_campaign(draft) {
                self.set_status(e);
            }
            return;
        }

        if self.demo {
            if let Some(id) = draft.agent_draft_id.as_deref() {
                self.agent_drafts.remove(id);
                self.agent_drafts_mtime += 1;
            }
            let msg = match draft.send_later {
                Some(preset) => format!("Scheduled for {} (to {})", preset.label(), draft.to),
                None => format!("Sent to {}", draft.to),
            };
            self.status_line = msg.clone();
            if let Some((tid, muid)) = optimistic_target
                && let Some(&idx) = self.thread_index.get(&tid)
                && let Some(detail) = self.all_threads[idx].detail.as_mut()
                && let Some(m) = detail.messages.iter_mut().find(|m| m.uid == muid)
            {
                m.date = match draft.send_later {
                    Some(preset) => format!("Scheduled for {}", preset.label()),
                    None => "Sent · Just now".into(),
                };
            }
            if draft.archive_after_send
                && let Some(target) = draft.reply_target
            {
                self.execute_action(MailAction::Archive, ActionTarget::Thread(target));
            }
            self.set_delivery_notice(
                DeliveryNoticeKind::Sent,
                msg,
                None,
                Some(DELIVERY_NOTICE_TTL_SECS),
            );
            return;
        }
        let acc_id = match self.validate_sender(&draft) {
            Ok(id) => id,
            Err(e) => {
                self.set_status(e.clone());
                self.set_delivery_notice(DeliveryNoticeKind::Failed, e, Some(draft), None);
                return;
            }
        };
        let send_at = draft
            .send_later
            .map(|preset| send_later_ts(preset, unix_now()));
        let out = OutgoingMessage {
            client_message_id: None,
            from_account_id: acc_id,
            from_alias: None,
            to: draft.to.clone(),
            cc: draft.cc.clone(),
            bcc: draft.bcc.clone(),
            reply_to: String::new(),
            subject: draft.subject.clone(),
            body: compose_body_to_plain(&draft.body, draft.message_signature.as_ref()),
            html: draft.html_body.clone(),
            attachments: draft.attachments.clone(),
            in_reply_to: draft.in_reply_to.clone().unwrap_or_default(),
            references: draft.references.clone(),
            draft_origin: None,
            outbox_origin: None,
            sign: false,
            encrypt: false,
            send_at,
            calendar: None,
        };
        let req_id = match self.queue_message(out) {
            Ok(id) => id,
            Err(e) => {
                self.set_status(e.clone());
                self.set_delivery_notice(DeliveryNoticeKind::Failed, e, Some(draft), None);
                return;
            }
        };
        let sender_email = self.account_email_for(&draft.account_id);
        let to_label = draft.to.clone();
        let send_later = draft.send_later;
        if let Some((thread_id, message_uid)) = optimistic_target {
            if self.in_flight_sends.len() >= 16
                && let Some(i) = self.in_flight_sends.iter().position(|s| {
                    matches!(s.state, InFlightSendState::Sent | InFlightSendState::Queued)
                })
            {
                self.in_flight_sends.remove(i);
            }
            self.in_flight_sends.push(InFlightSend {
                request_id: req_id,
                account_id: acc_id,
                draft,
                thread_id,
                message_uid,
                sender_email,
                state: InFlightSendState::Sending,
            });
        }
        let msg = match send_later {
            Some(preset) => format!("Scheduling for {} (to {to_label})…", preset.label()),
            None => format!("Sending to {to_label}…"),
        };
        self.status_line = msg.clone();
        self.set_delivery_notice(DeliveryNoticeKind::Sending, msg, None, None);
    }

    // --- Public API Contract ---

    pub fn accounts(&self) -> &[AccountSummary] {
        &self.accounts
    }

    pub fn active_account_id(&self) -> Option<&str> {
        self.active_account_id.as_deref()
    }

    fn request_folder_hydration(&self, folder: &FolderKind) {
        let limit = cache_limit_for_folder(folder);
        let active_acc = self.active_account_id.as_deref();
        let targets: Vec<(u32, u32, String, bool)> = self
            .workers
            .values()
            .filter(|w| active_acc.is_none_or(|a| w.account_key == a))
            .filter_map(|w| {
                w.folder_by_store_kind(folder).map(|f| {
                    let has_cached = w.messages.keys().any(|(fid, _)| *fid == f.id);
                    (w.account_id, f.id, f.path.clone(), has_cached)
                })
            })
            .collect();
        for (acc_id, fid, path, has_cached) in targets {
            // Hydrate cached SQLite rows on the dedicated reader worker if not loaded yet.
            if !has_cached && let Some(req_tx) = &self.cache_req_tx {
                let _ = req_tx.send(CacheRequest::LoadFolder {
                    account_id: acc_id,
                    folder_id: fid,
                    folder_path: path.clone(),
                    limit,
                });
            }
            if let Some(w) = self.workers.get(&acc_id) {
                w.send(MailRequest::LoadMessages {
                    folder_id: fid,
                    path,
                });
            }
        }
    }

    pub fn select_account(&mut self, id: Option<String>) {
        self.select_account_quiet(id);
        let next = self.visible_threads.first().map(|t| t.id.clone());
        self.select_thread(next);
    }

    /// Switch the active account scope without auto-selecting or marking any unread
    /// thread seen (used by read-only overview surfaces such as Catch-up).
    pub fn select_account_quiet(&mut self, id: Option<String>) {
        self.active_account_id = id;
        self.clear_checked();
        if !self.demo {
            let folder = self.active_folder.clone();
            self.request_folder_hydration(&folder);
        }
        self.recompute_views();
        self.nav_revision = self.nav_revision.wrapping_add(1);
    }

    pub fn folders(&self) -> &[FolderSummary] {
        &self.folders
    }

    pub fn active_folder(&self) -> &FolderKind {
        &self.active_folder
    }

    pub fn select_folder(&mut self, folder: FolderKind) {
        if !self.demo {
            self.request_folder_hydration(&folder);
        }
        self.active_folder = folder;
        self.clear_checked();
        if self.active_folder != FolderKind::Inbox {
            self.active_split = SplitKind::All;
        }
        let woke = self.triage.expire_due_snoozes(unix_now());
        if !woke.is_empty() {
            self.save_triage();
            self.recompute_views();
        } else {
            self.recompute_visible_only();
        }
        let next = self.visible_threads.first().map(|t| t.id.clone());
        self.select_thread(next);
    }

    pub fn filter_mode(&self) -> FilterMode {
        self.filter_mode
    }

    pub fn set_filter_mode(&mut self, mode: FilterMode) {
        if self.filter_mode == mode {
            return;
        }
        self.filter_mode = mode;
        self.recompute_visible_only();
        if self
            .selected_thread_id
            .as_deref()
            .is_some_and(|id| !self.visible_threads.iter().any(|t| t.id == id))
        {
            let next = self.visible_threads.first().map(|t| t.id.clone());
            self.select_thread(next);
        }
    }

    pub fn sort_mode(&self) -> SortMode {
        self.sort_mode
    }

    pub fn set_sort_mode(&mut self, mode: SortMode) {
        if self.sort_mode == mode {
            return;
        }
        self.sort_mode = mode;
        self.recompute_visible_only();
    }

    pub fn group_mode(&self) -> GroupMode {
        self.group_mode
    }

    pub fn set_group_mode(&mut self, mode: GroupMode) {
        if self.group_mode == mode {
            return;
        }
        self.group_mode = mode;
        self.prefs.group_mode = mode;
        self.commit_prefs();
        self.list_version = self.list_version.wrapping_add(1);
    }

    pub fn time_range(&self) -> &TimeRange {
        &self.time_range
    }

    pub fn set_time_range(&mut self, range: TimeRange) {
        if self.time_range == range {
            return;
        }
        self.time_range = range;
        self.recompute_visible_only();
        if self
            .selected_thread_id
            .as_deref()
            .is_some_and(|id| !self.visible_threads.iter().any(|t| t.id == id))
        {
            let next = self.visible_threads.first().map(|t| t.id.clone());
            self.select_thread(next);
        }
    }

    pub fn active_split(&self) -> SplitKind {
        self.active_split
    }

    pub fn set_split(&mut self, split: SplitKind) {
        self.active_split = split;
        self.recompute_visible_only();
        if self
            .selected_thread_id
            .as_deref()
            .is_some_and(|id| !self.visible_threads.iter().any(|t| t.id == id))
        {
            let next = self.visible_threads.first().map(|t| t.id.clone());
            self.select_thread(next);
        }
    }

    pub fn split_count(&self, split: SplitKind) -> usize {
        self.split_counts[split as usize]
    }

    pub fn search_query(&self) -> &str {
        &self.search_query
    }

    pub fn set_search_query(&mut self, q: String) {
        self.search_query = q;
        self.recompute_visible_only();
        if self
            .selected_thread_id
            .as_deref()
            .is_some_and(|id| !self.visible_threads.iter().any(|t| t.id == id))
        {
            let next = self.visible_threads.first().map(|t| t.id.clone());
            self.select_thread(next);
        }
    }

    pub fn remember_visual_order(&self, indices: impl Iterator<Item = usize>) {
        let mut order = self.visual_order.borrow_mut();
        order.clear();
        order.extend(indices);
    }

    fn advance_after_move(&self, targets: &[String]) -> Option<String> {
        let current = self.selected_thread_id()?;
        if !self.prefs.auto_advance || !targets.iter().any(|id| id == current) {
            return None;
        }
        let order = self.visual_order.borrow();
        let pos = order
            .iter()
            .position(|&idx| self.visible_threads[idx].id == current)?;
        let removed: HashSet<_> = targets.iter().collect();
        order[pos + 1..]
            .iter()
            .chain(order[..pos].iter().rev())
            .map(|&idx| &self.visible_threads[idx].id)
            .find(|id| !removed.contains(id))
            .cloned()
    }

    pub fn visible_threads(&self) -> &[Arc<ThreadRow>] {
        &self.visible_threads
    }

    pub fn selected_thread_id(&self) -> Option<&str> {
        self.selected_thread_id.as_deref()
    }

    pub fn select_thread(&mut self, id: Option<String>) {
        if self.selected_thread_id != id {
            self.bump_selection_version();
        }
        self.selection_gen = self.selection_gen.wrapping_add(1);
        let sel_gen = self.selection_gen;
        self.selected_thread_id = id.clone();
        let Some(tid) = id else {
            self.active_detail = None;
            self.detail_version = self.detail_version.wrapping_add(1);
            return;
        };

        // Queue non-blocking SQLite body lookups per `(folder_path, uid)` so cross-folder
        // threads resolve every message accurately with ZERO synchronous SQLite I/O on UI thread.
        if !self.demo
            && let Some(&idx) = self.thread_index.get(&tid)
        {
            let acc_num = self.all_threads[idx].account_num;
            let member_refs = self.all_threads[idx].members.clone();
            let mut to_load: Vec<(String, u32)> = Vec::new();
            for (_fid, path, uid) in member_refs {
                let in_mem = self
                    .workers
                    .get(&acc_num)
                    .is_some_and(|w| w.bodies.contains_key(&(path.clone(), uid)));
                if !in_mem
                    && self
                        .pending_body_requests
                        .insert((acc_num, path.clone(), uid))
                {
                    to_load.push((path, uid));
                }
            }
            if !to_load.is_empty() {
                if let Some(req_tx) = &self.cache_req_tx {
                    let _ = req_tx.send(CacheRequest::LoadBodies {
                        account_id: acc_num,
                        thread_id: tid.clone(),
                        selection_gen: sel_gen,
                        items: to_load,
                    });
                } else {
                    self.send_network_load_bodies(acc_num, to_load);
                }
            }
        }

        // Mark unread thread as read on open (O(1) folder unread decrement instead of
        // full mailbox reclassification so opening/switching folders stays instant).
        if let Some(&idx) = self.thread_index.get(&tid)
            && self.all_threads[idx].row.unread
        {
            let (acc_num, path, uid) = {
                let t = &mut self.all_threads[idx];
                Arc::make_mut(&mut t.row).unread = false;
                (t.account_num, t.folder_path.clone(), t.row.uid)
            };
            if !self.demo
                && let Some(w) = self.workers.get(&acc_num)
            {
                w.send(MailRequest::SetSeen {
                    path,
                    uid,
                    seen: true,
                });
            }
            self.on_single_thread_marked_read(idx);
        }

        self.refresh_active_detail();
    }

    /// O(folders) update when a single thread transitions from `unread = true` to `false`.
    fn on_single_thread_marked_read(&mut self, idx: usize) {
        self.nav_revision += 1;
        let now = unix_now();
        let due_reminders: HashSet<String> = self.triage.due_reminders(now).into_iter().collect();
        let (tid, acc_id, is_demo_inbox_unread, matches_acc, dec_folder_indices) = {
            let t = &self.all_threads[idx];
            let snoozed = self.triage.is_snoozed(&t.row.id, now);
            let is_demo_inbox = self.demo && t.folder_kind == FolderKind::Inbox && !snoozed;
            let matches_acc = self.matches_account(t);
            let dec_indices: Vec<usize> = if matches_acc {
                self.folders
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| self.matches_folder(t, &f.kind, now, &due_reminders))
                    .map(|(i, _)| i)
                    .collect()
            } else {
                Vec::new()
            };
            (
                t.row.id.clone(),
                t.row.account_id.clone(),
                is_demo_inbox,
                matches_acc,
                dec_indices,
            )
        };
        if is_demo_inbox_unread && let Some(acc) = self.accounts.iter_mut().find(|a| a.id == acc_id)
        {
            acc.unread = acc.unread.saturating_sub(1);
        }
        if matches_acc {
            for i in dec_folder_indices {
                self.folders[i].unread = self.folders[i].unread.saturating_sub(1);
            }
        }
        if self.filter_mode == FilterMode::Unread || self.sort_mode == SortMode::UnreadFirst {
            self.recompute_visible_only();
        } else if let Some(slot) = self.visible_threads.iter_mut().find(|r| r.id == tid) {
            *slot = Arc::clone(&self.all_threads[idx].row);
        }
    }

    pub fn move_selection(&mut self, delta: isize) {
        if self.visible_threads.is_empty() {
            return;
        }
        let len = self.visible_threads.len() as isize;
        let current = self
            .selected_thread_id
            .as_deref()
            .and_then(|id| self.visible_threads.iter().position(|t| t.id == id))
            .map(|i| i as isize)
            .unwrap_or(0);
        let next = (current + delta).clamp(0, len - 1) as usize;
        let next_id = self.visible_threads[next].id.clone();
        self.select_thread(Some(next_id));
    }

    pub fn active_detail(&self) -> Option<&ThreadDetail> {
        self.active_detail.as_deref()
    }

    #[allow(dead_code)]
    pub fn active_detail_arc(&self) -> Option<Arc<ThreadDetail>> {
        self.active_detail.clone()
    }

    pub fn list_version(&self) -> u64 {
        self.list_version
    }

    pub fn detail_version(&self) -> u64 {
        self.detail_version
    }

    #[allow(dead_code)]
    pub fn selection_version(&self) -> u64 {
        self.selection_version
    }

    #[allow(dead_code)]
    pub fn prefs_version(&self) -> u64 {
        self.prefs_version
    }

    #[allow(dead_code)]
    pub fn status_version(&self) -> u64 {
        self.status_version
    }

    pub fn toggle_message_collapse(&mut self, idx: usize) {
        let Some(tid) = self.selected_thread_id.clone() else {
            return;
        };
        if let Some(&slot) = self.thread_index.get(&tid) {
            let t = &mut self.all_threads[slot];
            if let Some(detail) = t.detail.as_mut() {
                if let Some(msg) = detail.messages.get_mut(idx) {
                    msg.collapsed = !msg.collapsed;
                }
            } else if let Some(&(_, _, uid)) = t.members.get(idx) {
                let last_idx = t.members.len().saturating_sub(1);
                let current = t
                    .collapsed_overrides
                    .get(&uid)
                    .copied()
                    .unwrap_or(idx != last_idx);
                t.collapsed_overrides.insert(uid, !current);
            }
        }
        self.refresh_active_detail();
    }

    /// Ephemerally allow remote images for one message in the current session (never persisted).
    #[allow(dead_code)]
    pub fn load_images_once(&mut self, thread_id: &str, message_uid: u32) {
        if self
            .session_allowed_images
            .insert((thread_id.to_owned(), message_uid))
        {
            if self.selected_thread_id.as_deref() == Some(thread_id) {
                self.refresh_active_detail();
            }
            self.set_status("Loaded remote images for this message");
        }
    }

    /// Whether remote images are persistently trusted for `email`.
    #[allow(dead_code)]
    pub fn is_sender_trusted(&self, email: &str) -> bool {
        let key = normalize_email(email);
        !key.is_empty() && self.triage.trusted_images.contains(&key)
    }

    /// Persistently allow remote images from `email` ("Always allow for this sender").
    pub fn trust_sender(&mut self, email: &str) {
        self.triage.trust_images_for(email);
        self.save_triage();
        self.reclassify_all_threads();
        self.refresh_active_detail();
        self.set_status(format!("Images allowed for {email}"));
    }

    /// Per-message remote image permission check: global auto-load, one-time session
    /// override for `(thread_id, msg.uid)`, or persistent sender trust.
    pub fn message_images_allowed(&self, thread_id: &str, msg: &MessageItem) -> bool {
        self.prefs.auto_load_images
            || self
                .session_allowed_images
                .contains(&(thread_id.to_owned(), msg.uid))
            || self.is_sender_trusted(&msg.sender_email)
    }

    // --- Unified Action Dispatcher & Consolidated Mutation Helpers ---

    fn resolve_action_targets(&self, target: &ActionTarget) -> (Vec<String>, bool) {
        match target {
            ActionTarget::Thread(id) => (vec![id.clone()], false),
            ActionTarget::Threads(ids) => (ids.clone(), false),
            ActionTarget::Selection => {
                if !self.checked_threads.is_empty() {
                    let ids = self
                        .all_threads
                        .iter()
                        .filter(|t| self.checked_threads.contains(&t.row.id))
                        .map(|t| t.row.id.clone())
                        .collect();
                    (ids, true)
                } else if let Some(tid) = self.selected_thread_id.clone() {
                    (vec![tid], false)
                } else {
                    (Vec::new(), false)
                }
            }
        }
    }

    /// Execute a typed [`MailAction`] against either an explicit thread ID (never
    /// mutating `selected_thread_id` or hydrating the reader) or the current selection.
    pub fn execute_action(&mut self, action: MailAction, target: ActionTarget) -> bool {
        let (targets, from_checked) = self.resolve_action_targets(&target);
        if targets.is_empty() {
            if from_checked {
                self.clear_checked();
            }
            return false;
        }
        match action {
            MailAction::Archive => self.move_targets_to_folder(
                &targets,
                FolderKind::Archive,
                Some("Archived conversation"),
                from_checked,
            ),
            MailAction::Trash => self.move_targets_to_folder(
                &targets,
                FolderKind::Trash,
                Some("Moved to Trash"),
                from_checked,
            ),
            MailAction::MarkSpam => self.move_targets_to_folder(
                &targets,
                FolderKind::Spam,
                Some("Marked as Spam"),
                from_checked,
            ),
            MailAction::MoveTo(dest) => {
                self.move_targets_to_folder(&targets, parse_folder_kind(&dest), None, from_checked)
            }
            MailAction::ToggleStar => {
                self.apply_flag(&targets, ThreadFlag::Starred, FlagOp::Toggle, from_checked)
            }
            MailAction::SetStar(v) => {
                self.apply_flag(&targets, ThreadFlag::Starred, FlagOp::Set(v), from_checked)
            }
            MailAction::ToggleRead => {
                self.apply_flag(&targets, ThreadFlag::Read, FlagOp::Toggle, from_checked)
            }
            MailAction::SetRead(v) => {
                self.apply_flag(&targets, ThreadFlag::Read, FlagOp::Set(v), from_checked)
            }
            MailAction::TogglePin => self.toggle_pin_targets(&targets, from_checked),
            MailAction::Snooze(preset) => {
                let until = snooze_until_ts(preset, unix_now());
                self.snooze_targets_until(&targets, until, preset.label().to_owned(), from_checked)
            }
            MailAction::Unsubscribe => {
                let mut ok = false;
                for tid in &targets {
                    if self.unsubscribe_thread(tid).is_ok() {
                        ok = true;
                    }
                }
                if from_checked {
                    self.clear_checked();
                }
                ok
            }
            MailAction::ApproveSender => self.apply_screener_targets(&targets, true, from_checked),
            MailAction::BlockSender => self.apply_screener_targets(&targets, false, from_checked),
            MailAction::ToggleVip => self.toggle_vip_targets(&targets, from_checked),
        }
    }

    fn apply_flag(
        &mut self,
        targets: &[String],
        flag: ThreadFlag,
        op: FlagOp,
        from_checked: bool,
    ) -> bool {
        let mut undo_items: Vec<FlagUndoItem> = Vec::new();
        let mut touched = 0usize;
        let mut last_next = false;

        for tid in targets {
            let Some(&idx) = self.thread_index.get(tid) else {
                continue;
            };
            touched += 1;
            let t = &mut self.all_threads[idx];
            let (prev_raw, next_raw, imap_val) = match flag {
                ThreadFlag::Starred => {
                    let prev = t.row.starred;
                    let next = match op {
                        FlagOp::Set(v) => v,
                        FlagOp::Toggle => !prev,
                    };
                    if prev != next {
                        Arc::make_mut(&mut t.row).starred = next;
                    }
                    (prev, next, next)
                }
                ThreadFlag::Read => {
                    let prev_unread = t.row.unread;
                    let next_read = match op {
                        FlagOp::Set(v) => v,
                        FlagOp::Toggle => prev_unread,
                    };
                    let next_unread = !next_read;
                    if prev_unread != next_unread {
                        Arc::make_mut(&mut t.row).unread = next_unread;
                    }
                    (prev_unread, next_unread, next_read)
                }
            };
            last_next = imap_val;
            if prev_raw != next_raw {
                let acc_num = t.account_num;
                let path = t.folder_path.clone();
                let uids = thread_uids_in_folder(&self.workers, &self.all_threads[idx]);
                if !self.demo
                    && let Some(w) = self.workers.get(&acc_num)
                {
                    for &uid in &uids {
                        match flag {
                            ThreadFlag::Starred => w.send(MailRequest::SetFlagged {
                                path: path.clone(),
                                uid,
                                flagged: imap_val,
                            }),
                            ThreadFlag::Read => w.send(MailRequest::SetSeen {
                                path: path.clone(),
                                uid,
                                seen: imap_val,
                            }),
                        }
                    }
                }
                undo_items.push(FlagUndoItem {
                    thread_id: tid.clone(),
                    account_num: acc_num,
                    folder_path: path,
                    uids,
                    previous: prev_raw,
                });
            }
        }

        if from_checked {
            self.clear_checked();
        }
        if touched == 0 {
            return false;
        }

        let label = if touched == 1 {
            match (flag, last_next) {
                (ThreadFlag::Starred, true) => "Starred".to_owned(),
                (ThreadFlag::Starred, false) => "Removed star".to_owned(),
                (ThreadFlag::Read, true) => "Marked read".to_owned(),
                (ThreadFlag::Read, false) => "Marked unread".to_owned(),
            }
        } else {
            match (flag, last_next) {
                (ThreadFlag::Starred, true) => format!("Starred {touched} thread(s)"),
                (ThreadFlag::Starred, false) => format!("Unstarred {touched} thread(s)"),
                (ThreadFlag::Read, true) => format!("Marked {touched} thread(s) read"),
                (ThreadFlag::Read, false) => format!("Marked {touched} thread(s) unread"),
            }
        };
        self.set_status(label.clone());
        if !undo_items.is_empty() {
            self.set_undo(
                label,
                UNDO_ACTION_SECS,
                PendingUndo::Flag {
                    flag,
                    items: undo_items,
                },
            );
            self.recompute_views();
            true
        } else {
            false
        }
    }

    fn move_targets_to_folder(
        &mut self,
        targets: &[String],
        dest_kind: FolderKind,
        single_label: Option<&str>,
        from_checked: bool,
    ) -> bool {
        let visual_next = self.advance_after_move(targets);
        let prev_visible_pos = self
            .selected_thread_id
            .as_deref()
            .and_then(|sel| self.visible_threads.iter().position(|t| t.id == sel));

        let mut imap_batches: HashMap<(u32, String, String), Vec<u32>> = HashMap::new();
        let mut undo_items: Vec<MoveUndoItem> = Vec::new();
        let mut moved_selected = false;

        for tid in targets {
            let Some(&idx) = self.thread_index.get(tid) else {
                continue;
            };
            let prev_kind = self.all_threads[idx].folder_kind.clone();
            if prev_kind == dest_kind {
                continue;
            }
            let prev_fid = self.all_threads[idx].row.folder_id.clone();
            let prev_path = self.all_threads[idx].folder_path.clone();
            let acc_num = self.all_threads[idx].account_num;
            let uids = thread_uids_in_folder(&self.workers, &self.all_threads[idx]);
            if uids.is_empty() {
                continue;
            }
            let msg_ids: Vec<String> = if let Some(detail) = &self.all_threads[idx].detail {
                detail
                    .messages
                    .iter()
                    .filter(|m| !m.message_id.is_empty())
                    .map(|m| m.message_id.clone())
                    .collect()
            } else if let Some(w) = self.workers.get(&acc_num) {
                self.all_threads[idx]
                    .members
                    .iter()
                    .filter_map(|(fid, _, uid)| w.messages.get(&(*fid, *uid)))
                    .filter(|m| !m.message_id.is_empty())
                    .map(|m| m.message_id.clone())
                    .collect()
            } else {
                Vec::new()
            };

            let dest_path = if self.demo {
                dest_kind.label().to_ascii_lowercase()
            } else if let Some(w) = self.workers.get(&acc_num) {
                let Some(f) = w.folder_by_store_kind(&dest_kind) else {
                    if targets.len() == 1 {
                        self.set_status(format!("No {} folder found", dest_kind.label()));
                    }
                    continue;
                };
                f.path.clone()
            } else {
                dest_kind.label().to_ascii_lowercase()
            };

            if !self.demo {
                imap_batches
                    .entry((acc_num, prev_path.clone(), dest_path.clone()))
                    .or_default()
                    .extend(uids.iter().copied());
            }

            // Spark/Superhuman "Done" behavior: archiving automatically marks the thread read.
            let marked_read_on_archive =
                dest_kind == FolderKind::Archive && self.all_threads[idx].row.unread;
            if marked_read_on_archive {
                Arc::make_mut(&mut self.all_threads[idx].row).unread = false;
                if !self.demo
                    && let Some(w) = self.workers.get(&acc_num)
                {
                    for &uid in &uids {
                        w.send(MailRequest::SetSeen {
                            path: prev_path.clone(),
                            uid,
                            seen: true,
                        });
                    }
                }
            }

            self.all_threads[idx].folder_kind = dest_kind.clone();
            Arc::make_mut(&mut self.all_threads[idx].row).folder_id = dest_path.clone();
            self.all_threads[idx].folder_path = dest_path.clone();
            if self.selected_thread_id.as_deref() == Some(tid.as_str()) {
                moved_selected = true;
            }
            undo_items.push(MoveUndoItem {
                thread_id: tid.clone(),
                previous_folder: prev_kind,
                previous_folder_id: prev_fid,
                previous_folder_path: prev_path,
                dest_path,
                account_num: acc_num,
                message_ids: msg_ids,
                uids,
                marked_read_on_archive,
            });
        }

        if !self.demo {
            for ((acc_num, prev_path, dest_path), mut uids) in imap_batches {
                uids.sort_unstable();
                uids.dedup();
                if uids.is_empty() {
                    continue;
                }
                if let Some(w) = self.workers.get(&acc_num) {
                    if uids.len() == 1 {
                        w.send(MailRequest::MoveMessage {
                            path: prev_path,
                            uid: uids[0],
                            dest: dest_path,
                        });
                    } else {
                        w.send(MailRequest::MoveMessages {
                            path: prev_path,
                            uids,
                            dest: dest_path,
                        });
                    }
                }
            }
        }

        if from_checked {
            self.clear_checked();
        }
        let moved_count = undo_items.len();
        if moved_count == 0 {
            if targets.len() > 1 {
                self.set_status(format!(
                    "No selected threads could be moved to {}",
                    dest_kind.label()
                ));
            }
            return false;
        }

        let label = if moved_count == 1 {
            single_label
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Moved to {}", dest_kind.label()))
        } else {
            format!("Moved {moved_count} thread(s) to {}", dest_kind.label())
        };
        self.set_status(label.clone());
        self.set_undo(
            label,
            UNDO_ACTION_SECS,
            PendingUndo::Move { items: undo_items },
        );
        self.recompute_views();

        // Only advance selection when the currently open thread itself moved away;
        // explicit `ActionTarget::Thread(other)` never alters `selected_thread_id`.
        if moved_selected
            && self
                .selected_thread_id
                .as_deref()
                .is_some_and(|id| !self.visible_threads.iter().any(|t| t.id == id))
        {
            let next = if visual_next
                .as_ref()
                .is_some_and(|next| self.visible_threads.iter().any(|t| &t.id == next))
            {
                visual_next
            } else if self.prefs.auto_advance {
                prev_visible_pos
                    .and_then(|pos| {
                        self.visible_threads
                            .get(pos)
                            .or_else(|| self.visible_threads.last())
                    })
                    .or_else(|| self.visible_threads.first())
                    .map(|t| t.id.clone())
            } else {
                self.visible_threads.first().map(|t| t.id.clone())
            };
            self.select_thread(next);
        }
        true
    }

    fn toggle_pin_targets(&mut self, targets: &[String], from_checked: bool) -> bool {
        let mut last_pinned = false;
        let mut count = 0usize;
        for tid in targets {
            if self.thread_index.contains_key(tid) {
                last_pinned = self.triage.toggle_pin(tid);
                count += 1;
            }
        }
        if from_checked {
            self.clear_checked();
        }
        if count == 0 {
            return false;
        }
        self.save_triage();
        self.recompute_views();
        if count == 1 {
            self.set_status(if last_pinned {
                "Pinned thread to top"
            } else {
                "Unpinned thread"
            });
        } else {
            self.set_status(format!("Toggled pin on {count} thread(s)"));
        }
        true
    }

    fn toggle_vip_targets(&mut self, targets: &[String], from_checked: bool) -> bool {
        let mut seen = HashSet::new();
        let mut last_email = String::new();
        let mut last_vip = false;
        for tid in targets {
            if let Some(&idx) = self.thread_index.get(tid) {
                let email = self.all_threads[idx].row.sender_email.clone();
                let norm = self.all_threads[idx].sender_email_lower.clone();
                if !norm.is_empty() && seen.insert(norm) {
                    last_vip = self.triage.toggle_vip(&email);
                    last_email = email;
                }
            }
        }
        if from_checked {
            self.clear_checked();
        }
        if seen.is_empty() {
            return false;
        }
        self.save_triage();
        self.bump_selection_version();
        if seen.len() == 1 {
            self.set_status(if last_vip {
                format!("Marked {last_email} as VIP")
            } else {
                format!("Removed {last_email} from VIP")
            });
        } else {
            self.set_status(format!("Toggled VIP on {} sender(s)", seen.len()));
        }
        true
    }

    fn snooze_targets_until(
        &mut self,
        targets: &[String],
        until: i64,
        label: String,
        from_checked: bool,
    ) -> bool {
        let mut undo_items: Vec<(String, Option<i64>)> = Vec::new();
        let mut snoozed_selected = false;
        for tid in targets {
            if !self.thread_index.contains_key(tid) {
                continue;
            }
            let prev = self.triage.snoozed.get(tid).copied();
            self.triage.set_snooze(tid, until);
            if self.selected_thread_id.as_deref() == Some(tid.as_str()) {
                snoozed_selected = true;
            }
            undo_items.push((tid.clone(), prev));
        }
        if from_checked {
            self.clear_checked();
        }
        if undo_items.is_empty() {
            return false;
        }
        self.save_triage();
        let banner = if undo_items.len() == 1 {
            format!("Snoozed until {label}")
        } else {
            format!("Snoozed {} thread(s) until {label}", undo_items.len())
        };
        self.set_status(banner.clone());
        self.set_undo(
            banner,
            UNDO_ACTION_SECS,
            PendingUndo::Snooze { items: undo_items },
        );
        self.recompute_views();
        if snoozed_selected {
            let next = self.visible_threads.first().map(|t| t.id.clone());
            self.select_thread(next);
        }
        true
    }

    fn apply_screener_targets(
        &mut self,
        targets: &[String],
        allow: bool,
        from_checked: bool,
    ) -> bool {
        let mut seen = HashSet::new();
        let mut undo_items: Vec<ScreenerUndoItem> = Vec::new();
        let mut selected_affected = false;
        for tid in targets {
            let Some(&idx) = self.thread_index.get(tid) else {
                continue;
            };
            let email = self.all_threads[idx].sender_email_lower.clone();
            if email.is_empty() || !seen.insert(email.clone()) {
                continue;
            }
            let prev_allowed = self.triage.allowed.contains(&email);
            let prev_blocked = self.triage.blocked.contains(&email);
            let prev_known = self.known_senders.contains(&email);
            self.triage.decide_screener(&email, allow);
            if allow {
                self.known_senders.insert(email.clone());
            }
            self.split_cache.remove(&email);
            if self.selected_thread_id.as_deref() == Some(tid.as_str()) {
                selected_affected = true;
            }
            undo_items.push(ScreenerUndoItem {
                email,
                previous_allowed: prev_allowed,
                previous_blocked: prev_blocked,
                previous_known: prev_known,
            });
        }
        if from_checked {
            self.clear_checked();
        }
        if undo_items.is_empty() {
            return false;
        }
        self.save_triage();
        let label = if undo_items.len() == 1 {
            let email = &undo_items[0].email;
            if allow {
                format!("Allowed {email} into People")
            } else {
                format!("Blocked {email}")
            }
        } else if allow {
            format!("Allowed {} sender(s) into People", undo_items.len())
        } else {
            format!("Blocked {} sender(s)", undo_items.len())
        };
        self.set_status(label.clone());
        self.set_undo(
            label,
            UNDO_ACTION_SECS,
            PendingUndo::Screener { items: undo_items },
        );
        self.recompute_views();
        if selected_affected {
            self.refresh_active_detail();
        }
        true
    }

    #[cfg(test)]
    pub fn archive_selected(&mut self) {
        self.execute_action(MailAction::Archive, ActionTarget::Selection);
    }

    pub fn is_pinned(&self, thread_id: &str) -> bool {
        self.triage.is_pinned(thread_id)
    }

    pub fn is_vip(&self, sender_email: &str) -> bool {
        self.triage.is_vip(sender_email)
    }

    /// AI-staged review drafts waiting in `~/.config/megamail/agent-drafts.json`.
    pub fn agent_draft_summaries(&self) -> Vec<super::agent_drafts::AgentDraftSummary> {
        self.agent_drafts.summaries()
    }

    pub fn agent_drafts(&self) -> &[AgentDraft] {
        &self.agent_drafts.drafts
    }

    /// Reusable quick reply snippets (`~/.config/megamail/snippets.json`).
    pub fn snippets(&self) -> &[QuickSnippet] {
        &self.snippets.snippets
    }

    /// Convert a staged [`AgentDraft`] into an editable [`ComposeDraft`] for the GUI Composer.
    pub fn open_agent_draft(&mut self, id: &str) -> Option<ComposeDraft> {
        if self.draft_submitted(id) {
            return None;
        }
        let ad = self.agent_drafts.open_for_review(id)?;
        let account_id = ad.sender_id(&self.accounts);
        let signature_id = ad.signature_for(|| {
            self.signatures
                .default_for(&account_id)
                .map(|s| s.id.clone())
        });
        let draft_id = format!("draft-{}", self.next_draft_id);
        self.next_draft_id += 1;
        Some(ComposeDraft {
            source: ad.context.source,
            message_signature: ad.context.message_signature,
            references: ad.context.references,
            reply_target: ad.context.reply_target,
            reply_warning: ad.context.reply_warning,
            id: draft_id,
            account_id,
            to: ad.to,
            cc: ad.cc,
            bcc: ad.bcc,
            subject: ad.subject,
            body: ad.body,
            html_body: String::new(),
            signature_id,
            align: ad.align,
            font: ad.font,
            font_size_px: ad.font_size_px,
            text_color_hex: ad.text_color_hex,
            pacing: ad.context.pacing,
            mass_recipients: ad.mass_recipients,
            agent_draft_id: Some(ad.id),
            archive_after_send: false,
            attachments: ad.attachments,
            in_reply_to: ad.context.in_reply_to,
            send_later: ad.context.send_later,
            remind_if_no_reply: ad.context.remind_if_no_reply,
            remind_at_ts: ad.context.remind_at_ts,
        })
    }

    /// Count active (non-Trash, non-Spam, non-Archive) threads from a sender for Bulk Sweep UI.
    pub fn count_threads_from_sender(&self, sender_email: &str) -> usize {
        let needle = normalize_email(sender_email);
        if needle.is_empty() {
            return 0;
        }
        self.sender_thread_counts.get(&needle).copied().unwrap_or(0)
    }

    /// Spark-style Bulk Sender Sweep: archive or trash all (or all-but-latest) threads
    /// from `sender_email` in one click, with full Undo support.
    pub fn sweep_sender(&mut self, sender_email: &str, keep_latest: bool, trash: bool) -> usize {
        let needle = normalize_email(sender_email);
        if needle.is_empty() {
            return 0;
        }
        let mut matching: Vec<(i64, String)> = self
            .all_threads
            .iter()
            .filter(|t| {
                self.matches_account(t)
                    && !matches!(
                        t.folder_kind,
                        FolderKind::Archive | FolderKind::Trash | FolderKind::Spam
                    )
                    && normalize_email(&t.row.sender_email) == needle
            })
            .map(|t| (t.sort_ts, t.row.id.clone()))
            .collect();
        if matching.is_empty() {
            return 0;
        }
        matching.sort_by(|a, b| b.0.cmp(&a.0));
        if keep_latest {
            if matching.len() <= 1 {
                self.status_line = "Only 1 active thread from this sender (kept latest)".into();
                return 0;
            }
            matching.remove(0);
        }
        let count = matching.len();
        self.checked_threads.clear();
        for (_, tid) in matching {
            self.checked_threads.insert(tid);
        }
        if trash {
            self.bulk_trash_checked();
            self.status_line = format!("Swept {count} threads from {needle} to Trash");
        } else {
            self.bulk_archive_checked();
            self.status_line = if keep_latest {
                format!("Kept latest & archived {count} older threads from {needle}")
            } else {
                format!("Swept {count} threads from {needle} to Archive")
            };
        }
        count
    }

    /// Cross-mailbox Attachment Gallery (`Files` view): aggregates every attachment across
    /// all loaded/demo threads sorted newest-first.
    pub fn attachment_gallery(&self) -> Vec<FileGalleryItem> {
        let mut out = Vec::new();
        for t in &self.all_threads {
            if !self.matches_account(t)
                || matches!(t.folder_kind, FolderKind::Trash | FolderKind::Spam)
            {
                continue;
            }
            if let Some(detail) = &t.detail {
                for m in &detail.messages {
                    for att in &m.attachments {
                        out.push(FileGalleryItem {
                            thread_id: t.row.id.clone(),
                            subject: t.row.subject.clone(),
                            sender_name: m.sender_name.clone(),
                            sender_email: m.sender_email.clone(),
                            date: m.date.clone(),
                            sort_ts: t.sort_ts,
                            category: FileCategory::classify(&att.name, &att.mime),
                            name: att.name.clone(),
                            mime: att.mime.clone(),
                            size_bytes: att.size_bytes,
                            account_num: t.account_num,
                            folder_path: t.folder_path.clone(),
                            uid: m.uid,
                        });
                    }
                }
            } else if let Some(w) = self.workers.get(&t.account_num) {
                for (_, path, uid) in &t.members {
                    if let Some(atts) = w.attachments.get(&(path.clone(), *uid)) {
                        for att in atts {
                            out.push(FileGalleryItem {
                                thread_id: t.row.id.clone(),
                                subject: t.row.subject.clone(),
                                sender_name: t.row.sender_name.clone(),
                                sender_email: t.row.sender_email.clone(),
                                date: t.row.timestamp.clone(),
                                sort_ts: t.sort_ts,
                                category: FileCategory::classify(&att.name, &att.mime),
                                name: att.name.clone(),
                                mime: att.mime.clone(),
                                size_bytes: att.size_bytes,
                                account_num: t.account_num,
                                folder_path: path.clone(),
                                uid: *uid,
                            });
                        }
                    }
                }
            }
        }
        out.sort_by(|a, b| b.sort_ts.cmp(&a.sort_ts));
        out
    }

    /// Jump directly from the `Files` attachment gallery to the owning thread in Inbox/All Mail.
    pub fn open_thread_from_gallery(&mut self, thread_id: &str) {
        if let Some(&idx) = self.thread_index.get(thread_id) {
            let fkind = self.all_threads[idx].folder_kind.clone();
            self.active_folder = fkind;
            self.active_split = SplitKind::All;
            self.filter_mode = FilterMode::All;
            self.search_query.clear();
            self.recompute_views();
            self.select_thread(Some(thread_id.to_owned()));
        }
    }

    fn self_emails_list(&self) -> Vec<String> {
        let mut out = Vec::with_capacity(self.accounts.len() * 2);
        for acct in &self.accounts {
            if !acct.email.trim().is_empty() {
                out.push(acct.email.clone());
            }
            for alias in &acct.aliases {
                if !alias.trim().is_empty() {
                    out.push(alias.clone());
                }
            }
        }
        out
    }

    /// Build a strictly read-only business-owner Catch-up & Paper Trail snapshot.
    /// Performs zero I/O and never alters any thread's unread flag.
    pub fn prepare_catch_up(&self) -> impl FnOnce() -> CatchUpSnapshot + Send + use<> {
        let now = unix_now();
        let self_emails = self.self_emails_list();
        let account_labels: HashMap<&str, &str> = self
            .accounts
            .iter()
            .map(|a| {
                let lbl = if a.label.trim().is_empty() {
                    a.email.as_str()
                } else {
                    a.label.as_str()
                };
                (a.id.as_str(), lbl)
            })
            .collect();

        // Precompute per-worker Message-ID copy counts in O(M) so multi-label copies
        // (e.g. Inbox + [Gmail]/All Mail) are surfaced accurately and never double-counted.
        let mut worker_mid_counts: HashMap<u32, HashMap<&str, usize>> = HashMap::new();
        for (&wid, w) in &self.workers {
            let mut counts: HashMap<&str, usize> = HashMap::new();
            for m in w.messages.values() {
                if !m.message_id.is_empty() {
                    *counts.entry(m.message_id.as_str()).or_insert(0) += 1;
                }
            }
            worker_mid_counts.insert(wid, counts);
        }

        let mut inputs = Vec::with_capacity(self.all_threads.len());
        for t in &self.all_threads {
            if !self.matches_account(t) {
                continue;
            }
            let account_label = account_labels
                .get(t.row.account_id.as_str())
                .copied()
                .unwrap_or(t.row.account_id.as_str())
                .to_owned();

            let mut copy_count = 1usize;
            let messages: Vec<CatchUpMessageInput> = if let Some(detail) = &t.detail {
                detail
                    .messages
                    .iter()
                    .map(|m| CatchUpMessageInput {
                        message_key: if m.message_id.is_empty() {
                            format!("{}:{}", t.row.id, m.uid)
                        } else {
                            m.message_id.clone()
                        },
                        sender_name: m.sender_name.clone(),
                        sender_email: m.sender_email.clone(),
                        subject: m.subject.clone(),
                        text: m.text.clone(),
                        timestamp_secs: t.sort_ts,
                        has_attachment: !m.attachments.is_empty(),
                        attachment_names: m.attachments.iter().map(|a| a.name.clone()).collect(),
                        due_ts: None,
                    })
                    .collect()
            } else if let Some(w) = self.workers.get(&t.account_num) {
                let mid_counts = worker_mid_counts.get(&t.account_num);
                let mut list = Vec::with_capacity(t.members.len());
                for (fid, path, uid) in &t.members {
                    if let Some(m) = w.messages.get(&(*fid, *uid)) {
                        if let Some(counts) = mid_counts
                            && !m.message_id.is_empty()
                            && let Some(&c) = counts.get(m.message_id.as_str())
                        {
                            copy_count = copy_count.max(c);
                        }
                        let att_names: Vec<String> = w
                            .attachments
                            .get(&(path.clone(), *uid))
                            .map(|atts| atts.iter().map(|a| a.name.clone()).collect())
                            .unwrap_or_default();
                        let text = if megamail_core::models::preview_is_encrypted(&m.preview)
                            || w.checks
                                .get(&(path.clone(), *uid))
                                .and_then(|c| c.pgp.as_ref())
                                .is_some_and(|p| p.encrypted)
                        {
                            String::new()
                        } else {
                            w.bodies
                                .get(&(path.clone(), *uid))
                                .and_then(|b| b.searchable())
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| {
                                    if m.preview.trim().is_empty() {
                                        &m.body
                                    } else {
                                        &m.preview
                                    }
                                })
                                .chars()
                                .take(4000)
                                .collect()
                        };
                        list.push(CatchUpMessageInput {
                            message_key: if m.message_id.is_empty() {
                                format!("{path}:{uid}:{}", m.timestamp)
                            } else {
                                m.message_id.clone()
                            },
                            sender_name: m.from_name.clone(),
                            sender_email: m.from_addr.clone(),
                            subject: m.subject.clone(),
                            text,
                            timestamp_secs: m.timestamp,
                            has_attachment: m.has_attachment || !att_names.is_empty(),
                            attachment_names: att_names,
                            due_ts: (m.due > 0).then_some(m.due),
                        });
                    }
                }
                list
            } else {
                Vec::new()
            };

            inputs.push(CatchUpThreadInput {
                account_id: t.row.account_id.clone(),
                thread_id: t.row.id.clone(),
                account_label,
                folder_kind: t.folder_kind.clone(),
                split: t.row.split,
                sender_name: t.row.sender_name.clone(),
                sender_email: t.row.sender_email.clone(),
                subject: t.row.subject.clone(),
                snippet: t.row.snippet.clone(),
                timestamp_label: t.row.timestamp.clone(),
                sort_ts: t.sort_ts,
                unread: t.row.unread,
                starred: t.row.starred,
                has_attachments: t.row.has_attachments,
                dmarc: t.row.dmarc,
                is_noisy_bot: t.is_noisy_bot,
                is_priority_alert: t.is_priority_alert,
                has_list_hint: t.has_list_hint,
                copy_count,
                avatar_path: t.row.avatar_path.clone(),
                messages,
            });
        }

        let active_subs = self
            .subscriptions
            .iter()
            .filter(|s| {
                !s.unsubscribed
                    && self
                        .active_account_id
                        .as_deref()
                        .is_none_or(|id| id == s.account_id.to_string())
            })
            .count();
        let triage = self.triage.clone();
        let summaries = self
            .agent_draft_summaries()
            .into_iter()
            .filter(|d| {
                self.active_account_id.as_deref().is_none_or(|id| {
                    self.agent_drafts
                        .get(&d.id)
                        .is_some_and(|a| a.sender_id(&self.accounts) == id)
                })
            })
            .collect();
        move || build_catch_up_snapshot(&inputs, &self_emails, &triage, summaries, active_subs, now)
    }

    /// Deliberately jump from Catch-up to a source thread and open it (this is the
    /// ONLY Catch-up interaction that marks an unread thread as seen).
    pub fn open_thread_from_catch_up(&mut self, thread_id: &str) {
        let Some(&idx) = self.thread_index.get(thread_id) else {
            return;
        };
        let (acc_id, fkind) = (
            self.all_threads[idx].row.account_id.clone(),
            self.all_threads[idx].folder_kind.clone(),
        );
        if self
            .active_account_id
            .as_deref()
            .is_some_and(|active| active != acc_id)
        {
            self.active_account_id = None;
        }
        let now = unix_now();
        self.active_folder = if self.triage.is_snoozed(thread_id, now) {
            FolderKind::Snoozed
        } else {
            fkind
        };
        self.active_split = SplitKind::All;
        self.filter_mode = FilterMode::All;
        self.search_query.clear();
        self.recompute_views();
        self.select_thread(Some(thread_id.to_owned()));
    }

    /// Resolve or reopen a Catch-up commitment without touching the thread's unread flag.
    pub fn set_catch_up_resolved(&mut self, thread_id: &str, resolved: bool) {
        self.triage.set_commitment_resolved(thread_id, resolved);
        self.save_triage();
        self.nav_revision = self.nav_revision.wrapping_add(1);
        self.list_version = self.list_version.wrapping_add(1);
    }

    /// Set or clear a Catch-up deadline without touching the thread's unread flag.
    pub fn set_catch_up_due(&mut self, thread_id: &str, due_ts: Option<i64>) {
        self.triage.set_commitment_due(thread_id, due_ts);
        self.save_triage();
        self.nav_revision = self.nav_revision.wrapping_add(1);
        self.list_version = self.list_version.wrapping_add(1);
    }

    /// Assign or clear a Catch-up follow-up owner without touching the thread's unread flag.
    pub fn set_catch_up_owner(&mut self, thread_id: &str, owner: Option<String>) {
        self.triage.set_commitment_owner(thread_id, owner);
        self.save_triage();
        self.list_version = self.list_version.wrapping_add(1);
    }

    /// Snooze a thread directly from Catch-up without selecting or marking it read.
    pub fn snooze_thread_quiet(&mut self, thread_id: &str, preset: SnoozePreset) {
        let until = snooze_until_ts(preset, unix_now());
        self.triage.set_snooze(thread_id, until);
        self.save_triage();
        self.recompute_views();
        self.nav_revision = self.nav_revision.wrapping_add(1);
    }

    /// Toggle Paper Trail `Reviewed` status (strictly distinct from `Paid`) without marking mail read.
    pub fn toggle_paper_trail_reviewed(&mut self, key: &str) {
        self.triage.toggle_paper_trail_reviewed(key);
        self.save_triage();
        self.nav_revision = self.nav_revision.wrapping_add(1);
        self.list_version = self.list_version.wrapping_add(1);
    }

    /// Toggle Paper Trail `Paid` status (strictly distinct from `Reviewed`) without marking mail read.
    pub fn toggle_paper_trail_paid(&mut self, key: &str) {
        self.triage.toggle_paper_trail_paid(key);
        self.save_triage();
        self.nav_revision = self.nav_revision.wrapping_add(1);
        self.list_version = self.list_version.wrapping_add(1);
    }

    /// Send an RFC 5546 iMIP Calendar RSVP (`Accept` / `Maybe` / `Decline`) for an invitation
    /// message inside the currently open thread.
    pub fn respond_to_invite(&mut self, msg_idx: usize, rsvp: Rsvp) -> Result<String, String> {
        let Some(detail) = self.active_detail.as_ref() else {
            return Err("No active conversation".into());
        };
        let Some(msg) = detail.messages.get(msg_idx) else {
            return Err("Message not found".into());
        };
        let Some(invite) = msg.invite.clone() else {
            return Err("This message has no calendar invitation".into());
        };
        let tid = detail.thread_id.clone();
        let (acc_num, acc_id) = self
            .thread_index
            .get(&tid)
            .and_then(|&i| self.all_threads.get(i))
            .map(|t| (t.account_num, t.row.account_id.clone()))
            .unwrap_or((1, String::new()));

        let (my_name, my_email) = self
            .accounts
            .iter()
            .find(|a| a.id == acc_id)
            .or_else(|| self.accounts.first())
            .map(|a| (a.label.clone(), a.email.clone()))
            .unwrap_or_else(|| ("Me".into(), "me@localhost".into()));

        let verb = match rsvp {
            Rsvp::Accepted => "Accepted",
            Rsvp::Tentative => "Tentatively accepted",
            Rsvp::Declined => "Declined",
        };

        if !self.demo
            && invite.asks_for_an_answer()
            && let Some(org) = invite.organizer.as_ref()
            && let Some(w) = self.workers.get(&acc_num)
        {
            let reply_ics =
                megamail_core::invite::reply_ics(&invite, &my_name, &my_email, rsvp.partstat());
            let subj = format!("{verb}: {}", invite.summary);
            let body = format!(
                "{my_name} ({my_email}) {verb_lower} \"{}\".",
                invite.summary,
                verb_lower = verb.to_ascii_lowercase()
            );
            let req_id = self.next_send_req_id;
            self.next_send_req_id += 1;
            let out = OutgoingMessage {
                client_message_id: None,
                from_account_id: acc_num,
                from_alias: None,
                to: org.email.clone(),
                cc: String::new(),
                bcc: String::new(),
                reply_to: String::new(),
                subject: subj,
                body,
                html: String::new(),
                attachments: Vec::new(),
                in_reply_to: msg.message_id.clone(),
                references: msg.message_id.clone(),
                draft_origin: None,
                outbox_origin: None,
                sign: false,
                encrypt: false,
                send_at: None,
                calendar: Some(CalendarPart {
                    ics: reply_ics,
                    method: "REPLY".into(),
                }),
            };
            w.send(MailRequest::Send {
                request_id: Some(req_id),
                message: Box::new(out),
                sent_path: w
                    .folder_by_core_kind(CoreFolderKind::Sent)
                    .map(|f| f.path.clone()),
            });
        }

        self.triage.set_rsvp(&invite.key(), rsvp.partstat());
        self.save_triage();
        if let Some(d) = self.active_detail.as_mut().map(Arc::make_mut)
            && let Some(m) = d.messages.get_mut(msg_idx)
        {
            m.rsvp_status = Some(rsvp);
        }
        self.detail_version = self.detail_version.wrapping_add(1);
        let status = format!("{verb} \"{}\"", invite.summary);
        self.set_status(status.clone());
        Ok(status)
    }

    pub fn discard_agent_draft(&mut self, id: &str) -> Result<(), String> {
        if self.draft_submitted(id) {
            return Err("This draft is awaiting delivery.".into());
        }
        self.remove_review_draft(id)?;
        self.set_status("Removed agent review draft");
        Ok(())
    }

    // --- Multi-Select & Mass Relabel / Bulk Triage Actions ---

    pub fn checked_count(&self) -> usize {
        self.checked_threads.len()
    }

    pub fn is_checked(&self, id: &str) -> bool {
        self.checked_threads.contains(id)
    }

    pub fn toggle_check_thread(&mut self, id: &str) {
        if !self.checked_threads.remove(id) {
            self.checked_threads.insert(id.to_owned());
            self.last_checked_thread = Some(id.to_owned());
        }
        self.bump_selection_version();
    }

    pub fn select_all_visible(&mut self) {
        if self.visible_threads.is_empty() {
            return;
        }
        let all_selected = self
            .visible_threads
            .iter()
            .all(|t| self.checked_threads.contains(&t.id));
        if all_selected {
            self.clear_checked();
        } else {
            for row in &self.visible_threads {
                self.checked_threads.insert(row.id.clone());
            }
            self.last_checked_thread = self.visible_threads.last().map(|t| t.id.clone());
            self.bump_selection_version();
        }
    }

    pub fn select_by_sender(&mut self, sender_email: &str) {
        let norm = normalize_email(sender_email);
        if norm.is_empty() {
            return;
        }
        let mut added = 0usize;
        for row in &self.visible_threads {
            if normalize_email(&row.sender_email) == norm {
                self.checked_threads.insert(row.id.clone());
                added += 1;
            }
        }
        if added > 0 {
            self.set_status(format!("Selected {added} thread(s) from {sender_email}"));
            self.bump_selection_version();
        }
    }

    pub fn select_threads_checked(&mut self, ids: &[String], label: &str) {
        let mut added = 0usize;
        for id in ids {
            if self.checked_threads.insert(id.clone()) {
                added += 1;
            }
        }
        if added > 0 {
            self.last_checked_thread = ids.last().cloned();
            self.set_status(format!("Selected {added} thread(s) in {label}"));
            self.bump_selection_version();
        }
    }

    pub fn clear_checked(&mut self) {
        if !self.checked_threads.is_empty() || self.last_checked_thread.is_some() {
            self.checked_threads.clear();
            self.last_checked_thread = None;
            self.bump_selection_version();
        }
    }

    /// List of move / relabel destination folders (core mailboxes + custom labels).
    pub fn available_move_targets(&self) -> Vec<FolderKind> {
        let mut out = vec![
            FolderKind::Inbox,
            FolderKind::Important,
            FolderKind::Archive,
            FolderKind::Spam,
            FolderKind::Trash,
        ];
        for f in &self.folders {
            if matches!(f.kind, FolderKind::Custom(_)) && !out.contains(&f.kind) {
                out.push(f.kind.clone());
            }
        }
        out
    }

    pub fn bulk_archive_checked(&mut self) {
        if !self.checked_threads.is_empty() {
            self.execute_action(MailAction::Archive, ActionTarget::Selection);
        }
    }

    pub fn bulk_trash_checked(&mut self) {
        if !self.checked_threads.is_empty() {
            self.execute_action(MailAction::Trash, ActionTarget::Selection);
        }
    }

    #[allow(dead_code)]
    pub fn create_label(&mut self, name: String) {
        let trimmed = name.trim().to_owned();
        if trimmed.is_empty() {
            return;
        }
        if !self.demo {
            let target = self
                .active_account_id
                .as_deref()
                .and_then(|id| id.parse::<u32>().ok())
                .or_else(|| self.workers.keys().copied().next());
            if let Some(acc_id) = target
                && let Some(w) = self.workers.get(&acc_id)
            {
                w.send(MailRequest::CreateFolder {
                    path: trimmed.clone(),
                });
            }
        }
        let kind = FolderKind::Custom(trimmed.clone());
        if !self.folders.iter().any(|f| f.kind == kind) {
            self.folders.push(FolderSummary {
                id: trimmed.clone(),
                kind,
                name: trimmed.clone(),
                unread: 0,
                total: 0,
            });
        }
        self.status_line = format!("Created label \"{trimmed}\"");
    }

    /// Superhuman-style natural-language snooze (`"next tuesday 9am"`, `"in 2 hours"`, etc.).
    pub fn snooze_selected_natural(&mut self, expr: &str) -> Result<String, String> {
        let (until, nice) = parse_natural_datetime(expr, unix_now())
            .ok_or_else(|| format!("Could not understand date/time {expr:?}"))?;
        let (targets, from_checked) = self.resolve_action_targets(&ActionTarget::Selection);
        self.snooze_targets_until(&targets, until, nice.clone(), from_checked);
        Ok(format!("Snoozed until {nice}"))
    }

    /// Superhuman-style natural-language "Remind me if no reply" on the selected thread.
    pub fn remind_selected_natural(&mut self, expr: &str) -> Result<String, String> {
        let Some(tid) = self.selected_thread_id.clone() else {
            return Err("No thread selected".into());
        };
        let (at_ts, nice) = parse_natural_datetime(expr, unix_now())
            .ok_or_else(|| format!("Could not understand reminder date {expr:?}"))?;
        self.triage
            .mark_waiting(&tid, None, unix_now(), Some(at_ts));
        self.save_triage();
        self.recompute_views();
        let msg = format!("Will bump to Inbox if no reply by {nice}");
        self.set_status(msg.clone());
        Ok(msg)
    }

    fn account_label_for(&self, account_id: u32) -> String {
        let key = account_id.to_string();
        self.accounts
            .iter()
            .find(|a| a.id == key)
            .map(|a| a.label.clone())
            .unwrap_or_else(|| format!("Account {account_id}"))
    }

    fn send_unsubscribe_mailto(
        &mut self,
        uri: &str,
        account_id: u32,
        storage_key: &str,
        sender: &str,
    ) -> Result<u64, String> {
        let target = megamail_core::unsubscribe::parse_mailto(uri)
            .ok_or_else(|| "Invalid mailto unsubscribe URI.".to_owned())?;
        // Strictly send from the owning account only; never fall back across accounts.
        if !self.workers.get(&account_id).is_some_and(|w| w.connected) {
            return Err(format!(
                "{} is offline; will not send unsubscribe email from another account.",
                self.account_label_for(account_id)
            ));
        }
        let out = OutgoingMessage {
            client_message_id: None,
            from_account_id: account_id,
            from_alias: None,
            to: target.to,
            cc: String::new(),
            bcc: String::new(),
            reply_to: String::new(),
            subject: target.subject,
            body: target.body,
            html: String::new(),
            attachments: Vec::new(),
            in_reply_to: String::new(),
            references: String::new(),
            draft_origin: None,
            outbox_origin: None,
            sign: false,
            encrypt: false,
            send_at: None,
            calendar: None,
        };
        let req_id = self.queue_message(out)?;
        self.pending_unsub_sends
            .insert(req_id, (storage_key.to_owned(), sender.to_owned()));
        Ok(req_id)
    }

    fn apply_subscription_outcome(
        &mut self,
        storage_key: &str,
        outcome: SubscriptionRequestOutcome,
    ) {
        let accepted = outcome.is_accepted();
        for sub in &mut self.subscriptions {
            if sub.key == storage_key {
                sub.outcome = outcome.clone();
                sub.unsubscribed = accepted;
                if accepted {
                    sub.selected = false;
                }
                self.nav_revision += 1;
            }
        }
        if !matches!(outcome, SubscriptionRequestOutcome::InFlight { .. }) {
            self.triage.set_subscription_outcome(storage_key, outcome);
        }
    }

    fn apply_unsubscribe_network_result(
        &mut self,
        storage_key: &str,
        sender: &str,
        result: Result<(), String>,
    ) -> String {
        let now = unix_now();
        let outcome = match result {
            Ok(()) => SubscriptionRequestOutcome::Accepted {
                route: "one-click".into(),
                at_ts: now,
            },
            Err(error) => SubscriptionRequestOutcome::Failed { error, at_ts: now },
        };
        self.apply_subscription_outcome(storage_key, outcome.clone());
        Self::format_unsubscribe_outcome(sender, &outcome)
    }

    fn handle_unsub_send_finished(&mut self, request_id: u64, outcome: SendOutcome) -> bool {
        let Some((storage_key, sender)) = self.pending_unsub_sends.remove(&request_id) else {
            return false;
        };
        let now = unix_now();
        let next = match outcome {
            SendOutcome::Sent => SubscriptionRequestOutcome::Accepted {
                route: "mailto".into(),
                at_ts: now,
            },
            SendOutcome::Queued => SubscriptionRequestOutcome::RequestQueued {
                route: "mailto (outbox)".into(),
                at_ts: now,
            },
            SendOutcome::Failed => SubscriptionRequestOutcome::Failed {
                error: "SMTP server rejected or could not send unsubscribe email.".into(),
                at_ts: now,
            },
        };
        self.apply_subscription_outcome(&storage_key, next.clone());
        self.set_status(Self::format_unsubscribe_outcome(&sender, &next));
        true
    }

    fn handle_unsub_send_unknown(&mut self, request_id: u64, reason: &str) -> bool {
        let Some((storage_key, sender)) = self.pending_unsub_sends.remove(&request_id) else {
            return false;
        };
        let next = SubscriptionRequestOutcome::Failed {
            error: format!("Delivery unconfirmed: {reason}"),
            at_ts: unix_now(),
        };
        self.apply_subscription_outcome(&storage_key, next.clone());
        self.set_status(Self::format_unsubscribe_outcome(&sender, &next));
        true
    }

    fn spawn_one_click_posts(&self, jobs: Vec<(String, String, String)>) {
        if jobs.is_empty() {
            return;
        }
        let tx = self.unsub_tx.clone();
        let wake = self.wakeup_tx.clone();
        let _ = std::thread::Builder::new()
            .name("megamail-unsub-post".into())
            .spawn(move || {
                for (storage_key, sender_email, url) in jobs {
                    let result = megamail_core::unsubscribe::one_click_post(&url);
                    let _ = tx.send(UnsubscribeNetworkResult {
                        storage_key,
                        sender_email,
                        result,
                    });
                    let _ = wake.unbounded_send(());
                }
            });
    }

    #[allow(clippy::too_many_arguments)]
    fn dispatch_unsubscribe_request(
        &mut self,
        storage_key: &str,
        account_id: u32,
        sender: &str,
        one_click: Option<&str>,
        mailto: Option<&str>,
        web: Option<&str>,
        web_opened: &mut usize,
        post_jobs: &mut Vec<(String, String, String)>,
    ) -> SubscriptionRequestOutcome {
        let now = unix_now();
        let Some(route) = select_unsubscribe_route(one_click, mailto, web) else {
            let outcome = SubscriptionRequestOutcome::Failed {
                error: "No supported unsubscribe route found for this list.".into(),
                at_ts: now,
            };
            self.apply_subscription_outcome(storage_key, outcome.clone());
            return outcome;
        };

        if self.demo {
            let outcome = match route {
                SelectedUnsubscribeRoute::OneClickPost(_) => SubscriptionRequestOutcome::Accepted {
                    route: "one-click (demo)".into(),
                    at_ts: now,
                },
                SelectedUnsubscribeRoute::Mailto(_) => SubscriptionRequestOutcome::RequestQueued {
                    route: "mailto (demo)".into(),
                    at_ts: now,
                },
                SelectedUnsubscribeRoute::WebPage(url) => {
                    SubscriptionRequestOutcome::WebOpened { url, at_ts: now }
                }
            };
            self.apply_subscription_outcome(storage_key, outcome.clone());
            return outcome;
        }

        let outcome = match route {
            SelectedUnsubscribeRoute::OneClickPost(url) => {
                post_jobs.push((storage_key.to_owned(), sender.to_owned(), url));
                SubscriptionRequestOutcome::InFlight {
                    route: "one-click".into(),
                }
            }
            SelectedUnsubscribeRoute::Mailto(uri) => {
                match self.send_unsubscribe_mailto(&uri, account_id, storage_key, sender) {
                    Ok(_) => SubscriptionRequestOutcome::InFlight {
                        route: "mailto".into(),
                    },
                    Err(error) => SubscriptionRequestOutcome::Failed { error, at_ts: now },
                }
            }
            SelectedUnsubscribeRoute::WebPage(url) => {
                if *web_opened >= MAX_WEB_OPEN_BATCH {
                    SubscriptionRequestOutcome::Failed {
                        error: format!(
                            "Stopped after {MAX_WEB_OPEN_BATCH} browser tabs; open the remaining pages next."
                        ),
                        at_ts: now,
                    }
                } else {
                    match open_external_url(&url) {
                        Ok(()) => {
                            *web_opened += 1;
                            SubscriptionRequestOutcome::WebOpened { url, at_ts: now }
                        }
                        Err(error) => SubscriptionRequestOutcome::Failed { error, at_ts: now },
                    }
                }
            }
        };
        self.apply_subscription_outcome(storage_key, outcome.clone());
        outcome
    }

    fn format_unsubscribe_outcome(sender: &str, outcome: &SubscriptionRequestOutcome) -> String {
        match outcome {
            SubscriptionRequestOutcome::Idle => format!("No request sent for {sender}."),
            SubscriptionRequestOutcome::InFlight { route } => {
                format!("Sending {route} unsubscribe request for {sender}…")
            }
            SubscriptionRequestOutcome::Accepted { route, .. } => {
                format!("Unsubscribe accepted for {sender} via {route}")
            }
            SubscriptionRequestOutcome::RequestQueued { route, .. } => {
                format!("Unsubscribe request queued for {sender} via {route} (awaiting delivery)")
            }
            SubscriptionRequestOutcome::WebOpened { .. } => {
                format!(
                    "Opened unsubscribe page for {sender} — finish in browser (not confirmed stopped)"
                )
            }
            SubscriptionRequestOutcome::Failed { error, .. } => {
                format!("Unsubscribe failed for {sender}: {error}")
            }
        }
    }

    fn unsubscribe_handles_for_thread(
        &self,
        tid: &str,
    ) -> Option<(
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        u32,
    )> {
        let &idx = self.thread_index.get(tid)?;
        let t = &self.all_threads[idx];
        if let Some(detail) = &t.detail {
            let msg = detail
                .messages
                .iter()
                .rev()
                .find(|m| m.unsubscribe_url.is_some() || m.unsubscribe_mailto.is_some())?;
            let one_click = msg
                .one_click_unsubscribe
                .then(|| msg.unsubscribe_url.clone())
                .flatten();
            let web = (!msg.one_click_unsubscribe)
                .then(|| msg.unsubscribe_url.clone())
                .flatten();
            return Some((
                msg.sender_email.clone(),
                None,
                one_click,
                msg.unsubscribe_mailto.clone(),
                web,
                t.account_num,
            ));
        }
        if let Some(w) = self.workers.get(&t.account_num) {
            for (fid, path, uid) in t.members.iter().rev() {
                if let Some(check) = w.checks.get(&(path.clone(), *uid))
                    && let Some(unsub) = &check.unsubscribe
                {
                    let sender = w
                        .messages
                        .get(&(*fid, *uid))
                        .map(|m| m.from_addr.clone())
                        .unwrap_or_else(|| t.row.sender_email.clone());
                    let list_id = (!unsub.list_id.trim().is_empty())
                        .then(|| unsub.list_id.trim().to_ascii_lowercase());
                    let one_click = unsub.in_headers.then(|| unsub.one_click.clone()).flatten();
                    return Some((
                        sender,
                        list_id,
                        one_click,
                        unsub.mailto.clone(),
                        unsub.web.clone(),
                        t.account_num,
                    ));
                }
            }
        }
        None
    }

    fn unsubscribe_thread(&mut self, tid: &str) -> Result<String, String> {
        let Some((sender, list_id, one_click, mailto, web, acc_num)) =
            self.unsubscribe_handles_for_thread(tid)
        else {
            return Err("No unsubscribe header found in this conversation.".into());
        };
        let list_key = subscription_list_key(list_id.as_deref(), &sender);
        let storage_key = subscription_storage_key(acc_num, &list_key);
        let mut web_opened = 0usize;
        let mut post_jobs = Vec::new();
        let outcome = self.dispatch_unsubscribe_request(
            &storage_key,
            acc_num,
            &sender,
            one_click.as_deref(),
            mailto.as_deref(),
            web.as_deref(),
            &mut web_opened,
            &mut post_jobs,
        );
        self.spawn_one_click_posts(post_jobs);
        let status = Self::format_unsubscribe_outcome(&sender, &outcome);
        self.save_triage();
        self.set_status(status.clone());
        match outcome {
            SubscriptionRequestOutcome::Failed { .. } => Err(status),
            _ => Ok(status),
        }
    }

    pub fn start_compose(
        &mut self,
        reply_to: Option<&MessageItem>,
        reply_all: bool,
        forward: bool,
    ) -> ComposeDraft {
        let draft_id = format!("draft-{}", self.next_draft_id);
        self.next_draft_id += 1;
        let account_id = self
            .selected_thread_id
            .as_deref()
            .and_then(|id| self.all_threads.iter().find(|t| t.row.id == id))
            .map(|t| t.row.account_id.clone())
            .or_else(|| self.active_account_id.clone())
            .or_else(|| self.accounts.first().map(|a| a.id.clone()))
            .unwrap_or_default();

        let default_sig = self
            .signatures
            .default_for(&account_id)
            .map(|s| s.id.clone());

        let mut draft = ComposeDraft {
            source: reply_to.and_then(|m| m.source.clone()),
            message_signature: None,
            id: draft_id,
            account_id,
            signature_id: default_sig,
            to: String::new(),
            cc: String::new(),
            bcc: String::new(),
            subject: String::new(),
            body: String::new(),
            html_body: String::new(),
            align: TextAlign::Left,
            font: ComposeFont::Sans,
            font_size_px: 15,
            text_color_hex: None,
            pacing: Default::default(),
            mass_recipients: Vec::new(),
            agent_draft_id: None,
            archive_after_send: false,
            attachments: Vec::new(),
            in_reply_to: None,
            references: String::new(),
            reply_target: None,
            reply_warning: None,
            send_later: None,
            remind_if_no_reply: false,
            remind_at_ts: None,
        };
        let Some(orig) = reply_to else {
            if let Some(tpl) = self.snippets.default_for(&draft.account_id) {
                draft.subject = tpl.subject.clone();
                draft.body = tpl.body.clone();
                draft.align = tpl.align;
                draft.font = tpl.font;
                draft.font_size_px = tpl.font_size_px;
                draft.text_color_hex = tpl.text_color_hex.clone();
            }
            return draft;
        };
        let prefix = if forward { "Fwd:" } else { "Re:" };
        draft.subject = if orig
            .subject
            .get(..prefix.len())
            .is_some_and(|s| s.eq_ignore_ascii_case(prefix))
        {
            orig.subject.clone()
        } else {
            format!("{prefix} {}", orig.subject)
        };
        if forward {
            draft.body = format!(
                "\n\n---------- Forwarded message ----------\nFrom: {} <{}>\nDate: {}\nSubject: {}\n\n{}",
                orig.sender_name, orig.sender_email, orig.date, orig.subject, orig.text
            );
            return draft;
        }
        let own = self
            .accounts
            .iter()
            .filter(|a| a.id == draft.account_id)
            .flat_map(|a| std::iter::once(&a.email).chain(&a.aliases))
            .cloned()
            .collect::<Vec<_>>();
        match super::reply::recipients(
            &orig.sender_email,
            &orig.reply_to,
            &orig.to.join(", "),
            &orig.cc.join(", "),
            &own,
            reply_all,
        ) {
            Ok(targets) => {
                draft.to = targets.to;
                draft.cc = targets.cc;
                draft.reply_warning =
                    if matches!(orig.dmarc, DmarcStatus::Fail | DmarcStatus::Suspicious)
                        || orig.is_junk
                    {
                        Some(
                            "Sender authentication or spam check failed. Verify the reply address."
                                .into(),
                        )
                    } else if targets.redirected {
                        Some(format!(
                            "Reply-To differs from {}. Verify the recipient.",
                            orig.sender_email
                        ))
                    } else {
                        None
                    };
            }
            Err(reason) => draft.reply_warning = Some(reason.into()),
        }
        if orig.body_loaded && !orig.text.trim().is_empty() {
            draft.body = super::reply::quote(&orig.date, &orig.sender_email, &orig.text);
        } else {
            draft.reply_warning = Some("Original unavailable. Verify recipient and reply without a quote only if intended.".into());
        }
        draft.reply_target = self.selected_thread_id.clone();
        draft.in_reply_to = (!orig.message_id.is_empty()).then(|| orig.message_id.clone());
        draft.references = super::reply::references(&orig.references, &orig.message_id);
        draft
    }

    fn source_still_matches(&self, draft: &ComposeDraft, thread_id: &str) -> bool {
        let Some(t) = self
            .thread_index
            .get(thread_id)
            .and_then(|&i| self.all_threads.get(i))
        else {
            return false;
        };
        let Some(origin) = &draft.source else {
            return self.demo;
        };
        if t.account_num != origin.account_id || t.folder_path != origin.folder {
            return false;
        }
        let Some(worker) = self.workers.get(&origin.account_id) else {
            return false;
        };
        t.members.iter().any(|(fid, path, uid)| {
            *uid == origin.uid
                && path == &origin.folder
                && worker.messages.get(&(*fid, *uid)).is_some_and(|m| {
                    !m.message_id.is_empty() && Some(&m.message_id) == draft.in_reply_to.as_ref()
                })
        })
    }

    /// Optimistically inserts the outgoing reply into `active_detail` immediately
    /// and queues a 10-second Undo Send timer before committing to SMTP.
    pub fn send_draft(&mut self, draft: ComposeDraft) {
        if matches!(self.pending_undo, Some((_, PendingUndo::Send { .. }))) {
            self.set_delivery_notice(
                DeliveryNoticeKind::Failed,
                "Finish the previous send first",
                Some(draft),
                None,
            );
            return;
        }
        if !draft.mass_recipients.is_empty() {
            self.commit_send_now(draft, None);
            return;
        }
        let msg_uid = self.next_local_uid;
        self.next_local_uid += 1;

        let now = unix_now();
        for addr in split_addrs(&draft.to) {
            let norm = normalize_email(&addr);
            self.split_cache.remove(&norm);
            self.known_senders.insert(norm);
        }

        let target_thread_id = draft
            .reply_target
            .clone()
            .filter(|id| self.thread_index.contains_key(id));

        let recipient_preview = draft.to.trim();
        let undo_label = match draft.send_later {
            Some(preset) => format!("Scheduled for {}…", preset.label()),
            None if !recipient_preview.is_empty() => format!("Sending to {recipient_preview}"),
            None => "Sending message".into(),
        };
        let status_msg = match draft.send_later {
            Some(preset) => format!(
                "Scheduled for {} ({UNDO_SEND_SECS}s to undo)…",
                preset.label()
            ),
            None => format!("Sending to {recipient_preview} ({UNDO_SEND_SECS}s to undo)…"),
        };
        let sender_email_resolved = self.account_email_for(&draft.account_id);
        let initial_optimistic_date = match draft.send_later {
            Some(preset) => format!("Scheduled for {}", preset.label()),
            None => format!("Sending in {UNDO_SEND_SECS}s…"),
        };

        let undo_action = if let Some(tid) = target_thread_id {
            let (reminder_tid, previous_reminder) = if draft.remind_if_no_reply {
                let prev_rem = self.triage.reminders.get(&tid).copied();
                let remind_ts = draft.remind_at_ts.unwrap_or(now + 3 * 86_400);
                self.triage.set_reminder(&tid, remind_ts);
                self.save_triage();
                (Some(tid.clone()), prev_rem)
            } else {
                (None, None)
            };

            let t = self
                .all_threads
                .iter_mut()
                .find(|t| t.row.id == tid)
                .expect("thread exists");
            let previous_snippet = t.row.snippet.clone();
            let previous_needs_reply = t.row.needs_reply;
            let previous_count = t.row.message_count;

            let out_item = optimistic_message(
                &draft,
                msg_uid,
                &sender_email_resolved,
                &initial_optimistic_date,
            );
            let new_count = if let Some(detail) = t.detail.as_mut() {
                for m in &mut detail.messages {
                    m.collapsed = true;
                }
                detail.messages.push(out_item);
                detail.messages.len()
            } else {
                t.members.len() + 1
            };
            {
                let row = Arc::make_mut(&mut t.row);
                row.message_count = new_count;
                row.snippet = snippet_of(&draft.body);
                row.needs_reply = false;
                row.timestamp = match draft.send_later {
                    Some(preset) => format!("Scheduled for {}", preset.label()),
                    None => "Just now".into(),
                };
            }
            t.sort_ts = now;

            PendingUndo::Send {
                draft,
                thread_id: tid,
                message_uid: msg_uid,
                previous_snippet,
                previous_needs_reply,
                previous_count,
                created_thread: false,
                reminder_tid,
                previous_reminder,
            }
        } else {
            let new_tid = format!("sent-{msg_uid}");
            let (reminder_tid, previous_reminder) = if draft.remind_if_no_reply {
                let prev_rem = self.triage.reminders.get(&new_tid).copied();
                let remind_ts = draft.remind_at_ts.unwrap_or(now + 3 * 86_400);
                self.triage.set_reminder(&new_tid, remind_ts);
                self.save_triage();
                (Some(new_tid.clone()), prev_rem)
            } else {
                (None, None)
            };
            let sender_email = self
                .accounts
                .iter()
                .find(|a| a.id == draft.account_id)
                .map(|a| a.email.clone())
                .unwrap_or_else(|| "me@localhost".into());
            let out_item = optimistic_message(
                &draft,
                msg_uid,
                &sender_email_resolved,
                &initial_optimistic_date,
            );
            let row = ThreadRow {
                id: new_tid.clone(),
                account_id: draft.account_id.clone(),
                folder_id: "sent".into(),
                uid: msg_uid,
                sender_name: "Me".into(),
                sender_email: sender_email.clone(),
                recipients_label: draft.to.clone(),
                subject: if draft.subject.trim().is_empty() {
                    "(no subject)".into()
                } else {
                    draft.subject.clone()
                },
                snippet: snippet_of(&draft.body),
                timestamp: match draft.send_later {
                    Some(preset) => format!("Scheduled for {}", preset.label()),
                    None => "Just now".into(),
                },
                unread: false,
                starred: false,
                has_attachments: false,
                message_count: 1,
                split: SplitKind::People,
                dmarc: DmarcStatus::Pass,
                snoozed_until: None,
                needs_reply: false,
                avatar_path: None,
                date_group: date_group_label(now, now),
                timestamp_secs: now,
                email_type_key: String::new(),
                email_type_label: String::new(),
            };
            let detail = ThreadDetail {
                thread_id: new_tid.clone(),
                subject: row.subject.clone(),
                sender_name: "Me".into(),
                sender_email: sender_email.clone(),
                sender_domain: domain_of(&sender_email),
                dmarc: DmarcStatus::Pass,
                messages: vec![out_item],
                recent_from_sender: Vec::new(),
                images_allowed: true,
                avatar_path: None,
            };
            let mut new_st = StoredThread {
                row: Arc::new(row),
                detail: Some(detail),
                members: Vec::new(),
                collapsed_overrides: HashMap::new(),
                folder_kind: FolderKind::Sent,
                sort_ts: now,
                has_list_hint: false,
                account_num: draft.account_id.parse::<u32>().unwrap_or(1),
                folder_path: "sent".into(),
                is_junk: false,
                sender_email_lower: String::new(),
                sender_lower: String::new(),
                search_haystack: String::new(),
                is_paper_trail: false,
                is_noisy_bot: false,
                is_priority_alert: false,
            };
            new_st.compute_indices();
            self.all_threads.insert(0, new_st);
            self.rebuild_thread_index();
            PendingUndo::Send {
                draft,
                thread_id: new_tid,
                message_uid: msg_uid,
                previous_snippet: String::new(),
                previous_needs_reply: false,
                previous_count: 0,
                created_thread: true,
                reminder_tid,
                previous_reminder,
            }
        };

        self.set_undo(undo_label, UNDO_SEND_SECS, undo_action);
        self.recompute_views();
        self.refresh_active_detail();
        self.set_status(status_msg);
    }

    pub fn undo_last(&mut self) {
        let Some((_, pending)) = self.pending_undo.take() else {
            return;
        };
        self.undo_banner = None;
        self.undo_deadline = None;
        self.status_version = self.status_version.wrapping_add(1);
        match pending {
            PendingUndo::Send {
                thread_id,
                message_uid,
                previous_snippet,
                previous_needs_reply,
                previous_count,
                created_thread,
                reminder_tid,
                previous_reminder,
                ..
            } => {
                if created_thread {
                    self.all_threads.retain(|t| t.row.id != thread_id);
                    self.rebuild_thread_index();
                } else if let Some(&idx) = self.thread_index.get(&thread_id) {
                    let t = &mut self.all_threads[idx];
                    if let Some(detail) = t.detail.as_mut() {
                        detail.messages.retain(|m| m.uid != message_uid);
                        if let Some(last) = detail.messages.last_mut() {
                            last.collapsed = false;
                        }
                    }
                    let row = Arc::make_mut(&mut t.row);
                    row.snippet = previous_snippet;
                    row.needs_reply = previous_needs_reply;
                    row.message_count = previous_count;
                }
                if let Some(rtid) = reminder_tid {
                    match previous_reminder {
                        Some(ts) => self.triage.set_reminder(&rtid, ts),
                        None => {
                            self.triage.clear_reminder(&rtid);
                        }
                    }
                    self.save_triage();
                }
                self.set_status("Send undone");
            }
            PendingUndo::Move { items } => {
                let count = items.len();
                for item in items {
                    if let Some(&idx) = self.thread_index.get(&item.thread_id) {
                        let t = &mut self.all_threads[idx];
                        t.folder_kind = item.previous_folder.clone();
                        t.folder_path = item.previous_folder_path.clone();
                        let row = Arc::make_mut(&mut t.row);
                        row.folder_id = item.previous_folder_id;
                        if item.marked_read_on_archive {
                            row.unread = true;
                        }
                    }
                    if !self.demo
                        && let Some(w) = self.workers.get(&item.account_num)
                    {
                        let dest_fid = w
                            .folder_by_store_kind(&item.previous_folder)
                            .map(|f| f.id)
                            .unwrap_or(0);
                        w.send(MailRequest::UndoMove {
                            path: item.dest_path,
                            dest: item.previous_folder_path.clone(),
                            dest_folder_id: dest_fid,
                            message_ids: item.message_ids,
                        });
                        if item.marked_read_on_archive {
                            for uid in item.uids {
                                w.send(MailRequest::SetSeen {
                                    path: item.previous_folder_path.clone(),
                                    uid,
                                    seen: false,
                                });
                            }
                        }
                    }
                }
                self.set_status(if count == 1 {
                    "Move undone".to_owned()
                } else {
                    format!("Undid move of {count} thread(s)")
                });
            }
            PendingUndo::Flag { flag, items } => {
                for item in items {
                    if let Some(&idx) = self.thread_index.get(&item.thread_id) {
                        let t = &mut self.all_threads[idx];
                        let row = Arc::make_mut(&mut t.row);
                        match flag {
                            ThreadFlag::Starred => row.starred = item.previous,
                            ThreadFlag::Read => row.unread = item.previous,
                        }
                    }
                    if !self.demo
                        && let Some(w) = self.workers.get(&item.account_num)
                    {
                        for uid in item.uids {
                            match flag {
                                ThreadFlag::Starred => w.send(MailRequest::SetFlagged {
                                    path: item.folder_path.clone(),
                                    uid,
                                    flagged: item.previous,
                                }),
                                ThreadFlag::Read => w.send(MailRequest::SetSeen {
                                    path: item.folder_path.clone(),
                                    uid,
                                    seen: !item.previous,
                                }),
                            }
                        }
                    }
                }
                self.set_status(match flag {
                    ThreadFlag::Starred => "Star change undone",
                    ThreadFlag::Read => "Read change undone",
                });
            }
            PendingUndo::Snooze { items } => {
                for (thread_id, previous_until) in items {
                    match previous_until {
                        Some(ts) => self.triage.set_snooze(&thread_id, ts),
                        None => {
                            self.triage.clear_snooze(&thread_id);
                        }
                    }
                }
                self.save_triage();
                self.set_status("Snooze undone");
            }
            PendingUndo::Screener { items } => {
                for item in items {
                    self.split_cache.remove(&item.email);
                    self.triage.allowed.remove(&item.email);
                    self.triage.blocked.remove(&item.email);
                    self.known_senders.remove(&item.email);
                    if item.previous_allowed {
                        self.triage.allowed.insert(item.email.clone());
                    }
                    if item.previous_blocked {
                        self.triage.blocked.insert(item.email.clone());
                    }
                    if item.previous_known {
                        self.known_senders.insert(item.email);
                    }
                }
                self.save_triage();
                self.set_status("Screener decision undone");
            }
        }
        self.recompute_views();
        self.refresh_active_detail();
    }

    pub fn dismiss_undo(&mut self) {
        if matches!(self.pending_undo, Some((_, PendingUndo::Send { .. }))) {
            return;
        }
        if self.undo_banner.is_some() || self.pending_undo.is_some() {
            self.undo_banner = None;
            self.undo_deadline = None;
            self.pending_undo = None;
            self.status_version = self.status_version.wrapping_add(1);
        }
    }

    pub fn tick_undo(&mut self) -> bool {
        self.tick_undo_at(Instant::now())
    }

    fn tick_undo_at(&mut self, now: Instant) -> bool {
        let mut changed = false;

        if let Some(notice_deadline) = self.delivery_notice_deadline
            && now >= notice_deadline
        {
            self.delivery_notice = None;
            self.delivery_notice_deadline = None;
            self.status_version = self.status_version.wrapping_add(1);
            changed = true;
        }

        let Some(deadline) = self.undo_deadline else {
            if let Some((label, seconds, action)) = self.deferred_undo.take() {
                self.set_undo(label, seconds, action);
                return true;
            }
            return changed;
        };
        if self.undo_banner.is_none() {
            self.undo_deadline = None;
            return changed;
        }
        if now >= deadline {
            // Timer expired: commit pending send if any, then clear banner.
            self.undo_banner = None;
            self.undo_deadline = None;
            self.status_version = self.status_version.wrapping_add(1);
            if let Some((_, pending)) = self.pending_undo.take()
                && let PendingUndo::Send {
                    draft,
                    thread_id,
                    message_uid,
                    ..
                } = pending
            {
                self.commit_send_now(draft, Some((thread_id, message_uid)));
                self.refresh_active_detail();
            }
            return true;
        }
        let remaining = deadline.duration_since(now);
        let secs_left = remaining
            .as_secs()
            .saturating_add(u64::from(remaining.subsec_nanos() > 0))
            .clamp(1, u64::from(u8::MAX)) as u8;
        if let Some(banner) = self.undo_banner.as_mut()
            && banner.seconds_left != secs_left
        {
            banner.seconds_left = secs_left;
            self.status_version = self.status_version.wrapping_add(1);
            if banner.is_send {
                self.refresh_active_detail();
            }
            return true;
        }
        changed
    }

    pub fn undo_banner(&self) -> Option<&UndoBanner> {
        self.undo_banner.as_ref()
    }

    pub fn subscriptions(&self) -> &[SubscriptionItem] {
        &self.subscriptions
    }

    pub fn toggle_subscription_select(&mut self, idx: usize) {
        if let Some(item) = self.subscriptions.get_mut(idx) {
            item.selected = !item.selected;
        }
    }

    pub fn select_all_subscriptions(&mut self, select: bool) {
        for item in &mut self.subscriptions {
            item.selected = select;
        }
    }

    /// Freeze an exact, account- and List-ID-scoped cleanup plan for the given subscription
    /// indices without moving any mail or touching inbox checkboxes.
    pub fn prepare_subscription_cleanup_plan(
        &self,
        indices: &[usize],
        action: CleanupAction,
    ) -> SubscriptionCleanupPlan {
        let mut scopes = Vec::new();
        let mut seen_thread_ids: HashSet<String> = HashSet::new();
        let mut total_threads = 0usize;
        let mut total_messages = 0usize;

        for &idx in indices {
            let Some(sub) = self.subscriptions.get(idx) else {
                continue;
            };
            let norm_sender = normalize_email(&sub.sender_email);
            let allowed_folder_uids: HashSet<(String, u32)> = sub
                .message_targets
                .iter()
                .filter(|m| !m.is_protected_receipt)
                .map(|m| (m.folder_path.clone(), m.uid))
                .collect();
            let mut target_threads = Vec::new();
            let mut folders: Vec<String> = Vec::new();
            let mut seen_folders: HashSet<String> = HashSet::new();
            let mut sample_subjects: Vec<String> = Vec::new();
            let mut seen_subjects: HashSet<String> = HashSet::new();
            let mut excluded_protected_receipts = 0usize;
            let mut excluded_other_accounts = 0usize;
            let mut excluded_unmatched_list = 0usize;

            for t in &self.all_threads {
                if matches!(
                    t.folder_kind,
                    FolderKind::Trash | FolderKind::Sent | FolderKind::Drafts
                ) || (action == CleanupAction::Archive && t.folder_kind == FolderKind::Archive)
                {
                    continue;
                }
                let same_sender = t.sender_email_lower == norm_sender;
                if t.account_num != sub.account_id {
                    if same_sender {
                        excluded_other_accounts += 1;
                    }
                    continue;
                }

                let is_receipt = t.is_paper_trail
                    || is_paper_trail_email(
                        &t.sender_email_lower,
                        &t.row.subject.to_ascii_lowercase(),
                        &t.row.snippet.to_ascii_lowercase(),
                    );

                // A folder move is thread-wide. One matching newsletter must never
                // pull an unrelated reply, receipt, or another list into cleanup.
                let uids = thread_uids_in_folder(&self.workers, t);
                let matches_frozen = same_sender
                    && !uids.is_empty()
                    && uids
                        .iter()
                        .all(|uid| allowed_folder_uids.contains(&(t.folder_path.clone(), *uid)));
                if is_receipt {
                    if same_sender || matches_frozen {
                        excluded_protected_receipts += 1;
                    }
                    continue;
                }

                if !matches_frozen {
                    if same_sender {
                        excluded_unmatched_list += 1;
                    }
                    continue;
                }

                if !seen_thread_ids.insert(t.row.id.clone()) {
                    continue;
                }
                if seen_folders.insert(t.folder_path.clone()) {
                    folders.push(t.folder_path.clone());
                }
                let subj = t.row.subject.trim();
                if !subj.is_empty()
                    && sample_subjects.len() < 3
                    && seen_subjects.insert(subj.to_ascii_lowercase())
                {
                    sample_subjects.push(subj.to_owned());
                }
                total_messages += uids.len();
                target_threads.push(CleanupTargetThread {
                    thread_id: t.row.id.clone(),
                    account_id: t.account_num,
                    folder_path: t.folder_path.clone(),
                    uids,
                });
            }

            let protected = excluded_protected_receipts.max(sub.protected_receipt_count);
            total_threads += target_threads.len();
            scopes.push(CleanupScopeSummary {
                account_id: sub.account_id,
                account_label: sub.account_label.clone(),
                sender_email: sub.sender_email.clone(),
                sender_name: sub.sender_name.clone(),
                list_id: sub.list_id.clone(),
                folders,
                sample_subjects,
                target_threads,
                excluded_protected_receipts: protected,
                excluded_other_accounts,
                excluded_unmatched_list,
            });
        }

        SubscriptionCleanupPlan {
            action,
            scopes,
            total_threads,
            total_messages,
        }
    }

    pub fn prepare_selected_subscription_cleanup(
        &self,
        action: CleanupAction,
    ) -> SubscriptionCleanupPlan {
        let indices: Vec<usize> = self
            .subscriptions
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.selected.then_some(i))
            .collect();
        self.prepare_subscription_cleanup_plan(&indices, action)
    }

    /// Execute ONLY the exact frozen thread targets previously reviewed by the user,
    /// re-checking account and folder identity before moving anything.
    pub fn execute_subscription_cleanup_plan(&mut self, plan: &SubscriptionCleanupPlan) -> String {
        let dest_kind = match plan.action {
            CleanupAction::Archive => FolderKind::Archive,
            CleanupAction::Trash => FolderKind::Trash,
        };
        let mut verified_ids = Vec::new();
        let mut skipped = 0usize;

        for scope in &plan.scopes {
            for target in &scope.target_threads {
                let matches_now = self
                    .thread_index
                    .get(&target.thread_id)
                    .and_then(|&idx| self.all_threads.get(idx))
                    .is_some_and(|t| {
                        t.account_num == scope.account_id
                            && t.account_num == target.account_id
                            && t.folder_path == target.folder_path
                            && t.sender_email_lower == normalize_email(&scope.sender_email)
                            && thread_uids_in_folder(&self.workers, t) == target.uids
                            && !t.is_paper_trail
                    });
                if matches_now {
                    verified_ids.push(target.thread_id.clone());
                } else {
                    skipped += 1;
                }
            }
        }

        if verified_ids.is_empty() {
            let msg = "No eligible frozen threads to move.".to_owned();
            self.set_status(msg.clone());
            return msg;
        }

        let verb = match plan.action {
            CleanupAction::Archive => "Archived",
            CleanupAction::Trash => "Moved to Trash",
        };
        let moved = self.move_targets_to_folder(&verified_ids, dest_kind, None, false);
        let msg = if !moved {
            "No threads were moved.".to_owned()
        } else if skipped > 0 {
            format!(
                "{verb} {} thread(s); skipped {skipped} changed target(s).",
                verified_ids.len()
            )
        } else {
            format!("{verb} {} thread(s).", verified_ids.len())
        };
        self.set_status(msg.clone());
        msg
    }

    pub fn unsubscribe_single_subscription(&mut self, idx: usize) -> String {
        let Some(item) = self.subscriptions.get(idx) else {
            return "Subscription not found.".into();
        };
        if item.outcome.is_accepted() {
            let msg = format!("Unsubscribe already accepted for {}.", item.sender_email);
            self.set_status(msg.clone());
            return msg;
        }
        if item.outcome.is_in_flight() {
            let msg = format!(
                "Unsubscribe request already in flight for {}.",
                item.sender_email
            );
            self.set_status(msg.clone());
            return msg;
        }
        let key = item.key.clone();
        let account_id = item.account_id;
        let sender = item.sender_email.clone();
        let one_click = item.one_click_url.clone();
        let mailto = item.mailto.clone();
        let web = item.web_url.clone();
        let mut web_opened = 0usize;
        let mut post_jobs = Vec::new();
        let outcome = self.dispatch_unsubscribe_request(
            &key,
            account_id,
            &sender,
            one_click.as_deref(),
            mailto.as_deref(),
            web.as_deref(),
            &mut web_opened,
            &mut post_jobs,
        );
        self.spawn_one_click_posts(post_jobs);
        self.save_triage();
        let msg = Self::format_unsubscribe_outcome(&sender, &outcome);
        self.set_status(msg.clone());
        msg
    }

    pub fn unsubscribe_selected_subscriptions(&mut self) -> String {
        let targets: Vec<(
            String,
            u32,
            String,
            Option<String>,
            Option<String>,
            Option<String>,
        )> = self
            .subscriptions
            .iter()
            .filter(|item| {
                item.selected && !item.outcome.is_accepted() && !item.outcome.is_in_flight()
            })
            .map(|item| {
                (
                    item.key.clone(),
                    item.account_id,
                    item.sender_email.clone(),
                    item.one_click_url.clone(),
                    item.mailto.clone(),
                    item.web_url.clone(),
                )
            })
            .collect();

        if targets.is_empty() {
            let msg = "Select one or more active subscriptions first.".to_owned();
            self.set_status(msg.clone());
            return msg;
        }

        let mut in_flight = 0usize;
        let mut accepted = 0usize;
        let mut queued = 0usize;
        let mut web_opened = 0usize;
        let mut web_reported = 0usize;
        let mut failed = 0usize;
        let mut first_err: Option<String> = None;
        let mut post_jobs = Vec::new();

        for (key, account_id, sender, one_click, mailto, web) in targets {
            match self.dispatch_unsubscribe_request(
                &key,
                account_id,
                &sender,
                one_click.as_deref(),
                mailto.as_deref(),
                web.as_deref(),
                &mut web_opened,
                &mut post_jobs,
            ) {
                SubscriptionRequestOutcome::InFlight { .. } => in_flight += 1,
                SubscriptionRequestOutcome::Accepted { .. } => accepted += 1,
                SubscriptionRequestOutcome::RequestQueued { .. } => queued += 1,
                SubscriptionRequestOutcome::WebOpened { .. } => web_reported += 1,
                SubscriptionRequestOutcome::Failed { error, .. } => {
                    failed += 1;
                    if first_err.is_none() {
                        first_err = Some(error);
                    }
                }
                SubscriptionRequestOutcome::Idle => {}
            }
        }
        self.spawn_one_click_posts(post_jobs);
        self.save_triage();

        let mut parts = Vec::new();
        if in_flight > 0 {
            parts.push(format!("{in_flight} one-click sent in background"));
        }
        if accepted > 0 {
            parts.push(format!("{accepted} accepted"));
        }
        if queued > 0 {
            parts.push(format!("{queued} email request(s) queued"));
        }
        if web_reported > 0 {
            parts.push(format!("{web_reported} web page(s) opened (not confirmed)"));
        }
        if failed > 0 {
            let detail = first_err.unwrap_or_default();
            parts.push(format!("{failed} failed ({detail})"));
        }
        let msg = if parts.is_empty() {
            "No unsubscribe requests dispatched.".to_owned()
        } else {
            parts.join(" · ")
        };
        self.set_status(msg.clone());
        msg
    }

    pub fn prefs(&self) -> &UserPrefs {
        &self.prefs
    }

    pub fn cycle_layout(&mut self) {
        self.prefs.layout = self.prefs.layout.next();
        self.commit_prefs();
    }

    pub fn set_layout(&mut self, m: LayoutMode) {
        if self.prefs.layout != m {
            self.prefs.layout = m;
            self.commit_prefs();
        }
    }

    pub fn set_composer_dock_mode(&mut self, m: ComposerDockMode) {
        if self.prefs.composer_dock_mode != m {
            self.prefs.composer_dock_mode = m;
            self.commit_prefs();
        }
    }

    pub fn set_reader_mode(&mut self, m: ReaderMode) {
        let changed = self.prefs.reader_mode != m;
        self.prefs.reader_mode = m;
        if changed {
            self.commit_prefs();
            if m != ReaderMode::Original {
                self.refresh_active_detail();
            }
        }
    }

    pub fn cycle_reader_mode(&mut self) {
        let next = self.prefs.reader_mode.next();
        self.set_reader_mode(next);
    }

    pub fn toggle_nav_collapsed(&mut self) {
        self.prefs.nav_collapsed = !self.prefs.nav_collapsed;
        self.commit_prefs();
    }

    pub fn edit_theme(&mut self, edit: ThemeEdit<'_>) -> Result<(), String> {
        let mut next = self.prefs.clone();
        edit.apply(&mut next)?;
        if !self.demo && !cfg!(test) {
            preferences::save(&next)?;
        }
        if self.prefs.density != next.density || self.prefs.ui_scale != next.ui_scale {
            self.list_version = self.list_version.wrapping_add(1);
        }
        self.prefs = next;
        self.prefs_version = self.prefs_version.wrapping_add(1);
        Ok(())
    }

    fn theme_command(&mut self, edit: ThemeEdit<'_>) {
        if let Err(error) = self.edit_theme(edit) {
            self.set_status(error);
        }
    }

    pub fn toggle_theme(&mut self) {
        self.set_dark_mode(match self.prefs.dark_mode {
            None => Some(true),
            Some(true) => Some(false),
            Some(false) => None,
        });
    }

    pub fn set_dark_mode(&mut self, dark: Option<bool>) {
        self.theme_command(ThemeEdit::Mode(dark));
    }

    pub fn set_theme_preset(&mut self, preset: ThemePreset) {
        self.theme_command(ThemeEdit::Preset(preset));
    }

    pub fn set_density(&mut self, density: Density) {
        self.theme_command(ThemeEdit::Density(density));
    }

    pub fn set_ui_scale(&mut self, scale: UiScale) {
        self.theme_command(ThemeEdit::Scale(scale));
    }

    pub fn set_custom_keybind(&mut self, cmd_id: &str, binding: Option<String>) {
        let changed = match binding {
            Some(key) if !key.trim().is_empty() => {
                self.prefs
                    .custom_keybinds
                    .insert(cmd_id.to_owned(), key.trim().to_owned())
                    .as_deref()
                    != Some(key.trim())
            }
            _ => self.prefs.custom_keybinds.remove(cmd_id).is_some(),
        };
        if changed {
            self.commit_prefs();
        }
    }

    pub fn reset_all_keybinds(&mut self) {
        if !self.prefs.custom_keybinds.is_empty() {
            self.prefs.custom_keybinds.clear();
            self.commit_prefs();
        }
    }

    pub fn toggle_reduced_motion(&mut self) {
        self.prefs.reduced_motion = !self.prefs.reduced_motion;
        self.commit_prefs();
    }

    pub fn toggle_sender_panel(&mut self) {
        self.prefs.show_sender_panel = !self.prefs.show_sender_panel;
        self.commit_prefs();
    }

    pub fn toggle_auto_load_images(&mut self) {
        self.prefs.auto_load_images = !self.prefs.auto_load_images;
        self.commit_prefs();
        self.reclassify_all_threads();
        self.refresh_active_detail();
    }

    pub fn add_account_app_password(
        &mut self,
        email: String,
        password: String,
        label: Option<String>,
    ) -> Result<String, String> {
        let email = email.trim().to_owned();
        discovery::validate_email_address(&email).map_err(|e| format!("Invalid email: {e:?}"))?;
        if password.trim().is_empty() {
            return Err("Password is required.".into());
        }

        if let Some((_, _, Some(blocked))) = app_password_guide("", &email) {
            return Err(blocked.to_owned());
        }

        let report = discovery::discover(&email)
            .map_err(|e| format!("Server discovery failed for {email}: {e:?}"))?;
        let candidate = report
            .candidates
            .iter()
            .find(|c| {
                c.incoming.tls != TlsMode::Plaintext
                    && c.outgoing.tls != TlsMode::Plaintext
                    && c.incoming.auth == AuthMethod::Password
            })
            .ok_or_else(|| {
                format!("No encrypted password IMAP/SMTP settings found for {email}.")
            })?;

        let imap_host = candidate.incoming.host.clone();
        if let Some((_, _, Some(blocked))) = app_password_guide(&imap_host, &email) {
            return Err(blocked.to_owned());
        }
        let cleaned = clean_app_password(&imap_host, &email, &password);

        let username = match &candidate.incoming.username {
            UsernameTemplate::LocalPart => email
                .split_once('@')
                .map(|(l, _)| l.to_owned())
                .unwrap_or_else(|| email.clone()),
            UsernameTemplate::Literal(s) => s.clone(),
            _ => email.clone(),
        };

        let mut cfg = AccountConfig::new(email.clone());
        cfg.name = label
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| email.clone());
        cfg.label = label.filter(|s| !s.trim().is_empty());
        cfg.imap_host = imap_host;
        cfg.imap_port = candidate.incoming.port;
        cfg.smtp_host = candidate.outgoing.host.clone();
        cfg.smtp_port = candidate.outgoing.port;
        cfg.username = username;
        cfg.password = cleaned.clone();
        cfg.security = Some(ServerSecurity {
            imap_starttls: candidate.incoming.tls == TlsMode::StartTls,
            smtp_starttls: candidate.outgoing.tls == TlsMode::StartTls,
            imap_accept_invalid_certs: false,
            smtp_accept_invalid_certs: false,
            smtp_no_auth: candidate.outgoing.auth == AuthMethod::None,
        });

        let test = worker::test_connection_blocking(cfg.clone());
        if let Err(err) = test.incoming {
            return Err(format!("IMAP login failed: {err}"));
        }
        if let Err(err) = test.smtp {
            return Err(format!("SMTP login failed: {err}"));
        }

        config::store_password(&cfg.email, &cleaned)
            .map_err(|e| format!("Could not store password in keyring: {e}"))?;
        let mut all_accounts = config::load().unwrap_or_default();
        all_accounts.retain(|a| !a.email.eq_ignore_ascii_case(&cfg.email));
        all_accounts.push(cfg.clone());
        config::save(&all_accounts)
            .map_err(|e| format!("Could not save account configuration: {e}"))?;

        if let Ok(profiles) = config::load_profiles_existing()
            && let Some((id, loaded_cfg)) = profiles
                .into_iter()
                .find(|(_, a)| a.email.eq_ignore_ascii_case(&cfg.email))
        {
            self.spawn_account_worker(id, loaded_cfg);
        }
        self.status_line = format!("Added {email}");
        Ok(format!("Connected {email}"))
    }

    pub fn sync_now(&mut self) {
        self.status_version += 1;
        if self.demo {
            self.status_line = "Demo mailbox is already up to date".into();
            return;
        }
        let active_folder = self.active_folder.clone();
        let active_acc = self.active_account_id.clone();
        let mut synced_accounts = 0usize;
        for w in self.workers.values_mut() {
            if let Some(acc) = active_acc.as_deref()
                && w.account_key != acc
            {
                continue;
            }
            w.syncing = true;
            synced_accounts += 1;
            w.send(MailRequest::RefreshUnread);
            let mut requested_paths = HashSet::new();
            if let Some(inbox) = w.folder_by_core_kind(CoreFolderKind::Inbox) {
                requested_paths.insert(inbox.path.clone());
                w.send(MailRequest::LoadMessages {
                    folder_id: inbox.id,
                    path: inbox.path.clone(),
                });
            }
            if active_folder != FolderKind::Inbox
                && let Some(active_f) = w.folder_by_store_kind(&active_folder)
                && requested_paths.insert(active_f.path.clone())
            {
                w.send(MailRequest::LoadMessages {
                    folder_id: active_f.id,
                    path: active_f.path.clone(),
                });
            }
        }
        self.status_line = if synced_accounts == 1 {
            format!("Syncing {}…", active_folder.label())
        } else {
            format!("Syncing {synced_accounts} accounts…")
        };
    }

    pub fn status_line(&self) -> &str {
        self.triage_error.as_deref().unwrap_or(&self.status_line)
    }
}

fn is_important_folder(f: &CoreFolder) -> bool {
    let p = f.path.trim();
    let n = f.name.trim();
    p.eq_ignore_ascii_case("[Gmail]/Important")
        || p.eq_ignore_ascii_case("[Google Mail]/Important")
        || p.eq_ignore_ascii_case("Important")
        || n.eq_ignore_ascii_case("Important")
}

fn is_all_mail_folder(f: &CoreFolder) -> bool {
    let p = f.path.trim();
    let n = f.name.trim();
    p.eq_ignore_ascii_case("[Gmail]/All Mail")
        || p.eq_ignore_ascii_case("[Google Mail]/All Mail")
        || p.eq_ignore_ascii_case("All Mail")
        || n.eq_ignore_ascii_case("All Mail")
}

fn map_core_folder_kind(kind: CoreFolderKind, name: &str, path: &str) -> FolderKind {
    let p = path.trim();
    let n = name.trim();
    if p.eq_ignore_ascii_case("[Gmail]/Important")
        || p.eq_ignore_ascii_case("[Google Mail]/Important")
        || p.eq_ignore_ascii_case("Important")
        || n.eq_ignore_ascii_case("Important")
    {
        return FolderKind::Important;
    }
    if p.eq_ignore_ascii_case("[Gmail]/All Mail")
        || p.eq_ignore_ascii_case("[Google Mail]/All Mail")
        || p.eq_ignore_ascii_case("All Mail")
        || n.eq_ignore_ascii_case("All Mail")
    {
        return FolderKind::AllMail;
    }
    match kind {
        CoreFolderKind::Inbox => FolderKind::Inbox,
        CoreFolderKind::Starred => FolderKind::Starred,
        CoreFolderKind::Sent => FolderKind::Sent,
        CoreFolderKind::Drafts => FolderKind::Drafts,
        CoreFolderKind::Archive => FolderKind::Archive,
        CoreFolderKind::Junk => FolderKind::Spam,
        CoreFolderKind::Trash => FolderKind::Trash,
        CoreFolderKind::Templates | CoreFolderKind::Custom => FolderKind::Custom(name.to_owned()),
    }
}

fn map_trust(trust: Option<SenderTrust>) -> DmarcStatus {
    match trust {
        Some(SenderTrust::Pass) => DmarcStatus::Pass,
        Some(SenderTrust::Fail) => DmarcStatus::Fail,
        Some(SenderTrust::Suspicious) => DmarcStatus::Suspicious,
        Some(SenderTrust::Unverified) | None => DmarcStatus::Neutral,
    }
}

fn split_addrs(raw: &str) -> Vec<String> {
    worker::parse_recipients(raw)
        .into_iter()
        .map(|(name, email)| worker::format_recipient(&name, &email))
        .collect()
}

pub(super) fn thread_key_for_message(account_id: u32, m: &CoreMessage) -> String {
    let root = m
        .references
        .split_whitespace()
        .next()
        .filter(|s| !s.is_empty())
        .or_else(|| (!m.message_id.is_empty()).then_some(m.message_id.as_str()));
    match root {
        Some(id) => format!("{account_id}:{}", id.trim().to_ascii_lowercase()),
        None => format!("{account_id}:folder:{}:uid:{}", m.folder_id, m.uid),
    }
}

fn snippet_of(body: &str) -> String {
    let line = body
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let mut out: String = line.chars().take(120).collect();
    if line.chars().count() > 120 {
        out.push('…');
    }
    out
}

fn folder_copy_priority(kind: &FolderKind) -> u8 {
    match kind {
        FolderKind::Inbox => 6,
        FolderKind::Sent => 5,
        FolderKind::Drafts => 4,
        FolderKind::Starred | FolderKind::Custom(_) => 3,
        FolderKind::Important => 2,
        FolderKind::Archive | FolderKind::AllMail => 1,
        FolderKind::Spam | FolderKind::Trash | FolderKind::Snoozed | FolderKind::PaperTrail => 0,
    }
}

fn message_dedup_key(message_id: &str, from_addr: &str, subject: &str, timestamp: i64) -> String {
    let mid = message_id.trim();
    if !mid.is_empty() {
        format!("id:{}", mid.to_ascii_lowercase())
    } else {
        format!(
            "meta:{}\0{}\0{}",
            normalize_email(from_addr),
            subject.trim().to_ascii_lowercase(),
            timestamp
        )
    }
}

fn deduplicate_detail_messages(messages: Vec<MessageItem>) -> Vec<MessageItem> {
    let mut slots: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<MessageItem> = Vec::with_capacity(messages.len());
    for msg in messages {
        let key = if !msg.message_id.trim().is_empty() {
            format!("id:{}", msg.message_id.trim().to_ascii_lowercase())
        } else {
            format!(
                "meta:{}\0{}\0{}",
                normalize_email(&msg.sender_email),
                msg.subject.trim().to_ascii_lowercase(),
                msg.date.trim()
            )
        };
        let has_body = msg.html.is_some() || !msg.text.trim().is_empty();
        if let Some(&slot) = slots.get(&key) {
            let cur_has_body = out[slot].html.is_some() || !out[slot].text.trim().is_empty();
            if has_body && !cur_has_body {
                out[slot] = msg;
            }
        } else {
            let slot = out.len();
            slots.insert(key, slot);
            out.push(msg);
        }
    }
    out
}

fn parse_folder_kind(dest: &str) -> FolderKind {
    let trimmed = dest.trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "inbox" => FolderKind::Inbox,
        "important" | "[gmail]/important" | "[google mail]/important" => FolderKind::Important,
        "paper trail" | "papertrail" => FolderKind::PaperTrail,
        "starred" => FolderKind::Starred,
        "snoozed" => FolderKind::Snoozed,
        "sent" => FolderKind::Sent,
        "drafts" => FolderKind::Drafts,
        "all mail" | "allmail" | "[gmail]/all mail" | "[google mail]/all mail" => {
            FolderKind::AllMail
        }
        "archive" => FolderKind::Archive,
        "spam" | "junk" => FolderKind::Spam,
        "trash" | "bin" => FolderKind::Trash,
        _ => FolderKind::Custom(trimmed.to_owned()),
    }
}

fn load_cached_folder_slice(
    cache: &Cache,
    account_id: u32,
    folder_path: &str,
    folder_id: u32,
    limit: usize,
) -> (Vec<CoreMessage>, HashMap<(String, u32), SenderCheck>) {
    let messages = cache.list_recent_headers(account_id, folder_path, folder_id, limit);
    let uids: Vec<u32> = messages.iter().map(|m| m.uid).collect();
    let checks = cache
        .get_sender_checks_batch(account_id, folder_path, &uids)
        .into_iter()
        .map(|(uid, check)| ((folder_path.to_owned(), uid), check))
        .collect();
    (messages, checks)
}

fn run_cache_reader_loop(
    cache: Cache,
    req_rx: Receiver<CacheRequest>,
    event_tx: Sender<CacheEvent>,
    wake_tx: futures::channel::mpsc::UnboundedSender<()>,
) {
    while let Ok(req) = req_rx.recv() {
        let ev = match req {
            CacheRequest::ReadText(body) => {
                body.text
                    .get_or_init(|| super::triage::readable_text(&body.raw));
                CacheEvent::TextReady
            }
            CacheRequest::LoadFolder {
                account_id,
                folder_id,
                folder_path,
                limit,
            } => {
                let (messages, checks) =
                    load_cached_folder_slice(&cache, account_id, &folder_path, folder_id, limit);
                CacheEvent::FolderMessages {
                    account_id,
                    folder_id,
                    messages,
                    checks,
                }
            }
            CacheRequest::LoadBodies {
                account_id,
                thread_id,
                selection_gen,
                items,
            } => {
                let mut bodies = Vec::new();
                let mut checks = Vec::new();
                let mut missing = Vec::new();

                // Group UIDs by folder path so sender checks are fetched in batched queries.
                let mut uids_by_folder: HashMap<&str, Vec<u32>> = HashMap::new();
                for (path, uid) in &items {
                    uids_by_folder.entry(path.as_str()).or_default().push(*uid);
                }
                for (folder_path, uids) in uids_by_folder {
                    for (uid, check) in
                        cache.get_sender_checks_batch(account_id, folder_path, &uids)
                    {
                        checks.push((folder_path.to_owned(), uid, check));
                    }
                }
                for (path, uid) in items {
                    if let Some(body) = cache.load_body(account_id, &path, uid) {
                        bodies.push((path, uid, body));
                    } else {
                        missing.push((path, uid));
                    }
                }
                CacheEvent::BodiesLoaded {
                    account_id,
                    thread_id,
                    selection_gen,
                    bodies,
                    checks,
                    missing,
                }
            }
        };
        if event_tx.send(ev).is_err() {
            break;
        }
        let _ = wake_tx.unbounded_send(());
    }
}

fn thread_uids_in_folder(workers: &HashMap<u32, WorkerHandle>, t: &StoredThread) -> Vec<u32> {
    let mut uids = Vec::new();
    if let Some(w) = workers.get(&t.account_num) {
        let target_fid = w
            .folders
            .iter()
            .find(|f| f.path == t.folder_path)
            .map(|f| f.id);
        if let Some(detail) = &t.detail {
            for m in &detail.messages {
                let in_folder = match target_fid {
                    Some(fid) => w.messages.contains_key(&(fid, m.uid)),
                    None => false,
                };
                if in_folder && !uids.contains(&m.uid) {
                    uids.push(m.uid);
                }
            }
        } else {
            for (fid, _, uid) in &t.members {
                if Some(*fid) == target_fid && !uids.contains(uid) {
                    uids.push(*uid);
                }
            }
        }
    } else if let Some(detail) = &t.detail {
        for m in &detail.messages {
            if !uids.contains(&m.uid) {
                uids.push(m.uid);
            }
        }
    }
    if uids.is_empty() && t.detail.is_some() && !workers.contains_key(&t.account_num) {
        uids.push(t.row.uid);
    }
    uids
}

fn optimistic_message(
    draft: &ComposeDraft,
    uid: u32,
    sender_email: &str,
    status_date: &str,
) -> MessageItem {
    MessageItem {
        source: None,
        reply_to: String::new(),
        references: draft.references.clone(),
        body_loaded: true,
        uid,
        message_id: format!("local-{uid}@megamail"),
        sender_name: "Me".into(),
        sender_email: sender_email.to_owned(),
        to: split_addrs(&draft.to),
        cc: split_addrs(&draft.cc),
        subject: draft.subject.clone(),
        date: status_date.to_owned(),
        html: (!draft.html_body.trim().is_empty()).then(|| draft.html_body.clone()),
        text: draft.body.clone(),
        clean_markdown: draft.body.clone(),
        dmarc: DmarcStatus::Pass,
        is_junk: false,
        attachments: Vec::new(),
        unsubscribe_url: None,
        unsubscribe_mailto: None,
        one_click_unsubscribe: false,
        collapsed: false,
        avatar_path: None,
        invite: None,
        rsvp_status: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::types::SnoozePreset;

    fn campaign_fixture() -> (
        MailStore,
        tokio::sync::mpsc::UnboundedReceiver<MailRequest>,
        Sender<WorkerEvent>,
    ) {
        let mut s = MailStore::new(false);
        let (tx, requests) = tokio::sync::mpsc::unbounded_channel();
        let (events, rx) = channel();
        s.workers.insert(
            1,
            WorkerHandle {
                account_id: 1,
                account_key: "1".into(),
                tx,
                rx,
                folders: vec![],
                messages: HashMap::new(),
                bodies: HashMap::new(),
                checks: HashMap::new(),
                attachments: HashMap::new(),
                syncing: false,
                connected: true,
            },
        );
        s.accounts.push(AccountSummary {
            aliases: vec![],
            id: "1".into(),
            label: "Studio".into(),
            email: "studio@example.org".into(),
            unread: 0,
            connected: true,
            syncing: false,
        });
        (s, requests, events)
    }

    #[test]
    fn campaign_restart_requires_resume_and_never_resends_ambiguous_rows() {
        use super::super::mass_mail::{RecipientSendState::*, parse_mass_recipients};
        let dir = std::env::temp_dir().join(megamail_core::rng::nonce(24).unwrap());
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("campaign.jsonl");
        let (mut s, mut requests, _) = campaign_fixture();
        let open = |s: &MailStore| CampaignJournal::open(path.clone(), s.wakeup_tx.clone());
        let (journal, run) = open(&s).unwrap();
        assert!(run.is_none() && open(&s).is_err());
        s.campaign_journal = Ok(Some(journal));
        s.agent_drafts.stage(AgentDraft {
            id: "source".into(),
            account: "1".into(),
            body: "Hello {first}".into(),
            mass_recipients: parse_mass_recipients("a@ok.org;b@ok.org;c@ok.org;d@ok.org;e@ok.org"),
            ..Default::default()
        });
        let mut draft = s.open_agent_draft("source").unwrap();
        let signature = EmailSignature {
            full_name: "Original Sender".into(),
            ..Default::default()
        };
        draft.message_signature = Some(signature.clone());
        draft.mass_recipients[4].subject_override = Some("Dear {first}".into());
        std::fs::create_dir(&path).unwrap();
        assert!(s.start_mass_campaign(draft.clone()).is_err());
        assert!(s.active_campaign.is_none() && s.agent_drafts.get("source").is_some());
        assert!(requests.try_recv().is_err());
        std::fs::remove_dir(&path).unwrap();
        s.start_mass_campaign(draft.clone()).unwrap();
        let saved = s.active_campaign.as_ref().unwrap();
        let message_id = saved.message_id(4);
        assert_eq!(
            serde_json::from_str::<MassCampaignRun>(&std::fs::read_to_string(&path).unwrap())
                .unwrap()
                .draft,
            draft
        );
        let dispatch =
            |s: &mut MailStore,
             requests: &mut tokio::sync::mpsc::UnboundedReceiver<MailRequest>| {
                assert!(s.dispatch_next_campaign_recipient().is_some());
                assert!(requests.try_recv().is_err());
                let ready = &s.campaign_journal.as_ref().unwrap().as_ref().unwrap().ready;
                let id = ready.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
                s.deliver_campaign_row(id);
                let MailRequest::Send {
                    message,
                    request_id: Some(request_id),
                    ..
                } = requests.try_recv().unwrap()
                else {
                    panic!("expected a durable campaign request")
                };
                assert_eq!(id, request_id);
                (id, message)
            };
        for outcome in [Sent, Outbox, Failed("Rejected".into())] {
            let (id, _) = dispatch(&mut s, &mut requests);
            assert!(s.campaign_result(id, outcome));
        }
        let (_, interrupted) = dispatch(&mut s, &mut requests);
        drop(s);
        // Simulate the OS terminating the process during the last outcome write.
        use std::io::Write as _;
        std::fs::File::options()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(b"{\"Row\":[3,")
            .unwrap();

        let (mut s, mut requests, _) = campaign_fixture();
        let (journal, run) = open(&s).unwrap();
        let run = run.unwrap();
        assert!(run.paused);
        assert_eq!(run.signature, Some(signature));
        assert_eq!(Some(run.message_id(3)), interrupted.client_message_id);
        assert!(matches!(
            run.statuses.as_slice(),
            [Sent, Outbox, Failed(_), Unconfirmed(_), Queued]
        ));
        s.active_campaign = Some(run);
        s.campaign_journal = Ok(Some(journal));
        assert!(s.dispatch_next_campaign_recipient().is_none());
        s.accounts[0].email = "changed@ok.org".into();
        s.resume_campaign();
        assert!(s.dispatch_next_campaign_recipient().is_none());
        s.accounts[0].email = "studio@example.org".into();
        s.resume_campaign();
        let (id, message) = dispatch(&mut s, &mut requests);
        assert_eq!(message.to, "e@ok.org");
        assert_eq!(message.subject, "Dear E");
        assert_eq!(message.client_message_id, Some(message_id));
        assert!(message.body.contains("Original Sender"));
        assert!(s.campaign_result(id, Sent));
        assert!(s.start_mass_campaign(draft).is_err());
        s.retry_failed_campaign();
        assert_eq!(dispatch(&mut s, &mut requests).1.to, "c@ok.org");
        assert!(s.dispatch_next_campaign_recipient().is_none());
        drop(s);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn campaign_worker_envelopes_and_delivery_boundaries() {
        use super::super::mass_mail::{MassPacing, RecipientSendState::*, parse_mass_recipients};
        let (mut s, mut requests, events) = campaign_fixture();
        s.agent_drafts.stage(AgentDraft {
            id: "abc".into(),
            account: "1".into(),
            cc: "other@example.org".into(),
            bcc: "private@example.org".into(),
            subject: "Hello {first}".into(),
            body: "Hi {first}".into(),
            mass_recipients: parse_mass_recipients(
                "a@example.org;b@example.org;c@example.org;d@example.org;e@example.org",
            ),
            ..Default::default()
        });
        let mut d = s.open_agent_draft("abc").unwrap();
        d.mass_recipients[0].excluded = true;
        d.mass_recipients[1].subject_override = Some("VIP {first}".into());
        d.mass_recipients[1].body_override = Some("Special for {email}".into());
        d.pacing = MassPacing::Instant;
        s.send_test_to_self(&d, 1).unwrap();
        let MailRequest::Send { message, .. } = requests.try_recv().unwrap() else {
            panic!("expected test envelope")
        };
        assert_eq!(message.to, "studio@example.org");
        assert!(message.cc.is_empty() && message.bcc.is_empty());
        assert_eq!(message.subject, "[TEST] VIP B");
        assert!(message.html.contains("Special for b@example.org"));
        assert!(s.agent_drafts.get("abc").is_some());
        s.start_mass_campaign(d.clone()).unwrap();
        assert!(s.agent_drafts.get("abc").is_none());
        s.pause_campaign();
        assert_eq!(s.dispatch_next_campaign_recipient(), None);
        s.resume_campaign();
        let mut ids = vec![];
        for expected in ["b", "c", "d", "e"] {
            assert_eq!(s.dispatch_next_campaign_recipient(), Some(Duration::ZERO));
            let MailRequest::Send {
                message,
                request_id: Some(id),
                ..
            } = requests.try_recv().unwrap()
            else {
                panic!("expected campaign envelope")
            };
            assert_eq!(message.to, format!("{expected}@example.org"));
            assert!(message.cc.is_empty() && message.bcc.is_empty());
            assert!(requests.try_recv().is_err());
            if expected == "b" {
                assert_eq!(message.subject, "VIP B");
                assert!(message.html.contains("Special for b@example.org"));
                events.send(WorkerEvent::Unsent(message)).unwrap();
            }
            ids.push(id);
        }
        assert!(s.start_mass_campaign(d).is_err());
        events
            .send(WorkerEvent::SendFinished {
                request_id: ids[0],
                outcome: SendOutcome::Failed,
            })
            .unwrap();
        events
            .send(WorkerEvent::SendFinished {
                request_id: ids[2],
                outcome: SendOutcome::Sent,
            })
            .unwrap();
        events
            .send(WorkerEvent::SendUnknown {
                request_id: ids[1],
                reason: "Disconnected".into(),
            })
            .unwrap();
        events
            .send(WorkerEvent::SendFinished {
                request_id: ids[3],
                outcome: SendOutcome::Queued,
            })
            .unwrap();
        assert!(s.poll_events());
        assert!(s.delivery_notice().is_none());
        assert_eq!(
            s.active_campaign.as_ref().unwrap().statuses,
            [
                Skipped,
                Failed("Send failed".into()),
                Unconfirmed("Disconnected".into()),
                Sent,
                Outbox
            ]
        );
        assert!(s.status_line().contains("1/4 sent (1 failed)"));
        s.retry_failed_campaign();
        assert_eq!(
            s.active_campaign.as_ref().unwrap().statuses,
            [
                Skipped,
                Queued,
                Unconfirmed("Disconnected".into()),
                Sent,
                Outbox
            ]
        );
        s.cancel_campaign();
        assert_eq!(s.dispatch_next_campaign_recipient(), None);
        assert_eq!(s.active_campaign.as_ref().unwrap().statuses[1], Skipped);
        for i in 0..100 {
            events
                .send(WorkerEvent::Status(format!("Event {i}")))
                .unwrap();
        }
        assert!(s.poll_events());
        assert!(s.more_events);
        assert_ne!(s.status_line(), "Event 99");
        assert!(s.poll_events());
        assert_eq!(s.status_line(), "Event 99");
    }

    #[test]
    fn staged_edits_survive_missing_worker_and_queue_navigation() {
        let mut store = MailStore::new(false);
        for idx in 0..41 {
            store.agent_drafts.stage(AgentDraft {
                id: idx.to_string(),
                to: "a@example.org".into(),
                ..Default::default()
            });
        }
        let mut draft = store.open_agent_draft("0").unwrap();
        draft.body = "**raw source**".into();
        store.update_agent_draft_from_compose(&draft).unwrap();
        assert_eq!(store.open_agent_draft("0").unwrap().body, "**raw source**");
        store.commit_send_now(draft.clone(), None);
        assert_eq!(store.agent_drafts().len(), 41);
        draft.mass_recipients = super::super::mass_mail::parse_mass_recipients("a@example.org");
        assert!(store.start_mass_campaign(draft).is_err());
        assert_eq!(store.agent_drafts().len(), 41);
    }

    #[test]
    fn demo_mailbox_navigation_and_splits() {
        let mut store = MailStore::new(true);
        assert!(store.is_demo());
        assert_eq!(store.accounts().len(), 2);
        assert!(store.split_count(SplitKind::All) >= 10);
        assert!(store.split_count(SplitKind::People) >= 2);
        assert!(store.split_count(SplitKind::Screener) >= 2);
        assert!(store.split_count(SplitKind::Updates) >= 2);
        assert!(store.split_count(SplitKind::Newsletters) >= 2);

        let first = store.selected_thread_id().unwrap().to_owned();
        store.move_selection(1);
        assert_ne!(store.selected_thread_id(), Some(first.as_str()));

        store.set_split(SplitKind::Newsletters);
        assert!(
            store
                .visible_threads()
                .iter()
                .all(|t| t.split == SplitKind::Newsletters)
        );
    }

    #[test]
    fn active_message_and_visual_order_follow_the_reader() {
        let mut store = MailStore::new(true);
        store.select_thread(Some("demo-1".into()));
        let mut detail = (*store.active_detail().unwrap()).clone();
        for (i, msg) in detail.messages.iter_mut().enumerate() {
            msg.collapsed = i != 0;
        }
        assert_eq!(detail.primary_index(), Some(0));
        detail.messages[0].collapsed = true;
        assert_eq!(detail.primary_index(), Some(detail.messages.len() - 1));
        let ids: Vec<_> = store
            .visible_threads()
            .iter()
            .map(|t| t.id.clone())
            .collect();
        store.prefs.auto_advance = true;
        store.select_thread(Some(ids[0].clone()));
        store.remember_visual_order([0, 2, 1].into_iter());
        assert!(store.execute_action(MailAction::Archive, ActionTarget::Selection));
        assert_eq!(store.selected_thread_id(), Some(ids[2].as_str()));
    }

    #[test]
    fn support_reply_survives_parking_without_interpreting_the_report() {
        let mut store = MailStore::new(true);
        store.select_thread(Some("demo-1".into()));
        let mut relay = store
            .active_detail()
            .unwrap()
            .messages
            .last()
            .unwrap()
            .clone();
        relay.sender_email = "alex@matari.audio".into();
        relay.to = vec![relay.sender_email.clone()];
        relay.reply_to = "client@example.org".into();
        relay.dmarc = DmarcStatus::Fail;
        relay.references = "<root@server> parent@server".into();
        relay.message_id = "parent@server".into();
        relay.text =
            "Reply to: decoy@example.org\n\n![logo](https://example.org/image)\n<b>freeze</b>"
                .into();
        let mut draft = store.start_compose(Some(&relay), true, false);
        assert_eq!(draft.to, "client@example.org");
        assert!(!draft.cc.contains("alex@matari.audio"));
        assert!(draft.reply_warning.is_some());
        assert_eq!(draft.references, "root@server parent@server");
        draft.body.insert_str(0, "Thanks for reporting this.");
        let sig = EmailSignature {
            full_name: "Test Signature".into(),
            ..Default::default()
        };
        draft.message_signature = Some(sig.clone());
        let html = compose_rich_to_html(&draft.body, &RichComposeOptions::default(), Some(&sig));
        assert!(!html.contains("<img"));
        assert!(html.contains("&lt;b&gt;freeze&lt;/b&gt;"));
        assert!(html.find("Test Signature").unwrap() < html.find("<blockquote").unwrap());
        let plain = compose_body_to_plain(&draft.body, Some(&sig));
        assert!(plain.contains("> Reply to: decoy@example.org\n> \n> ![logo]"));
        store.update_agent_draft_from_compose(&draft).unwrap();
        let id = store.agent_drafts()[0].id.clone();
        let reopened = store.open_agent_draft(&id).unwrap();
        assert_eq!(reopened.references, draft.references);
        assert_eq!(reopened.in_reply_to, draft.in_reply_to);
        assert_eq!(reopened.reply_target, draft.reply_target);
        assert_eq!(reopened.message_signature, draft.message_signature);
        assert_eq!(reopened.reply_warning, draft.reply_warning);
        assert_eq!(reopened.body, draft.body);
        assert!(
            store
                .start_mass_campaign(reopened)
                .unwrap_err()
                .contains("private")
        );
    }

    #[test]
    fn send_and_archive_waits_and_only_moves_source_even_after_selection_changes() {
        let mut store = MailStore::new(true);
        store.select_thread(Some("demo-1".into()));
        let msg = store
            .active_detail()
            .unwrap()
            .messages
            .last()
            .unwrap()
            .clone();
        let mut draft = store.start_compose(Some(&msg), false, false);
        draft.archive_after_send = true;
        draft.body = "Friday works".into();
        store.select_thread(Some("demo-2".into()));
        store.checked_threads.insert("demo-2".into());
        let folder =
            |s: &MailStore, id: &str| s.all_threads[s.thread_index[id]].folder_kind.clone();
        store.send_draft(draft.clone());
        store.dismiss_undo();
        assert!(store.undo_banner().unwrap().is_send);
        assert_eq!(folder(&store, "demo-1"), FolderKind::Inbox);
        store.undo_last();
        assert_eq!(folder(&store, "demo-1"), FolderKind::Inbox);
        store.send_draft(draft);
        store.send_pending_now();
        assert_eq!(folder(&store, "demo-1"), FolderKind::Archive);
        assert_eq!(folder(&store, "demo-2"), FolderKind::Inbox);
    }

    #[test]
    fn optimistic_reply_and_undo_send() {
        let mut store = MailStore::new(true);
        store.select_thread(Some("demo-1".into()));
        let before_count = store.active_detail().unwrap().messages.len();
        let last_msg = store
            .active_detail()
            .unwrap()
            .messages
            .last()
            .unwrap()
            .clone();

        let mut draft = store.start_compose(Some(&last_msg), false, false);
        draft.body = "Friday morning works great!".into();
        draft.remind_if_no_reply = true;
        store.send_draft(draft);

        assert_eq!(
            store.active_detail().unwrap().messages.len(),
            before_count + 1
        );
        assert_eq!(store.undo_banner().unwrap().seconds_left, UNDO_SEND_SECS);
        assert!(store.triage.reminders.contains_key("demo-1"));

        let start = store.undo_deadline.unwrap() - Duration::from_secs(u64::from(UNDO_SEND_SECS));
        // At +150ms the wall-clock timer has not crossed a whole-second boundary.
        assert!(!store.tick_undo_at(start + Duration::from_millis(150)));
        assert_eq!(store.undo_banner().unwrap().seconds_left, UNDO_SEND_SECS);
        // At +1s it decrements cleanly by 1.
        assert!(store.tick_undo_at(start + Duration::from_secs(1)));
        assert_eq!(
            store.undo_banner().unwrap().seconds_left,
            UNDO_SEND_SECS - 1
        );

        // Undo cancels the send, removes the optimistic card, and clears the reminder.
        store.undo_last();
        assert_eq!(store.active_detail().unwrap().messages.len(), before_count);
        assert!(store.undo_banner().is_none());
        assert!(store.undo_deadline.is_none());
        assert!(!store.triage.reminders.contains_key("demo-1"));

        // Send Later expires cleanly at +10s with scheduled status in demo mode.
        let mut scheduled = store.start_compose(None, false, false);
        scheduled.to = "friend@example.com".into();
        scheduled.subject = "Tomorrow note".into();
        scheduled.body = "See you soon.".into();
        scheduled.send_later = Some(crate::store::types::SendLaterPreset::TomorrowMorning);
        scheduled.remind_if_no_reply = true;
        store.send_draft(scheduled);
        assert!(
            store
                .undo_banner()
                .unwrap()
                .label
                .starts_with("Scheduled for Tomorrow morning")
        );
        // Brand-new message attaches reminder to the newly created thread, NOT demo-1.
        assert!(!store.triage.reminders.contains_key("demo-1"));
        assert!(
            store
                .triage
                .reminders
                .keys()
                .any(|k| k.starts_with("sent-"))
        );

        let start2 = store.undo_deadline.unwrap() - Duration::from_secs(10);
        assert!(store.tick_undo_at(start2 + Duration::from_secs(10)));
        assert!(store.undo_banner().is_none());
        assert!(
            store
                .status_line()
                .starts_with("Scheduled for Tomorrow morning")
        );
    }

    #[test]
    fn snooze_archive_and_screener_undo() {
        let mut store = MailStore::new(true);
        store.select_thread(Some("demo-4".into())); // Samir in Screener
        store.execute_action(MailAction::ApproveSender, ActionTarget::Selection);
        assert_eq!(
            store
                .all_threads
                .iter()
                .find(|t| t.row.id == "demo-4")
                .unwrap()
                .row
                .split,
            SplitKind::People
        );
        store.undo_last();
        assert_eq!(
            store
                .all_threads
                .iter()
                .find(|t| t.row.id == "demo-4")
                .unwrap()
                .row
                .split,
            SplitKind::Screener
        );

        store.select_thread(Some("demo-1".into()));
        store.execute_action(
            MailAction::Snooze(SnoozePreset::TomorrowMorning),
            ActionTarget::Selection,
        );
        assert!(store.visible_threads().iter().all(|t| t.id != "demo-1"));
        store.undo_last();
        assert!(store.visible_threads().iter().any(|t| t.id == "demo-1"));

        store.select_thread(Some("demo-1".into()));
        store.archive_selected();
        assert!(store.visible_threads().iter().all(|t| t.id != "demo-1"));
        store.undo_last();
        assert!(store.visible_threads().iter().any(|t| t.id == "demo-1"));
    }

    #[test]
    fn auto_load_images_allows_all_senders_and_manual_mode_respects_trust() {
        let mut store = MailStore::new(true);
        store.select_thread(Some("demo-5".into()));
        let email = {
            let detail = store.active_detail().unwrap();
            assert_eq!(detail.dmarc, DmarcStatus::Fail);
            // Default auto_load_images = true allows images for ALL senders (including DMARC fail).
            assert!(detail.images_allowed);
            detail.sender_email.clone()
        };

        // Switching to manual-only blocks untrusted senders until explicitly trusted.
        store.toggle_auto_load_images();
        assert!(!store.active_detail().unwrap().images_allowed);

        store.trust_sender(&email);
        assert!(store.active_detail().unwrap().images_allowed);
    }

    #[test]
    fn important_and_all_mail_folder_mapping_and_bulk_relabel() {
        assert_eq!(
            map_core_folder_kind(CoreFolderKind::Custom, "Important", "[Gmail]/Important"),
            FolderKind::Important
        );
        assert_eq!(
            map_core_folder_kind(CoreFolderKind::Archive, "All Mail", "[Gmail]/All Mail"),
            FolderKind::AllMail
        );

        let mut store = MailStore::new(true);
        assert!(
            store
                .folders()
                .iter()
                .any(|f| f.kind == FolderKind::Important)
        );
        assert!(
            store
                .folders()
                .iter()
                .any(|f| f.kind == FolderKind::AllMail)
        );

        // Multi-select + bulk relabel to Important + undo
        store.toggle_check_thread("demo-1");
        store.toggle_check_thread("demo-2");
        assert_eq!(store.checked_count(), 2);
        store.execute_action(
            MailAction::MoveTo("Important".into()),
            ActionTarget::Selection,
        );
        assert_eq!(store.checked_count(), 0);
        assert!(
            store
                .visible_threads()
                .iter()
                .all(|t| t.id != "demo-1" && t.id != "demo-2")
        );

        store.select_folder(FolderKind::Important);
        assert_eq!(store.visible_threads().len(), 2);

        // Undo moves both back to Inbox
        store.undo_last();
        store.select_folder(FolderKind::Inbox);
        assert!(store.visible_threads().iter().any(|t| t.id == "demo-1"));
        assert!(store.visible_threads().iter().any(|t| t.id == "demo-2"));

        // Bulk mark read & star
        store.select_all_visible();
        assert!(store.checked_count() >= 5);
        store.execute_action(MailAction::SetRead(true), ActionTarget::Selection);
        assert!(store.visible_threads().iter().all(|t| !t.unread));
    }

    #[test]
    fn filter_sort_and_date_groups() {
        let mut store = MailStore::new(true);
        assert_eq!(store.filter_mode(), FilterMode::All);
        assert_eq!(store.sort_mode(), SortMode::Newest);

        // Date groups span Today, Yesterday, This Week, and Earlier in demo mode.
        let groups: HashSet<String> = store
            .visible_threads()
            .iter()
            .map(|t| t.date_group.clone())
            .collect();
        assert!(groups.contains("Today"));
        assert!(groups.contains("Yesterday"));
        assert!(groups.contains("This Week"));
        assert!(groups.contains("Earlier"));

        // Filter: Unread
        store.set_filter_mode(FilterMode::Unread);
        assert!(!store.visible_threads().is_empty());
        assert!(store.visible_threads().iter().all(|t| t.unread));

        // Filter: Starred
        store.set_filter_mode(FilterMode::Starred);
        assert!(!store.visible_threads().is_empty());
        assert!(store.visible_threads().iter().all(|t| t.starred));

        // Filter: Attachments
        store.set_filter_mode(FilterMode::Attachments);
        assert!(!store.visible_threads().is_empty());
        assert!(store.visible_threads().iter().all(|t| t.has_attachments));

        // Sort: UnreadFirst puts all unread rows ahead of read rows.
        store.set_filter_mode(FilterMode::All);
        store.set_sort_mode(SortMode::UnreadFirst);
        let mut seen_read = false;
        for row in store.visible_threads() {
            if !row.unread {
                seen_read = true;
            } else {
                assert!(!seen_read, "unread thread appeared after a read thread");
            }
        }
    }

    #[test]
    fn natural_dates_paper_trail_sweep_files_and_rsvp() {
        let now = unix_now();
        for expr in [
            "in 20m",
            "in 2 hours",
            "in 3 days",
            "tomorrow 8am",
            "next tuesday 9am",
            "friday 14:30",
            "next week",
            "weekend",
            "2027-01-15 09:30",
        ] {
            let (ts, nice) = parse_natural_datetime(expr, now).unwrap_or_else(|| {
                panic!("failed to parse natural datetime: {expr}");
            });
            assert!(ts > now, "{expr} -> {ts} ({nice}) should be in the future");
        }

        assert!(is_paper_trail_email(
            "receipts@stripe.com",
            "Your receipt",
            ""
        ));
        assert!(is_paper_trail_email(
            "no-reply@shop.io",
            "Order #4912 has shipped",
            ""
        ));
        assert!(!is_paper_trail_email(
            "alice@studio.io",
            "Lunch tomorrow?",
            "See you at noon"
        ));

        let mut store = MailStore::new(true);

        // Attachment gallery aggregates demo attachments.
        let files = store.attachment_gallery();
        assert!(
            files.len() >= 4,
            "expected >= 4 demo attachments, got {}",
            files.len()
        );
        assert!(files.iter().any(|f| f.category == FileCategory::Pdf));
        assert!(files.iter().any(|f| f.category == FileCategory::Image));

        // Inline Calendar RSVP on demo-1 (message index 2 has demo invite).
        store.select_thread(Some("demo-1".into()));
        let status = store.respond_to_invite(2, Rsvp::Accepted).unwrap();
        assert!(status.contains("Accepted"), "{status}");
        assert_eq!(
            store.active_detail().unwrap().messages[2].rsvp_status,
            Some(Rsvp::Accepted)
        );

        // Group by sender sort mode groups by sender header.
        store.set_sort_mode(SortMode::GroupBySender);
        assert!(
            store
                .visible_threads()
                .iter()
                .any(|t| t.date_group.contains('@'))
        );

        // Bulk Sender Sweep + Undo.
        let target_sender = store.visible_threads()[0].sender_email.clone();
        let before = store.count_threads_from_sender(&target_sender);
        assert!(before >= 1);
        let swept = store.sweep_sender(&target_sender, false, false);
        assert_eq!(swept, before);
        assert_eq!(store.count_threads_from_sender(&target_sender), 0);
        store.undo_last();
        assert_eq!(store.count_threads_from_sender(&target_sender), before);
    }

    #[test]
    fn live_search_requires_every_term_on_one_message_and_refreshes_on_body_arrival() {
        let mut store = MailStore::new(false);
        let (tx, _requests) = tokio::sync::mpsc::unbounded_channel();
        let (events, rx) = channel();
        let older = CoreMessage {
            id: 1,
            uid: 1,
            timestamp: 100,
            message_id: "<first@example.org>".into(),
            references: String::new(),
            cc: "Ada <ada@example.org>".into(),
            body: String::new(),
            ..megamail_core::backend::demo_arrival()
        };
        let newer = CoreMessage {
            id: 2,
            uid: 2,
            timestamp: 200,
            message_id: "<last@example.org>".into(),
            references: older.message_id.clone(),
            cc: String::new(),
            body: "later".into(),
            ..older.clone()
        };
        store.workers.insert(
            1,
            WorkerHandle {
                account_id: 1,
                account_key: "1".into(),
                tx,
                rx,
                syncing: false,
                connected: true,
                folders: vec![CoreFolder {
                    id: 1,
                    account_id: 1,
                    name: "Inbox".into(),
                    path: "INBOX".into(),
                    kind: CoreFolderKind::Inbox,
                    unread: 1,
                }],
                messages: HashMap::from([((1, 1), older), ((1, 2), newer)]),
                bodies: HashMap::new(),
                checks: HashMap::new(),
                attachments: HashMap::from([(
                    ("INBOX".into(), 1),
                    vec![AttachmentMeta {
                        name: "plan.pdf".into(),
                        mime: "application/pdf".into(),
                        size_bytes: 12,
                    }],
                )]),
            },
        );
        store.rebuild_live_threads();
        store.set_search_query("cc:ada@example.org body:later".into());
        assert!(store.visible_threads().is_empty());
        store.set_search_query(
            "cc:ada@example.org uid:1 id:first@example.org attachment:plan.pdf body:early".into(),
        );
        assert!(store.visible_threads().is_empty());
        events
            .send(WorkerEvent::Body {
                message_id: 1,
                path: "INBOX".into(),
                body: "early".into(),
            })
            .unwrap();
        assert!(store.poll_events());
        assert_eq!(store.visible_threads().len(), 1);
        assert_eq!(store.visible_threads()[0].message_count, 2);
    }

    #[test]
    fn perf_5000_threads_search_and_recompute_benchmark() {
        let mut store = MailStore::new(true);
        let now = unix_now();
        let template = store.all_threads[0].clone();
        store.all_threads.clear();
        for i in 0..5_000usize {
            let mut st = template.clone();
            {
                let row = Arc::make_mut(&mut st.row);
                row.id = format!("bench-{i}");
                row.sender_email = format!("sender{}@domain{}.io", i % 120, i % 15);
                row.sender_name = format!("Sender {}", i % 120);
                row.subject = if i % 7 == 0 {
                    format!("Invoice #{i} — Monthly Receipt")
                } else {
                    format!("Project milestone update #{i}")
                };
                row.snippet = format!("Checking in on deliverable #{i} for Q4 launch");
                row.timestamp_secs = now - (i as i64) * 300;
                row.unread = i % 3 == 0;
            }
            st.sort_ts = st.row.timestamp_secs;
            st.detail = None;
            st.compute_indices();
            store.all_threads.push(st);
        }
        store.rebuild_thread_index();

        let t0 = Instant::now();
        store.recompute_views();
        let cold_recompute_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let t0_warm = Instant::now();
        store.recompute_views();
        let warm_recompute_ms = t0_warm.elapsed().as_secs_f64() * 1000.0;

        let t_splits = Instant::now();
        let split_total: usize = SplitKind::ALL.iter().map(|&s| store.split_count(s)).sum();
        let five_split_counts_us = t_splits.elapsed().as_secs_f64() * 1_000_000.0;

        let t_sender = Instant::now();
        let sender_cnt = store.count_threads_from_sender("sender0@domain0.io");
        let sender_count_us = t_sender.elapsed().as_secs_f64() * 1_000_000.0;

        let t1 = Instant::now();
        store.set_search_query("invoice 490".into());
        let cold_search_ms = t1.elapsed().as_secs_f64() * 1000.0;

        let t1_warm = Instant::now();
        store.set_search_query("invoice 490".into());
        let warm_search_ms = t1_warm.elapsed().as_secs_f64() * 1000.0;

        let t2 = Instant::now();
        store.set_search_query(String::new());
        store.set_sort_mode(SortMode::GroupBySender);
        let cold_group_sender_ms = t2.elapsed().as_secs_f64() * 1000.0;

        let t2_warm = Instant::now();
        store.recompute_visible_only();
        let warm_group_sender_ms = t2_warm.elapsed().as_secs_f64() * 1000.0;

        let t3 = Instant::now();
        let cutoffs = DateGroupCutoffs::from_now(now);
        let mut today_cnt = 0usize;
        for st in &store.all_threads {
            if cutoffs.label(st.row.timestamp_secs) == "Today" {
                today_cnt += 1;
            }
        }
        let date_bucket_us = t3.elapsed().as_secs_f64() * 1_000_000.0;

        eprintln!(
            "PERF(5000 threads): recompute cold={cold_recompute_ms:.2}ms warm={warm_recompute_ms:.2}ms | \
             search cold={cold_search_ms:.2}ms warm={warm_search_ms:.2}ms | \
             group_by_sender cold={cold_group_sender_ms:.2}ms warm={warm_group_sender_ms:.2}ms | \
             5x split_count={five_split_counts_us:.2}us (sum={split_total}) | \
             sender_count={sender_count_us:.2}us (n={sender_cnt}) | \
             5000x date_cutoffs={date_bucket_us:.1}us (today={today_cnt})"
        );
        assert!(!store.visible_threads().is_empty());
        assert!(today_cnt > 0);
        assert!(sender_cnt > 0);
        assert!(split_total >= 5_000);
    }

    #[test]
    fn execute_action_thread_target_does_not_mutate_selection_or_double_toggle() {
        let mut store = MailStore::new(true);
        store.select_thread(Some("demo-1".into()));

        // Pick another unread thread that is NOT selected.
        let other_id = store
            .visible_threads()
            .iter()
            .find(|t| t.id != "demo-1" && t.unread)
            .expect("demo mailbox should have another unread thread")
            .id
            .clone();

        let sel_before = store.selected_thread_id().map(str::to_owned);
        let detail_ver_before = store.detail_version();
        let sel_ver_before = store.selection_version();

        // SetRead(true) on explicit Thread(other_id) must mark it read WITHOUT mutating selection or hydrating detail.
        assert!(store.execute_action(
            MailAction::SetRead(true),
            ActionTarget::Thread(other_id.clone())
        ));
        assert_eq!(store.selected_thread_id(), sel_before.as_deref());
        assert_eq!(store.detail_version(), detail_ver_before);
        assert_eq!(store.selection_version(), sel_ver_before);
        assert!(
            !store.all_threads[store.thread_index[&other_id]].row.unread,
            "target thread should be marked read"
        );

        // ToggleRead flips read -> unread -> read cleanly with ZERO double-toggle.
        assert!(store.execute_action(
            MailAction::ToggleRead,
            ActionTarget::Thread(other_id.clone())
        ));
        assert!(store.all_threads[store.thread_index[&other_id]].row.unread);
        assert!(store.execute_action(
            MailAction::ToggleRead,
            ActionTarget::Thread(other_id.clone())
        ));
        assert!(!store.all_threads[store.thread_index[&other_id]].row.unread);
        assert_eq!(store.selected_thread_id(), sel_before.as_deref());
        assert_eq!(store.detail_version(), detail_ver_before);

        // Hover Star / Pin / Archive / MoveTo on non-selected thread never change active selection.
        let was_starred = store.all_threads[store.thread_index[&other_id]].row.starred;
        assert!(store.execute_action(
            MailAction::ToggleStar,
            ActionTarget::Thread(other_id.clone())
        ));
        assert_ne!(
            store.all_threads[store.thread_index[&other_id]].row.starred,
            was_starred
        );
        assert!(store.execute_action(
            MailAction::TogglePin,
            ActionTarget::Thread(other_id.clone())
        ));
        assert!(store.is_pinned(&other_id));
        assert!(store.execute_action(MailAction::Archive, ActionTarget::Thread(other_id.clone())));
        assert_eq!(
            store.all_threads[store.thread_index[&other_id]].folder_kind,
            FolderKind::Archive
        );
        assert_eq!(store.selected_thread_id(), sel_before.as_deref());
        assert_eq!(store.detail_version(), detail_ver_before);

        // MoveTo("Important") and MarkSpam work via execute_action.
        assert!(store.execute_action(
            MailAction::MoveTo("Important".into()),
            ActionTarget::Thread(other_id.clone())
        ));
        assert_eq!(
            store.all_threads[store.thread_index[&other_id]].folder_kind,
            FolderKind::Important
        );
        assert!(store.execute_action(MailAction::MarkSpam, ActionTarget::Thread(other_id.clone())));
        assert_eq!(
            store.all_threads[store.thread_index[&other_id]].folder_kind,
            FolderKind::Spam
        );

        // ToggleVip via execute_action never mutates selection.
        let other_email = store.all_threads[store.thread_index[&other_id]]
            .row
            .sender_email
            .clone();
        assert!(!store.is_vip(&other_email));
        assert!(store.execute_action(
            MailAction::ToggleVip,
            ActionTarget::Thread(other_id.clone())
        ));
        assert!(store.is_vip(&other_email));
        assert_eq!(store.selected_thread_id(), sel_before.as_deref());

        // Unsubscribe via execute_action on a newsletter thread without mutating selection.
        if let Some(news_id) = store
            .all_threads
            .iter()
            .find(|t| {
                t.row.id != "demo-1"
                    && t.detail.as_ref().is_some_and(|d| {
                        d.messages
                            .iter()
                            .any(|m| m.unsubscribe_url.is_some() || m.unsubscribe_mailto.is_some())
                    })
            })
            .map(|t| t.row.id.clone())
        {
            assert!(store.execute_action(MailAction::Unsubscribe, ActionTarget::Thread(news_id)));
            assert_eq!(store.selected_thread_id(), sel_before.as_deref());
            assert_eq!(store.detail_version(), detail_ver_before);
        }
    }

    #[test]
    fn o1_split_counts_and_sender_counts_match_full_scan() {
        let mut store = MailStore::new(true);

        let verify_matches = |s: &MailStore| {
            let now = unix_now();
            let due: HashSet<String> = s.triage.due_reminders(now).into_iter().collect();
            let parsed_search = s.parse_search_terms();
            for split in SplitKind::ALL {
                let expected = s
                    .all_threads
                    .iter()
                    .filter(|t| {
                        s.matches_account(t)
                            && s.matches_folder(t, &s.active_folder, now, &due)
                            && MailStore::matches_query_terms(t, &parsed_search)
                            && (split == SplitKind::All
                                || (t.row.split == split
                                    && !s.triage.blocked.contains(&t.sender_email_lower)))
                    })
                    .count();
                assert_eq!(
                    s.split_count(split),
                    expected,
                    "split_count mismatch for {split:?}"
                );
            }
        };

        verify_matches(&store);
        store.set_search_query("a".into());
        verify_matches(&store);
        store.set_search_query(String::new());
        store.select_thread(Some("demo-4".into()));
        store.execute_action(MailAction::BlockSender, ActionTarget::Selection);
        verify_matches(&store);
        store.undo_last();
        verify_matches(&store);

        let sender = store.visible_threads()[0].sender_email.clone();
        let before = store.count_threads_from_sender(&sender);
        assert!(before >= 1);
        let tid = store.visible_threads()[0].id.clone();
        store.execute_action(MailAction::Archive, ActionTarget::Thread(tid));
        assert_eq!(store.count_threads_from_sender(&sender), before - 1);
        store.undo_last();
        assert_eq!(store.count_threads_from_sender(&sender), before);
    }

    #[test]
    fn per_message_load_images_once_vs_trust_sender_and_granular_versions() {
        let mut store = MailStore::new(true);
        store.select_thread(Some("demo-1".into()));

        // Zero-clone Arc<ThreadDetail>: repeated reads return the exact same allocation.
        let arc1 = store.active_detail_arc().expect("detail present");
        let arc2 = store.active_detail_arc().expect("detail present");
        assert!(Arc::ptr_eq(&arc1, &arc2));
        assert!(arc1.messages.len() >= 2, "demo-1 should have >= 2 messages");

        let prefs_before = store.prefs_version();
        store.toggle_auto_load_images();
        assert_eq!(store.prefs_version(), prefs_before + 1);
        assert!(!store.prefs().auto_load_images);

        let detail = store.active_detail_arc().unwrap();
        let msg0 = detail.messages[0].clone();
        let msg1 = detail.messages[1].clone();
        assert!(!store.message_images_allowed("demo-1", &msg0));
        assert!(!store.message_images_allowed("demo-1", &msg1));

        // Ephemeral load_images_once allows ONLY msg0, NOT msg1, and does NOT persist to trusted_images.
        let status_before = store.status_version();
        store.load_images_once("demo-1", msg0.uid);
        assert!(store.status_version() > status_before);
        assert!(store.message_images_allowed("demo-1", &msg0));
        assert!(!store.message_images_allowed("demo-1", &msg1));
        assert!(!store.is_sender_trusted(&msg0.sender_email));
        assert!(store.triage.trusted_images.is_empty());

        // Persistent trust_sender allows images for that sender globally.
        store.trust_sender(&msg1.sender_email);
        assert!(store.is_sender_trusted(&msg1.sender_email));
        assert!(store.message_images_allowed("demo-1", &msg1));
    }

    #[test]
    fn stale_async_body_completion_is_discarded() {
        let mut store = MailStore::new(true);
        // Switch demo flag off for poll_events cache drain path and attach a test cache channel.
        store.demo = false;
        let (tx, rx) = channel::<CacheEvent>();
        store.cache_rx = Some(rx);

        store.select_thread(Some("demo-1".into()));
        let stale_gen = store.selection_gen;
        store.pending_body_requests.insert((1, "INBOX".into(), 999));

        // User moves on to demo-2 before the async body completion for demo-1 arrives.
        store.select_thread(Some("demo-2".into()));
        let detail_ver_before = store.detail_version();

        tx.send(CacheEvent::BodiesLoaded {
            account_id: 1,
            thread_id: "demo-1".into(),
            selection_gen: stale_gen,
            bodies: Vec::new(),
            checks: Vec::new(),
            missing: vec![("INBOX".into(), 999)],
        })
        .unwrap();

        store.poll_events();
        assert_eq!(store.selected_thread_id(), Some("demo-2"));
        assert_eq!(
            store.detail_version(),
            detail_ver_before,
            "stale body completion must not trigger reader refresh for the newer selection"
        );
        assert!(
            !store
                .pending_body_requests
                .contains(&(1, "INBOX".into(), 999)),
            "stale missing request should be cleared from pending_body_requests"
        );
    }

    #[test]
    fn duplicate_gmail_folder_copies_collapse_to_single_filled_message() {
        let mut store = MailStore::new(true);
        store.demo = false;
        store.all_threads.clear();
        store.thread_index.clear();
        store.workers.clear();
        store.accounts = vec![AccountSummary {
            aliases: vec![],
            id: "1".into(),
            label: "Gmail".into(),
            email: "me@gmail.com".into(),
            unread: 1,
            connected: true,
            syncing: false,
        }];

        let (req_tx, _req_rx) = tokio::sync::mpsc::unbounded_channel();
        let (_ev_tx, ev_rx) = channel();
        let inbox = CoreFolder {
            id: 1,
            account_id: 1,
            name: "INBOX".into(),
            path: "INBOX".into(),
            kind: CoreFolderKind::Inbox,
            unread: 1,
        };
        let all_mail = CoreFolder {
            id: 2,
            account_id: 1,
            name: "All Mail".into(),
            path: "[Gmail]/All Mail".into(),
            kind: CoreFolderKind::Archive,
            unread: 1,
        };
        let important = CoreFolder {
            id: 3,
            account_id: 1,
            name: "Important".into(),
            path: "[Gmail]/Important".into(),
            kind: CoreFolderKind::Custom,
            unread: 1,
        };

        let make_core_msg = |folder_id: u32, uid: u32, message_id: &str| CoreMessage {
            id: uid,
            account_id: 1,
            folder_id,
            uid,
            from_name: "Cloudflare".into(),
            from_addr: "noreply@notify.cloudflare.com".into(),
            reply_to: String::new(),
            to: "me@gmail.com".into(),
            cc: String::new(),
            subject: "Verify your email".into(),
            preview: String::new(),
            body: String::new(),
            date: "Today 10:00".into(),
            timestamp: 1_750_000_000,
            unread: true,
            starred: false,
            keywords: Vec::new(),
            has_attachment: false,
            message_id: message_id.to_owned(),
            references: String::new(),
            importance: megamail_core::models::Importance::Normal,
            due: 0,
        };

        let mut messages = HashMap::new();
        // Same Cloudflare email stored in All Mail (empty body), Important (empty body), and INBOX (filled HTML body).
        messages.insert(
            (2, 9001),
            make_core_msg(2, 9001, "<CF-1234@notify.cloudflare.com>"),
        );
        messages.insert(
            (3, 5001),
            make_core_msg(3, 5001, "<cf-1234@notify.cloudflare.com>"),
        );
        messages.insert(
            (1, 101),
            make_core_msg(1, 101, "<cf-1234@notify.cloudflare.com>"),
        );

        let mut bodies = HashMap::new();
        bodies.insert(
            ("INBOX".into(), 101),
            LoadedBody::receive(
                "<html><body><p>Click to verify your Cloudflare account.</p></body></html>".into(),
                None,
            ),
        );

        store.workers.insert(
            1,
            WorkerHandle {
                account_id: 1,
                account_key: "1".into(),
                tx: req_tx,
                rx: ev_rx,
                folders: vec![inbox, all_mail, important],
                messages,
                bodies,
                checks: HashMap::new(),
                attachments: HashMap::new(),
                syncing: false,
                connected: true,
            },
        );

        store.rebuild_live_threads();
        store.recompute_views();
        assert_eq!(store.all_threads.len(), 1);
        assert_eq!(store.all_threads[0].folder_kind, FolderKind::Inbox);
        assert_eq!(store.all_threads[0].row.message_count, 1);

        let tid = store.all_threads[0].row.id.clone();
        store.select_thread(Some(tid));
        let detail = store.active_detail().expect("detail built");
        assert_eq!(
            detail.messages.len(),
            1,
            "duplicate Gmail folder copies must collapse to exactly 1 message"
        );
        assert!(
            detail.messages[0]
                .html
                .as_deref()
                .is_some_and(|h| h.contains("verify your Cloudflare account")),
            "collapsed message must preserve the loaded body"
        );
    }

    #[test]
    fn spark_done_archive_marks_read_advances_selection_and_undo_restores_both() {
        let mut store = MailStore::new(true);
        // Find an unread thread in Inbox that is NOT the last visible thread.
        let unread_pos = store
            .visible_threads()
            .iter()
            .position(|t| t.unread)
            .expect("demo inbox should contain an unread thread");
        let target_id = store.visible_threads()[unread_pos].id.clone();
        let expected_next_id = store
            .visible_threads()
            .get(unread_pos + 1)
            .map(|t| t.id.clone());

        // Select the thread then mark it unread again so we test Done on an unread active thread.
        store.select_thread(Some(target_id.clone()));
        store.execute_action(
            MailAction::SetRead(false),
            ActionTarget::Thread(target_id.clone()),
        );
        assert!(store.all_threads[store.thread_index[&target_id]].row.unread);

        // Execute Spark Done (`MailAction::Archive` on Selection).
        assert!(store.execute_action(MailAction::Archive, ActionTarget::Selection));
        assert_eq!(
            store.all_threads[store.thread_index[&target_id]].folder_kind,
            FolderKind::Archive
        );
        assert!(
            !store.all_threads[store.thread_index[&target_id]].row.unread,
            "Spark Done Archive must mark the thread read"
        );
        if let Some(next_id) = expected_next_id {
            assert_eq!(
                store.selected_thread_id(),
                Some(next_id.as_str()),
                "Spark Done Archive must auto-advance selection to the next visible thread"
            );
        }

        // Undo must restore BOTH Inbox folder AND unread = true!
        store.undo_last();
        assert_eq!(
            store.all_threads[store.thread_index[&target_id]].folder_kind,
            FolderKind::Inbox
        );
        assert!(
            store.all_threads[store.thread_index[&target_id]].row.unread,
            "Undo after Spark Done Archive must restore previous unread state"
        );
    }

    #[test]
    fn bloated_all_mail_folder_switch_is_fast() {
        let mut store = MailStore::new(true);
        let now = unix_now();
        let cutoffs = DateGroupCutoffs::from_now(now);
        let template = store.all_threads[0].clone();
        store.all_threads.clear();
        store.all_threads.reserve(6_000);

        // 1,000 Inbox threads (newest) + 5,000 AllMail threads (older) = 6,000 total.
        for i in 0..6_000usize {
            let mut st = template.clone();
            let is_inbox = i < 1_000;
            let ts = now - (i as i64) * 180;
            {
                let row = Arc::make_mut(&mut st.row);
                row.id = format!("bloat-{i}");
                row.folder_id = if is_inbox {
                    "inbox".into()
                } else {
                    "[gmail]/all mail".into()
                };
                row.sender_email = format!("sender{}@corp{}.io", i % 200, i % 20);
                row.sender_name = format!("Sender {}", i % 200);
                row.subject = format!("Conversation #{i}");
                row.snippet = format!("Preview line for conversation #{i}");
                row.timestamp_secs = ts;
                row.date_group = cutoffs.label(ts).to_owned();
                row.unread = i % 4 == 0;
            }
            st.folder_kind = if is_inbox {
                FolderKind::Inbox
            } else {
                FolderKind::AllMail
            };
            st.folder_path = st.row.folder_id.clone();
            st.sort_ts = ts;
            st.detail = None;
            st.compute_indices();
            store.all_threads.push(st);
        }
        store.rebuild_thread_index();
        store.recompute_views();
        assert_eq!(store.visible_threads().len(), 1_000);

        // Switch Inbox -> AllMail (cold)
        let t_all_cold = Instant::now();
        store.select_folder(FolderKind::AllMail);
        let all_mail_cold_ms = t_all_cold.elapsed().as_secs_f64() * 1000.0;
        // In demo mode, AllMail includes all non-Trash/Spam threads (1,000 Inbox + 5,000 AllMail).
        assert_eq!(store.visible_threads().len(), 6_000);
        assert!(
            store
                .visible_threads()
                .windows(2)
                .all(|w| w[0].timestamp_secs >= w[1].timestamp_secs),
            "AllMail threads must stay strictly ordered newest-first"
        );

        // Switch AllMail -> Inbox
        let t_inbox = Instant::now();
        store.select_folder(FolderKind::Inbox);
        let inbox_ms = t_inbox.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(store.visible_threads().len(), 1_000);
        assert!(
            store
                .visible_threads()
                .windows(2)
                .all(|w| w[0].timestamp_secs >= w[1].timestamp_secs),
            "Inbox threads must stay strictly ordered newest-first"
        );

        // Switch Inbox -> AllMail (warm)
        let t_all_warm = Instant::now();
        store.select_folder(FolderKind::AllMail);
        let all_mail_warm_ms = t_all_warm.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(store.visible_threads().len(), 6_000);

        eprintln!(
            "PERF(bloated folder switch 6000 threads): \
             Inbox->AllMail cold={all_mail_cold_ms:.2}ms | \
             AllMail->Inbox={inbox_ms:.2}ms | \
             Inbox->AllMail warm={all_mail_warm_ms:.2}ms"
        );
        assert!(
            all_mail_cold_ms < 50.0,
            "AllMail cold switch took {all_mail_cold_ms:.2}ms (expected < 50ms)"
        );
        assert!(
            inbox_ms < 50.0,
            "Inbox switch took {inbox_ms:.2}ms (expected < 50ms)"
        );
        assert!(
            all_mail_warm_ms < 50.0,
            "AllMail warm switch took {all_mail_warm_ms:.2}ms (expected < 50ms)"
        );
    }

    #[test]
    fn incremental_worker_rebuild_preserves_clean_workers_and_tiered_cache_limits() {
        assert_eq!(
            cache_limit_for_folder(&FolderKind::Inbox),
            INBOX_CACHE_LIMIT
        );
        assert_eq!(
            cache_limit_for_folder(&FolderKind::Important),
            INBOX_CACHE_LIMIT
        );
        assert_eq!(cache_limit_for_folder(&FolderKind::Sent), INBOX_CACHE_LIMIT);
        assert_eq!(
            cache_limit_for_folder(&FolderKind::Drafts),
            INBOX_CACHE_LIMIT
        );
        assert_eq!(
            cache_limit_for_folder(&FolderKind::Starred),
            INBOX_CACHE_LIMIT
        );
        assert_eq!(
            cache_limit_for_folder(&FolderKind::AllMail),
            ARCHIVE_CACHE_LIMIT
        );
        assert_eq!(
            cache_limit_for_folder(&FolderKind::Archive),
            ARCHIVE_CACHE_LIMIT
        );
        assert_eq!(
            cache_limit_for_folder(&FolderKind::Trash),
            ARCHIVE_CACHE_LIMIT
        );
        assert_eq!(
            cache_limit_for_folder(&FolderKind::Spam),
            ARCHIVE_CACHE_LIMIT
        );

        let mut store = MailStore::new(true);
        store.demo = false;
        store.all_threads.clear();
        store.workers.clear();

        let make_worker = |acc_id: u32, uid: u32, subj: &str, ts: i64| -> WorkerHandle {
            let (req_tx, _req_rx) = tokio::sync::mpsc::unbounded_channel();
            let (_ev_tx, ev_rx) = channel();
            let inbox = CoreFolder {
                id: 1,
                account_id: acc_id,
                name: "Inbox".into(),
                path: "INBOX".into(),
                kind: CoreFolderKind::Inbox,
                unread: 1,
            };
            let msg = CoreMessage {
                id: uid,
                account_id: acc_id,
                uid,
                folder_id: 1,
                from_name: format!("Sender {acc_id}"),
                from_addr: format!("sender{acc_id}@example.com"),
                reply_to: String::new(),
                to: "me@example.com".into(),
                cc: String::new(),
                subject: subj.into(),
                preview: "hello".into(),
                body: String::new(),
                date: "Today".into(),
                timestamp: ts,
                unread: true,
                starred: false,
                keywords: Vec::new(),
                has_attachment: false,
                message_id: format!("<m-{acc_id}-{uid}@example.com>"),
                references: String::new(),
                importance: megamail_core::models::Importance::Normal,
                due: 0,
            };
            let mut messages = HashMap::new();
            messages.insert((1, uid), msg);
            WorkerHandle {
                account_id: acc_id,
                account_key: acc_id.to_string(),
                tx: req_tx,
                rx: ev_rx,
                folders: vec![inbox],
                messages,
                bodies: HashMap::new(),
                checks: HashMap::new(),
                attachments: HashMap::new(),
                syncing: false,
                connected: true,
            }
        };

        let now = unix_now();
        store
            .workers
            .insert(1, make_worker(1, 10, "Worker 1 mail", now));
        store
            .workers
            .insert(2, make_worker(2, 20, "Worker 2 mail", now - 60));
        store.rebuild_live_threads();
        assert_eq!(store.all_threads.len(), 2);

        // Apply an optimistic local mutation (star) to Worker 1's thread.
        let w1_tid = store
            .all_threads
            .iter()
            .find(|t| t.account_num == 1)
            .expect("worker 1 thread")
            .row
            .id
            .clone();
        let w1_idx = store.thread_index[&w1_tid];
        Arc::make_mut(&mut store.all_threads[w1_idx].row).starred = true;

        // Add a second message to Worker 2 ONLY, and rebuild ONLY Worker 2.
        let new_msg = CoreMessage {
            id: 21,
            account_id: 2,
            uid: 21,
            folder_id: 1,
            from_name: "Sender 2b".into(),
            from_addr: "sender2b@example.com".into(),
            reply_to: String::new(),
            to: "me@example.com".into(),
            cc: String::new(),
            subject: "Worker 2 fresh arrival".into(),
            preview: "fresh".into(),
            body: String::new(),
            date: "Today".into(),
            timestamp: now + 10,
            unread: true,
            starred: false,
            keywords: Vec::new(),
            has_attachment: false,
            message_id: "<m-2-21@example.com>".into(),
            references: String::new(),
            importance: megamail_core::models::Importance::Normal,
            due: 0,
        };
        store
            .workers
            .get_mut(&2)
            .expect("worker 2")
            .messages
            .insert((1, 21), new_msg);

        let mut dirty = HashSet::new();
        dirty.insert(2);
        store.rebuild_threads_for_workers(&dirty);

        assert_eq!(store.all_threads.len(), 3);
        assert_eq!(store.all_threads[0].row.subject, "Worker 2 fresh arrival");
        // Worker 1 was NOT dirty, so its thread and optimistic star stayed untouched!
        let w1_after = &store.all_threads[store.thread_index[&w1_tid]];
        assert!(
            w1_after.row.starred,
            "clean worker thread must be retained in-place with optimistic edits preserved"
        );
    }

    #[test]
    fn time_range_filter_and_batch_bundle_actions_work() {
        let mut store = MailStore::new(true);
        let all_count = store.visible_threads().len();
        assert!(all_count >= 6);

        store.set_time_range(TimeRange::Today);
        let today_count = store.visible_threads().len();
        assert!(today_count > 0 && today_count < all_count);

        store.set_time_range(TimeRange::AllTime);
        assert_eq!(store.visible_threads().len(), all_count);

        // Batch ActionTarget::Threads archives multiple threads at once and supports Undo
        let batch: Vec<String> = store
            .visible_threads()
            .iter()
            .take(2)
            .map(|t| t.id.clone())
            .collect();
        assert!(store.execute_action(MailAction::Archive, ActionTarget::Threads(batch.clone())));
        assert_eq!(store.visible_threads().len(), all_count - 2);
        store.undo_last();
        assert_eq!(store.visible_threads().len(), all_count);
    }

    #[test]
    fn send_pending_now_flushes_undo_and_emits_sent_delivery_notice() {
        let mut store = MailStore::new(true);
        let mut draft = store.start_compose(None, false, false);
        draft.to = "david@example.com".into();
        draft.subject = "Thanks David".into();
        draft.body = "Really appreciate the note!".into();

        store.send_draft(draft);
        let banner = store.undo_banner().expect("undo send banner active");
        assert!(banner.is_send, "send countdown banner must expose Send now");
        assert!(banner.seconds_left <= UNDO_SEND_SECS);

        // Clicking "Send now" skips the countdown immediately and surfaces Sent delivery notice
        store.send_pending_now();
        assert!(store.undo_banner().is_none());
        let notice = store.delivery_notice().expect("delivery notice present");
        assert_eq!(notice.kind, DeliveryNoticeKind::Sent);
        assert!(notice.message.contains("david@example.com"));
    }

    #[test]
    fn send_finished_worker_event_updates_in_flight_status_and_triggers_change() {
        let mut store = MailStore::new(false);
        let (tx, _rx_req) = tokio::sync::mpsc::unbounded_channel();
        let (ev_tx, ev_rx) = std::sync::mpsc::channel();
        store.workers.insert(
            1,
            WorkerHandle {
                account_id: 1,
                account_key: "1".into(),
                tx,
                rx: ev_rx,
                folders: Vec::new(),
                messages: HashMap::new(),
                bodies: HashMap::new(),
                checks: HashMap::new(),
                attachments: HashMap::new(),
                syncing: false,
                connected: true,
            },
        );
        store.accounts.push(AccountSummary {
            aliases: vec![],
            id: "1".into(),
            label: "Support".into(),
            email: "support@matari-audio.com".into(),
            unread: 0,
            connected: true,
            syncing: false,
        });

        let mut draft = store.start_compose(None, false, false);
        draft.account_id = "1".into();
        draft.to = "dmoz@bigpond.com".into();
        draft.subject = "Re: thank you Matari Audio".into();
        draft.body = "Hey David!".into();

        store.commit_send_now(draft, Some(("thread-1".into(), 900_001)));
        let req_id = store
            .in_flight_sends
            .last()
            .expect("tracked in-flight")
            .request_id;
        assert_eq!(
            store.delivery_notice().map(|n| n.kind),
            Some(DeliveryNoticeKind::Sending)
        );

        ev_tx
            .send(WorkerEvent::SendFinished {
                request_id: req_id,
                outcome: SendOutcome::Sent,
            })
            .unwrap();
        assert!(
            store.poll_events(),
            "SendFinished must return changed = true so UI repaints immediately"
        );
        let notice = store.delivery_notice().expect("sent notice");
        assert_eq!(notice.kind, DeliveryNoticeKind::Sent);
        assert!(notice.message.contains("dmoz@bigpond.com"));
        assert!(matches!(
            store.in_flight_sends.last().unwrap().state,
            InFlightSendState::Sent
        ));
    }

    #[test]
    fn subscription_cleanup_and_outcomes_stay_account_and_list_scoped() {
        use crate::store::types::SubscriptionMessageTarget;

        let mut store = MailStore::new(true);
        store.demo = false;
        store.all_threads.clear();
        store.thread_index.clear();
        store.workers.clear();
        store.accounts = vec![
            AccountSummary {
                aliases: Vec::new(),
                id: "1".into(),
                label: "Work".into(),
                email: "me@work.test".into(),
                unread: 0,
                connected: true,
                syncing: false,
            },
            AccountSummary {
                aliases: Vec::new(),
                id: "2".into(),
                label: "Personal".into(),
                email: "me@home.test".into(),
                unread: 0,
                connected: true,
                syncing: false,
            },
        ];

        let (tx1, mut rx1) = tokio::sync::mpsc::unbounded_channel();
        let (ev_tx1, ev_rx1) = channel();
        let (tx2, mut rx2) = tokio::sync::mpsc::unbounded_channel();
        let (_ev_tx2, ev_rx2) = channel();
        for (acc_id, tx, rx, connected) in [(1u32, tx1, ev_rx1, true), (2u32, tx2, ev_rx2, false)] {
            store.workers.insert(
                acc_id,
                WorkerHandle {
                    account_id: acc_id,
                    account_key: acc_id.to_string(),
                    tx,
                    rx,
                    folders: vec![
                        CoreFolder {
                            id: 1,
                            account_id: acc_id,
                            name: "INBOX".into(),
                            path: "INBOX".into(),
                            kind: CoreFolderKind::Inbox,
                            unread: 0,
                        },
                        CoreFolder {
                            id: 2,
                            account_id: acc_id,
                            name: "Archive".into(),
                            path: "Archive".into(),
                            kind: CoreFolderKind::Archive,
                            unread: 0,
                        },
                    ],
                    messages: HashMap::new(),
                    bodies: HashMap::new(),
                    checks: HashMap::new(),
                    attachments: HashMap::new(),
                    syncing: false,
                    connected,
                },
            );
        }

        let make_thread = |id: &str, acc: u32, uid: u32, subject: &str, is_paper: bool| {
            let mut st = StoredThread {
                row: Arc::new(ThreadRow {
                    id: id.into(),
                    account_id: acc.to_string(),
                    folder_id: "INBOX".into(),
                    uid,
                    sender_name: "Acme".into(),
                    sender_email: "updates@acme.com".into(),
                    recipients_label: String::new(),
                    subject: subject.into(),
                    snippet: String::new(),
                    timestamp: "Now".into(),
                    unread: true,
                    starred: false,
                    has_attachments: false,
                    message_count: 1,
                    split: SplitKind::Newsletters,
                    dmarc: DmarcStatus::Pass,
                    snoozed_until: None,
                    needs_reply: false,
                    avatar_path: None,
                    date_group: "Today".into(),
                    timestamp_secs: 1_700_000_000,
                    email_type_key: String::new(),
                    email_type_label: String::new(),
                }),
                detail: None,
                members: vec![(1, "INBOX".into(), uid)],
                collapsed_overrides: HashMap::new(),
                folder_kind: FolderKind::Inbox,
                sort_ts: 1_700_000_000,
                has_list_hint: !is_paper,
                account_num: acc,
                folder_path: "INBOX".into(),
                is_junk: false,
                sender_email_lower: "updates@acme.com".into(),
                sender_lower: "acme updates@acme.com".into(),
                search_haystack: String::new(),
                is_paper_trail: is_paper,
                is_noisy_bot: false,
                is_priority_alert: false,
            };
            st.compute_indices();
            st
        };

        store.all_threads = vec![
            make_thread("t-a1-news", 1, 10, "Acme Weekly #1", false),
            make_thread("t-a1-inv", 1, 11, "Invoice #1042 - $299.00", true),
            make_thread("t-a2-news", 2, 20, "Acme Weekly #1", false),
            make_thread("t-a2-inv", 2, 21, "Receipt for Order #88", true),
        ];
        store.rebuild_thread_index();

        store.subscriptions = vec![
            SubscriptionItem {
                key: "acct:1:list:weekly.acme.com".into(),
                account_id: 1,
                account_label: "Work".into(),
                sender_email: "updates@acme.com".into(),
                sender_name: "Acme".into(),
                domain: "acme.com".into(),
                list_id: Some("weekly.acme.com".into()),
                count: 1,
                folders: vec!["INBOX".into()],
                sample_subjects: vec!["Acme Weekly #1".into()],
                protected_receipt_count: 1,
                last_human_interaction_ts: None,
                last_message_ts: 1_700_000_000,
                one_click_url: None,
                mailto: Some("mailto:leave@acme.com?subject=unsubscribe".into()),
                web_url: None,
                message_targets: vec![SubscriptionMessageTarget {
                    folder_path: "INBOX".into(),
                    uid: 10,
                    message_id: "<a1-n1@acme.com>".into(),
                    is_protected_receipt: false,
                }],
                selected: true,
                unsubscribed: false,
                outcome: SubscriptionRequestOutcome::Idle,
            },
            SubscriptionItem {
                key: "acct:2:list:weekly.acme.com".into(),
                account_id: 2,
                account_label: "Personal".into(),
                sender_email: "updates@acme.com".into(),
                sender_name: "Acme".into(),
                domain: "acme.com".into(),
                list_id: Some("weekly.acme.com".into()),
                count: 1,
                folders: vec!["INBOX".into()],
                sample_subjects: vec!["Acme Weekly #1".into()],
                protected_receipt_count: 1,
                last_human_interaction_ts: None,
                last_message_ts: 1_700_000_000,
                one_click_url: None,
                mailto: Some("mailto:leave@acme.com?subject=unsubscribe".into()),
                web_url: None,
                message_targets: vec![SubscriptionMessageTarget {
                    folder_path: "INBOX".into(),
                    uid: 20,
                    message_id: "<a2-n1@acme.com>".into(),
                    is_protected_receipt: false,
                }],
                selected: false,
                unsubscribed: false,
                outcome: SubscriptionRequestOutcome::Idle,
            },
            SubscriptionItem {
                key: "acct:1:list:noroute.acme.com".into(),
                account_id: 1,
                account_label: "Work".into(),
                sender_email: "updates@acme.com".into(),
                sender_name: "Acme NoRoute".into(),
                domain: "acme.com".into(),
                list_id: Some("noroute.acme.com".into()),
                count: 1,
                folders: vec!["INBOX".into()],
                sample_subjects: vec![],
                protected_receipt_count: 0,
                last_human_interaction_ts: None,
                last_message_ts: 1_700_000_000,
                one_click_url: None,
                mailto: None,
                web_url: None,
                message_targets: vec![],
                selected: false,
                unsubscribed: false,
                outcome: SubscriptionRequestOutcome::Idle,
            },
        ];

        // 1. Account 2 is offline: mailto must FAIL and never fall back to connected Account 1.
        let _ = store.unsubscribe_single_subscription(1);
        assert!(matches!(
            store.subscriptions[1].outcome,
            SubscriptionRequestOutcome::Failed { .. }
        ));
        assert!(!store.subscriptions[1].unsubscribed);
        assert!(rx1.try_recv().is_err(), "must not send via another account");
        assert!(rx2.try_recv().is_err());

        // 2. Missing route fails cleanly and moves nothing.
        let _ = store.unsubscribe_single_subscription(2);
        assert!(matches!(
            store.subscriptions[2].outcome,
            SubscriptionRequestOutcome::Failed { .. }
        ));
        assert!(
            store
                .all_threads
                .iter()
                .all(|t| t.folder_kind == FolderKind::Inbox),
            "unsubscribe requests must never move mail"
        );

        // 3. Keep duplicate requests disabled before and after outbox acknowledgement.
        let _ = store.unsubscribe_single_subscription(0);
        assert!(matches!(
            store.subscriptions[0].outcome,
            SubscriptionRequestOutcome::InFlight { .. }
        ));
        assert!(!store.subscriptions[0].unsubscribed);
        let _ = store.unsubscribe_single_subscription(0);
        let req_id = match rx1.try_recv().expect("account 1 mailto dispatched") {
            MailRequest::Send {
                request_id: Some(id),
                ..
            } => id,
            other => panic!("expected MailRequest::Send, got {other:?}"),
        };
        ev_tx1
            .send(WorkerEvent::SendFinished {
                request_id: req_id,
                outcome: SendOutcome::Queued,
            })
            .unwrap();
        assert!(store.poll_events());
        assert!(matches!(
            store.subscriptions[0].outcome,
            SubscriptionRequestOutcome::RequestQueued { .. }
        ));
        assert!(!store.subscriptions[0].unsubscribed);

        let _ = store.unsubscribe_single_subscription(0);
        assert!(
            rx1.try_recv().is_err(),
            "duplicate mailto in flight or queued"
        );

        // Simulated one-click failure on Account 2 leaves Account 1 intact and moves nothing.
        let _ = store.apply_unsubscribe_network_result(
            "acct:2:list:weekly.acme.com",
            "updates@acme.com",
            Err("the list's server answered 500".into()),
        );
        assert!(matches!(
            store.subscriptions[1].outcome,
            SubscriptionRequestOutcome::Failed { .. }
        ));
        assert!(!store.subscriptions[1].unsubscribed);

        // 4. Separate frozen cleanup review for Account 1 weekly newsletter freezes ONLY t-a1-news.
        let plan = store.prepare_subscription_cleanup_plan(&[0], CleanupAction::Archive);
        assert_eq!(plan.total_threads, 1);
        assert_eq!(plan.scopes.len(), 1);
        assert_eq!(plan.scopes[0].target_threads.len(), 1);
        assert_eq!(plan.scopes[0].target_threads[0].thread_id, "t-a1-news");
        assert_eq!(plan.scopes[0].excluded_protected_receipts, 1);
        assert_eq!(plan.scopes[0].excluded_other_accounts, 2);
        // Preparing a plan must move nothing.
        assert!(
            store
                .all_threads
                .iter()
                .all(|t| t.folder_kind == FolderKind::Inbox)
        );

        // New arrivals invalidate a reviewed thread, even when its ID and sender match.
        store.all_threads[0].members.push((1, "INBOX".into(), 12));
        store.execute_subscription_cleanup_plan(&plan);
        assert_eq!(store.all_threads[0].folder_kind, FolderKind::Inbox);
        assert_eq!(
            store
                .prepare_subscription_cleanup_plan(&[0], CleanupAction::Archive)
                .total_threads,
            0
        );
        store.all_threads[0].members.pop();

        // 5. Executing the frozen plan moves ONLY t-a1-news; invoice & Account 2 stay in INBOX.
        let _ = store.execute_subscription_cleanup_plan(&plan);
        assert_eq!(store.all_threads[0].folder_kind, FolderKind::Archive);
        assert_eq!(store.all_threads[1].folder_kind, FolderKind::Inbox);
        assert_eq!(store.all_threads[2].folder_kind, FolderKind::Inbox);
        assert_eq!(store.all_threads[3].folder_kind, FolderKind::Inbox);
    }
}
