//! Root retained GPUI Fast workspace orchestrating `NavRailView`, `ThreadListView`,
//! `ThreadReaderView`, `SubscriptionsView`, overlays, responsive pane collapse,
//! unified `MailAction` dispatch, and `UndoToast`.

use gpui_kit::assets::IconName;
use std::time::Duration;

use futures::{FutureExt as _, StreamExt as _};
use gpui_kit::component::resizable::{ResizableState, h_resizable, resizable_panel, v_resizable};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, AnyWindowHandle, AppContext as _, Context, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, Stateful,
    Styled as _, Subscription, Task, Window, WindowBounds, WindowOptions, deferred, div, px, size,
};

use crate::store::{
    ActionTarget, ComposeDraft, ComposerDockMode, DeliveryNoticeKind, LayoutMode, MailAction,
    MailStore, MessageItem, SplitKind, UserPrefs,
};
use crate::ui::atoms::{
    DialogAlign, DialogBodyMode, DialogConfig, DialogHeight, ToastActionCallback,
    delivery_notice_toast, dialog_shell, kbd_hint, kit_btn, surface, undo_toast,
};

use crate::ui::motion;
use crate::ui::tokens::{
    ButtonTone, S2Tokens, SurfaceLayer, TYPE_DETAIL, TYPE_TITLE_M, WEIGHT_BOLD,
};
use crate::views::catch_up::{CatchUpEvent, CatchUpView};
use crate::views::command_palette::{CommandPaletteView, PaletteCommand, PaletteEvent};
use crate::views::composer::{ComposerEvent, ComposerView, campaign_controls};
use crate::views::files_view::{FilesEvent, FilesView};
use crate::views::nav_rail::{NavEvent, NavRailView};
use crate::views::settings_modal::{SettingsEvent, SettingsModal};
use crate::views::setup_modal::{SetupEvent, SetupModal};
use crate::views::subscriptions_view::{SubscriptionsEvent, SubscriptionsView};
use crate::views::thread_list::{ThreadListEvent, ThreadListView};
use crate::views::thread_reader::{ReaderEvent, ThreadReaderView};
use crate::views::{
    Archive, BackToList, Compose, CycleLayout, CycleReaderMode, Escape, FocusSearch, Forward,
    NextThread, OpenPalette, OpenSettings, OpenThread, PrevThread, Reply, ReplyAll, ScreenerAllow,
    ScreenerBlock, SelectAll, SyncNow, ToggleNav, TogglePin, ToggleRead, ToggleShortcuts,
    ToggleStar, Trash, Undo, Unsubscribe,
};

/// Viewport width below which the inline sender profile panel auto-collapses into a drawer.
pub(crate) const SENDER_INLINE_BREAKPOINT_PX: f32 = 1080.0;
/// Viewport width below which the navigation rail auto-collapses without mutating saved prefs.
pub(crate) const NAV_AUTO_COLLAPSE_BREAKPOINT_PX: f32 = 1050.0;
/// Viewport width below which multi-pane layouts fall back to single-pane `LayoutMode::Full`.
pub(crate) const FULL_LAYOUT_BREAKPOINT_PX: f32 = 796.0;

enum ActiveOverlay {
    Palette(Entity<CommandPaletteView>),
    Settings(Entity<SettingsModal>),
    Setup(Entity<SetupModal>),
    Shortcuts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ResponsiveLayout {
    nav_collapsed: bool,
    layout: LayoutMode,
}

fn compute_responsive_layout(viewport_w: f32, prefs: &UserPrefs) -> ResponsiveLayout {
    ResponsiveLayout {
        nav_collapsed: prefs.nav_collapsed || viewport_w < NAV_AUTO_COLLAPSE_BREAKPOINT_PX,
        layout: if viewport_w < FULL_LAYOUT_BREAKPOINT_PX {
            LayoutMode::Full
        } else {
            prefs.layout
        },
    }
}

fn palette_to_mail_action(cmd: &PaletteCommand) -> Option<MailAction> {
    Some(match cmd {
        PaletteCommand::Archive => MailAction::Archive,
        PaletteCommand::Trash => MailAction::Trash,
        PaletteCommand::ToggleStar => MailAction::ToggleStar,
        PaletteCommand::TogglePin => MailAction::TogglePin,
        PaletteCommand::ToggleVip => MailAction::ToggleVip,
        PaletteCommand::ToggleRead => MailAction::ToggleRead,
        PaletteCommand::Snooze(preset) => MailAction::Snooze(*preset),
        PaletteCommand::Unsubscribe => MailAction::Unsubscribe,
        PaletteCommand::ScreenerAllow => MailAction::ApproveSender,
        PaletteCommand::ScreenerBlock => MailAction::BlockSender,
        _ => return None,
    })
}

const UNDO_TICK_INTERVAL_MS: u64 = 500;
const NAV_RAIL_DEFAULT_PX: f32 = 200.0;
const NAV_RAIL_MIN_PX: f32 = 160.0;
const NAV_RAIL_MAX_PX: f32 = 320.0;
const NAV_RAIL_COLLAPSED_PX: f32 = 56.0;
const LIST_PANE_WIDTH_PX: f32 = 362.0;
const LIST_PANE_MIN_WIDTH_PX: f32 = 270.0;
const LIST_PANE_MAX_WIDTH_PX: f32 = 540.0;
const LIST_PANE_HEIGHT_BELOW_PX: f32 = 280.0;
const LIST_PANE_MIN_HEIGHT_BELOW_PX: f32 = 140.0;
const LIST_PANE_MAX_HEIGHT_BELOW_PX: f32 = 540.0;
const COMPOSER_DOCK_DEFAULT_PX: f32 = 340.0;
const COMPOSER_DOCK_MIN_PX: f32 = 200.0;
const COMPOSER_DOCK_MAX_PX: f32 = 640.0;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct FloatingComposerRect {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

impl FloatingComposerRect {
    fn initial(w: f32, h: f32, mass: bool) -> Self {
        let (width, height) = if mass { (980., 680.) } else { (920., 660.) };
        Self {
            x: w - width - 20.,
            y: h - height - 20.,
            width,
            height,
        }
        .clamped(w, h)
    }

    fn clamped(mut self, w: f32, h: f32) -> Self {
        self.width = self.width.max(440.).min(w);
        self.height = self.height.max(320.).min(h);
        self.x = self.x.clamp(0., (w - self.width).max(0.));
        self.y = self.y.clamp(0., (h - self.height).max(0.));
        self
    }
}

pub struct WorkspaceView {
    focus_handle: FocusHandle,
    shortcuts_focus: FocusHandle,
    store: Entity<MailStore>,
    nav_rail: Entity<NavRailView>,
    thread_list: Entity<ThreadListView>,
    thread_reader: Entity<ThreadReaderView>,
    nav_split_state: Entity<ResizableState>,
    right_split_state: Entity<ResizableState>,
    below_split_state: Entity<ResizableState>,
    composer_below_split_state: Entity<ResizableState>,
    composer_above_split_state: Entity<ResizableState>,
    subscriptions_view: Option<Entity<SubscriptionsView>>,
    files_view: Option<Entity<FilesView>>,
    catch_up_view: Option<Entity<CatchUpView>>,
    active_composer: Option<Entity<ComposerView>>,
    composer_dock_mode: ComposerDockMode,
    popout: Option<AnyWindowHandle>,
    popout_size: Option<gpui_kit::Size<gpui_kit::Pixels>>,
    minimized: bool,
    compose_request: u64,
    campaign_task: Option<Task<()>>,
    campaign_panel: bool,
    overlay: Option<ActiveOverlay>,
    full_showing_reader: bool,
    _poll_task: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl WorkspaceView {
    pub fn new(store: Entity<MailStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let shortcuts_focus = cx.focus_handle();
        window.focus(&focus_handle, cx);

        let nav_rail = cx.new(|cx| NavRailView::new(store.clone(), cx));
        let thread_list = cx.new(|cx| ThreadListView::new(store.clone(), window, cx));
        let thread_reader =
            cx.new(|cx| ThreadReaderView::new(store.clone(), thread_list.clone(), cx));

        let revision = |s: &MailStore| (s.prefs_version(), s.status_version(), s.campaign_version);
        let mut previous = revision(store.read(cx));
        let subs = vec![
            cx.observe_window_appearance(window, |_, window, cx| {
                window.refresh();
                cx.notify();
            }),
            cx.observe(&store, move |this, store, cx| {
                let next = revision(store.read(cx));
                if previous == next {
                    return;
                }
                if previous.2 != next.2 {
                    this.drive_campaign(cx);
                }
                previous = next;
                cx.notify();
            }),
            cx.subscribe_in(
                &nav_rail,
                window,
                |this, _, ev: &NavEvent, window, cx| match ev {
                    NavEvent::Compose => this.open_composer(None, false, false, window, cx),
                    NavEvent::OpenCatchUp => this.open_catch_up(window, cx),
                    NavEvent::OpenAgentDraftQueue => {
                        this.run_palette_command(PaletteCommand::OpenAgentDraftQueue, window, cx)
                    }
                    NavEvent::MassMail => {
                        this.run_palette_command(PaletteCommand::ComposeMass, window, cx)
                    }
                    NavEvent::OpenAgentDraft(id) => {
                        if !this.save_review(cx) {
                            return;
                        }
                        let id = id.clone();
                        if let Some(draft) = this.store.update(cx, |s, _| s.open_agent_draft(&id)) {
                            this.open_compose_draft(draft, window, cx);
                        }
                    }
                    NavEvent::FolderSelected => {
                        this.clear_secondary_views(cx);
                        this.full_showing_reader = false;
                        cx.notify();
                    }
                    NavEvent::OpenFiles => this.open_files(window, cx),
                    NavEvent::OpenSubscriptions => this.open_subscriptions(window, cx),
                    NavEvent::OpenSettings => this.open_settings(window, cx),
                    NavEvent::OpenAddAccount => this.open_setup(window, cx),
                },
            ),
            cx.subscribe_in(
                &thread_list,
                window,
                |this, _, ev: &ThreadListEvent, window, cx| match ev {
                    ThreadListEvent::OpenThread(tid) => {
                        let tid = tid.clone();
                        this.update_store(cx, |s| {
                            if s.selected_thread_id() != Some(tid.as_str()) {
                                s.select_thread(Some(tid));
                            }
                        });
                        if this.effective_layout(window, cx).layout == LayoutMode::Full {
                            this.full_showing_reader = true;
                            cx.notify();
                        }
                    }
                    ThreadListEvent::RequestSync => this.update_store(cx, MailStore::sync_now),
                    ThreadListEvent::ReplyThread {
                        thread_id,
                        reply_all,
                        forward,
                    } => {
                        let tid = thread_id.clone();
                        this.update_store(cx, |s| s.select_thread(Some(tid)));
                        let msg = this.primary_message(cx);
                        this.open_composer(msg.as_ref(), *reply_all, *forward, window, cx);
                    }
                },
            ),
            cx.subscribe_in(
                &thread_reader,
                window,
                |this, _, ev: &ReaderEvent, window, cx| match ev {
                    ReaderEvent::ToggleFocus => this.toggle_focus(cx),
                    ReaderEvent::BackToList => {
                        if this.thread_reader.read(cx).focused_layout {
                            this.toggle_focus(cx);
                        }
                        this.full_showing_reader = false;
                        cx.notify();
                    }
                    ReaderEvent::Reply {
                        message,
                        reply_all,
                        forward,
                    } => {
                        this.open_composer(message.as_ref(), *reply_all, *forward, window, cx);
                    }
                    ReaderEvent::Unsubscribe => this.dispatch_action(MailAction::Unsubscribe, cx),
                },
            ),
        ];

        // Event-driven wakeup loop: reacts in <1ms to IMAP IDLE / cache hydrator / avatar
        // updates, with a quiet 500ms fallback tick for Undo countdowns & due snooze expiry.
        let store_poll = store.clone();
        let mut wakeup_rx = store.update(cx, |s, _| s.take_event_wakeup());
        let poll_task = cx.spawn(async move |this, cx| {
            let mut backlog = false;
            loop {
                if backlog {
                    cx.background_executor()
                        .timer(Duration::from_millis(16))
                        .await;
                } else if let Some(rx) = wakeup_rx.as_mut() {
                    let mut timer = cx
                        .background_executor()
                        .timer(Duration::from_millis(UNDO_TICK_INTERVAL_MS))
                        .fuse();
                    let mut wake = rx.next().fuse();
                    futures::select_biased! {
                        item = wake => {
                            if item.is_none() {
                                wakeup_rx = None;
                            } else {
                                for _ in 0..64 { if rx.try_recv().is_err() { break; } }
                            }
                        }
                        _ = timer => {}
                    }
                } else {
                    cx.background_executor()
                        .timer(Duration::from_millis(UNDO_TICK_INTERVAL_MS))
                        .await;
                }
                let alive = this.update(cx, |_, cx| {
                    backlog = store_poll.update(cx, |s, cx| {
                        if s.poll_events() | s.tick_undo() {
                            cx.notify();
                        }
                        s.more_events
                    });
                });
                if alive.is_err() {
                    break;
                }
            }
        });

        let workspace = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            workspace
                .update(cx, |this, cx| {
                    if !this.save_review(cx) {
                        return false;
                    }
                    this.close_popout(cx);
                    true
                })
                .unwrap_or(true)
        });
        let initial_dock = store.read(cx).prefs().composer_dock_mode;
        Self {
            focus_handle,
            shortcuts_focus,
            store,
            nav_rail,
            thread_list,
            thread_reader,
            nav_split_state: cx.new(|_| ResizableState::default()),
            right_split_state: cx.new(|_| ResizableState::default()),
            below_split_state: cx.new(|_| ResizableState::default()),
            composer_below_split_state: cx.new(|_| ResizableState::default()),
            composer_above_split_state: cx.new(|_| ResizableState::default()),
            subscriptions_view: None,
            files_view: None,
            catch_up_view: None,
            active_composer: None,
            composer_dock_mode: initial_dock,
            popout: None,
            popout_size: None,
            minimized: false,
            compose_request: 0,
            campaign_task: None,
            campaign_panel: false,
            overlay: None,
            full_showing_reader: false,
            _poll_task: poll_task,
            _subscriptions: subs,
        }
    }

    fn toggle_focus(&mut self, cx: &mut Context<Self>) {
        self.thread_reader.update(cx, |reader, cx| {
            reader.focused_layout = !reader.focused_layout;
            cx.notify();
        });
        self.full_showing_reader = true;
        cx.notify();
    }

    fn effective_layout(&self, window: &Window, cx: &Context<Self>) -> ResponsiveLayout {
        compute_responsive_layout(
            f32::from(window.viewport_size().width),
            self.store.read(cx).prefs(),
        )
    }

    fn update_store(&self, cx: &mut Context<Self>, f: impl FnOnce(&mut MailStore)) {
        self.store.update(cx, |s, cx| {
            f(s);
            cx.notify();
        });
    }

    fn dispatch_action(&self, action: MailAction, cx: &mut Context<Self>) {
        self.update_store(cx, |s| {
            s.execute_action(action, ActionTarget::Selection);
        });
    }

    fn shortcuts_allowed(&self) -> bool {
        self.overlay.is_none() && self.active_composer.is_none()
    }

    fn dispatch_if_no_overlay(&self, action: MailAction, cx: &mut Context<Self>) {
        if self.shortcuts_allowed() {
            self.dispatch_action(action, cx);
        }
    }

    fn drive_campaign(&mut self, cx: &mut Context<Self>) {
        let Some(run) = self.store.read(cx).active_campaign.as_ref() else {
            return;
        };
        if run.paused || run.cancelled || !run.pending() {
            self.campaign_task = None;
            return;
        }
        if self.campaign_task.is_some() {
            return;
        }
        let id = run.id;
        let store = self.store.clone();
        self.campaign_task = Some(cx.spawn(async move |_, cx| {
            loop {
                let delay = store.update(cx, |s, cx| {
                    if s.active_campaign.as_ref()?.id != id {
                        return None;
                    }
                    let delay = s.dispatch_next_campaign_recipient()?;
                    cx.notify();
                    Some(delay)
                });
                let Some(delay) = delay else {
                    break;
                };
                cx.background_executor()
                    .timer(delay.max(Duration::from_millis(1)))
                    .await;
            }
        }));
    }

    fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pending_id = self.store.read(cx).pending_review_id().map(str::to_owned);
        self.update_store(cx, MailStore::undo_last);
        if self.active_composer.is_none()
            && let Some(id) = pending_id
            && let Some(draft) = self.store.update(cx, |s, _| s.open_agent_draft(&id))
        {
            self.open_compose_draft(draft, window, cx);
        }
    }

    fn save_review(&mut self, cx: &mut Context<Self>) -> bool {
        self.active_composer
            .as_ref()
            .is_none_or(|c| c.update(cx, |view, cx| view.park_draft(cx)))
    }

    fn close_composer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.save_review(cx) {
            return;
        }
        self.dismiss_composer(window, cx);
    }

    fn dismiss_composer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_popout(cx);
        self.minimized = false;
        self.compose_request += 1;
        if self.active_composer.take().is_some() {
            window.focus(&self.focus_handle, cx);
            cx.notify();
        }
    }

    fn close_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay.take().is_some() {
            window.focus(&self.focus_handle, cx);
            cx.notify();
        }
    }

    fn open_shortcuts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.overlay = Some(ActiveOverlay::Shortcuts);
        window.focus(&self.shortcuts_focus, cx);
        cx.notify();
    }

    fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prefs = self.store.read(cx).prefs().clone();
        let palette = cx.new(|cx| CommandPaletteView::new(prefs, window, cx));
        cx.subscribe_in(
            &palette,
            window,
            |this, _, ev: &PaletteEvent, window, cx| match ev {
                PaletteEvent::Close => this.close_overlay(window, cx),
                PaletteEvent::Execute(cmd) => {
                    let cmd = cmd.clone();
                    this.close_overlay(window, cx);
                    this.run_palette_command(cmd, window, cx);
                }
            },
        )
        .detach();
        self.overlay = Some(ActiveOverlay::Palette(palette));
        cx.notify();
    }

    fn open_composer(
        &mut self,
        reply_to: Option<&MessageItem>,
        reply_all: bool,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.compose_request += 1;
        if let Some(original) = reply_to {
            if !original.body_loaded {
                self.update_store(cx, |s| s.compose_error("Full original unavailable. Wait for loading to finish. Encrypted content cannot be quoted."));
                return;
            }
            if let Some(html) = original.html.clone() {
                let mut message = original.clone();
                let request = self.compose_request;
                let revision = self.store.read(cx).selection_version();
                let bg = cx.background_executor().clone();
                cx.spawn_in(window, async move |weak, cx| {
                    message.text = bg
                        .spawn(async move { crate::store::triage::plain_reader_text(&html) })
                        .await;
                    let _ = weak.update_in(cx, |this, window, cx| {
                        if request != this.compose_request
                            || this.store.read(cx).selection_version() != revision
                        {
                            return;
                        }
                        let draft = this.store.update(cx, |s, _| {
                            s.start_compose(Some(&message), reply_all, forward)
                        });
                        this.open_compose_draft(draft, window, cx);
                    });
                })
                .detach();
                return;
            }
        }
        let draft = self
            .store
            .update(cx, |s, _| s.start_compose(reply_to, reply_all, forward));
        self.open_compose_draft(draft, window, cx);
    }

    fn close_popout(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.popout.take() {
            self.popout_size = handle
                .update(cx, |_, window, _| {
                    let size = window.viewport_size();
                    window.remove_window();
                    size
                })
                .ok();
        }
    }

    fn pop_out(&mut self, cx: &mut Context<Self>) {
        let Some(composer) = self.active_composer.clone() else {
            return;
        };
        if self.popout.is_some() {
            return;
        }
        let screen = cx
            .primary_display()
            .map(|d| d.bounds().size)
            .unwrap_or(size(px(1280.), px(820.)));
        let default =
            FloatingComposerRect::initial(screen.width.into(), screen.height.into(), false);
        let mut initial = self
            .popout_size
            .unwrap_or(size(px(default.width), px(default.height)));
        initial.width = initial.width.min(screen.width);
        initial.height = initial.height.min(screen.height);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, initial, cx)),
            window_min_size: Some(size(
                px(380.).min(screen.width),
                px(280.).min(screen.height),
            )),
            is_resizable: true,
            ..Default::default()
        };
        let opening = gpui_kit::open_window(options, cx, move |window, cx| {
            window.set_window_title("Compose · MegaMail");
            let weak = composer.downgrade();
            window.on_window_should_close(cx, move |_, cx| {
                // Closing a detached window returns the same editor to the mailbox.
                weak.update(cx, |_, cx| {
                    cx.emit(ComposerEvent::SetDockMode(ComposerDockMode::DockedBelow))
                })
                .is_err()
            });
            composer.update(cx, |c, cx| c.focus_body(window, cx));
            composer
        });
        let request = self.compose_request;
        cx.spawn(async move |weak, cx| {
            let result = opening.await;
            let mut orphan = result.as_ref().ok().map(|(handle, _)| *handle);
            let _ = weak.update(cx, |this, cx| {
                if this.compose_request != request
                    || this.composer_dock_mode != ComposerDockMode::Floating
                {
                    return;
                }
                match result {
                    Ok((handle, _)) => {
                        this.popout = Some(handle);
                        orphan = None;
                    }
                    Err(err) => {
                        this.composer_dock_mode = ComposerDockMode::DockedBelow;
                        if let Some(view) = &this.active_composer {
                            view.update(cx, |c, cx| {
                                c.set_dock_mode(ComposerDockMode::DockedBelow, cx)
                            });
                        }
                        this.update_store(cx, |s| {
                            s.compose_error(format!("Could not open compose window: {err}"))
                        });
                    }
                }
                cx.notify();
            });
            if let Some(handle) = orphan {
                let _ = handle.update(cx, |_, w, _| w.remove_window());
            }
        })
        .detach();
    }

    fn open_compose_draft(
        &mut self,
        draft: ComposeDraft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.save_review(cx) {
            return;
        }
        let dock_mode = self.store.read(cx).prefs().composer_dock_mode;
        if dock_mode != ComposerDockMode::Floating {
            self.ensure_reader_visible_for_dock(window, cx);
        }
        self.composer_dock_mode = dock_mode;
        self.close_popout(cx);
        self.compose_request += 1;
        self.minimized = false;
        let composer =
            cx.new(|cx| ComposerView::new(draft, dock_mode, self.store.clone(), window, cx));
        cx.subscribe_in(
            &composer,
            window,
            |this, _, ev: &ComposerEvent, window, cx| match ev {
                ComposerEvent::Send(draft, next) => {
                    let draft = draft.clone();
                    this.update_store(cx, |s| s.send_draft(*draft));
                    this.dismiss_composer(window, cx);
                    if let Some(id) = next
                        && let Some(draft) = this.store.update(cx, |s, _| s.open_agent_draft(id))
                    {
                        this.open_compose_draft(draft, window, cx);
                    }
                }
                ComposerEvent::Review(next) => {
                    this.dismiss_composer(window, cx);
                    if let Some(id) = next
                        && let Some(draft) = this.store.update(cx, |s, _| s.open_agent_draft(id))
                    {
                        this.open_compose_draft(draft, window, cx);
                    }
                }
                ComposerEvent::OpenAll => {
                    this.dismiss_composer(window, cx);
                    this.run_palette_command(PaletteCommand::ImportAgentDraftsToMass, window, cx);
                }
                ComposerEvent::Minimize => {
                    if let Some(handle) = this.popout {
                        let _ = handle.update(cx, |_, w, _| w.minimize_window());
                    } else {
                        this.minimized = !this.minimized;
                        if let Some(view) = &this.active_composer {
                            view.update(cx, |v, cx| v.set_minimized(this.minimized, cx));
                        }
                        cx.notify();
                    }
                }
                ComposerEvent::Close => this.close_composer(window, cx),
                ComposerEvent::Discard => this.dismiss_composer(window, cx),
                ComposerEvent::SetDockMode(mode) => {
                    this.composer_dock_mode = *mode;
                    if *mode == ComposerDockMode::Floating {
                        if let Some(view) = &this.active_composer {
                            view.update(cx, |v, cx| v.set_dock_mode(*mode, cx));
                        }
                        this.pop_out(cx);
                    } else {
                        this.close_popout(cx);
                        this.ensure_reader_visible_for_dock(window, cx);
                        if let Some(view) = &this.active_composer {
                            view.update(cx, |v, cx| {
                                v.set_dock_mode(*mode, cx);
                                v.focus_body(window, cx);
                            });
                        }
                    }
                    this.update_store(cx, |s| s.set_composer_dock_mode(*mode));
                    cx.notify();
                }
            },
        )
        .detach();
        self.active_composer = Some(composer);
        if dock_mode == ComposerDockMode::Floating {
            self.pop_out(cx);
        }
        cx.notify();
    }

    fn clear_secondary_views(&mut self, cx: &mut Context<Self>) -> bool {
        let had = self.subscriptions_view.take().is_some()
            | self.files_view.take().is_some()
            | self.catch_up_view.take().is_some();
        if had {
            self.nav_rail.update(cx, |rail, cx| {
                rail.set_subscriptions_active(false, cx);
                rail.set_files_active(false, cx);
                rail.set_catch_up_active(false, cx);
            });
        }
        had
    }

    fn ensure_reader_visible_for_dock(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.clear_secondary_views(cx);
        if self.effective_layout(window, cx).layout == LayoutMode::Full {
            self.full_showing_reader = true;
        }
    }

    fn float_active_composer_if_docked(&mut self, cx: &mut Context<Self>) {
        if let Some(composer) = self.active_composer.clone()
            && self.composer_dock_mode != ComposerDockMode::Floating
        {
            self.composer_dock_mode = ComposerDockMode::Floating;
            self.minimized = false;
            composer.update(cx, |c, cx| {
                c.set_minimized(false, cx);
                c.set_dock_mode(ComposerDockMode::Floating, cx);
            });
            self.pop_out(cx);
        }
    }

    fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let settings = cx.new(|cx| SettingsModal::new(self.store.clone(), window, cx));
        cx.subscribe_in(
            &settings,
            window,
            |this, _, ev: &SettingsEvent, window, cx| {
                if matches!(ev, SettingsEvent::Close) {
                    this.close_overlay(window, cx);
                }
            },
        )
        .detach();
        self.overlay = Some(ActiveOverlay::Settings(settings));
        cx.notify();
    }

    fn open_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let setup = cx.new(|cx| SetupModal::new(self.store.clone(), window, cx));
        cx.subscribe_in(
            &setup,
            window,
            |this, _, ev: &SetupEvent, window, cx| match ev {
                SetupEvent::AccountAdded(msg) => {
                    tracing::info!("{msg}");
                    this.close_overlay(window, cx);
                }
                SetupEvent::Close => this.close_overlay(window, cx),
            },
        )
        .detach();
        self.overlay = Some(ActiveOverlay::Setup(setup));
        cx.notify();
    }

    fn open_catch_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.float_active_composer_if_docked(cx);
        self.subscriptions_view = None;
        self.files_view = None;
        let cu = cx.new(|cx| CatchUpView::new(self.store.clone(), cx));
        cx.subscribe_in(
            &cu,
            window,
            |this, _, ev: &CatchUpEvent, window, cx| match ev {
                CatchUpEvent::Close => {
                    this.clear_secondary_views(cx);
                    cx.notify();
                }
                CatchUpEvent::OpenThread(tid) => {
                    let tid = tid.clone();
                    this.clear_secondary_views(cx);
                    this.update_store(cx, |s| s.open_thread_from_catch_up(&tid));
                    if this.effective_layout(window, cx).layout == LayoutMode::Full {
                        this.full_showing_reader = true;
                    }
                    cx.notify();
                }
                CatchUpEvent::OpenFolder(kind) => {
                    let kind = kind.clone();
                    this.clear_secondary_views(cx);
                    this.full_showing_reader = false;
                    this.update_store(cx, |s| s.select_folder(kind));
                    cx.notify();
                }
                CatchUpEvent::OpenAgentDraft(id) => {
                    if !this.save_review(cx) {
                        return;
                    }
                    let id = id.clone();
                    if let Some(draft) = this.store.update(cx, |s, _| s.open_agent_draft(&id)) {
                        this.open_compose_draft(draft, window, cx);
                    }
                }
                CatchUpEvent::OpenSubscriptions => this.open_subscriptions(window, cx),
            },
        )
        .detach();
        self.catch_up_view = Some(cu);
        self.nav_rail
            .update(cx, |rail, cx| rail.set_catch_up_active(true, cx));
        cx.notify();
    }

    fn open_subscriptions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.float_active_composer_if_docked(cx);
        self.files_view = None;
        self.catch_up_view = None;
        let subs_view = cx.new(|cx| SubscriptionsView::new(self.store.clone(), cx));
        cx.subscribe_in(
            &subs_view,
            window,
            |this, _, ev: &SubscriptionsEvent, _, cx| {
                if matches!(ev, SubscriptionsEvent::Close) {
                    this.subscriptions_view = None;
                    this.nav_rail
                        .update(cx, |rail, cx| rail.set_subscriptions_active(false, cx));
                    cx.notify();
                }
            },
        )
        .detach();
        self.subscriptions_view = Some(subs_view);
        self.nav_rail
            .update(cx, |rail, cx| rail.set_subscriptions_active(true, cx));
        cx.notify();
    }

    fn open_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.float_active_composer_if_docked(cx);
        self.subscriptions_view = None;
        self.catch_up_view = None;
        let fv = cx.new(|cx| FilesView::new(self.store.clone(), window, cx));
        cx.subscribe_in(
            &fv,
            window,
            |this, _, ev: &FilesEvent, window, cx| match ev {
                FilesEvent::Close => {
                    this.files_view = None;
                    this.nav_rail
                        .update(cx, |rail, cx| rail.set_files_active(false, cx));
                    cx.notify();
                }
                FilesEvent::OpenThread(tid) => {
                    let tid = tid.clone();
                    this.files_view = None;
                    this.nav_rail
                        .update(cx, |rail, cx| rail.set_files_active(false, cx));
                    this.update_store(cx, |s| s.open_thread_from_gallery(&tid));
                    if this.effective_layout(window, cx).layout == LayoutMode::Full {
                        this.full_showing_reader = true;
                    }
                    cx.notify();
                }
            },
        )
        .detach();
        self.files_view = Some(fv);
        self.nav_rail
            .update(cx, |rail, cx| rail.set_files_active(true, cx));
        cx.notify();
    }

    fn primary_message(&self, cx: &Context<Self>) -> Option<MessageItem> {
        self.store
            .read(cx)
            .active_detail()
            .and_then(|d| d.messages.get(d.primary_index()?).cloned())
    }

    fn run_palette_command(
        &mut self,
        cmd: PaletteCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(action) = palette_to_mail_action(&cmd) {
            self.dispatch_action(action, cx);
            return;
        }
        match cmd {
            PaletteCommand::Compose => self.open_composer(None, false, false, window, cx),
            PaletteCommand::ComposeMass | PaletteCommand::ImportAgentDraftsToMass => {
                if !self.save_review(cx) {
                    return;
                }
                let draft = self
                    .store
                    .update(cx, |s, _| s.start_compose(None, false, false));
                self.open_compose_draft(draft, window, cx);
                if let Some(c) = &self.active_composer {
                    c.update(cx, |view, cx| {
                        view.enable_mass(
                            matches!(cmd, PaletteCommand::ImportAgentDraftsToMass),
                            window,
                            cx,
                        )
                    });
                }
            }
            PaletteCommand::OpenFirstAgentDraft | PaletteCommand::OpenAgentDraftQueue => {
                if !self.save_review(cx) {
                    return;
                }
                let first_id = self
                    .store
                    .read(cx)
                    .agent_drafts()
                    .iter()
                    .find(|d| !self.store.read(cx).draft_submitted(&d.id))
                    .map(|d| d.id.clone());
                if let Some(id) = first_id
                    && let Some(draft) = self.store.update(cx, |s, _| s.open_agent_draft(&id))
                {
                    self.open_compose_draft(draft, window, cx);
                }
            }
            PaletteCommand::Reply => {
                let m = self.primary_message(cx);
                self.open_composer(m.as_ref(), false, false, window, cx);
            }
            PaletteCommand::ReplyAll => {
                let m = self.primary_message(cx);
                self.open_composer(m.as_ref(), true, false, window, cx);
            }
            PaletteCommand::Forward => {
                let m = self.primary_message(cx);
                self.open_composer(m.as_ref(), false, true, window, cx);
            }
            PaletteCommand::SnoozeNatural(expr) => self.update_store(cx, |s| {
                let _ = s.snooze_selected_natural(&expr);
            }),
            PaletteCommand::RemindNatural(expr) => self.update_store(cx, |s| {
                let _ = s.remind_selected_natural(&expr);
            }),
            PaletteCommand::SortBy(mode) => self.update_store(cx, |s| s.set_sort_mode(mode)),
            PaletteCommand::SweepSender { keep_latest, trash } => {
                let sender = {
                    let s = self.store.read(cx);
                    s.selected_thread_id().and_then(|id| {
                        s.visible_threads()
                            .iter()
                            .find(|t| t.id == id)
                            .map(|t| t.sender_email.clone())
                    })
                };
                if let Some(email) = sender {
                    self.update_store(cx, |s| {
                        s.sweep_sender(&email, keep_latest, trash);
                    });
                }
            }
            PaletteCommand::OpenFiles => self.open_files(window, cx),
            PaletteCommand::OpenFolder(kind) => {
                self.clear_secondary_views(cx);
                self.full_showing_reader = false;
                self.update_store(cx, |s| s.select_folder(kind));
            }
            PaletteCommand::OpenSubscriptions => self.open_subscriptions(window, cx),
            PaletteCommand::CycleLayout => self.update_store(cx, MailStore::cycle_layout),
            PaletteCommand::CycleReaderMode => self.update_store(cx, MailStore::cycle_reader_mode),
            PaletteCommand::ToggleNav => self.update_store(cx, MailStore::toggle_nav_collapsed),
            PaletteCommand::ToggleDarkMode => self.update_store(cx, MailStore::toggle_theme),
            PaletteCommand::SetThemePreset(p) => self.update_store(cx, |s| s.set_theme_preset(p)),
            PaletteCommand::SetDensity(d) => self.update_store(cx, |s| s.set_density(d)),
            PaletteCommand::SetUiScale(sc) => self.update_store(cx, |s| s.set_ui_scale(sc)),
            PaletteCommand::SelectAllVisible => {
                self.update_store(cx, MailStore::select_all_visible)
            }
            PaletteCommand::OpenSettings => self.open_settings(window, cx),
            PaletteCommand::OpenAddAccount => self.open_setup(window, cx),
            PaletteCommand::SyncNow => self.update_store(cx, MailStore::sync_now),
            PaletteCommand::RunAutoOrganize => {
                self.update_store(cx, MailStore::run_auto_organize_now)
            }
            PaletteCommand::Undo => self.undo(window, cx),
            PaletteCommand::ToggleShortcuts => self.open_shortcuts(window, cx),
            _ => {}
        }
    }

    fn move_thread_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        if !self.shortcuts_allowed() {
            return;
        }
        let handled = self
            .thread_list
            .update(cx, |list, cx| list.move_visual_selection(delta, cx));
        if !handled {
            self.update_store(cx, |s| s.move_selection(delta));
            self.thread_list
                .update(cx, |list, cx| list.scroll_selected_into_view(cx));
        }
    }

    fn can_screen_selected(&self, cx: &Context<Self>) -> bool {
        let store = self.store.read(cx);
        let Some(selected_id) = store.selected_thread_id() else {
            return false;
        };
        store.active_split() == SplitKind::Screener
            || store
                .visible_threads()
                .iter()
                .find(|t| t.id == selected_id)
                .is_some_and(|t| t.split == SplitKind::Screener)
    }

    fn run_screener_decision(&mut self, allow: bool, cx: &mut Context<Self>) {
        if self.shortcuts_allowed()
            && self.subscriptions_view.is_none()
            && self.can_screen_selected(cx)
        {
            let action = if allow {
                MailAction::ApproveSender
            } else {
                MailAction::BlockSender
            };
            self.dispatch_action(action, cx);
        }
    }

    fn on_open_thread(&mut self, _: &OpenThread, window: &mut Window, cx: &mut Context<Self>) {
        if self.shortcuts_allowed()
            && self.effective_layout(window, cx).layout == LayoutMode::Full
            && self.store.read(cx).selected_thread_id().is_some()
        {
            self.full_showing_reader = true;
            cx.notify();
        }
    }

    fn on_escape(&mut self, _: &Escape, window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay.is_some() {
            self.close_overlay(window, cx);
        } else if self.active_composer.is_some() {
            self.close_composer(window, cx);
        } else if self.store.read(cx).checked_count() > 0 {
            self.update_store(cx, MailStore::clear_checked);
        } else if self.clear_secondary_views(cx) {
            cx.notify();
        } else if self.thread_reader.read(cx).focused_layout {
            self.toggle_focus(cx);
        } else if self.full_showing_reader {
            self.full_showing_reader = false;
            cx.notify();
        }
    }

    fn render_shortcuts_overlay(
        &self,
        tokens: &S2Tokens,
        reduced: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui_kit::Div> {
        let ws = cx.entity();
        let prefs = self.store.read(cx).prefs().clone();
        let entries: Vec<(&'static str, String)> = crate::views::KEYBIND_SPECS
            .iter()
            .map(|spec| {
                let raw = prefs
                    .effective_shortcut(spec.id, Some(spec.default_key))
                    .unwrap_or_else(|| spec.default_key.to_owned());
                (spec.label, crate::views::display_keystroke(&raw))
            })
            .collect();

        let header = div()
            .w_full()
            .h(px(tokens.toolbar_height()))
            .px(px(tokens.gap_section()))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(tokens.text(TYPE_TITLE_M)))
                    .font_weight(WEIGHT_BOLD)
                    .text_color(tokens.text_primary)
                    .child("Keyboard Shortcuts"),
            )
            .child(
                kit_btn(
                    "shortcuts-close",
                    ButtonTone::Quiet,
                    Some(IconName::Close),
                    None,
                    Some("Close (Esc)"),
                )
                .on_click(move |_, window, cx| {
                    ws.update(cx, |this, cx| this.close_overlay(window, cx))
                }),
            );

        let mut rows = div()
            .w_full()
            .p(px(tokens.gap_group()))
            .flex()
            .flex_col()
            .gap(px(tokens.gap_peer()));
        for (desc, keys) in entries {
            rows = rows.child(
                div()
                    .w_full()
                    .px(px(tokens.gap_group()))
                    .py(px(tokens.gap_bond()))
                    .rounded(px(tokens.radius_md()))
                    .bg(tokens.surface(SurfaceLayer::Layer1))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(tokens.gap_group()))
                    .child(
                        div()
                            .text_size(px(tokens.text(TYPE_DETAIL)))
                            .text_color(tokens.text_secondary)
                            .child(desc),
                    )
                    .child(kbd_hint(tokens, &keys)),
            );
        }

        dialog_shell(
            tokens,
            window,
            &self.shortcuts_focus,
            DialogConfig {
                id: "shortcuts-modal",
                max_w: 480.0,
                max_h: 560.0,
                align: DialogAlign::Center,
                height: DialogHeight::Intrinsic,
                body_mode: DialogBodyMode::Scroll,
                reduced_motion: reduced,
            },
            header,
            rows,
            None,
            cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key == "escape" || ev.keystroke.key == "?" {
                    this.close_overlay(window, cx);
                }
            }),
            cx.listener(|this, _, window, cx| this.close_overlay(window, cx)),
        )
    }
}

impl Focusable for WorkspaceView {
    fn focus_handle(&self, _cx: &gpui_kit::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for WorkspaceView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport_w = f32::from(window.viewport_size().width);
        let viewport_h = f32::from(window.viewport_size().height);
        let (tokens, reduced, mut responsive, undo_banner, delivery_notice) = {
            let store = self.store.read(cx);
            let prefs = store.prefs();
            (
                S2Tokens::from_prefs(window, prefs),
                motion::prefers_reduced(prefs.reduced_motion, cx),
                compute_responsive_layout(viewport_w, prefs),
                store.undo_banner().cloned(),
                store.delivery_notice().cloned(),
            )
        };
        if self.thread_reader.read(cx).focused_layout {
            responsive.layout = LayoutMode::Full;
        }
        tokens.sync_gpui_theme(window, cx);

        let reader_area: AnyElement = match (&self.active_composer, self.composer_dock_mode) {
            (Some(composer), mode) if mode != ComposerDockMode::Floating => {
                if self.minimized {
                    div()
                        .size_full()
                        .flex()
                        .flex_col()
                        .child(div().flex_1().min_h_0().child(self.thread_reader.clone()))
                        .child(div().h(px(42.)).flex_shrink_0().child(composer.clone()))
                        .into_any_element()
                } else {
                    let above = mode == ComposerDockMode::DockedAbove;
                    let state = if above {
                        &self.composer_above_split_state
                    } else {
                        &self.composer_below_split_state
                    };
                    let max = (viewport_h - 100.).clamp(COMPOSER_DOCK_MIN_PX, COMPOSER_DOCK_MAX_PX);
                    let writer = resizable_panel()
                        .size(px(COMPOSER_DOCK_DEFAULT_PX.min(max)))
                        .size_range(px(COMPOSER_DOCK_MIN_PX)..px(max))
                        .fixed()
                        .flex_none()
                        .child(composer.clone());
                    let reader = resizable_panel().child(self.thread_reader.clone());
                    let (first, second) = if above {
                        (writer, reader)
                    } else {
                        (reader, writer)
                    };
                    v_resizable(if above {
                        "workspace-reader-composer-above"
                    } else {
                        "workspace-reader-composer-below"
                    })
                    .with_state(state)
                    .child(first)
                    .child(second)
                    .into_any_element()
                }
            }
            _ => self.thread_reader.clone().into_any_element(),
        };

        let content_pane: AnyElement = if let Some(cu) = &self.catch_up_view {
            div().size_full().child(cu.clone()).into_any_element()
        } else if let Some(subs) = &self.subscriptions_view {
            div().size_full().child(subs.clone()).into_any_element()
        } else if let Some(fv) = &self.files_view {
            div().size_full().child(fv.clone()).into_any_element()
        } else {
            match responsive.layout {
                LayoutMode::Full => {
                    let active: AnyElement = if self.full_showing_reader {
                        reader_area
                    } else {
                        self.thread_list.clone().into_any_element()
                    };
                    div().size_full().child(active).into_any_element()
                }
                LayoutMode::Right => h_resizable("workspace-right-split")
                    .with_state(&self.right_split_state)
                    .child(
                        resizable_panel()
                            .size(px(LIST_PANE_WIDTH_PX))
                            .size_range(px(LIST_PANE_MIN_WIDTH_PX)..px(LIST_PANE_MAX_WIDTH_PX))
                            .fixed()
                            .flex_none()
                            .child(self.thread_list.clone()),
                    )
                    .child(resizable_panel().child(reader_area))
                    .into_any_element(),
                LayoutMode::Below => v_resizable("workspace-below-split")
                    .with_state(&self.below_split_state)
                    .child(
                        resizable_panel()
                            .size(px(LIST_PANE_HEIGHT_BELOW_PX))
                            .size_range(
                                px(LIST_PANE_MIN_HEIGHT_BELOW_PX)
                                    ..px(LIST_PANE_MAX_HEIGHT_BELOW_PX),
                            )
                            .fixed()
                            .flex_none()
                            .child(self.thread_list.clone()),
                    )
                    .child(resizable_panel().child(reader_area))
                    .into_any_element(),
            }
        };

        // Focus and automatic collapse never mutate the saved pane widths.
        let main_shell: AnyElement = if self.thread_reader.read(cx).focused_layout
            && self.files_view.is_none()
            && self.catch_up_view.is_none()
            && self.subscriptions_view.is_none()
        {
            content_pane
        } else if responsive.nav_collapsed {
            div()
                .size_full()
                .flex()
                .flex_row()
                .child(
                    div()
                        .w(px(NAV_RAIL_COLLAPSED_PX))
                        .h_full()
                        .flex_shrink_0()
                        .overflow_hidden()
                        .child(self.nav_rail.clone()),
                )
                .child(div().w(px(1.0)).h_full().flex_shrink_0().bg(tokens.border))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .overflow_hidden()
                        .child(content_pane),
                )
                .into_any_element()
        } else {
            h_resizable("workspace-nav-split")
                .with_state(&self.nav_split_state)
                .child(
                    resizable_panel()
                        .size(px(NAV_RAIL_DEFAULT_PX))
                        .size_range(px(NAV_RAIL_MIN_PX)..px(NAV_RAIL_MAX_PX))
                        .fixed()
                        .flex_none()
                        .child(self.nav_rail.clone()),
                )
                .child(resizable_panel().child(content_pane))
                .into_any_element()
        };

        let campaign_bar = self
            .store
            .read(cx)
            .active_campaign
            .as_ref()
            .filter(|run| {
                !self
                    .active_composer
                    .as_ref()
                    .is_some_and(|c| c.read(cx).is_campaign(&run.draft.id))
            })
            .map(|run| {
                let summary = if self.store.read(cx).is_demo() {
                    format!("Demo · {}", run.summary())
                } else {
                    run.summary()
                };
                let ws = cx.entity();
                let mut bar = surface(&tokens, SurfaceLayer::Elevated)
                    .absolute()
                    .bottom(px(10.))
                    .right(px(24.))
                    .p(px(4.))
                    .rounded(px(tokens.radius_md()))
                    .flex()
                    .flex_col()
                    .child(
                        kit_btn(
                            "campaign-pill",
                            ButtonTone::Secondary,
                            None,
                            Some(&summary),
                            Some("Campaign controls"),
                        )
                        .on_click(move |_, _, cx| {
                            ws.update(cx, |this, cx| {
                                this.campaign_panel = !this.campaign_panel;
                                cx.notify();
                            })
                        }),
                    );
                if self.campaign_panel {
                    bar = bar.child(campaign_controls(run, &self.store, &tokens));
                }
                deferred(bar).with_priority(2)
            });

        let overlay_el: Option<AnyElement> = match &self.overlay {
            Some(ActiveOverlay::Palette(p)) => Some(p.clone().into_any_element()),
            Some(ActiveOverlay::Settings(s)) => Some(s.clone().into_any_element()),
            Some(ActiveOverlay::Setup(s)) => Some(s.clone().into_any_element()),
            Some(ActiveOverlay::Shortcuts) => Some(
                self.render_shortcuts_overlay(&tokens, reduced, window, cx)
                    .into_any_element(),
            ),
            None => None,
        };

        let workspace_undo = cx.entity();
        let store_send_now = self.store.clone();
        let store_dismiss = self.store.clone();
        let store_notice_dismiss = self.store.clone();
        let ws_recover = cx.entity();

        surface(&tokens, SurfaceLayer::Base)
            .id("megamail-workspace")
            .key_context(
                if self.active_composer.is_some()
                    && self.overlay.is_none()
                    && !self.minimized
                    && self.popout.is_none()
                {
                    "Composing"
                } else {
                    "Workspace"
                },
            )
            .size_full()
            .relative()
            .flex()
            .flex_row()
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &NextThread, _, cx| this.move_thread_selection(1, cx)))
            .on_action(
                cx.listener(|this, _: &PrevThread, _, cx| this.move_thread_selection(-1, cx)),
            )
            .on_action(cx.listener(Self::on_open_thread))
            .on_action(cx.listener(|this, _: &BackToList, _, cx| {
                if this.thread_reader.read(cx).focused_layout {
                    this.toggle_focus(cx);
                } else if this.full_showing_reader {
                    this.float_active_composer_if_docked(cx);
                    this.full_showing_reader = false;
                    cx.notify();
                }
            }))
            .on_action(cx.listener(Self::on_escape))
            .on_action(cx.listener(|this, _: &Archive, _, cx| {
                this.dispatch_if_no_overlay(MailAction::Archive, cx)
            }))
            .on_action(cx.listener(|this, _: &Trash, _, cx| {
                this.dispatch_if_no_overlay(MailAction::Trash, cx)
            }))
            .on_action(cx.listener(|this, _: &ToggleStar, _, cx| {
                this.dispatch_if_no_overlay(MailAction::ToggleStar, cx)
            }))
            .on_action(cx.listener(|this, _: &TogglePin, _, cx| {
                this.dispatch_if_no_overlay(MailAction::TogglePin, cx)
            }))
            .on_action(cx.listener(|this, _: &ToggleRead, _, cx| {
                this.dispatch_if_no_overlay(MailAction::ToggleRead, cx)
            }))
            .on_action(cx.listener(|this, _: &Unsubscribe, _, cx| {
                this.dispatch_if_no_overlay(MailAction::Unsubscribe, cx)
            }))
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| {
                if this.shortcuts_allowed() {
                    this.update_store(cx, MailStore::select_all_visible);
                }
            }))
            .on_action(cx.listener(|this, _: &Compose, window, cx| {
                if this.shortcuts_allowed() {
                    this.open_composer(None, false, false, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Reply, window, cx| {
                if this.shortcuts_allowed() {
                    let m = this.primary_message(cx);
                    this.open_composer(m.as_ref(), false, false, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ReplyAll, window, cx| {
                if this.shortcuts_allowed() {
                    let m = this.primary_message(cx);
                    this.open_composer(m.as_ref(), true, false, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Forward, window, cx| {
                if this.shortcuts_allowed() {
                    let m = this.primary_message(cx);
                    this.open_composer(m.as_ref(), false, true, window, cx);
                }
            }))
            .on_action(
                cx.listener(|this, _: &ScreenerAllow, _, cx| this.run_screener_decision(true, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ScreenerBlock, _, cx| this.run_screener_decision(false, cx)),
            )
            .on_action(cx.listener(|this, _: &CycleLayout, _, cx| {
                this.update_store(cx, MailStore::cycle_layout)
            }))
            .on_action(cx.listener(|this, _: &CycleReaderMode, _, cx| {
                if this.shortcuts_allowed() {
                    this.update_store(cx, MailStore::cycle_reader_mode);
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleNav, _, cx| {
                this.update_store(cx, MailStore::toggle_nav_collapsed)
            }))
            .on_action(cx.listener(|this, _: &OpenPalette, window, cx| {
                if matches!(this.overlay, Some(ActiveOverlay::Palette(_))) {
                    this.close_overlay(window, cx);
                } else {
                    this.open_palette(window, cx);
                }
            }))
            .on_action(
                cx.listener(|this, _: &OpenSettings, window, cx| this.open_settings(window, cx)),
            )
            .on_action(cx.listener(|this, _: &FocusSearch, window, cx| {
                if this.shortcuts_allowed() {
                    this.thread_list
                        .update(cx, |list, cx| list.focus_search(window, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &Undo, window, cx| {
                if this.shortcuts_allowed() {
                    this.undo(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleShortcuts, window, cx| {
                if matches!(this.overlay, Some(ActiveOverlay::Shortcuts)) {
                    this.close_overlay(window, cx);
                } else {
                    this.open_shortcuts(window, cx);
                }
            }))
            .on_action(
                cx.listener(|this, _: &SyncNow, _, cx| this.update_store(cx, MailStore::sync_now)),
            )
            .child(main_shell)
            .when_some(campaign_bar, |el, bar| el.child(bar))
            .when_some(undo_banner.clone(), |el, banner| {
                let label = format!("{} ({}s)", banner.label, banner.seconds_left);
                let toast_id = ("undo-toast", banner.id);
                let primary: Option<(&str, ToastActionCallback)> = banner.is_send.then(|| {
                    let sh = store_send_now.clone();
                    (
                        "Send now",
                        Box::new(move |_: &mut Window, cx: &mut gpui_kit::App| {
                            sh.update(cx, |s, cx| {
                                s.send_pending_now();
                                cx.notify();
                            });
                        }) as ToastActionCallback,
                    )
                });
                el.child(
                    deferred(
                        div()
                            .absolute()
                            .left(px(tokens.gap_section()))
                            .bottom(px(tokens.gap_section()))
                            .child(motion::reveal_toast(
                                undo_toast(
                                    &tokens,
                                    &label,
                                    primary,
                                    move |window, cx| {
                                        workspace_undo.update(cx, |this, cx| this.undo(window, cx))
                                    },
                                    move |_, cx| {
                                        store_dismiss.update(cx, |s, cx| {
                                            s.dismiss_undo();
                                            cx.notify();
                                        });
                                    },
                                ),
                                toast_id,
                                reduced,
                            )),
                    )
                    .with_priority(2),
                )
            })
            .when(undo_banner.is_none(), |el| {
                el.when_some(delivery_notice, |el, notice| {
                    let toast_id = ("delivery-toast", notice.id);
                    let (icon, tone_color) = match notice.kind {
                        DeliveryNoticeKind::Sending => (IconName::Send, tokens.accent),
                        DeliveryNoticeKind::Sent => (IconName::ShieldCheck, tokens.positive),
                        DeliveryNoticeKind::Queued => (IconName::Clock, tokens.notice),
                        DeliveryNoticeKind::Failed => (IconName::CircleX, tokens.negative),
                        DeliveryNoticeKind::Unconfirmed => (IconName::TriangleAlert, tokens.notice),
                    };
                    let has_recovery = notice.recoverable_draft.is_some();
                    let action_label = has_recovery.then_some("Reopen draft");
                    let action_cb: Option<ToastActionCallback> = has_recovery.then(|| {
                        let ws = ws_recover.clone();
                        Box::new(move |window: &mut Window, cx: &mut gpui_kit::App| {
                            ws.update(cx, |this, cx| {
                                let draft =
                                    this.store.update(cx, |s, _| s.take_recoverable_draft());
                                if let Some(d) = draft {
                                    this.open_compose_draft(d, window, cx);
                                }
                                cx.notify();
                            });
                        }) as ToastActionCallback
                    });
                    el.child(
                        deferred(
                            div()
                                .absolute()
                                .left(px(tokens.gap_section()))
                                .bottom(px(tokens.gap_section()))
                                .child(motion::reveal_toast(
                                    delivery_notice_toast(
                                        &tokens,
                                        icon,
                                        tone_color,
                                        &notice.message,
                                        action_label,
                                        action_cb,
                                        move |_, cx| {
                                            store_notice_dismiss.update(cx, |s, cx| {
                                                s.dismiss_delivery_notice();
                                                cx.notify();
                                            });
                                        },
                                    ),
                                    toast_id,
                                    reduced,
                                )),
                        )
                        .with_priority(2),
                    )
                })
            })
            .when_some(overlay_el, |el, ov| el.child(ov))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        FULL_LAYOUT_BREAKPOINT_PX, NAV_AUTO_COLLAPSE_BREAKPOINT_PX, ResponsiveLayout,
        compute_responsive_layout,
    };
    use crate::store::{LayoutMode, UserPrefs};

    #[test]
    fn responsive_layout_collapses_cleanly_without_mutating_prefs() {
        let mut prefs = UserPrefs::default();
        prefs.layout = LayoutMode::Right;
        prefs.nav_collapsed = false;

        assert_eq!(
            compute_responsive_layout(1280.0, &prefs),
            ResponsiveLayout {
                nav_collapsed: false,
                layout: LayoutMode::Right,
            }
        );

        assert_eq!(
            compute_responsive_layout(NAV_AUTO_COLLAPSE_BREAKPOINT_PX - 1.0, &prefs),
            ResponsiveLayout {
                nav_collapsed: true,
                layout: LayoutMode::Right,
            }
        );

        assert_eq!(
            compute_responsive_layout(FULL_LAYOUT_BREAKPOINT_PX - 1.0, &prefs),
            ResponsiveLayout {
                nav_collapsed: true,
                layout: LayoutMode::Full,
            }
        );

        // User's saved prefs remain completely untouched.
        assert_eq!(prefs.layout, LayoutMode::Right);
        assert!(!prefs.nav_collapsed);
    }

    #[test]
    fn floating_defaults_and_drag_bounds() {
        use super::FloatingComposerRect;
        let mut rect = FloatingComposerRect::initial(1440., 900., true);
        assert_eq!((rect.width, rect.height), (980., 680.));
        rect.x = -10.;
        rect.y = 400.;
        let clamped = rect.clamped(1280., 800.);
        assert_eq!((clamped.x, clamped.y), (0., 120.));
        let small = clamped.clamped(400., 300.);
        assert_eq!(
            (small.x, small.y, small.width, small.height),
            (0., 0., 400., 300.)
        );
    }
}
