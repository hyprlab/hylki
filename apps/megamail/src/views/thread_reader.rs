//! Adaptive Spectrum 2 Thread Reader (`Layer2`) on one uninterrupted reading canvas:
//! zero-clone `Arc<ThreadDetail>` rendering, adaptive toolbar and 65–80ch prose measure
//! with full-width HTML toggle, clean hairline subthreads, unified DMARC / Reply-To
//! provenance / remote-content warning with on-demand technical details, index+UID-validated
//! reply targeting, and responsive lazy Sender Profile panel (inline `>= 1080px`,
//! overlay drawer `< 1080px`).

use gpui_kit::assets::IconName;
use std::cell::Cell;
use std::collections::HashSet;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash as _, Hasher as _};
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::clipboard::Clipboard;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::resizable::{ResizableState, h_resizable, resizable_panel};
use gpui_kit::component::{Selectable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Div, Entity, EventEmitter,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Stateful,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};
use megamail_core::worker::{invalid_recipient, parse_recipients};

use crate::store::{
    ActionTarget, Density, DmarcStatus, FolderKind, LayoutMode, MailAction, MailStore, MessageItem,
    ReaderMode, SnoozePreset, ThemePreset, ThreadDetail, UiScale,
};
use crate::ui::atoms::{
    empty_state, hairline_h, hairline_v, kit_btn, pill_tag, row_bond, row_peer, section_header,
    sender_avatar, surface, toolbar_bar, trust_badge,
};
use crate::ui::icons;
use crate::ui::motion;
use crate::ui::tokens::{
    ButtonTone, RADIUS_PILL, S2Tokens, SurfaceLayer, TYPE_BODY, TYPE_BODY_S, TYPE_DETAIL,
    TYPE_HEADING, TYPE_TITLE_S, WEIGHT_BOLD, WEIGHT_MEDIUM, WEIGHT_REGULAR,
};
use crate::views::html_pane::HtmlPane;
use crate::views::workspace::{FULL_LAYOUT_BREAKPOINT_PX, SENDER_INLINE_BREAKPOINT_PX};
use crate::views::{dmarc_to_trust, format_bytes};

/// Events emitted from [`ThreadReaderView`] to [`WorkspaceView`].
#[derive(Clone, Debug)]
pub enum ReaderEvent {
    BackToList,
    ToggleFocus,
    Reply {
        message: Option<MessageItem>,
        reply_all: bool,
        forward: bool,
    },
    #[allow(dead_code)]
    Unsubscribe,
}

const COLLAPSED_AVATAR_SIZE_PX: f32 = 22.0;
const SENDER_DRAWER_WIDTH_PX: f32 = 264.0;
const SENDER_PANE_DEFAULT_PX: f32 = 240.0;
const SENDER_PANE_MIN_PX: f32 = 180.0;
const SENDER_PANE_MAX_PX: f32 = 320.0;
const COMPACT_TOOLBAR_BREAKPOINT_PX: f32 = 440.0;
const WIDE_TOOLBAR_BREAKPOINT_PX: f32 = 620.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ToolbarTier {
    /// Narrow pane: icon-only Done, Trash, Star, View, More (overflows Unread/Move/Snooze/Sender).
    Compact,
    /// Mid pane: labeled Done, core triage, Move, Snooze, icon-only View, Sender, More.
    Medium,
    /// Wide pane: full triage plus labeled View mode dropdown, Sender, More.
    Wide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ReaderLayout {
    tier: ToolbarTier,
    pad_x: i32,
    avatar_px: i32,
    can_expand_wide_html: bool,
}

fn compute_reader_layout(reader_w: f32, tokens: &S2Tokens) -> ReaderLayout {
    let scale = tokens.scale();
    let tier = if reader_w < COMPACT_TOOLBAR_BREAKPOINT_PX * scale {
        ToolbarTier::Compact
    } else if reader_w < WIDE_TOOLBAR_BREAKPOINT_PX * scale {
        ToolbarTier::Medium
    } else {
        ToolbarTier::Wide
    };
    let min_pad = tokens.gap_group();
    let max_pad = (40.0 * scale).round();
    let fluid_pad = (reader_w * 0.046).clamp(min_pad, max_pad);
    let pad_x = ((fluid_pad / 4.0).round() as i32 * 4).max(min_pad.round() as i32);
    let avatar_px = if tier == ToolbarTier::Compact {
        (32.0 * scale).round() as i32
    } else {
        (36.0 * scale).round() as i32
    };
    let can_expand_wide_html = reader_w > tokens.reader_max_w() + 48.0;
    ReaderLayout {
        tier,
        pad_x,
        avatar_px,
        can_expand_wide_html,
    }
}

fn estimate_initial_reader_width(
    viewport_w: f32,
    layout_mode: LayoutMode,
    show_inline_sender: bool,
) -> f32 {
    let mut w = viewport_w;
    if layout_mode != LayoutMode::Full && viewport_w >= FULL_LAYOUT_BREAKPOINT_PX {
        w -= 360.0;
    }
    if viewport_w >= super::workspace::NAV_AUTO_COLLAPSE_BREAKPOINT_PX {
        w -= 200.0;
    }
    if show_inline_sender {
        w -= SENDER_PANE_DEFAULT_PX;
    }
    w.max(320.0)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ReplyToProvenance {
    /// Formatted Reply-To target(s) (`Name <addr>` or sanitized malformed header).
    display: String,
    /// External Reply-To domain when it differs from the sender's domain.
    external_domain: Option<String>,
    /// True when `Reply-To` is malformed or contains control characters.
    malformed: bool,
}

fn email_domain(addr: &str) -> Option<&str> {
    let (_, domain) = addr.trim().rsplit_once('@')?;
    let domain = domain.trim().trim_end_matches('.');
    if domain.is_empty() {
        None
    } else {
        Some(domain)
    }
}

/// Inspect `msg.reply_to` against `msg.sender_email` using the mail address parser.
/// Returns `Some` only when `Reply-To` routes replies to a different address or is malformed.
fn different_reply_to_provenance(sender_email: &str, reply_to: &str) -> Option<ReplyToProvenance> {
    let raw = reply_to.trim();
    if raw.is_empty() {
        return None;
    }
    if raw.contains(['\r', '\n']) || invalid_recipient(raw).is_some() {
        return Some(ReplyToProvenance {
            display: raw.replace(['\r', '\n'], " "),
            external_domain: None,
            malformed: true,
        });
    }

    let sender_addr = parse_recipients(sender_email)
        .into_iter()
        .next()
        .map(|(_, addr)| addr)
        .unwrap_or_else(|| sender_email.trim().to_owned())
        .to_ascii_lowercase();
    let sender_dom = email_domain(&sender_addr);

    let mut seen: HashSet<String> = HashSet::new();
    let mut targets: Vec<(String, String)> = Vec::new();
    for (name, addr) in parse_recipients(raw) {
        let lower = addr.trim().to_ascii_lowercase();
        if lower.is_empty() || !seen.insert(lower) {
            continue;
        }
        targets.push((name, addr));
    }
    if targets.is_empty() {
        return None;
    }
    if targets.len() == 1 && targets[0].1.eq_ignore_ascii_case(&sender_addr) {
        return None;
    }

    let external_domain = targets.iter().find_map(|(_, addr)| {
        let dom = email_domain(addr)?;
        match sender_dom {
            Some(sdom) if dom.eq_ignore_ascii_case(sdom) => None,
            _ => Some(dom.to_ascii_lowercase()),
        }
    });
    let display = targets
        .into_iter()
        .map(|(name, addr)| {
            let trimmed = name.trim();
            if trimmed.is_empty() {
                addr
            } else {
                format!("{trimmed} <{addr}>")
            }
        })
        .collect::<Vec<_>>()
        .join(", ");

    Some(ReplyToProvenance {
        display,
        external_domain,
        malformed: false,
    })
}

/// Resolve a clicked message by its index validated against UID.
/// Falls back to a UID lookup ONLY when the UID is unique in the thread (handles concurrent shifts
/// without mis-targeting duplicate UIDs across folders).
fn resolve_message_by_index_and_uid<T>(
    messages: &[T],
    msg_idx: usize,
    msg_uid: u32,
    uid_of: impl Fn(&T) -> u32,
) -> Option<&T> {
    if let Some(msg) = messages.get(msg_idx)
        && uid_of(msg) == msg_uid
    {
        return Some(msg);
    }
    let mut matches = messages.iter().filter(|m| uid_of(m) == msg_uid);
    let first = matches.next()?;
    if matches.next().is_none() {
        Some(first)
    } else {
        None
    }
}

fn collapsed_message_snippet(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('>'))
        .or_else(|| text.lines().map(str::trim).find(|line| !line.is_empty()))
        .unwrap_or("")
        .to_owned()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PaneSyncKey {
    detail_version: u64,
    primary_msg_uid: Option<u32>,
    mode: ReaderMode,
    images_allowed: bool,
    prefs_version: u64,
}

/// Narrow observation fingerprint of every [`MailStore`] field that [`ThreadReaderView`]
/// actually renders. Background status ticks, agent-draft polls, nav-rail collapses, and
/// unrelated list/selection updates leave this key unchanged so `cx.notify()` is skipped.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ReaderObserveKey {
    selected_thread_id: Option<String>,
    detail_version: u64,
    selected_starred: bool,
    selected_unread: bool,
    selected_pinned: bool,
    selected_vip: bool,
    sender_active_count: usize,
    folder_count: usize,
    reader_mode: ReaderMode,
    layout_mode: LayoutMode,
    show_sender_panel: bool,
    dark_mode: Option<bool>,
    theme_preset: ThemePreset,
    custom_theme_hash: u64,
    group_version: Option<u64>,
    density: Density,
    ui_scale: UiScale,
    reduced_motion: bool,
    auto_load_images: bool,
}

impl ReaderObserveKey {
    fn group_version(store: &MailStore) -> Option<u64> {
        (store.group_mode() != crate::store::GroupMode::None
            || store.sort_mode() == crate::store::SortMode::GroupBySender)
            .then(|| store.list_version())
    }

    fn custom_theme_hash(store: &MailStore) -> u64 {
        let ct = &store.prefs().custom_theme;
        let mut h = DefaultHasher::new();
        ct.bg_canvas.hash(&mut h);
        ct.bg_surface.hash(&mut h);
        ct.accent.hash(&mut h);
        ct.text_primary.hash(&mut h);
        ct.border.hash(&mut h);
        store.prefs().corner_radius.hash(&mut h);
        h.finish()
    }

    fn row_and_sender_state(
        store: &MailStore,
        sender_drawer_open: bool,
    ) -> (bool, bool, bool, bool, usize) {
        let selected_id = store.selected_thread_id();
        let row = selected_id.and_then(|id| store.visible_threads().iter().find(|t| t.id == id));
        let detail = store.active_detail();
        let selected_starred = row.is_some_and(|t| t.starred);
        let selected_unread = row.is_some_and(|t| t.unread);
        let selected_pinned = detail.is_some_and(|d| store.is_pinned(&d.thread_id));
        let selected_vip = detail.is_some_and(|d| store.is_vip(&d.sender_email));
        let sender_visible = store.prefs().show_sender_panel || sender_drawer_open;
        let sender_active_count = if sender_visible {
            detail
                .map(|d| store.count_threads_from_sender(&d.sender_email))
                .unwrap_or(0)
        } else {
            0
        };
        (
            selected_starred,
            selected_unread,
            selected_pinned,
            selected_vip,
            sender_active_count,
        )
    }

    fn capture(store: &MailStore, sender_drawer_open: bool) -> Self {
        let prefs = store.prefs();
        let (selected_starred, selected_unread, selected_pinned, selected_vip, sender_active_count) =
            Self::row_and_sender_state(store, sender_drawer_open);
        Self {
            selected_thread_id: store.selected_thread_id().map(str::to_owned),
            detail_version: store.detail_version(),
            selected_starred,
            selected_unread,
            selected_pinned,
            selected_vip,
            sender_active_count,
            folder_count: store.folders().len(),
            reader_mode: prefs.reader_mode,
            layout_mode: prefs.layout,
            show_sender_panel: prefs.show_sender_panel,
            dark_mode: prefs.dark_mode,
            theme_preset: prefs.theme_preset,
            custom_theme_hash: Self::custom_theme_hash(store),
            group_version: Self::group_version(store),
            density: prefs.density,
            ui_scale: prefs.ui_scale,
            reduced_motion: prefs.reduced_motion,
            auto_load_images: prefs.auto_load_images,
        }
    }

    /// Allocation-free equality check against live store state.
    fn matches(&self, store: &MailStore, sender_drawer_open: bool) -> bool {
        let prefs = store.prefs();
        if self.detail_version != store.detail_version()
            || self.selected_thread_id.as_deref() != store.selected_thread_id()
            || self.folder_count != store.folders().len()
            || self.reader_mode != prefs.reader_mode
            || self.layout_mode != prefs.layout
            || self.show_sender_panel != prefs.show_sender_panel
            || self.dark_mode != prefs.dark_mode
            || self.theme_preset != prefs.theme_preset
            || self.density != prefs.density
            || self.ui_scale != prefs.ui_scale
            || self.reduced_motion != prefs.reduced_motion
            || self.auto_load_images != prefs.auto_load_images
            || self.custom_theme_hash != Self::custom_theme_hash(store)
            || self.group_version != Self::group_version(store)
        {
            return false;
        }
        let (selected_starred, selected_unread, selected_pinned, selected_vip, sender_active_count) =
            Self::row_and_sender_state(store, sender_drawer_open);
        self.selected_starred == selected_starred
            && self.selected_unread == selected_unread
            && self.selected_pinned == selected_pinned
            && self.selected_vip == selected_vip
            && self.sender_active_count == sender_active_count
    }
}

struct ReaderSnapshot {
    tokens: S2Tokens,
    reduced: bool,
    detail_version: u64,
    prefs_version: u64,
    reader_mode: ReaderMode,
    layout_mode: LayoutMode,
    show_sender_pref: bool,
    detail: Option<Arc<ThreadDetail>>,
    move_targets: Vec<FolderKind>,
    selected_starred: bool,
    selected_unread: bool,
    selected_pinned: bool,
    selected_vip: bool,
    msg_images_allowed: Vec<bool>,
    sender_active_count: usize,
    primary_can_refresh_logo: bool,
    detail_can_refresh_logo: bool,
}

pub struct ThreadReaderView {
    pub focused_layout: bool,
    list: Entity<super::thread_list::ThreadListView>,
    store: Entity<MailStore>,
    html_pane: Entity<HtmlPane>,
    sender_split_state: Entity<ResizableState>,
    last_pane_sync: Option<PaneSyncKey>,
    last_observed: ReaderObserveKey,
    /// Overlay drawer state when viewport `< 1080px` auto-collapses the inline panel.
    sender_drawer_open: bool,
    /// Last measured pixel width of the reader canvas (from `on_children_prepainted`).
    measured_width: Rc<Cell<Option<f32>>>,
    /// Last quantized adaptive layout used to avoid resize relayout thrashing.
    last_layout: Rc<Cell<Option<ReaderLayout>>>,
    /// User-toggled full-width mode for wide HTML messages (resets on thread change).
    wide_html: bool,
    /// Per-message indices with technical security/routing details expanded.
    expanded_warning_details: HashSet<usize>,
    _obs: Subscription,
}

impl EventEmitter<ReaderEvent> for ThreadReaderView {}

impl ThreadReaderView {
    pub fn new(
        store: Entity<MailStore>,
        list: Entity<super::thread_list::ThreadListView>,
        cx: &mut Context<Self>,
    ) -> Self {
        let html_pane = cx.new(HtmlPane::new);
        let sender_split_state = cx.new(|_| ResizableState::default());
        let last_observed = ReaderObserveKey::capture(store.read(cx), false);
        let obs = cx.observe(&store, |this, store, cx| {
            let s = store.read(cx);
            if !this.last_observed.matches(s, this.sender_drawer_open) {
                let thread_changed =
                    this.last_observed.selected_thread_id.as_deref() != s.selected_thread_id();
                if thread_changed {
                    this.wide_html = false;
                    this.expanded_warning_details.clear();
                }
                this.last_observed = ReaderObserveKey::capture(s, this.sender_drawer_open);
                cx.notify();
            }
        });
        Self {
            focused_layout: false,
            list,
            store,
            html_pane,
            sender_split_state,
            last_pane_sync: None,
            last_observed,
            sender_drawer_open: false,
            measured_width: Rc::new(Cell::new(None)),
            last_layout: Rc::new(Cell::new(None)),
            wide_html: false,
            expanded_warning_details: HashSet::new(),
            _obs: obs,
        }
    }

    /// Resolve a message on demand from the active `Arc<ThreadDetail>` by index validated
    /// against UID so rendering never clones full message bodies and duplicate UIDs across
    /// folders never target the wrong message.
    fn emit_reply_for_message(
        &mut self,
        msg_idx: usize,
        msg_uid: u32,
        revision: u64,
        reply_all: bool,
        forward: bool,
        cx: &mut Context<Self>,
    ) {
        if revision != self.store.read(cx).detail_version() {
            return;
        }
        let message = self.store.read(cx).active_detail().and_then(|detail| {
            resolve_message_by_index_and_uid(&detail.messages, msg_idx, msg_uid, |m| m.uid).cloned()
        });
        if message.is_some() {
            cx.emit(ReaderEvent::Reply {
                message,
                reply_all,
                forward,
            });
        }
    }

    fn toggle_sender_drawer(&mut self, cx: &mut Context<Self>) {
        self.sender_drawer_open = !self.sender_drawer_open;
        cx.notify();
    }

    fn close_sender_drawer(&mut self, cx: &mut Context<Self>) {
        if self.sender_drawer_open {
            self.sender_drawer_open = false;
            cx.notify();
        }
    }

    fn toggle_wide_html(&mut self, cx: &mut Context<Self>) {
        self.wide_html = !self.wide_html;
        cx.notify();
    }

    fn toggle_warning_details(&mut self, idx: usize, cx: &mut Context<Self>) {
        if !self.expanded_warning_details.remove(&idx) {
            self.expanded_warning_details.insert(idx);
        }
        cx.notify();
    }

    fn snapshot(
        &self,
        window: &Window,
        cx: &Context<Self>,
        allow_inline_sender: bool,
    ) -> ReaderSnapshot {
        let store = self.store.read(cx);
        let prefs = store.prefs();
        let detail = store.active_detail_arc();
        let sender_visible = if allow_inline_sender {
            prefs.show_sender_panel
        } else {
            self.sender_drawer_open
        };
        let row = store
            .selected_thread_id()
            .and_then(|id| store.visible_threads().iter().find(|t| t.id == id));
        let msg_images_allowed = detail
            .as_ref()
            .map(|d| {
                d.messages
                    .iter()
                    .map(|m| store.message_images_allowed(&d.thread_id, m))
                    .collect()
            })
            .unwrap_or_default();
        let sender_active_count = if sender_visible {
            detail
                .as_ref()
                .map(|d| store.count_threads_from_sender(&d.sender_email))
                .unwrap_or(0)
        } else {
            0
        };
        let primary_sender = detail.as_ref().map(|d| {
            d.primary_index()
                .and_then(|i| d.messages.get(i))
                .map_or(d.sender_email.as_str(), |m| m.sender_email.as_str())
        });
        let primary_can_refresh_logo =
            primary_sender.is_some_and(|email| store.can_refresh_brand_logo(email));
        let detail_can_refresh_logo = detail
            .as_ref()
            .is_some_and(|d| store.can_refresh_brand_logo(&d.sender_email));

        ReaderSnapshot {
            tokens: S2Tokens::from_prefs(window, prefs),
            reduced: motion::prefers_reduced(prefs.reduced_motion, cx),
            detail_version: store.detail_version(),
            prefs_version: store.prefs_version(),
            reader_mode: prefs.reader_mode,
            layout_mode: prefs.layout,
            show_sender_pref: prefs.show_sender_panel,
            selected_starred: row.is_some_and(|t| t.starred),
            selected_unread: row.is_some_and(|t| t.unread),
            selected_pinned: detail
                .as_ref()
                .is_some_and(|d| store.is_pinned(&d.thread_id)),
            selected_vip: detail
                .as_ref()
                .is_some_and(|d| store.is_vip(&d.sender_email)),
            move_targets: store.available_move_targets(),
            detail,
            msg_images_allowed,
            sender_active_count,
            primary_can_refresh_logo,
            detail_can_refresh_logo,
        }
    }

    fn sync_html_pane(
        &mut self,
        key: PaneSyncKey,
        msg: Option<&MessageItem>,
        cx: &mut Context<Self>,
    ) {
        if self.last_pane_sync == Some(key) {
            return;
        }
        self.last_pane_sync = Some(key);
        let prefs = self.store.read(cx).prefs().clone();
        self.html_pane.update(cx, |pane, cx| match msg {
            Some(m) => pane.set_content(
                m.html.clone(),
                m.text.clone(),
                m.clean_markdown.clone(),
                key.mode,
                key.images_allowed,
                prefs,
                cx,
            ),
            None => pane.set_content(
                None,
                String::new(),
                String::new(),
                key.mode,
                false,
                prefs,
                cx,
            ),
        });
    }
}

fn thread_id_hash(id: &str) -> u64 {
    let mut h = DefaultHasher::new();
    id.hash(&mut h);
    h.finish()
}

fn dispatch_action(
    store: Entity<MailStore>,
    action: MailAction,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    move |_, _, cx| {
        store.update(cx, |s, cx| {
            s.execute_action(action.clone(), ActionTarget::Selection);
            cx.notify();
        });
    }
}

fn sender_toggle_handler(
    allow_inline_sender: bool,
    store: Entity<MailStore>,
    reader_entity: Entity<ThreadReaderView>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
        if allow_inline_sender {
            store.update(cx, |s, cx| {
                s.toggle_sender_panel();
                cx.notify();
            });
        } else {
            reader_entity.update(cx, |this, cx| this.toggle_sender_drawer(cx));
        }
    }
}

impl Render for ThreadReaderView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport_w = f32::from(window.viewport_size().width);
        let allow_inline_sender = viewport_w >= SENDER_INLINE_BREAKPOINT_PX;
        if allow_inline_sender {
            self.sender_drawer_open = false;
        }

        let snap = self.snapshot(window, cx, allow_inline_sender);
        let Some(detail) = snap.detail.as_ref() else {
            self.sync_html_pane(
                PaneSyncKey {
                    detail_version: snap.detail_version,
                    primary_msg_uid: None,
                    mode: snap.reader_mode,
                    images_allowed: false,
                    prefs_version: snap.prefs_version,
                },
                None,
                cx,
            );
            return surface(&snap.tokens, SurfaceLayer::Layer2)
                .size_full()
                .child(empty_state(
                    &snap.tokens,
                    IconName::Mail,
                    "Select a conversation",
                    "Choose a thread from the list or press J / K to navigate.",
                ));
        };

        let primary_idx = detail.primary_index();
        let primary_msg = primary_idx.and_then(|i| detail.messages.get(i));
        let primary_images_allowed = primary_idx
            .and_then(|i| snap.msg_images_allowed.get(i).copied())
            .unwrap_or(false);
        let primary_has_html = primary_msg.is_some_and(|m| {
            m.html
                .as_deref()
                .is_some_and(|html| !html.trim().is_empty())
        });

        self.sync_html_pane(
            PaneSyncKey {
                detail_version: snap.detail_version,
                primary_msg_uid: primary_msg.map(|m| m.uid),
                mode: snap.reader_mode,
                images_allowed: primary_images_allowed,
                prefs_version: snap.prefs_version,
            },
            primary_msg,
            cx,
        );

        let show_inline_sender = allow_inline_sender && snap.show_sender_pref;
        let show_drawer_sender = !allow_inline_sender && self.sender_drawer_open;
        let sender_visible = show_inline_sender || show_drawer_sender;
        let show_back =
            snap.layout_mode == LayoutMode::Full || viewport_w < FULL_LAYOUT_BREAKPOINT_PX;
        let reader_entity = cx.entity();
        let store_handle = self.store.clone();
        let tokens = &snap.tokens;

        let effective_reader_w = self.measured_width.get().unwrap_or_else(|| {
            estimate_initial_reader_width(viewport_w, snap.layout_mode, show_inline_sender)
        });
        let layout = compute_reader_layout(effective_reader_w, tokens);
        self.last_layout.set(Some(layout));

        let use_full_width_html =
            self.wide_html && primary_has_html && snap.reader_mode == ReaderMode::Original;

        let toolbar = self.render_toolbar(
            &snap,
            detail,
            primary_msg,
            primary_has_html,
            primary_images_allowed,
            show_back,
            allow_inline_sender,
            sender_visible,
            layout,
            reader_entity.clone(),
        );

        let gap_group = tokens.gap_group();
        let gap_section = tokens.gap_section();
        let msg_count = detail.messages.len();

        let group_controls = [
            (-1, "group-newer", IconName::ChevronUp, "Newer in group"),
            (1, "group-older", IconName::ChevronDown, "Older in group"),
        ]
        .into_iter()
        .filter_map(|(delta, id, icon, tip)| {
            let neighbor = self
                .list
                .read(cx)
                .group_neighbor(self.store.read(cx), delta)?;
            let store = self.store.clone();
            Some(
                kit_btn(id, ButtonTone::Quiet, Some(icon), None, Some(tip)).on_click(
                    move |_, _, cx| {
                        store.update(cx, |s, cx| {
                            s.select_thread(Some(neighbor.clone()));
                            cx.notify();
                        });
                    },
                ),
            )
        })
        .collect::<Vec<_>>();
        let mut column = div()
            .w_full()
            .when(!use_full_width_html, |el| {
                el.max_w(px(tokens.reader_max_w())).mx_auto()
            })
            .flex()
            .flex_col()
            .child(
                div()
                    .w_full()
                    .pb(px(gap_group))
                    .flex()
                    .flex_row()
                    .items_baseline()
                    .justify_between()
                    .gap(px(gap_group))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(tokens.text(TYPE_HEADING)))
                            .font_weight(WEIGHT_BOLD)
                            .text_color(tokens.text_primary)
                            .child(detail.subject.clone()),
                    )
                    .children(group_controls)
                    .when(msg_count > 1, |el| {
                        el.child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(tokens.text(TYPE_DETAIL)))
                                .text_color(tokens.text_muted)
                                .child(format!("{msg_count} messages")),
                        )
                    }),
            );

        for (idx, msg) in detail.messages.iter().enumerate() {
            if idx > 0 {
                column = column.child(hairline_h(tokens));
            }
            let allowed = snap.msg_images_allowed.get(idx).copied().unwrap_or(false);
            if msg.collapsed {
                column = column.child(render_collapsed_message(
                    idx,
                    msg,
                    tokens,
                    store_handle.clone(),
                ));
            } else {
                let details_open = self.expanded_warning_details.contains(&idx);
                column = column.child(render_expanded_message(
                    snap.detail_version,
                    idx,
                    msg_count,
                    &detail.thread_id,
                    msg,
                    primary_idx == Some(idx),
                    allowed,
                    details_open,
                    layout.avatar_px as f32,
                    &self.html_pane,
                    tokens,
                    store_handle.clone(),
                    reader_entity.clone(),
                ));
            }
        }

        let reveal_id = ("reader-reveal", thread_id_hash(&detail.thread_id));
        let pad_x = layout.pad_x as f32;
        let pad_y = (gap_section * 1.25).round();
        let msg_stack = div()
            .id("reader-message-stack")
            .size_full()
            .min_w_0()
            .overflow_y_scroll()
            .bg(tokens.surface(SurfaceLayer::Layer2))
            .px(px(pad_x))
            .py(px(pad_y))
            .child(motion::reveal_up(column, reveal_id, snap.reduced));

        let content_row: AnyElement = if show_inline_sender {
            h_resizable("reader-sender-split")
                .with_state(&self.sender_split_state)
                .child(resizable_panel().child(msg_stack))
                .child(
                    resizable_panel()
                        .size(px(SENDER_PANE_DEFAULT_PX))
                        .size_range(px(SENDER_PANE_MIN_PX)..px(SENDER_PANE_MAX_PX))
                        .fixed()
                        .flex_none()
                        .child(render_sender_context_pane(
                            tokens,
                            detail,
                            snap.sender_active_count,
                            snap.detail_can_refresh_logo,
                            store_handle.clone(),
                            None,
                        )),
                )
                .into_any_element()
        } else {
            msg_stack.into_any_element()
        };

        let sender_drawer = show_drawer_sender.then(|| {
            let re_bg = reader_entity.clone();
            let drawer_w = SENDER_DRAWER_WIDTH_PX.min((viewport_w - gap_section).max(200.0));
            div()
                .id("reader-sender-drawer-backdrop")
                .absolute()
                .inset_0()
                .flex()
                .flex_row()
                .justify_end()
                .bg(tokens.active_bg)
                .on_click(move |_, _, cx| re_bg.update(cx, |this, cx| this.close_sender_drawer(cx)))
                .child(
                    div()
                        .id("reader-sender-drawer-panel")
                        .w(px(drawer_w))
                        .h_full()
                        .border_l_1()
                        .border_color(tokens.border)
                        .shadow(tokens.shadow_elevated())
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .child(render_sender_context_pane(
                            tokens,
                            detail,
                            snap.sender_active_count,
                            snap.detail_can_refresh_logo,
                            store_handle,
                            Some(reader_entity.clone()),
                        )),
                )
        });

        let width_cell = self.measured_width.clone();
        let layout_cell = self.last_layout.clone();
        let tokens_for_measure = snap.tokens;
        let re_measure = reader_entity;

        surface(tokens, SurfaceLayer::Layer2)
            .size_full()
            .flex()
            .flex_col()
            .on_children_prepainted(move |children_bounds, _, cx| {
                if let Some(first) = children_bounds.first() {
                    let w = f32::from(first.size.width);
                    if w >= 120.0 {
                        let prev = width_cell.get();
                        if prev.is_none_or(|p| (w - p).abs() > 2.0) {
                            width_cell.set(Some(w));
                            let next_layout = compute_reader_layout(w, &tokens_for_measure);
                            if layout_cell.get() != Some(next_layout) {
                                layout_cell.set(Some(next_layout));
                                re_measure.update(cx, |_, cx| cx.notify());
                            }
                        }
                    }
                }
            })
            .child(toolbar)
            .child(hairline_h(tokens))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(content_row)
                    .when_some(sender_drawer, |el, drawer| el.child(drawer)),
            )
    }
}

impl ThreadReaderView {
    #[allow(clippy::too_many_arguments)]
    fn render_toolbar(
        &self,
        snap: &ReaderSnapshot,
        detail: &ThreadDetail,
        primary_msg: Option<&MessageItem>,
        primary_has_html: bool,
        primary_images_allowed: bool,
        show_back: bool,
        allow_inline_sender: bool,
        sender_visible: bool,
        layout: ReaderLayout,
        reader_entity: Entity<Self>,
    ) -> Div {
        let tokens = &snap.tokens;
        let sh = self.store.clone();
        let primary_uid = primary_msg.map(|m| m.uid);
        let primary_sender = primary_msg
            .map(|m| m.sender_email.clone())
            .unwrap_or_else(|| detail.sender_email.clone());
        let thread_id = detail.thread_id.clone();
        let has_unsub = detail
            .messages
            .iter()
            .any(|m| m.unsubscribe_url.is_some() || m.unsubscribe_mailto.is_some());
        let move_targets = snap.move_targets.clone();
        let move_targets_more = snap.move_targets.clone();
        let reader_mode = snap.reader_mode;
        let selected_unread = snap.selected_unread;
        let pinned = snap.selected_pinned;
        let vip = snap.selected_vip;
        let wide_html = self.wide_html;
        let compact = layout.tier == ToolbarTier::Compact;
        let show_view_label = layout.tier == ToolbarTier::Wide;
        let can_refresh_logo = snap.primary_can_refresh_logo;

        let left = row_peer(tokens)
            .min_w_0()
            .when(show_back, |el| {
                let re = reader_entity.clone();
                el.child(
                    kit_btn(
                        "reader-back",
                        ButtonTone::Quiet,
                        Some(IconName::ArrowLeft),
                        (!compact).then_some("Back"),
                        Some("Back to list (Esc)"),
                    )
                    .on_click(move |_, _, cx| {
                        re.update(cx, |_, cx| cx.emit(ReaderEvent::BackToList))
                    }),
                )
            })
            .child(
                kit_btn(
                    "reader-done",
                    ButtonTone::Accent,
                    Some(IconName::Check),
                    (!compact).then_some("Done"),
                    Some("Mark done & archive (E)"),
                )
                .on_click(dispatch_action(sh.clone(), MailAction::Archive)),
            )
            .child(
                kit_btn(
                    "reader-trash",
                    ButtonTone::Quiet,
                    Some(IconName::Trash),
                    None,
                    Some("Move to Trash (#)"),
                )
                .on_click(dispatch_action(sh.clone(), MailAction::Trash)),
            )
            .child(
                kit_btn(
                    "reader-star",
                    ButtonTone::Quiet,
                    Some(if snap.selected_starred {
                        IconName::StarFill
                    } else {
                        IconName::Star
                    }),
                    None,
                    Some(if snap.selected_starred {
                        "Unstar (S)"
                    } else {
                        "Star (S)"
                    }),
                )
                .selected(snap.selected_starred)
                .on_click(dispatch_action(sh.clone(), MailAction::ToggleStar)),
            )
            .when(!compact, |el| {
                let sh_mv = sh.clone();
                let sh_sn = sh.clone();
                el.child(
                    kit_btn(
                        "reader-unread",
                        ButtonTone::Quiet,
                        Some(if snap.selected_unread {
                            IconName::Eye
                        } else {
                            IconName::EyeOff
                        }),
                        None,
                        Some(if snap.selected_unread {
                            "Mark as read (U)"
                        } else {
                            "Mark as unread (U)"
                        }),
                    )
                    .on_click(dispatch_action(sh.clone(), MailAction::ToggleRead)),
                )
                .child(hairline_v(tokens))
                .child(
                    kit_btn(
                        "reader-move",
                        ButtonTone::Quiet,
                        Some(IconName::Folder),
                        None,
                        Some("Move / Relabel conversation"),
                    )
                    .px(px(tokens.gap_peer()))
                    .dropdown_caret(true)
                    .dropdown_menu(move |mut menu, _, _| {
                        for dest in &move_targets {
                            menu = menu.item(
                                PopupMenuItem::new(format!("Move to {}", dest.label()))
                                    .icon(icons::folder_icon(dest))
                                    .on_click(dispatch_action(
                                        sh_mv.clone(),
                                        MailAction::MoveTo(dest.label()),
                                    )),
                            );
                        }
                        menu
                    }),
                )
                .child(
                    kit_btn(
                        "reader-snooze",
                        ButtonTone::Quiet,
                        Some(IconName::Clock),
                        None,
                        Some("Snooze conversation"),
                    )
                    .px(px(tokens.gap_peer()))
                    .dropdown_caret(true)
                    .dropdown_menu(move |mut menu, _, _| {
                        for preset in SnoozePreset::ALL {
                            menu = menu.item(
                                PopupMenuItem::new(preset.label())
                                    .icon(IconName::Clock)
                                    .on_click(dispatch_action(
                                        sh_sn.clone(),
                                        MailAction::Snooze(preset),
                                    )),
                            );
                        }
                        menu = menu.separator();
                        for (label, expr) in [
                            ("Remind if no reply (3 days)", "in 3 days"),
                            ("Remind if no reply (1 week)", "in 1 week"),
                        ] {
                            let sh_r = sh_sn.clone();
                            menu =
                                menu.item(PopupMenuItem::new(label).icon(IconName::Bell).on_click(
                                    move |_, _, cx| {
                                        sh_r.update(cx, |s, cx| {
                                            let _ = s.remind_selected_natural(expr);
                                            cx.notify();
                                        });
                                    },
                                ));
                        }
                        menu
                    }),
                )
            });

        let sh_view = sh.clone();
        let hp_view = self.html_pane.clone();
        let re_view = reader_entity.clone();
        let view_label = if show_view_label {
            Some(reader_mode.label())
        } else {
            None
        };

        let right = row_peer(tokens)
            .flex_shrink_0()
            .when(!compact || self.focused_layout, |el| {
                let view = reader_entity.clone();
                el.child(
                    kit_btn(
                        "reader-focus",
                        ButtonTone::Quiet,
                        Some(if self.focused_layout {
                            IconName::PanelLeftOpen
                        } else {
                            IconName::PanelLeftClose
                        }),
                        show_view_label.then_some(if self.focused_layout {
                            "Inbox"
                        } else {
                            "Focus"
                        }),
                        Some(if self.focused_layout {
                            "Restore inbox"
                        } else {
                            "Focus on this thread"
                        }),
                    )
                    .on_click(move |_, _, cx| {
                        view.update(cx, |_, cx| cx.emit(ReaderEvent::ToggleFocus))
                    }),
                )
            })
            .child(
                kit_btn(
                    "reader-view-menu",
                    ButtonTone::Quiet,
                    Some(IconName::SlidersHorizontal),
                    view_label,
                    Some("Reading view options"),
                )
                .px(px(tokens.gap_peer()))
                .dropdown_caret(true)
                .dropdown_menu(move |mut menu, _, _| {
                    for (mode, label) in [
                        (ReaderMode::Original, "Original HTML"),
                        (ReaderMode::Clean, "Clean Markdown"),
                        (ReaderMode::Text, "Plain Text"),
                    ] {
                        let sh_m = sh_view.clone();
                        menu = menu.item(
                            PopupMenuItem::new(label)
                                .checked(reader_mode == mode)
                                .on_click(move |_, _, cx| {
                                    sh_m.update(cx, |s, cx| {
                                        s.set_reader_mode(mode);
                                        cx.notify();
                                    });
                                }),
                        );
                    }
                    if primary_has_html && reader_mode == ReaderMode::Original {
                        let re_w = re_view.clone();
                        menu = menu.separator().item(
                            PopupMenuItem::new("Full-width HTML")
                                .icon(IconName::LayoutDashboard)
                                .checked(wide_html)
                                .on_click(move |_, _, cx| {
                                    re_w.update(cx, |this, cx| this.toggle_wide_html(cx));
                                }),
                        );
                    }
                    if primary_has_html {
                        let hp = hp_view.clone();
                        menu = menu.item(
                            PopupMenuItem::new("Open HTML in browser")
                                .icon(IconName::ExternalLink)
                                .on_click(move |_, _, cx| hp.read(cx).open_in_browser()),
                        );
                    }
                    menu
                }),
            )
            .when(!compact, |el| {
                el.child(
                    kit_btn(
                        "reader-sender-toggle",
                        ButtonTone::Quiet,
                        Some(IconName::User),
                        None,
                        Some("Toggle sender profile panel"),
                    )
                    .selected(sender_visible)
                    .on_click(sender_toggle_handler(
                        allow_inline_sender,
                        sh.clone(),
                        reader_entity.clone(),
                    )),
                )
            })
            .child(
                kit_btn(
                    "reader-more",
                    ButtonTone::Quiet,
                    Some(IconName::Ellipsis),
                    None,
                    Some("More actions"),
                )
                .dropdown_menu(move |mut menu, _, _| {
                    if compact {
                        menu = menu.item(
                            PopupMenuItem::new(if selected_unread {
                                "Mark as read (U)"
                            } else {
                                "Mark as unread (U)"
                            })
                            .icon(if selected_unread {
                                IconName::Eye
                            } else {
                                IconName::EyeOff
                            })
                            .on_click(dispatch_action(sh.clone(), MailAction::ToggleRead)),
                        );
                        for dest in &move_targets_more {
                            menu = menu.item(
                                PopupMenuItem::new(format!("Move to {}", dest.label()))
                                    .icon(icons::folder_icon(dest))
                                    .on_click(dispatch_action(
                                        sh.clone(),
                                        MailAction::MoveTo(dest.label()),
                                    )),
                            );
                        }
                        menu = menu.separator();
                        for preset in SnoozePreset::ALL {
                            menu = menu.item(
                                PopupMenuItem::new(format!("Snooze · {}", preset.label()))
                                    .icon(IconName::Clock)
                                    .on_click(dispatch_action(
                                        sh.clone(),
                                        MailAction::Snooze(preset),
                                    )),
                            );
                        }
                        menu = menu.separator();
                    }
                    menu = menu
                        .item(
                            PopupMenuItem::new(if pinned {
                                "Unpin Thread (P)"
                            } else {
                                "Pin to Top (P)"
                            })
                            .icon(IconName::Sparkles)
                            .on_click(dispatch_action(sh.clone(), MailAction::TogglePin)),
                        )
                        .item(
                            PopupMenuItem::new(if vip {
                                "Remove VIP Sender"
                            } else {
                                "Mark Sender as VIP"
                            })
                            .icon(IconName::Star)
                            .on_click(dispatch_action(sh.clone(), MailAction::ToggleVip)),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new("Unsubscribe (Ctrl+U)")
                                .icon(IconName::Bell)
                                .disabled(!has_unsub)
                                .on_click(dispatch_action(sh.clone(), MailAction::Unsubscribe)),
                        )
                        .item(
                            PopupMenuItem::new("Sender Profile Panel")
                                .icon(IconName::User)
                                .checked(sender_visible)
                                .on_click(sender_toggle_handler(
                                    allow_inline_sender,
                                    sh.clone(),
                                    reader_entity.clone(),
                                )),
                        );
                    if can_refresh_logo {
                        let sh_logo = sh.clone();
                        let email = primary_sender.clone();
                        menu = menu.item(
                            PopupMenuItem::new("Refresh sender logo")
                                .icon(IconName::RefreshCw)
                                .on_click(move |_, _, cx| {
                                    sh_logo.update(cx, |s, cx| {
                                        if s.refresh_brand_logo(&email) {
                                            cx.notify();
                                        }
                                    });
                                }),
                        );
                    }
                    if !primary_images_allowed {
                        menu = menu.separator();
                        if let Some(uid) = primary_uid {
                            let sh_once = sh.clone();
                            let tid = thread_id.clone();
                            menu = menu.item(
                                PopupMenuItem::new("Load images once")
                                    .icon(IconName::Eye)
                                    .on_click(move |_, _, cx| {
                                        sh_once.update(cx, |s, cx| {
                                            s.load_images_once(&tid, uid);
                                            cx.notify();
                                        });
                                    }),
                            );
                        }
                        let sh_trust = sh.clone();
                        let email = primary_sender.clone();
                        menu = menu.item(
                            PopupMenuItem::new("Always allow sender")
                                .icon(IconName::ShieldCheck)
                                .on_click(move |_, _, cx| {
                                    sh_trust.update(cx, |s, cx| {
                                        s.trust_sender(&email);
                                        cx.notify();
                                    });
                                }),
                        );
                    }
                    menu
                }),
            );

        toolbar_bar(tokens).child(left).child(right)
    }
}

fn render_collapsed_message(
    idx: usize,
    msg: &MessageItem,
    tokens: &S2Tokens,
    store: Entity<MailStore>,
) -> Stateful<Div> {
    let preview = collapsed_message_snippet(&msg.text);
    let hover_bg = tokens.hover_bg;
    let sender = if msg.sender_name.is_empty() {
        &msg.sender_email
    } else {
        &msg.sender_name
    };
    let show_dmarc_alert = matches!(msg.dmarc, DmarcStatus::Fail | DmarcStatus::Suspicious);
    let att_count = msg.attachments.len();

    div()
        .id(("collapsed-msg", idx))
        .w_full()
        .px(px(tokens.gap_peer()))
        .py(px(tokens.gap_group()))
        .rounded(px(tokens.radius_md()))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(tokens.gap_peer()))
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(move |_, _, cx| {
            store.update(cx, |s, cx| {
                s.toggle_message_collapse(idx);
                cx.notify();
            });
        })
        .child(icons::icon(IconName::ChevronRight, 14.0, tokens.text_muted))
        .child(sender_avatar(
            tokens,
            &msg.sender_name,
            &msg.sender_email,
            msg.avatar_path.as_deref(),
            COLLAPSED_AVATAR_SIZE_PX,
        ))
        .child(
            row_bond(tokens)
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(tokens.text(TYPE_BODY_S)))
                        .font_weight(WEIGHT_MEDIUM)
                        .text_color(tokens.text_primary)
                        .child(sender.to_owned()),
                )
                .when(show_dmarc_alert, |el| {
                    el.child(trust_badge(tokens, dmarc_to_trust(msg.dmarc)))
                })
                .when(!preview.is_empty(), |el| {
                    el.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(tokens.text(TYPE_BODY_S)))
                            .text_color(tokens.text_muted)
                            .child(preview),
                    )
                }),
        )
        .when(att_count > 0, |el| {
            el.child(
                row_bond(tokens)
                    .flex_shrink_0()
                    .child(icons::icon(IconName::Paperclip, 12.0, tokens.text_muted))
                    .when(att_count > 1, |row| {
                        row.child(
                            div()
                                .text_size(px(tokens.text(TYPE_DETAIL)))
                                .text_color(tokens.text_muted)
                                .child(att_count.to_string()),
                        )
                    }),
            )
        })
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(tokens.text(TYPE_DETAIL)))
                .text_color(tokens.text_muted)
                .child(msg.date.clone()),
        )
}

#[allow(clippy::too_many_arguments)]
fn render_message_warning_strip(
    idx: usize,
    thread_id: &str,
    msg: &MessageItem,
    reply_to_prov: Option<&ReplyToProvenance>,
    images_allowed: bool,
    details_open: bool,
    tokens: &S2Tokens,
    store: Entity<MailStore>,
    reader_entity: Entity<ThreadReaderView>,
) -> Option<Div> {
    let has_dmarc_warn = matches!(msg.dmarc, DmarcStatus::Fail | DmarcStatus::Suspicious);
    let has_reply_to_alert =
        reply_to_prov.is_some_and(|p| p.malformed || p.external_domain.is_some());

    if !has_dmarc_warn && !has_reply_to_alert && images_allowed {
        return None;
    }

    let (bg, border_fg, fg, icon_name) = match msg.dmarc {
        DmarcStatus::Suspicious => (
            tokens.negative_soft,
            tokens.negative,
            tokens.negative,
            IconName::CircleX,
        ),
        DmarcStatus::Fail => (
            tokens.notice_soft,
            tokens.notice,
            tokens.notice,
            IconName::ShieldAlert,
        ),
        _ if has_reply_to_alert => (
            tokens.notice_soft,
            tokens.notice,
            tokens.notice,
            IconName::TriangleAlert,
        ),
        _ => (
            tokens.gray_100,
            tokens.border_strong,
            tokens.text_secondary,
            IconName::EyeOff,
        ),
    };

    let summary = match (msg.dmarc, reply_to_prov, images_allowed) {
        (DmarcStatus::Suspicious, Some(prov), false) if prov.malformed => {
            "DMARC failed and Reply-To header is malformed. Remote images are hidden.".to_owned()
        }
        (DmarcStatus::Suspicious, Some(prov), true) if prov.malformed => {
            "DMARC failed and Reply-To header is malformed. Choose reply recipients manually."
                .to_owned()
        }
        (DmarcStatus::Suspicious, Some(prov), false) => format!(
            "Suspicious authentication (DMARC failed) · Replies route to {}. Verify before sending. Remote images are hidden.",
            prov.display
        ),
        (DmarcStatus::Suspicious, Some(prov), true) => format!(
            "Suspicious authentication (DMARC failed) · Replies route to {}. Verify before sending.",
            prov.display
        ),
        (DmarcStatus::Fail, Some(prov), false) if prov.malformed => {
            "DMARC failed and Reply-To header is malformed. Remote images are hidden.".to_owned()
        }
        (DmarcStatus::Fail, Some(prov), true) if prov.malformed => {
            "DMARC failed and Reply-To header is malformed. Choose reply recipients manually."
                .to_owned()
        }
        (DmarcStatus::Fail, Some(prov), false) => format!(
            "DMARC failed · Replies route to {}. Verify before sending. Remote images are hidden.",
            prov.display
        ),
        (DmarcStatus::Fail, Some(prov), true) => format!(
            "DMARC failed · Replies route to {}. Verify before sending.",
            prov.display
        ),
        (DmarcStatus::Suspicious, None, false) => {
            "Suspicious sender authentication (DMARC failed). Remote images are hidden.".to_owned()
        }
        (DmarcStatus::Suspicious, None, true) => {
            "Suspicious sender authentication (DMARC failed).".to_owned()
        }
        (DmarcStatus::Fail, None, false) => {
            "DMARC verification failed for this sender. Remote images are hidden.".to_owned()
        }
        (DmarcStatus::Fail, None, true) => "DMARC verification failed for this sender.".to_owned(),
        (_, Some(prov), false) if prov.malformed => {
            "Malformed Reply-To header. Remote images are hidden.".to_owned()
        }
        (_, Some(prov), true) if prov.malformed => {
            "Malformed Reply-To header. Choose reply recipients manually.".to_owned()
        }
        (_, Some(prov), false) if prov.external_domain.is_some() => format!(
            "Replies route to a different domain ({}). Verify before sending. Remote images are hidden.",
            prov.display
        ),
        (_, Some(prov), true) if prov.external_domain.is_some() => format!(
            "Replies route to a different domain ({}). Verify before sending.",
            prov.display
        ),
        (_, _, false) => "Remote images are hidden for this message.".to_owned(),
        _ => return None,
    };

    let has_technical_details = has_dmarc_warn || has_reply_to_alert;
    let sh_once = store.clone();
    let tid_once = thread_id.to_owned();
    let uid = msg.uid;
    let sender_email = msg.sender_email.clone();
    let re_det = reader_entity;

    let dmarc_detail = match msg.dmarc {
        DmarcStatus::Pass => "DMARC: Pass",
        DmarcStatus::Fail => {
            "DMARC: Failed (sender domain did not authenticate; logos do not verify identity)"
        }
        DmarcStatus::Suspicious => {
            "DMARC: Suspicious (authentication failed with spoof indicators; logos do not verify identity)"
        }
        DmarcStatus::Neutral => "DMARC: None reported",
    };

    Some(
        div()
            .w_full()
            .px(px(tokens.gap_group()))
            .py(px(tokens.gap_peer()))
            .rounded(px(tokens.radius_md()))
            .border_l_2()
            .border_color(border_fg)
            .bg(bg)
            .flex()
            .flex_col()
            .gap(px(tokens.gap_peer()))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(tokens.gap_peer()))
                    .child(
                        row_bond(tokens)
                            .flex_1()
                            .min_w_0()
                            .items_start()
                            .child(icons::icon(icon_name, 14.0, fg))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(tokens.text(TYPE_BODY_S)))
                                    .font_weight(WEIGHT_MEDIUM)
                                    .text_color(fg)
                                    .child(summary),
                            ),
                    )
                    .child(
                        row_peer(tokens)
                            .flex_shrink_0()
                            .when(has_technical_details, |el| {
                                el.child(
                                    kit_btn(
                                        ("msg-warn-details", idx),
                                        ButtonTone::Quiet,
                                        Some(if details_open {
                                            IconName::ChevronUp
                                        } else {
                                            IconName::Info
                                        }),
                                        Some(if details_open { "Hide" } else { "Details" }),
                                        Some("Toggle authentication and routing details"),
                                    )
                                    .xsmall()
                                    .on_click(
                                        move |_, _, cx| {
                                            re_det.update(cx, |this, cx| {
                                                this.toggle_warning_details(idx, cx);
                                            });
                                        },
                                    ),
                                )
                            })
                            .when(!images_allowed, |el| {
                                el.child(
                                    kit_btn(
                                        ("msg-load-images-once", idx),
                                        ButtonTone::Secondary,
                                        Some(IconName::Eye),
                                        Some("Load once"),
                                        Some("Load remote images for this message only"),
                                    )
                                    .xsmall()
                                    .on_click(
                                        move |_, _, cx| {
                                            sh_once.update(cx, |s, cx| {
                                                s.load_images_once(&tid_once, uid);
                                                cx.notify();
                                            });
                                        },
                                    ),
                                )
                                .child(
                                    kit_btn(
                                        ("msg-trust-sender", idx),
                                        ButtonTone::Quiet,
                                        Some(IconName::ShieldCheck),
                                        Some("Always allow sender"),
                                        Some("Persistently allow remote images from this sender"),
                                    )
                                    .xsmall()
                                    .on_click(
                                        move |_, _, cx| {
                                            store.update(cx, |s, cx| {
                                                s.trust_sender(&sender_email);
                                                cx.notify();
                                            });
                                        },
                                    ),
                                )
                            }),
                    ),
            )
            .when(has_technical_details && details_open, |el| {
                let mut details = div()
                    .w_full()
                    .pt(px(tokens.gap_peer()))
                    .border_t_1()
                    .border_color(tokens.border)
                    .flex()
                    .flex_col()
                    .gap(px(tokens.gap_bond()))
                    .text_size(px(tokens.text(TYPE_DETAIL)))
                    .text_color(tokens.text_secondary)
                    .child(dmarc_detail)
                    .child(format!("From: {}", msg.sender_email));
                if let Some(prov) = reply_to_prov {
                    let dom_note = if prov.malformed {
                        " (malformed header)"
                    } else if prov.external_domain.is_some() {
                        " (different domain — routing header only, not verified identity)"
                    } else {
                        " (different address on same domain)"
                    };
                    details = details.child(format!("Reply-To: {}{dom_note}", prov.display));
                }
                details = details.child(if images_allowed {
                    "Remote images: Allowed"
                } else {
                    "Remote images: Blocked until you choose Load once or Always allow sender"
                });
                el.child(details)
            }),
    )
}

#[allow(clippy::too_many_arguments)]
fn render_expanded_message(
    revision: u64,
    idx: usize,
    msg_count: usize,
    thread_id: &str,
    msg: &MessageItem,
    is_primary: bool,
    images_allowed: bool,
    details_open: bool,
    avatar_size_px: f32,
    html_pane: &Entity<HtmlPane>,
    tokens: &S2Tokens,
    store: Entity<MailStore>,
    reader_entity: Entity<ThreadReaderView>,
) -> Div {
    let recipients = if msg.to.is_empty() {
        "me".to_owned()
    } else {
        msg.to.join(", ")
    };
    let cc_suffix = if msg.cc.is_empty() {
        String::new()
    } else {
        format!(" · Cc {}", msg.cc.join(", "))
    };
    let sender = if msg.sender_name.is_empty() {
        &msg.sender_email
    } else {
        &msg.sender_name
    };
    let reply_to_prov = different_reply_to_provenance(&msg.sender_email, &msg.reply_to);
    let can_collapse = msg_count > 1;

    let body_el: AnyElement = if is_primary {
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .child(html_pane.clone())
            .into_any_element()
    } else {
        let mut lines = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(tokens.gap_bond()))
            .text_size(px(tokens.text(TYPE_BODY)))
            .text_color(tokens.text_primary);
        for line in msg.text.lines().take(120) {
            lines = lines.child(if line.is_empty() {
                " ".to_owned()
            } else {
                line.to_owned()
            });
        }
        lines.into_any_element()
    };

    let attachments = (!msg.attachments.is_empty()).then(|| {
        let mut strip = div()
            .w_full()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(px(tokens.gap_peer()));
        for att in &msg.attachments {
            strip = strip.child(
                row_bond(tokens)
                    .px(px(tokens.gap_group()))
                    .py(px(tokens.gap_bond()))
                    .rounded(px(RADIUS_PILL))
                    .border_1()
                    .border_color(tokens.border)
                    .bg(tokens.surface(SurfaceLayer::Layer1))
                    .child(icons::icon(IconName::Paperclip, 12.0, tokens.text_muted))
                    .child(
                        div()
                            .text_size(px(tokens.text(TYPE_DETAIL)))
                            .font_weight(WEIGHT_MEDIUM)
                            .text_color(tokens.text_primary)
                            .child(att.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(tokens.text(TYPE_DETAIL)))
                            .text_color(tokens.text_muted)
                            .child(format_bytes(att.size_bytes)),
                    ),
            );
        }
        strip
    });

    let msg_uid = msg.uid;
    let mut reply_bar = row_peer(tokens).w_full().pt(px(tokens.gap_peer()));
    for (id, tone, ic, label, tip, reply_all, forward) in [
        (
            "msg-reply",
            ButtonTone::Secondary,
            IconName::Reply,
            "Reply",
            "Reply to sender (R)",
            false,
            false,
        ),
        (
            "msg-reply-all",
            ButtonTone::Quiet,
            IconName::ReplyAll,
            "Reply All",
            "Reply to all recipients (A)",
            true,
            false,
        ),
        (
            "msg-forward",
            ButtonTone::Quiet,
            IconName::Forward,
            "Forward",
            "Forward message (F)",
            false,
            true,
        ),
    ] {
        let re = reader_entity.clone();
        reply_bar = reply_bar.child(
            kit_btn((id, idx), tone, Some(ic), Some(label), Some(tip)).on_click(move |_, _, cx| {
                re.update(cx, |this, cx| {
                    this.emit_reply_for_message(idx, msg_uid, revision, reply_all, forward, cx);
                });
            }),
        );
    }

    let warning_strip = render_message_warning_strip(
        idx,
        thread_id,
        msg,
        reply_to_prov.as_ref(),
        images_allowed,
        details_open,
        tokens,
        store.clone(),
        reader_entity.clone(),
    );
    let invite_card = msg
        .invite
        .as_ref()
        .map(|inv| render_calendar_invite_card(idx, inv, msg.rsvp_status, tokens, store.clone()));

    let date_el: AnyElement = if msg.date.starts_with("Sent ·") {
        pill_tag(
            tokens,
            tokens.positive_soft,
            tokens.positive,
            format!("✓ {}", msg.date),
        )
        .into_any_element()
    } else if msg.date.starts_with("Sending") || msg.date.starts_with("Scheduled") {
        pill_tag(tokens, tokens.accent_soft, tokens.accent, msg.date.clone()).into_any_element()
    } else if msg.date.starts_with("Queued") || msg.date.starts_with("Send unconfirmed") {
        pill_tag(tokens, tokens.notice_soft, tokens.notice, msg.date.clone()).into_any_element()
    } else if msg.date.starts_with("Send failed") {
        pill_tag(
            tokens,
            tokens.negative_soft,
            tokens.negative,
            msg.date.clone(),
        )
        .into_any_element()
    } else {
        div()
            .flex_shrink_0()
            .text_size(px(tokens.text(TYPE_DETAIL)))
            .text_color(tokens.text_muted)
            .child(msg.date.clone())
            .into_any_element()
    };

    let re_quick = reader_entity;
    let show_trust_pill = msg.dmarc != DmarcStatus::Neutral;

    let sender_block = div()
        .id(("expanded-msg-hdr", idx))
        .flex_1()
        .min_w_0()
        .flex()
        .flex_row()
        .items_start()
        .gap(px(tokens.gap_group()))
        .when(can_collapse, |el| {
            let st = store.clone();
            el.cursor_pointer().on_click(move |_, _, cx| {
                st.update(cx, |s, cx| {
                    s.toggle_message_collapse(idx);
                    cx.notify();
                });
            })
        })
        .child(div().flex_shrink_0().pt(px(1.0)).child(sender_avatar(
            tokens,
            &msg.sender_name,
            &msg.sender_email,
            msg.avatar_path.as_deref(),
            avatar_size_px,
        )))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(tokens.gap_bond()))
                .child(
                    row_bond(tokens)
                        .min_w_0()
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(tokens.text(TYPE_TITLE_S)))
                                .font_weight(WEIGHT_BOLD)
                                .text_color(tokens.text_primary)
                                .child(sender.to_owned()),
                        )
                        .when(show_trust_pill, |el| {
                            el.child(trust_badge(tokens, dmarc_to_trust(msg.dmarc)))
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(tokens.text(TYPE_DETAIL)))
                                .text_color(tokens.text_muted)
                                .child(format!("<{}>", msg.sender_email)),
                        ),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(tokens.text(TYPE_DETAIL)))
                        .text_color(tokens.text_muted)
                        .child(format!("To {recipients}{cc_suffix}")),
                )
                .when_some(reply_to_prov.as_ref(), |el, prov| {
                    let is_alert = prov.malformed || prov.external_domain.is_some();
                    el.child(
                        row_bond(tokens)
                            .min_w_0()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(tokens.text(TYPE_DETAIL)))
                                    .font_weight(if is_alert {
                                        WEIGHT_MEDIUM
                                    } else {
                                        WEIGHT_REGULAR
                                    })
                                    .text_color(if is_alert {
                                        tokens.notice
                                    } else {
                                        tokens.text_secondary
                                    })
                                    .child(format!("Reply-To {}", prov.display)),
                            )
                            .when(prov.malformed, |row| {
                                row.child(pill_tag(
                                    tokens,
                                    tokens.negative_soft,
                                    tokens.negative,
                                    "Malformed",
                                ))
                            })
                            .when(!prov.malformed && prov.external_domain.is_some(), |row| {
                                row.child(pill_tag(
                                    tokens,
                                    tokens.notice_soft,
                                    tokens.notice,
                                    "Different domain",
                                ))
                            }),
                    )
                }),
        );

    // One uninterrupted Layer2 canvas: subject, sender, warning, body, and actions share an edge.
    div()
        .w_full()
        .min_w_0()
        .py(px(tokens.gap_section()))
        .flex()
        .flex_col()
        .gap(px(tokens.gap_group()))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_start()
                .justify_between()
                .gap(px(tokens.gap_peer()))
                .child(sender_block)
                .child(
                    row_bond(tokens)
                        .flex_shrink_0()
                        .child(date_el)
                        .child(
                            Clipboard::new(("copy-msg-sender", idx))
                                .xsmall()
                                .value(msg.sender_email.clone())
                                .tooltip("Copy sender email"),
                        )
                        .child(
                            kit_btn(
                                ("msg-hdr-reply", idx),
                                ButtonTone::Quiet,
                                Some(IconName::Reply),
                                None,
                                Some("Reply to this message (R)"),
                            )
                            .xsmall()
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                re_quick.update(cx, |this, cx| {
                                    this.emit_reply_for_message(
                                        idx, msg_uid, revision, false, false, cx,
                                    );
                                });
                            }),
                        ),
                ),
        )
        .when_some(warning_strip, |el, strip| el.child(strip))
        .when_some(invite_card, |el, card| el.child(card))
        .child(body_el)
        .when_some(attachments, |el, strip| el.child(strip))
        .child(reply_bar)
}

fn render_calendar_invite_card(
    msg_idx: usize,
    inv: &megamail_core::models::Invite,
    current_rsvp: Option<megamail_core::models::Rsvp>,
    tokens: &S2Tokens,
    store: Entity<MailStore>,
) -> Div {
    use megamail_core::models::Rsvp;

    let title = if inv.summary.trim().is_empty() {
        "Calendar Invitation".to_owned()
    } else {
        inv.summary.clone()
    };
    let when = if inv.start > 0 {
        let start_s = megamail_core::datefmt::date_time(inv.start);
        if inv.end > inv.start {
            format!("{start_s} → {}", megamail_core::datefmt::date_time(inv.end))
        } else {
            start_s
        }
    } else {
        "Time unspecified".to_owned()
    };
    let organizer = inv
        .organizer
        .as_ref()
        .map(|o| o.label().to_owned())
        .unwrap_or_default();
    let guest_count = inv.guests().count();
    let status_pill = if inv.cancelled {
        Some(pill_tag(
            tokens,
            tokens.negative_soft,
            tokens.negative,
            "Cancelled",
        ))
    } else {
        current_rsvp.map(|r| match r {
            Rsvp::Accepted => pill_tag(tokens, tokens.positive_soft, tokens.positive, "Going"),
            Rsvp::Tentative => pill_tag(tokens, tokens.notice_soft, tokens.notice, "Maybe"),
            Rsvp::Declined => pill_tag(tokens, tokens.negative_soft, tokens.negative, "Declined"),
        })
    };

    div()
        .w_full()
        .p(px(tokens.gap_group()))
        .rounded(px(tokens.radius_md()))
        .border_1()
        .border_color(tokens.border)
        .bg(tokens.surface(SurfaceLayer::Layer1))
        .flex()
        .flex_col()
        .gap(px(tokens.gap_group()))
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(tokens.gap_group()))
                .child(
                    row_bond(tokens)
                        .min_w_0()
                        .child(icons::icon(IconName::Clock, 15.0, tokens.accent))
                        .child(
                            div()
                                .text_size(px(tokens.text(TYPE_TITLE_S)))
                                .font_weight(WEIGHT_BOLD)
                                .text_color(tokens.text_primary)
                                .truncate()
                                .child(title),
                        ),
                )
                .when_some(status_pill, |el, pill| el.child(pill)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(tokens.gap_bond()))
                .text_size(px(tokens.text(TYPE_DETAIL)))
                .text_color(tokens.text_secondary)
                .child(when)
                .when(!inv.location.trim().is_empty(), |el| {
                    el.child(format!("Location: {}", inv.location.trim()))
                })
                .when(!organizer.is_empty() || guest_count > 0, |el| {
                    let guests = if guest_count > 0 {
                        format!(" · {guest_count} guests")
                    } else {
                        String::new()
                    };
                    el.child(format!("Organizer: {organizer}{guests}"))
                }),
        )
        .when(!inv.cancelled, |el| {
            let mut row = row_peer(tokens);
            for (id, rsvp, active_tone, ic, label, tip) in [
                (
                    "rsvp-accept",
                    Rsvp::Accepted,
                    ButtonTone::Accent,
                    IconName::Check,
                    "Accept",
                    "Send iCalendar Accept RSVP",
                ),
                (
                    "rsvp-maybe",
                    Rsvp::Tentative,
                    ButtonTone::Accent,
                    IconName::Clock,
                    "Maybe",
                    "Send iCalendar Tentative RSVP",
                ),
                (
                    "rsvp-decline",
                    Rsvp::Declined,
                    ButtonTone::Negative,
                    IconName::Close,
                    "Decline",
                    "Send iCalendar Decline RSVP",
                ),
            ] {
                let sh = store.clone();
                let tone = if current_rsvp == Some(rsvp) {
                    active_tone
                } else {
                    ButtonTone::Secondary
                };
                row = row.child(
                    kit_btn((id, msg_idx), tone, Some(ic), Some(label), Some(tip))
                        .xsmall()
                        .on_click(move |_, _, cx| {
                            sh.update(cx, |s, cx| {
                                let _ = s.respond_to_invite(msg_idx, rsvp);
                                cx.notify();
                            });
                        }),
                );
            }
            el.child(row)
        })
}

fn render_sender_context_pane(
    tokens: &S2Tokens,
    detail: &ThreadDetail,
    sender_active_count: usize,
    can_refresh_logo: bool,
    store: Entity<MailStore>,
    drawer_close_target: Option<Entity<ThreadReaderView>>,
) -> Div {
    let hover_bg = tokens.hover_bg;
    let mut recent = div().w_full().flex().flex_col().gap(px(tokens.gap_peer()));
    if detail.recent_from_sender.is_empty() {
        recent = recent.child(
            div()
                .text_size(px(tokens.text(TYPE_DETAIL)))
                .text_color(tokens.text_muted)
                .child("No other recent threads."),
        );
    } else {
        for (idx, subject) in detail.recent_from_sender.iter().enumerate() {
            let subj_click = subject.clone();
            let sh = store.clone();
            recent = recent.child(
                div()
                    .id(("sender-recent-thread", idx))
                    .w_full()
                    .px(px(tokens.gap_group()))
                    .py(px(tokens.gap_peer()))
                    .rounded(px(tokens.radius_md()))
                    .bg(tokens.surface(SurfaceLayer::Layer2))
                    .border_1()
                    .border_color(tokens.border)
                    .text_size(px(tokens.text(TYPE_DETAIL)))
                    .text_color(tokens.text_secondary)
                    .truncate()
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover_bg))
                    .on_click(move |_, _, cx| {
                        sh.update(cx, |s, cx| {
                            if let Some(tid) = s
                                .visible_threads()
                                .iter()
                                .find(|t| t.subject == subj_click)
                                .map(|t| t.id.clone())
                            {
                                s.select_thread(Some(tid));
                            } else {
                                s.set_search_query(subj_click.clone());
                            }
                            cx.notify();
                        });
                    })
                    .child(subject.clone()),
            );
        }
    }

    let archive_all_label = format!("Archive all ({sender_active_count})");
    let mut sweep_col = div().w_full().flex().flex_col().gap(px(tokens.gap_bond()));
    for (id, tone, ic, label, tip, keep_latest, trash) in [
        (
            "sender-sweep-archive",
            ButtonTone::Secondary,
            IconName::Archive,
            archive_all_label.as_str(),
            "Archive every active thread from this sender (with Undo)",
            false,
            false,
        ),
        (
            "sender-sweep-keep",
            ButtonTone::Quiet,
            IconName::Archive,
            "Keep latest, archive older",
            "Keep newest thread and archive older ones from this sender",
            true,
            false,
        ),
        (
            "sender-sweep-trash",
            ButtonTone::Negative,
            IconName::Trash,
            "Trash all from sender",
            "Move all active threads from this sender to Trash (with Undo)",
            false,
            true,
        ),
    ] {
        let sh = store.clone();
        let email = detail.sender_email.clone();
        sweep_col = sweep_col.child(
            kit_btn(id, tone, Some(ic), Some(label), Some(tip))
                .xsmall()
                .w_full()
                .on_click(move |_, _, cx| {
                    sh.update(cx, |s, cx| {
                        s.sweep_sender(&email, keep_latest, trash);
                        cx.notify();
                    });
                }),
        );
    }

    let sender_label = if detail.sender_name.is_empty() {
        detail.sender_email.clone()
    } else {
        detail.sender_name.clone()
    };

    surface(tokens, SurfaceLayer::Layer1)
        .w_full()
        .h_full()
        .p(px(tokens.gap_group()))
        .flex()
        .flex_col()
        .gap(px(tokens.gap_group()))
        .overflow_hidden()
        .when_some(drawer_close_target, |el, re| {
            el.child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(section_header(tokens, "Sender Profile"))
                    .child(
                        kit_btn(
                            "sender-drawer-close",
                            ButtonTone::Quiet,
                            Some(IconName::Close),
                            None,
                            Some("Close sender profile"),
                        )
                        .xsmall()
                        .on_click(move |_, _, cx| {
                            re.update(cx, |this, cx| this.close_sender_drawer(cx))
                        }),
                    ),
            )
        })
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(tokens.gap_peer()))
                .pt(px(tokens.gap_peer()))
                .child(sender_avatar(
                    tokens,
                    &detail.sender_name,
                    &detail.sender_email,
                    detail.avatar_path.as_deref(),
                    56.0,
                ))
                .child(
                    div()
                        .max_w_full()
                        .truncate()
                        .text_size(px(tokens.text(TYPE_TITLE_S)))
                        .font_weight(WEIGHT_BOLD)
                        .text_color(tokens.text_primary)
                        .child(sender_label),
                )
                .child(
                    row_bond(tokens)
                        .max_w_full()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(tokens.text(TYPE_DETAIL)))
                                .text_color(tokens.text_muted)
                                .child(detail.sender_email.clone()),
                        )
                        .child(
                            Clipboard::new("copy-sender-panel-email")
                                .xsmall()
                                .value(detail.sender_email.clone())
                                .tooltip("Copy email address"),
                        ),
                )
                .child(
                    div()
                        .max_w_full()
                        .truncate()
                        .text_size(px(tokens.text(TYPE_DETAIL)))
                        .text_color(tokens.text_muted)
                        .child(detail.sender_domain.clone()),
                )
                .child(trust_badge(tokens, dmarc_to_trust(detail.dmarc)))
                .when(can_refresh_logo, |el| {
                    let sh = store.clone();
                    let email = detail.sender_email.clone();
                    el.child(
                        kit_btn(
                            "sender-refresh-logo",
                            ButtonTone::Quiet,
                            Some(IconName::RefreshCw),
                            Some("Refresh logo"),
                            Some("Re-fetch verified domain logo from source"),
                        )
                        .xsmall()
                        .on_click(move |_, _, cx| {
                            sh.update(cx, |s, cx| {
                                if s.refresh_brand_logo(&email) {
                                    cx.notify();
                                }
                            });
                        }),
                    )
                }),
        )
        .child(hairline_h(tokens))
        .child(section_header(
            tokens,
            &format!("Sender Sweep ({sender_active_count})"),
        ))
        .child(sweep_col)
        .child(hairline_h(tokens))
        .child(section_header(tokens, "Recent Threads"))
        .child(
            div()
                .id("sender-recent-scroll")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .child(recent),
        )
}

#[cfg(test)]
mod tests {
    use super::{
        PaneSyncKey, ReaderObserveKey, ReplyToProvenance, ToolbarTier, collapsed_message_snippet,
        compute_reader_layout, different_reply_to_provenance, resolve_message_by_index_and_uid,
    };
    use crate::store::{Density, MailStore, ReaderMode, ThemePreset, UiScale};
    use crate::ui::tokens::{S2Tokens, ThemeMode};

    #[test]
    fn reader_layout_adapts_toolbar_padding_and_wide_html_eligibility() {
        let tokens = S2Tokens::for_preset(
            ThemeMode::Light,
            ThemePreset::Spectrum,
            Density::Comfortable,
            UiScale::Default,
        );
        let narrow = compute_reader_layout(380.0, &tokens);
        assert_eq!(narrow.tier, ToolbarTier::Compact);
        assert!(!narrow.can_expand_wide_html);

        let mid = compute_reader_layout(540.0, &tokens);
        assert_eq!(mid.tier, ToolbarTier::Medium);
        assert!(!mid.can_expand_wide_html);

        let wide = compute_reader_layout(1040.0, &tokens);
        assert_eq!(wide.tier, ToolbarTier::Wide);
        assert!(wide.can_expand_wide_html);
        assert!(wide.pad_x >= narrow.pad_x);
    }

    #[test]
    fn different_reply_to_provenance_flags_external_same_domain_and_malformed() {
        assert_eq!(
            different_reply_to_provenance("support@matari-audio.com", ""),
            None
        );
        assert_eq!(
            different_reply_to_provenance(
                "support@matari-audio.com",
                "Support <SUPPORT@matari-audio.com>"
            ),
            None
        );
        assert_eq!(
            different_reply_to_provenance(
                "support@matari-audio.com",
                "\"Jules\" <jules@example.com>"
            ),
            Some(ReplyToProvenance {
                display: "Jules <jules@example.com>".into(),
                external_domain: Some("example.com".into()),
                malformed: false,
            })
        );
        assert_eq!(
            different_reply_to_provenance("noreply@matari-audio.com", "help@matari-audio.com"),
            Some(ReplyToProvenance {
                display: "help@matari-audio.com".into(),
                external_domain: None,
                malformed: false,
            })
        );
        let bad = different_reply_to_provenance("support@matari-audio.com", "not-an-address")
            .expect("malformed reply-to should surface");
        assert!(bad.malformed);
    }

    #[test]
    fn resolve_message_by_index_and_uid_disambiguates_duplicate_uids() {
        #[derive(Debug, PartialEq, Eq)]
        struct Stub {
            uid: u32,
            label: &'static str,
        }
        let msgs = [
            Stub {
                uid: 42,
                label: "inbox-42",
            },
            Stub {
                uid: 99,
                label: "inbox-99",
            },
            Stub {
                uid: 42,
                label: "sent-42",
            },
        ];

        // Index validated against UID selects the exact second UID-42 message, never the first.
        assert_eq!(
            resolve_message_by_index_and_uid(&msgs, 2, 42, |m| m.uid),
            Some(&msgs[2])
        );
        // Unique UID recovers if the thread shifted concurrently.
        assert_eq!(
            resolve_message_by_index_and_uid(&msgs, 0, 99, |m| m.uid),
            Some(&msgs[1])
        );
        // Duplicate UID with mismatched index refuses to guess the wrong message.
        assert_eq!(
            resolve_message_by_index_and_uid(&msgs, 1, 42, |m| m.uid),
            None
        );
    }

    #[test]
    fn collapsed_snippet_skips_quoted_lines_when_new_text_exists() {
        assert_eq!(
            collapsed_message_snippet("\n> Earlier quote\nActual reply line\nMore"),
            "Actual reply line"
        );
        assert_eq!(
            collapsed_message_snippet("\n> Only quoted text"),
            "> Only quoted text"
        );
    }

    #[test]
    fn pane_sync_key_tracks_per_message_images_and_versions() {
        let base = PaneSyncKey {
            detail_version: 3,
            primary_msg_uid: Some(42),
            mode: ReaderMode::Original,
            images_allowed: false,
            prefs_version: 1,
        };
        let mut with_images = base;
        with_images.images_allowed = true;
        assert_ne!(base, with_images);

        let mut other_msg = base;
        other_msg.primary_msg_uid = Some(43);
        assert_ne!(base, other_msg);
    }

    #[test]
    fn reader_observe_key_ignores_unrelated_store_changes_and_detects_relevant_ones() {
        let mut store = MailStore::new(true);
        let key = ReaderObserveKey::capture(&store, false);
        assert!(key.matches(&store, false));

        // Unrelated nav-rail toggle must NOT trigger a reader re-render.
        store.toggle_nav_collapsed();
        assert!(
            key.matches(&store, false),
            "nav collapse should not invalidate thread reader"
        );

        store.set_group_mode(crate::store::GroupMode::ByTypeNewest);
        assert!(
            !key.matches(&store, false),
            "group controls must follow the list"
        );
        let key = ReaderObserveKey::capture(&store, false);

        // Switching reader mode MUST invalidate.
        store.set_reader_mode(ReaderMode::Clean);
        assert!(
            !key.matches(&store, false),
            "reader mode change must invalidate thread reader"
        );
        let key = ReaderObserveKey::capture(&store, false);

        // Toggling dark mode MUST invalidate.
        store.set_dark_mode(Some(true));
        assert!(
            !key.matches(&store, false),
            "theme change must invalidate thread reader"
        );
        let key = ReaderObserveKey::capture(&store, false);

        // Selecting a different thread MUST invalidate.
        let other_id = store
            .visible_threads()
            .iter()
            .map(|t| t.id.clone())
            .find(|id| Some(id.as_str()) != store.selected_thread_id());
        if let Some(tid) = other_id {
            store.select_thread(Some(tid));
            assert!(
                !key.matches(&store, false),
                "selected thread change must invalidate thread reader"
            );
        }
    }
}
