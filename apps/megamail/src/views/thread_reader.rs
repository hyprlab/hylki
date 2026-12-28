//! Spectrum 2 Thread Reader (`Layer2`) with Spark "Done" (`E`) triage toolbar,
//! zero-clone `Arc<ThreadDetail>` rendering, per-message DMARC & image permissions,
//! single conversation typographic spine, strict 4/6/10/16 proximity ladder, and
//! responsive lazy Sender Profile panel (inline `>= 1080px`, overlay drawer `< 1080px`).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash as _, Hasher as _};
use std::sync::Arc;

use gpui_kit::component::clipboard::Clipboard;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::resizable::{ResizableState, h_resizable, resizable_panel};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{IconName, Selectable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Div, Entity, EventEmitter,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Stateful,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};

use crate::store::{
    ActionTarget, Density, DmarcStatus, FolderKind, LayoutMode, MailAction, MailStore, MessageItem,
    ReaderMode, SnoozePreset, ThemePreset, ThreadDetail, UiScale,
};
use crate::ui::atoms::{
    container_card, empty_state, hairline_h, hairline_v, kit_btn, pill_tag, row_bond, row_peer,
    section_header, sender_avatar, surface, toolbar_bar, trust_badge,
};
use crate::ui::icons;
use crate::ui::motion;
use crate::ui::tokens::{
    ButtonTone, RADIUS_MD, RADIUS_PILL, S2Tokens, SurfaceLayer, TYPE_BODY_S, TYPE_DETAIL,
    TYPE_HEADING, TYPE_TITLE_S, WEIGHT_BOLD, WEIGHT_MEDIUM,
};
use crate::views::html_pane::HtmlPane;
use crate::views::workspace::{FULL_LAYOUT_BREAKPOINT_PX, SENDER_INLINE_BREAKPOINT_PX};
use crate::views::{dmarc_to_trust, format_bytes};

/// Events emitted from [`ThreadReaderView`] to [`WorkspaceView`].
#[derive(Clone, Debug)]
pub enum ReaderEvent {
    BackToList,
    Reply {
        message: Option<MessageItem>,
        reply_all: bool,
        forward: bool,
    },
    #[allow(dead_code)]
    Unsubscribe,
}

const READER_MODES: [ReaderMode; 3] = [ReaderMode::Original, ReaderMode::Clean, ReaderMode::Text];
const AVATAR_SIZE_PX: f32 = 32.0;
const COLLAPSED_AVATAR_SIZE_PX: f32 = 22.0;
const SENDER_DRAWER_WIDTH_PX: f32 = 264.0;
const SENDER_PANE_DEFAULT_PX: f32 = 240.0;
const SENDER_PANE_MIN_PX: f32 = 180.0;
const SENDER_PANE_MAX_PX: f32 = 320.0;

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
    density: Density,
    ui_scale: UiScale,
    reduced_motion: bool,
    auto_load_images: bool,
}

impl ReaderObserveKey {
    fn custom_theme_hash(store: &MailStore) -> u64 {
        let ct = &store.prefs().custom_theme;
        let mut h = DefaultHasher::new();
        ct.bg_canvas.hash(&mut h);
        ct.bg_surface.hash(&mut h);
        ct.accent.hash(&mut h);
        ct.text_primary.hash(&mut h);
        ct.border.hash(&mut h);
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
}

pub struct ThreadReaderView {
    store: Entity<MailStore>,
    html_pane: Entity<HtmlPane>,
    sender_split_state: Entity<ResizableState>,
    last_pane_sync: Option<PaneSyncKey>,
    last_observed: ReaderObserveKey,
    /// Overlay drawer state when viewport `< 1080px` auto-collapses the inline panel.
    sender_drawer_open: bool,
    _obs: Subscription,
}

impl EventEmitter<ReaderEvent> for ThreadReaderView {}

impl ThreadReaderView {
    pub fn new(store: Entity<MailStore>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        let html_pane = cx.new(HtmlPane::new);
        let sender_split_state = cx.new(|_| ResizableState::default());
        let last_observed = ReaderObserveKey::capture(store.read(cx), false);
        let obs = cx.observe(&store, |this, store, cx| {
            let s = store.read(cx);
            if !this.last_observed.matches(s, this.sender_drawer_open) {
                this.last_observed = ReaderObserveKey::capture(s, this.sender_drawer_open);
                cx.notify();
            }
        });
        Self {
            store,
            html_pane,
            sender_split_state,
            last_pane_sync: None,
            last_observed,
            sender_drawer_open: false,
            _obs: obs,
        }
    }

    /// Resolve a message on demand from the active `Arc<ThreadDetail>` when the user clicks
    /// Reply / Reply All / Forward so rendering never clones full message bodies.
    fn emit_reply_for_message(
        &mut self,
        msg_idx: usize,
        msg_uid: u32,
        reply_all: bool,
        forward: bool,
        cx: &mut Context<Self>,
    ) {
        let message = self.store.read(cx).active_detail().and_then(|detail| {
            detail
                .messages
                .iter()
                .find(|m| m.uid == msg_uid)
                .or_else(|| detail.messages.get(msg_idx))
                .cloned()
        });
        cx.emit(ReaderEvent::Reply {
            message,
            reply_all,
            forward,
        });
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
        // Lazy O(1) sender profile lookup ONLY when the sender profile panel is visible.
        let sender_active_count = if sender_visible {
            detail
                .as_ref()
                .map(|d| store.count_threads_from_sender(&d.sender_email))
                .unwrap_or(0)
        } else {
            0
        };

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

#[inline]
fn spine_gutter(tokens: &S2Tokens) -> f32 {
    AVATAR_SIZE_PX + tokens.gap_group()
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

fn folder_icon(dest: &FolderKind) -> IconName {
    match dest {
        FolderKind::Inbox => icons::inbox(),
        FolderKind::Important => icons::sparkles(),
        FolderKind::Archive => icons::archive(),
        FolderKind::Spam => icons::shield_alert(),
        FolderKind::Trash => icons::trash(),
        _ => icons::folder(),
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
                    icons::mail(),
                    "Select a conversation",
                    "Choose a thread from the list or press J / K to navigate.",
                ));
        };

        let primary_idx = detail
            .messages
            .iter()
            .rposition(|m| !m.collapsed)
            .or_else(|| detail.messages.len().checked_sub(1));
        let primary_msg = primary_idx.and_then(|i| detail.messages.get(i));
        let primary_images_allowed = primary_idx
            .and_then(|i| snap.msg_images_allowed.get(i).copied())
            .unwrap_or(false);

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

        let toolbar = self.render_toolbar(
            &snap,
            detail,
            primary_msg,
            primary_images_allowed,
            show_back,
            allow_inline_sender,
            sender_visible,
            reader_entity.clone(),
        );

        let gap_group = tokens.gap_group();
        let gap_section = tokens.gap_section();
        let subject_lead = gap_group + 1.0 + spine_gutter(tokens);

        let mut msg_inner = div().w_full().flex().flex_col().gap(px(gap_section)).child(
            div()
                .w_full()
                .pl(px(subject_lead))
                .pr(px(gap_group + 1.0))
                .text_size(px(tokens.text(TYPE_HEADING)))
                .font_weight(WEIGHT_BOLD)
                .text_color(tokens.text_primary)
                .child(detail.subject.clone()),
        );

        for (idx, msg) in detail.messages.iter().enumerate() {
            let allowed = snap.msg_images_allowed.get(idx).copied().unwrap_or(false);
            if msg.collapsed {
                msg_inner = msg_inner.child(render_collapsed_message(
                    idx,
                    msg,
                    tokens,
                    store_handle.clone(),
                ));
            } else {
                msg_inner = msg_inner.child(render_expanded_message(
                    idx,
                    &detail.thread_id,
                    msg,
                    primary_idx == Some(idx),
                    allowed,
                    &self.html_pane,
                    tokens,
                    store_handle.clone(),
                    reader_entity.clone(),
                ));
            }
        }

        let reveal_id = ("reader-reveal", thread_id_hash(&detail.thread_id));
        let msg_stack = div()
            .id("reader-message-stack")
            .size_full()
            .min_w_0()
            .overflow_y_scroll()
            .bg(tokens.surface(SurfaceLayer::Layer1))
            .px(px(gap_section))
            .py(px(gap_section))
            .child(motion::reveal_up(msg_inner, reveal_id, snap.reduced));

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
                            store_handle,
                            Some(reader_entity),
                        )),
                )
        });

        surface(tokens, SurfaceLayer::Layer2)
            .size_full()
            .flex()
            .flex_col()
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
        primary_images_allowed: bool,
        show_back: bool,
        allow_inline_sender: bool,
        sender_visible: bool,
        reader_entity: Entity<Self>,
    ) -> Div {
        let tokens = &snap.tokens;
        let sh = self.store.clone();
        let primary_has_html = primary_msg.is_some_and(|m| m.html.is_some());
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
        let reader_mode = snap.reader_mode;
        let pinned = snap.selected_pinned;
        let vip = snap.selected_vip;

        let toggle_sender = move |sh: Entity<MailStore>, re: Entity<Self>| {
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                if allow_inline_sender {
                    sh.update(cx, |s, cx| {
                        s.toggle_sender_panel();
                        cx.notify();
                    });
                } else {
                    re.update(cx, |this, cx| this.toggle_sender_drawer(cx));
                }
            }
        };

        let left = row_peer(tokens)
            .min_w_0()
            .when(show_back, |el| {
                let re = reader_entity.clone();
                el.child(
                    kit_btn(
                        "reader-back",
                        ButtonTone::Quiet,
                        Some(icons::back()),
                        Some("Back"),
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
                    Some(icons::check()),
                    Some("Done"),
                    Some("Mark done & archive (E)"),
                )
                .on_click(dispatch_action(sh.clone(), MailAction::Archive)),
            )
            .child(
                kit_btn(
                    "reader-trash",
                    ButtonTone::Quiet,
                    Some(icons::trash()),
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
                        icons::star_filled()
                    } else {
                        icons::star()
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
            .child(
                kit_btn(
                    "reader-unread",
                    ButtonTone::Quiet,
                    Some(if snap.selected_unread {
                        icons::eye()
                    } else {
                        icons::eye_off()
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
            .child({
                let sh_mv = sh.clone();
                kit_btn(
                    "reader-move",
                    ButtonTone::Quiet,
                    Some(icons::folder()),
                    None,
                    Some("Move / Relabel conversation"),
                )
                .px(px(tokens.gap_peer()))
                .dropdown_caret(true)
                .dropdown_menu(move |mut menu, _, _| {
                    for dest in &move_targets {
                        menu = menu.item(
                            PopupMenuItem::new(format!("Move to {}", dest.label()))
                                .icon(folder_icon(dest))
                                .on_click(dispatch_action(
                                    sh_mv.clone(),
                                    MailAction::MoveTo(dest.label()),
                                )),
                        );
                    }
                    menu
                })
            })
            .child({
                let sh_sn = sh.clone();
                kit_btn(
                    "reader-snooze",
                    ButtonTone::Quiet,
                    Some(icons::clock()),
                    None,
                    Some("Snooze conversation"),
                )
                .px(px(tokens.gap_peer()))
                .dropdown_caret(true)
                .dropdown_menu(move |mut menu, _, _| {
                    for preset in SnoozePreset::ALL {
                        menu = menu.item(
                            PopupMenuItem::new(preset.label())
                                .icon(icons::clock())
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
                        menu = menu.item(PopupMenuItem::new(label).icon(icons::bell()).on_click(
                            move |_, _, cx| {
                                sh_r.update(cx, |s, cx| {
                                    let _ = s.remind_selected_natural(expr);
                                    cx.notify();
                                });
                            },
                        ));
                    }
                    menu
                })
            });

        let right = row_peer(tokens)
            .flex_shrink_0()
            .child({
                let sh_mode = sh.clone();
                TabBar::new("reader-mode-tabs")
                    .segmented()
                    .xsmall()
                    .selected_index(reader_mode as usize)
                    .on_click(move |&idx, _, cx| {
                        if let Some(&mode) = READER_MODES.get(idx) {
                            sh_mode.update(cx, |s, cx| {
                                s.set_reader_mode(mode);
                                cx.notify();
                            });
                        }
                    })
                    .children(
                        READER_MODES
                            .into_iter()
                            .map(|m| Tab::new().label(m.label())),
                    )
            })
            .when(primary_has_html, |el| {
                let hp = self.html_pane.clone();
                el.child(
                    kit_btn(
                        "reader-open-browser",
                        ButtonTone::Quiet,
                        Some(icons::external_link()),
                        None,
                        Some("Open full HTML in browser"),
                    )
                    .on_click(move |_, _, cx| hp.read(cx).open_in_browser()),
                )
            })
            .child(
                kit_btn(
                    "reader-sender-toggle",
                    ButtonTone::Quiet,
                    Some(icons::user()),
                    None,
                    Some("Toggle sender profile panel"),
                )
                .selected(sender_visible)
                .on_click(toggle_sender(sh.clone(), reader_entity.clone())),
            )
            .child(
                kit_btn(
                    "reader-more",
                    ButtonTone::Quiet,
                    Some(icons::more()),
                    None,
                    Some("More actions"),
                )
                .dropdown_menu(move |mut menu, _, _| {
                    menu = menu
                        .item(
                            PopupMenuItem::new(if pinned {
                                "Unpin Thread (P)"
                            } else {
                                "Pin to Top (P)"
                            })
                            .icon(icons::sparkles())
                            .on_click(dispatch_action(sh.clone(), MailAction::TogglePin)),
                        )
                        .item(
                            PopupMenuItem::new(if vip {
                                "Remove VIP Sender"
                            } else {
                                "Mark Sender as VIP"
                            })
                            .icon(icons::star())
                            .on_click(dispatch_action(sh.clone(), MailAction::ToggleVip)),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new("Unsubscribe (Ctrl+U)")
                                .icon(icons::bell())
                                .disabled(!has_unsub)
                                .on_click(dispatch_action(sh.clone(), MailAction::Unsubscribe)),
                        )
                        .item(
                            PopupMenuItem::new("Sender Profile Panel")
                                .icon(icons::user())
                                .checked(sender_visible)
                                .on_click(toggle_sender(sh.clone(), reader_entity.clone())),
                        )
                        .separator();
                    for (mode, label) in [
                        (ReaderMode::Original, "View Original HTML"),
                        (ReaderMode::Clean, "View Clean Markdown"),
                        (ReaderMode::Text, "View Plain Text"),
                    ] {
                        let sh_m = sh.clone();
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
                    if !primary_images_allowed {
                        menu = menu.separator();
                        if let Some(uid) = primary_uid {
                            let sh_once = sh.clone();
                            let tid = thread_id.clone();
                            menu = menu.item(
                                PopupMenuItem::new("Load images once")
                                    .icon(icons::eye())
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
                                .icon(icons::shield_check())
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
    let preview = msg
        .text
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim()
        .to_owned();
    let hover_bg = tokens.hover_bg;
    let sender = if msg.sender_name.is_empty() {
        &msg.sender_email
    } else {
        &msg.sender_name
    };

    div()
        .id(("collapsed-msg", idx))
        .w_full()
        .px(px(tokens.gap_group()))
        .py(px(tokens.gap_peer()))
        .rounded(px(RADIUS_MD))
        .border_1()
        .border_color(tokens.border)
        .bg(tokens.surface(SurfaceLayer::Layer1))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(tokens.gap_group()))
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(move |_, _, cx| {
            store.update(cx, |s, cx| {
                s.toggle_message_collapse(idx);
                cx.notify();
            });
        })
        .child(
            div()
                .w(px(AVATAR_SIZE_PX))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .child(sender_avatar(
                    tokens,
                    &msg.sender_name,
                    &msg.sender_email,
                    msg.avatar_path.as_deref(),
                    COLLAPSED_AVATAR_SIZE_PX,
                )),
        )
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
                .child(trust_badge(tokens, dmarc_to_trust(msg.dmarc)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(tokens.text(TYPE_DETAIL)))
                        .text_color(tokens.text_muted)
                        .child(preview),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(tokens.text(TYPE_DETAIL)))
                .text_color(tokens.text_muted)
                .child(msg.date.clone()),
        )
}

fn render_message_trust_banner(
    idx: usize,
    thread_id: &str,
    msg: &MessageItem,
    images_allowed: bool,
    tokens: &S2Tokens,
    store: Entity<MailStore>,
) -> Option<Div> {
    let (bg, fg, msg_text) = match (msg.dmarc, images_allowed) {
        (DmarcStatus::Suspicious, true) => (
            tokens.negative_soft,
            tokens.negative,
            "Suspicious sender authentication (DMARC failed).",
        ),
        (DmarcStatus::Suspicious, false) => (
            tokens.negative_soft,
            tokens.negative,
            "Suspicious sender authentication. Remote images are hidden.",
        ),
        (DmarcStatus::Fail, true) => (
            tokens.notice_soft,
            tokens.notice,
            "Unverified sender authentication (DMARC failed).",
        ),
        (DmarcStatus::Fail, false) => (
            tokens.notice_soft,
            tokens.notice,
            "DMARC verification failed for this sender. Remote images are hidden.",
        ),
        (_, false) => (
            tokens.gray_100,
            tokens.text_secondary,
            "Remote images are hidden for this message.",
        ),
        _ => return None,
    };

    let sh_once = store.clone();
    let tid_once = thread_id.to_owned();
    let uid = msg.uid;
    let sender_email = msg.sender_email.clone();

    Some(
        div()
            .w_full()
            .px(px(tokens.gap_group()))
            .py(px(tokens.gap_peer()))
            .rounded(px(RADIUS_MD))
            .bg(bg)
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(tokens.gap_peer()))
            .child(
                row_bond(tokens)
                    .min_w_0()
                    .child(icons::icon(icons::shield_alert(), 14.0, fg))
                    .child(
                        div()
                            .text_size(px(tokens.text(TYPE_BODY_S)))
                            .font_weight(WEIGHT_MEDIUM)
                            .text_color(fg)
                            .child(msg_text),
                    ),
            )
            .when(!images_allowed, |el| {
                el.child(
                    row_peer(tokens)
                        .flex_shrink_0()
                        .child(
                            kit_btn(
                                ("msg-load-images-once", idx),
                                ButtonTone::Secondary,
                                Some(icons::eye()),
                                Some("Load once"),
                                Some("Load remote images for this message only"),
                            )
                            .xsmall()
                            .on_click(move |_, _, cx| {
                                sh_once.update(cx, |s, cx| {
                                    s.load_images_once(&tid_once, uid);
                                    cx.notify();
                                });
                            }),
                        )
                        .child(
                            kit_btn(
                                ("msg-trust-sender", idx),
                                ButtonTone::Quiet,
                                Some(icons::shield_check()),
                                Some("Always allow sender"),
                                Some("Persistently allow remote images from this sender"),
                            )
                            .xsmall()
                            .on_click(move |_, _, cx| {
                                store.update(cx, |s, cx| {
                                    s.trust_sender(&sender_email);
                                    cx.notify();
                                });
                            }),
                        ),
                )
            }),
    )
}

#[allow(clippy::too_many_arguments)]
fn render_expanded_message(
    idx: usize,
    thread_id: &str,
    msg: &MessageItem,
    is_primary: bool,
    images_allowed: bool,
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
    let sender = if msg.sender_name.is_empty() {
        &msg.sender_email
    } else {
        &msg.sender_name
    };

    let body_el: AnyElement = if is_primary {
        div()
            .w_full()
            .flex()
            .flex_col()
            .child(html_pane.clone())
            .into_any_element()
    } else {
        let mut lines = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(tokens.gap_bond()))
            .text_size(px(tokens.text(TYPE_BODY_S)))
            .text_color(tokens.text_primary);
        for line in msg.text.lines().take(60) {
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
                    .child(icons::icon(icons::attachment(), 12.0, tokens.text_muted))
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
    let mut reply_bar = row_peer(tokens).w_full();
    for (id, tone, ic, label, tip, reply_all, forward) in [
        (
            "msg-reply",
            ButtonTone::Secondary,
            icons::reply(),
            "Reply",
            "Reply to sender (R)",
            false,
            false,
        ),
        (
            "msg-reply-all",
            ButtonTone::Quiet,
            icons::reply(),
            "Reply All",
            "Reply to all recipients (A)",
            true,
            false,
        ),
        (
            "msg-forward",
            ButtonTone::Quiet,
            icons::forward(),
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
                    this.emit_reply_for_message(idx, msg_uid, reply_all, forward, cx);
                });
            }),
        );
    }

    let trust_banner =
        render_message_trust_banner(idx, thread_id, msg, images_allowed, tokens, store.clone());
    let invite_card = msg
        .invite
        .as_ref()
        .map(|inv| render_calendar_invite_card(idx, inv, msg.rsvp_status, tokens, store.clone()));

    // Elevated Layer2 + subtle accent border reserved for the active/primary expanded message.
    container_card(tokens, SurfaceLayer::Layer2)
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .p(px(tokens.gap_group()))
        .border_color(if is_primary {
            tokens.accent_soft
        } else {
            tokens.border
        })
        .flex()
        .flex_col()
        .gap(px(tokens.gap_group()))
        .child(
            div()
                .id(("expanded-msg-hdr", idx))
                .w_full()
                .flex()
                .flex_row()
                .items_start()
                .gap(px(tokens.gap_group()))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    store.update(cx, |s, cx| {
                        s.toggle_message_collapse(idx);
                        cx.notify();
                    });
                })
                .child(
                    div()
                        .w(px(AVATAR_SIZE_PX))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(sender_avatar(
                            tokens,
                            &msg.sender_name,
                            &msg.sender_email,
                            msg.avatar_path.as_deref(),
                            AVATAR_SIZE_PX,
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(tokens.gap_bond()))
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
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .text_size(px(tokens.text(TYPE_TITLE_S)))
                                                .font_weight(WEIGHT_BOLD)
                                                .text_color(tokens.text_primary)
                                                .child(sender.to_owned()),
                                        )
                                        .child(trust_badge(tokens, dmarc_to_trust(msg.dmarc)))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .truncate()
                                                .text_size(px(tokens.text(TYPE_DETAIL)))
                                                .text_color(tokens.text_muted)
                                                .child(format!("<{}>", msg.sender_email)),
                                        )
                                        .child(
                                            Clipboard::new(("copy-msg-sender", msg.uid))
                                                .xsmall()
                                                .value(msg.sender_email.clone())
                                                .tooltip("Copy sender email"),
                                        ),
                                )
                                .child(if msg.date.starts_with("Sent ·") {
                                    pill_tag(
                                        tokens,
                                        tokens.positive_soft,
                                        tokens.positive,
                                        format!("✓ {}", msg.date),
                                    )
                                    .into_any_element()
                                } else if msg.date.starts_with("Sending")
                                    || msg.date.starts_with("Scheduled")
                                {
                                    pill_tag(
                                        tokens,
                                        tokens.accent_soft,
                                        tokens.accent,
                                        msg.date.clone(),
                                    )
                                    .into_any_element()
                                } else if msg.date.starts_with("Queued")
                                    || msg.date.starts_with("Send unconfirmed")
                                {
                                    pill_tag(
                                        tokens,
                                        tokens.notice_soft,
                                        tokens.notice,
                                        msg.date.clone(),
                                    )
                                    .into_any_element()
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
                                }),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(tokens.text(TYPE_DETAIL)))
                                .text_color(tokens.text_muted)
                                .child(format!("To {recipients}")),
                        ),
                ),
        )
        // Spine-aligned column: banner, invite, body, attachments, and reply bar share one edge.
        .child(
            div()
                .w_full()
                .pl(px(spine_gutter(tokens)))
                .flex()
                .flex_col()
                .gap(px(tokens.gap_group()))
                .when_some(trust_banner, |el, banner| el.child(banner))
                .when_some(invite_card, |el, card| el.child(card))
                .child(body_el)
                .when_some(attachments, |el, strip| el.child(strip))
                .child(hairline_h(tokens))
                .child(reply_bar),
        )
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
        .rounded(px(RADIUS_MD))
        .border_1()
        .border_color(tokens.accent)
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
                        .child(icons::icon(icons::clock(), 15.0, tokens.accent))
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
                    icons::check(),
                    "Accept",
                    "Send iCalendar Accept RSVP",
                ),
                (
                    "rsvp-maybe",
                    Rsvp::Tentative,
                    ButtonTone::Accent,
                    icons::clock(),
                    "Maybe",
                    "Send iCalendar Tentative RSVP",
                ),
                (
                    "rsvp-decline",
                    Rsvp::Declined,
                    ButtonTone::Negative,
                    icons::close(),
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
                    .rounded(px(RADIUS_MD))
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
            icons::archive(),
            archive_all_label.as_str(),
            "Archive every active thread from this sender (with Undo)",
            false,
            false,
        ),
        (
            "sender-sweep-keep",
            ButtonTone::Quiet,
            icons::archive(),
            "Keep latest, archive older",
            "Keep newest thread and archive older ones from this sender",
            true,
            false,
        ),
        (
            "sender-sweep-trash",
            ButtonTone::Negative,
            icons::trash(),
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
                            Some(icons::close()),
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
                .child(trust_badge(tokens, dmarc_to_trust(detail.dmarc))),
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
    use super::{AVATAR_SIZE_PX, PaneSyncKey, ReaderObserveKey, spine_gutter};
    use crate::store::{Density, MailStore, ReaderMode, ThemePreset, UiScale};
    use crate::ui::tokens::{S2Tokens, ThemeMode};

    #[test]
    fn spine_gutter_matches_avatar_plus_gap_group() {
        let tokens = S2Tokens::for_preset(
            ThemeMode::Light,
            ThemePreset::Spectrum,
            Density::Comfortable,
            UiScale::Default,
        );
        assert_eq!(spine_gutter(&tokens), AVATAR_SIZE_PX + tokens.gap_group());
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
