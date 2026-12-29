//! Pure GPU-native email body reader powered by Dioxus Blitz (`Original` HTML with
//! full Stylo CSS + Taffy layout + reversible Auto-Dark-Mode + link hit-testing +
//! native drag-to-select), plus GPUI Kit `TextView` (`Clean` Markdown and selectable `Text`).
//!
//! Runs 100% natively on GPUI Fast (native Wayland on Hyprland, native X11 on X11)
//! without GTK3/WebKitGTK child windows, eliminating XWayland focus stealing and
//! synchronous X11/GTK IPC frame drops.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use futures::StreamExt as _;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use gpui_kit::component::text::TextView;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Bounds, ClipboardItem, Context, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, Pixels, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Task, Window, div, img, px,
};

use crate::store::{ReaderMode, UserPrefs};
use crate::ui::tokens::{
    RADIUS_MD, RADIUS_PILL, RADIUS_SM, S2Tokens, SP_4, SP_8, SP_12, SP_16, SurfaceLayer, TYPE_BODY,
    TYPE_BODY_S, TYPE_DETAIL, ThemeMode, WEIGHT_MEDIUM,
};
use crate::views::blitz_pane::{
    BlitzEmailSurface, BlitzSnapshot, MIN_DOC_WIDTH_CSS, SanitizePolicy, blitz_cache_key,
    invalidate_cached_snapshot, lookup_cached_snapshot, quantize_blitz_width,
    render_blitz_snapshot, sanitize_email_html, strip_tracking_params,
};
use crate::views::open_external_url;

/// Debounce window before re-laying out an active interactive Blitz DOM during continuous
/// window or splitter resizing (cached tiles scale smoothly via GPU in the meantime).
const INTERACTIVE_RESIZE_DEBOUNCE_MS: u64 = 75;

/// Reusable retained email-body view with off-thread async Blitz rendering + byte-weighted
/// LRU GPU tile cache so `J`/`K` navigation never blocks the UI thread (`< 0.05ms` on cache hit).
pub struct HtmlPane {
    html_raw: Option<String>,
    text_body: String,
    clean_markdown: String,
    mode: ReaderMode,
    images_allowed: bool,
    prefs: UserPrefs,
    /// Instant GPU tile snapshot (populated from LRU cache or background Blitz thread).
    snapshot: Option<BlitzSnapshot>,
    /// `doc_revision` that produced `snapshot`, preventing cross-message stale paints/clicks.
    snapshot_doc_rev: u64,
    /// Cache key for the currently displayed or in-flight Blitz snapshot.
    snapshot_key: u64,
    /// Forces a fresh background render after async remote images arrive without blanking tiles.
    force_rerender: bool,
    /// Generation counter canceling superseded off-thread Blitz builds during rapid J/K nav.
    render_gen: u64,
    /// Active off-thread Blitz render task (dropped automatically when superseded).
    _render_task: Option<Task<()>>,
    /// Pending debounced `(width_bucket, scale)` update for interactive Blitz during resize.
    pending_blitz_resize: Option<(f32, f32)>,
    /// Active debounce timer task for interactive Blitz relayout+paint after resize settles.
    _blitz_resize_task: Option<Task<()>>,
    /// Lazily hydrated interactive Blitz DOM (created only on drag-to-select).
    blitz: Option<BlitzEmailSurface>,
    /// Currently hovered `<a href>` URL (from snapshot hitboxes or interactive Blitz).
    hovered_link: Option<String>,
    /// Whether to adapt light emails into dark mode when MegaMail's UI is dark.
    auto_dark_enabled: bool,
    /// Visual zoom multiplier for the Blitz email surface (`0.75..=1.75`).
    zoom: f32,
    /// Measured viewport width of the Blitz surface container (`None` until first layout pass).
    measured_width: Rc<Cell<Option<f32>>>,
    /// Last measured window bounds of the rendered tile column for exact mouse -> CSS mapping.
    surface_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// Ratio `tile_css_w / display_w` matching current proportional tile scaling.
    css_per_display_px: Rc<Cell<f32>>,
    /// Wakeup channel triggered when background remote images finish loading in Blitz.
    net_wakeup_tx: UnboundedSender<()>,
    _net_wakeup_task: Option<Task<()>>,
    /// Press start position (screen-local px) to distinguish a link click from drag selection.
    press_origin: Option<(f32, f32)>,
    /// Last pointer position (screen-local px) processed during active drag selection.
    last_drag_point: Option<(f32, f32)>,
    /// Lazily computed markdown for `TextView::markdown` (only built in Clean mode).
    prepared_markdown: Option<SharedString>,
    /// Lazily computed selectable HTML for `ReaderMode::Text` (only built in Text mode).
    prepared_plain_html: Option<SharedString>,
    /// Monotonic counter so `TextView` IDs and stale-snapshot guards refresh on message switch.
    doc_revision: u64,
}

impl HtmlPane {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let (net_wakeup_tx, mut net_wakeup_rx) = unbounded::<()>();
        let wakeup_task = cx.spawn(async move |this, cx| {
            while net_wakeup_rx.next().await.is_some() {
                // Drain coalesced image arrivals so multiple images trigger one clean repaint.
                while net_wakeup_rx.try_recv().is_ok() {}
                let _ = this.update(cx, |pane, cx| {
                    if pane.snapshot_key != 0 {
                        invalidate_cached_snapshot(pane.snapshot_key);
                        pane.force_rerender = true;
                    }
                    if let Some(blitz) = pane.blitz.as_mut() {
                        blitz.poll_resources_and_repaint();
                    }
                    cx.notify();
                });
            }
        });

        Self {
            html_raw: None,
            text_body: String::new(),
            clean_markdown: String::new(),
            mode: ReaderMode::Original,
            images_allowed: true,
            prefs: UserPrefs::default(),
            snapshot: None,
            snapshot_doc_rev: 0,
            snapshot_key: 0,
            force_rerender: false,
            render_gen: 0,
            _render_task: None,
            pending_blitz_resize: None,
            _blitz_resize_task: None,
            blitz: None,
            hovered_link: None,
            auto_dark_enabled: true,
            zoom: 1.0,
            measured_width: Rc::new(Cell::new(None)),
            surface_bounds: Rc::new(Cell::new(None)),
            css_per_display_px: Rc::new(Cell::new(1.0)),
            net_wakeup_tx,
            _net_wakeup_task: Some(wakeup_task),
            press_origin: None,
            last_drag_point: None,
            prepared_markdown: None,
            prepared_plain_html: None,
            doc_revision: 0,
        }
    }

    /// Update the message body, clean markdown, reader mode, image trust, and prefs.
    /// Zero eager HTML/Markdown work on the UI thread when in Original (Blitz) mode.
    #[allow(clippy::too_many_arguments)]
    pub fn set_content(
        &mut self,
        html: Option<String>,
        text: String,
        clean_markdown: String,
        mode: ReaderMode,
        images_allowed: bool,
        prefs: UserPrefs,
        cx: &mut Context<Self>,
    ) {
        let html_changed = self.html_raw != html || self.images_allowed != images_allowed;
        let text_changed = self.text_body != text;
        let md_changed = self.clean_markdown != clean_markdown || text_changed;
        let mode_changed = self.mode != mode;
        let prefs_changed = self.prefs.dark_mode != prefs.dark_mode
            || self.prefs.theme_preset != prefs.theme_preset
            || self.prefs.density != prefs.density
            || self.prefs.ui_scale != prefs.ui_scale;

        if !html_changed && !text_changed && !md_changed && !mode_changed && !prefs_changed {
            return;
        }

        self.html_raw = html;
        self.text_body = text;
        self.clean_markdown = clean_markdown;
        self.mode = mode;
        self.images_allowed = images_allowed;
        self.prefs = prefs;

        if html_changed || prefs_changed {
            self.blitz = None;
            self.hovered_link = None;
            self.snapshot = None;
            self.snapshot_doc_rev = 0;
            self.snapshot_key = 0;
            self.force_rerender = false;
            self.render_gen = self.render_gen.wrapping_add(1);
            self._render_task = None;
            self.pending_blitz_resize = None;
            self._blitz_resize_task = None;
            self.press_origin = None;
            self.last_drag_point = None;
            self.doc_revision = self.doc_revision.wrapping_add(1);
        }

        if md_changed {
            self.prepared_markdown = None;
            self.doc_revision = self.doc_revision.wrapping_add(1);
        }

        if text_changed {
            self.prepared_plain_html = None;
            self.doc_revision = self.doc_revision.wrapping_add(1);
        }

        cx.notify();
    }

    /// Return the current snapshot only if it belongs to the active message revision and
    /// matches `desired_key` (or an in-flight resize of the same message).
    fn active_snapshot(&self, desired_key: Option<u64>) -> Option<&BlitzSnapshot> {
        let snap = self.snapshot.as_ref()?;
        if self.snapshot_doc_rev != self.doc_revision || self.snapshot_key == 0 {
            return None;
        }
        if let Some(k) = desired_key
            && snap.key != k
            && self.snapshot_key != k
        {
            return None;
        }
        Some(snap)
    }

    fn ensure_prepared_markdown(&mut self) -> SharedString {
        if let Some(md) = &self.prepared_markdown {
            return md.clone();
        }
        let s: SharedString = self.effective_clean_markdown().into();
        self.prepared_markdown = Some(s.clone());
        s
    }

    fn ensure_prepared_plain_html(&mut self) -> SharedString {
        if let Some(h) = &self.prepared_plain_html {
            return h.clone();
        }
        let display = if self.text_body.trim().is_empty() {
            "(No message body)"
        } else {
            self.text_body.as_str()
        };
        let s: SharedString = plain_text_to_selectable_html(display).into();
        self.prepared_plain_html = Some(s.clone());
        s
    }

    /// Lazily hydrate interactive Blitz DOM on drag start while reusing already-rasterized
    /// snapshot tiles so zero Vello CPU tile rasterization occurs during text selection.
    fn hydrate_interactive_blitz_for_drag(
        &mut self,
        scale: f32,
        tokens: &S2Tokens,
        origin_local: (f32, f32),
        current_local: (f32, f32),
    ) -> bool {
        if self.blitz.is_some() {
            return false;
        }
        let Some(raw_html) = self.html_raw.as_deref() else {
            return false;
        };
        let is_dark = tokens.mode == ThemeMode::Dark;
        let dark_adapt = is_dark && self.auto_dark_enabled;
        let measured_w = self
            .measured_width
            .get()
            .unwrap_or(720.0)
            .clamp(MIN_DOC_WIDTH_CSS, 1600.0);
        let width_bucket = quantize_blitz_width(measured_w);
        let existing_tiles = self
            .active_snapshot(None)
            .map(|snap| snap.tiles.clone())
            .unwrap_or_default();
        let mut surface = BlitzEmailSurface::new_for_selection(
            raw_html,
            width_bucket,
            scale,
            self.zoom,
            self.images_allowed,
            dark_adapt,
            tokens.blitz_theme(),
            Some(self.net_wakeup_tx.clone()),
            existing_tiles,
        );
        let (_, _, ratio) = tile_display_metrics(
            surface.render_css_w,
            surface.css_height,
            measured_w,
            surface.content_overflows_x,
        );
        self.css_per_display_px.set(ratio);
        surface.begin_selection(origin_local.0 * ratio, origin_local.1 * ratio);
        surface.extend_selection(current_local.0 * ratio, current_local.1 * ratio);
        self.blitz = Some(surface);
        true
    }

    /// Open the full original HTML email in the user's external browser inside a
    /// strict-CSP, private (`0600`) temporary `.html` document.
    pub fn open_in_browser(&self) {
        let Some(raw) = self.html_raw.as_deref() else {
            return;
        };
        open_html_in_browser(
            raw,
            self.images_allowed,
            self.prefs.dark_mode.unwrap_or(false),
        );
    }

    fn effective_clean_markdown(&self) -> String {
        if !self.clean_markdown.trim().is_empty() {
            return self.clean_markdown.clone();
        }
        if !self.text_body.trim().is_empty() {
            return self.text_body.clone();
        }
        "(No message body)".to_owned()
    }

    fn local_coords(&self, pos: gpui_kit::Point<Pixels>) -> Option<(f32, f32)> {
        let bounds = self.surface_bounds.get()?;
        let lx = f32::from(pos.x - bounds.origin.x);
        let ly = f32::from(pos.y - bounds.origin.y);
        if lx < 0.0 || ly < 0.0 {
            return None;
        }
        Some((lx, ly))
    }

    fn local_to_css(&self, local: (f32, f32)) -> (f32, f32) {
        let ratio = self.css_per_display_px.get();
        (local.0 * ratio, local.1 * ratio)
    }

    pub(super) fn selected_text(&self) -> Option<String> {
        self.blitz.as_ref()?.selected_text()
    }

    fn copy_selected_text(&self, cx: &mut Context<Self>) -> bool {
        if let Some(text) = self.selected_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            return true;
        }
        false
    }

    /// Clear any lingering press/drag state when the left mouse button is not actively held,
    /// preventing stuck drag-selection if a mouse-up occurred outside the pane or window.
    fn clear_drag_if_unpressed(&mut self, pressed_button: Option<MouseButton>) -> bool {
        if pressed_button == Some(MouseButton::Left) {
            return false;
        }
        let had_origin = self.press_origin.take().is_some();
        let had_drag_pt = self.last_drag_point.take().is_some();
        let was_dragging = self.blitz.as_mut().is_some_and(|blitz| {
            let dragging = blitz.is_dragging;
            blitz.end_selection();
            dragging
        });
        had_origin || had_drag_pt || was_dragging
    }
}

impl Render for HtmlPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = S2Tokens::from_prefs(window, &self.prefs);

        match self.mode {
            ReaderMode::Original => {
                if let Some(raw_html) = self.html_raw.as_deref()
                    && !raw_html.trim().is_empty()
                {
                    let is_dark = tokens.mode == ThemeMode::Dark;
                    let dark_adapt = is_dark && self.auto_dark_enabled;
                    let theme = tokens.blitz_theme();
                    let measured_w_opt = self.measured_width.get();
                    let scale = window.scale_factor();
                    let desired_key = measured_w_opt.map(|measured_w| {
                        let width = measured_w.clamp(MIN_DOC_WIDTH_CSS, 1600.0);
                        blitz_cache_key(
                            raw_html,
                            width,
                            scale,
                            self.zoom,
                            self.images_allowed,
                            dark_adapt,
                            theme,
                        )
                    });

                    // Defer the initial Blitz raster until the container's real width has been
                    // measured on screen so frame 1 never wastes a throwaway 720px render.
                    if let (Some(measured_w), Some(key)) = (measured_w_opt, desired_key) {
                        let width = measured_w.clamp(MIN_DOC_WIDTH_CSS, 1600.0);
                        let width_bucket = quantize_blitz_width(width);
                        if let Some(blitz) = self.blitz.as_mut() {
                            if blitz.needs_appearance_update(self.zoom, dark_adapt, theme) {
                                // Explicit zoom/theme/dark toggle applies immediately.
                                self.pending_blitz_resize = None;
                                self._blitz_resize_task = None;
                                blitz.update_presentation(
                                    width_bucket,
                                    scale,
                                    self.zoom,
                                    dark_adapt,
                                    theme,
                                );
                            } else if blitz.needs_resize_update(width_bucket, scale) {
                                // Continuous window/splitter resize: paint smoothly scaled
                                // cached tiles immediately and debounce synchronous relayout+paint.
                                let target = (width_bucket, scale);
                                let already_scheduled =
                                    self.pending_blitz_resize.is_some_and(|(pw, ps)| {
                                        (pw - width_bucket).abs() < 0.5
                                            && (ps - scale).abs() < 0.005
                                    });
                                if !already_scheduled {
                                    self.pending_blitz_resize = Some(target);
                                    let req_doc_rev = self.doc_revision;
                                    let zoom = self.zoom;
                                    let bg = cx.background_executor().clone();
                                    self._blitz_resize_task =
                                        Some(cx.spawn(async move |this, cx| {
                                            bg.timer(Duration::from_millis(
                                                INTERACTIVE_RESIZE_DEBOUNCE_MS,
                                            ))
                                            .await;
                                            let _ = this.update(cx, |pane, cx| {
                                                if pane.doc_revision == req_doc_rev
                                                    && pane.pending_blitz_resize.is_some_and(
                                                        |(pw, ps)| {
                                                            (pw - width_bucket).abs() < 0.5
                                                                && (ps - scale).abs() < 0.005
                                                        },
                                                    )
                                                {
                                                    pane.pending_blitz_resize = None;
                                                    if let Some(blitz) = pane.blitz.as_mut() {
                                                        blitz.update_presentation(
                                                            width_bucket,
                                                            scale,
                                                            zoom,
                                                            dark_adapt,
                                                            theme,
                                                        );
                                                    }
                                                    cx.notify();
                                                }
                                            });
                                        }));
                                }
                            } else {
                                self.pending_blitz_resize = None;
                                self._blitz_resize_task = None;
                            }
                        } else if self.snapshot_key != key || self.force_rerender {
                            self.snapshot_key = key;
                            self.force_rerender = false;
                            if let Some(cached) = lookup_cached_snapshot(key) {
                                // < 0.05ms instant LRU GPU tile hit!
                                self.snapshot = Some(cached);
                                self.snapshot_doc_rev = self.doc_revision;
                                self._render_task = None;
                            } else {
                                // Off-thread async Blitz render (0ms UI frame block).
                                self.render_gen = self.render_gen.wrapping_add(1);
                                let req_gen = self.render_gen;
                                let req_doc_rev = self.doc_revision;
                                let html_owned = raw_html.to_owned();
                                let zoom = self.zoom;
                                let images_allowed = self.images_allowed;
                                let wakeup_tx = self.net_wakeup_tx.clone();
                                let bg = cx.background_executor().clone();
                                self._render_task = Some(cx.spawn(async move |this, cx| {
                                    let snap = bg
                                        .spawn(async move {
                                            render_blitz_snapshot(
                                                &html_owned,
                                                width,
                                                scale,
                                                zoom,
                                                images_allowed,
                                                dark_adapt,
                                                theme,
                                                Some(wakeup_tx),
                                            )
                                        })
                                        .await;
                                    let _ = this.update(cx, |pane, cx| {
                                        if pane.render_gen == req_gen
                                            && pane.snapshot_key == key
                                            && pane.doc_revision == req_doc_rev
                                        {
                                            pane.snapshot = Some(snap);
                                            pane.snapshot_doc_rev = req_doc_rev;
                                            cx.notify();
                                        }
                                    });
                                }));
                            }
                        }
                    }

                    let entity = cx.entity().clone();
                    let hovered_link = self
                        .blitz
                        .as_ref()
                        .and_then(|b| b.hovered_link.clone())
                        .or_else(|| self.hovered_link.clone());
                    let has_selection = self
                        .blitz
                        .as_ref()
                        .and_then(|b| b.selected_text())
                        .is_some();
                    let selection_rects = self
                        .blitz
                        .as_ref()
                        .map(|b| b.selection_rects.clone())
                        .unwrap_or_default();
                    let (tiles, content_overflows_x) = if let Some(blitz) = self.blitz.as_ref() {
                        (blitz.tiles.clone(), blitz.content_overflows_x)
                    } else if let Some(snap) = self.active_snapshot(desired_key) {
                        (snap.tiles.clone(), snap.content_overflows_x)
                    } else {
                        (Vec::new(), false)
                    };

                    let measured_for_scale = measured_w_opt.unwrap_or(0.0);
                    let first_tile_css_w = tiles.first().map(|t| t.css_w).unwrap_or(0.0);
                    let first_tile_css_h = tiles.first().map(|t| t.css_h).unwrap_or(0.0);
                    let (display_w, _, css_per_display_px) = tile_display_metrics(
                        first_tile_css_w,
                        first_tile_css_h,
                        measured_for_scale,
                        content_overflows_x,
                    );
                    self.css_per_display_px.set(css_per_display_px);
                    let needs_h_scroll = content_overflows_x
                        && measured_for_scale > 0.0
                        && first_tile_css_w > measured_for_scale + 1.0;

                    let zoom_pct = (self.zoom * 100.0).round() as i32;
                    let controls_bar = div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(SP_8))
                        .px(px(SP_12))
                        .py(px(SP_4))
                        .border_b_1()
                        .border_color(tokens.border)
                        .bg(tokens.surface(SurfaceLayer::Layer1))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(SP_8))
                                .text_size(px(TYPE_DETAIL))
                                .text_color(tokens.text_secondary)
                                .when(is_dark, |row| {
                                    let e = entity.clone();
                                    let active = self.auto_dark_enabled;
                                    row.child(
                                        div()
                                            .id("blitz-auto-dark-toggle")
                                            .cursor_pointer()
                                            .px(px(SP_8))
                                            .py(px(2.0))
                                            .rounded(px(RADIUS_PILL))
                                            .border_1()
                                            .border_color(if active {
                                                tokens.accent
                                            } else {
                                                tokens.border
                                            })
                                            .bg(if active {
                                                tokens.accent_soft
                                            } else {
                                                tokens.surface(SurfaceLayer::Layer2)
                                            })
                                            .text_color(if active {
                                                tokens.accent
                                            } else {
                                                tokens.text_secondary
                                            })
                                            .font_weight(WEIGHT_MEDIUM)
                                            .on_click(move |_, _, cx| {
                                                e.update(cx, |pane, cx| {
                                                    pane.auto_dark_enabled =
                                                        !pane.auto_dark_enabled;
                                                    cx.notify();
                                                });
                                            })
                                            .child(if active {
                                                "Auto Dark"
                                            } else {
                                                "Original Light"
                                            }),
                                    )
                                })
                                .when(has_selection, |row| {
                                    let e = entity.clone();
                                    row.child(
                                        div()
                                            .id("blitz-copy-sel")
                                            .cursor_pointer()
                                            .px(px(SP_8))
                                            .py(px(2.0))
                                            .rounded(px(RADIUS_PILL))
                                            .bg(tokens.accent)
                                            .text_color(tokens.on_accent)
                                            .font_weight(WEIGHT_MEDIUM)
                                            .on_click(move |_, _, cx| {
                                                e.update(cx, |pane, cx| {
                                                    pane.copy_selected_text(cx);
                                                });
                                            })
                                            .child("Copy Selection"),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(SP_4))
                                .text_size(px(TYPE_DETAIL))
                                .text_color(tokens.text_secondary)
                                .child({
                                    let e = entity.clone();
                                    div()
                                        .id("blitz-zoom-out")
                                        .cursor_pointer()
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded(px(RADIUS_SM))
                                        .hover(|s| s.bg(tokens.hover_bg))
                                        .on_click(move |_, _, cx| {
                                            e.update(cx, |pane, cx| {
                                                pane.zoom = (pane.zoom - 0.1).clamp(0.7, 1.8);
                                                cx.notify();
                                            });
                                        })
                                        .child("-")
                                })
                                .child({
                                    let e = entity.clone();
                                    div()
                                        .id("blitz-zoom-reset")
                                        .cursor_pointer()
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded(px(RADIUS_SM))
                                        .hover(|s| s.bg(tokens.hover_bg))
                                        .on_click(move |_, _, cx| {
                                            e.update(cx, |pane, cx| {
                                                pane.zoom = 1.0;
                                                cx.notify();
                                            });
                                        })
                                        .child(format!("{zoom_pct}%"))
                                })
                                .child({
                                    let e = entity.clone();
                                    div()
                                        .id("blitz-zoom-in")
                                        .cursor_pointer()
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded(px(RADIUS_SM))
                                        .hover(|s| s.bg(tokens.hover_bg))
                                        .on_click(move |_, _, cx| {
                                            e.update(cx, |pane, cx| {
                                                pane.zoom = (pane.zoom + 0.1).clamp(0.7, 1.8);
                                                cx.notify();
                                            });
                                        })
                                        .child("+")
                                }),
                        );

                    let bounds_cell = self.surface_bounds.clone();
                    let width_cell = self.measured_width.clone();
                    let entity_resize = entity.clone();
                    let entity_down = entity.clone();
                    let entity_move = entity.clone();
                    let entity_up = entity.clone();
                    let entity_up_out = entity.clone();
                    let entity_key = entity.clone();

                    let mut surface_div = div()
                        .id(("blitz-email-surface", self.doc_revision))
                        .w_full()
                        .flex()
                        .flex_col()
                        .when(needs_h_scroll, |s| s.overflow_x_scroll())
                        .when(!needs_h_scroll, |s| s.overflow_hidden())
                        .on_key_down(move |ev, _, cx| {
                            if (ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform)
                                && ev.keystroke.key.eq_ignore_ascii_case("c")
                            {
                                entity_key.update(cx, |pane, cx| {
                                    pane.copy_selected_text(cx);
                                });
                            } else if ev.keystroke.key.eq_ignore_ascii_case("escape") {
                                entity_key.update(cx, |pane, cx| {
                                    if let Some(blitz) = pane.blitz.as_mut() {
                                        blitz.clear_selection();
                                        cx.notify();
                                    }
                                });
                            }
                        })
                        .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, _, cx| {
                            entity_down.update(cx, |pane, cx| {
                                if let Some((lx, ly)) = pane.local_coords(ev.position) {
                                    pane.press_origin = Some((lx, ly));
                                    pane.last_drag_point = Some((lx, ly));
                                    // Defer interactive Blitz DOM creation unless user drags >= 5px
                                    // (instant link clicks use zero-cost snapshot hitboxes!).
                                    let (css_x, css_y) = pane.local_to_css((lx, ly));
                                    if let Some(blitz) = pane.blitz.as_mut()
                                        && blitz.begin_selection(css_x, css_y)
                                    {
                                        cx.notify();
                                    }
                                }
                            });
                        })
                        .on_mouse_move(move |ev: &MouseMoveEvent, window, cx| {
                            let scale_now = window.scale_factor();
                            let pressed_button = ev.pressed_button;
                            let left_pressed = pressed_button == Some(MouseButton::Left);
                            entity_move.update(cx, |pane, cx| {
                                let mut changed = pane.clear_drag_if_unpressed(pressed_button);
                                if let Some((lx, ly)) = pane.local_coords(ev.position) {
                                    // Lazily hydrate interactive Blitz DOM ONLY when actively dragging with left button.
                                    if left_pressed
                                        && let Some((ox, oy)) = pane.press_origin
                                        && pane.blitz.is_none()
                                        && ((lx - ox).powi(2) + (ly - oy).powi(2)).sqrt() >= 5.0
                                    {
                                        let t = S2Tokens::from_prefs(window, &pane.prefs);
                                        if pane.hydrate_interactive_blitz_for_drag(
                                            scale_now,
                                            &t,
                                            (ox, oy),
                                            (lx, ly),
                                        ) {
                                            pane.last_drag_point = Some((lx, ly));
                                            changed = true;
                                        }
                                    } else if left_pressed
                                        && pane.blitz.as_ref().is_some_and(|b| b.is_dragging)
                                    {
                                        // Coalesce sub-pixel pointer jitter (< 1.0px) while dragging.
                                        if let Some((px_x, px_y)) = pane.last_drag_point
                                            && ((lx - px_x).powi(2) + (ly - px_y).powi(2)).sqrt()
                                                < 1.0
                                        {
                                            return;
                                        }
                                        pane.last_drag_point = Some((lx, ly));
                                        let (css_x, css_y) = pane.local_to_css((lx, ly));
                                        if let Some(blitz) = pane.blitz.as_mut()
                                            && blitz.extend_selection(css_x, css_y)
                                        {
                                            changed = true;
                                        }
                                    } else {
                                        let (css_x, css_y) = pane.local_to_css((lx, ly));
                                        if let Some(blitz) = pane.blitz.as_mut() {
                                            let link = blitz.link_at(css_x, css_y);
                                            if blitz.hovered_link != link {
                                                blitz.hovered_link = link;
                                                changed = true;
                                            }
                                        } else if let Some(snap) = pane.active_snapshot(None) {
                                            let link = snap.link_at(css_x, css_y);
                                            if pane.hovered_link != link {
                                                pane.hovered_link = link;
                                                changed = true;
                                            }
                                        } else if pane.hovered_link.is_some() {
                                            pane.hovered_link = None;
                                            changed = true;
                                        }
                                    }
                                }
                                if changed {
                                    cx.notify();
                                }
                            });
                        })
                        .on_mouse_up(MouseButton::Left, move |ev: &MouseUpEvent, _, cx| {
                            entity_up.update(cx, |pane, cx| {
                                let origin = pane.press_origin.take();
                                pane.last_drag_point = None;
                                let local = pane.local_coords(ev.position);
                                let mut clicked_link: Option<String> = None;
                                let css_local = local.map(|pt| pane.local_to_css(pt));
                                if let Some(blitz) = pane.blitz.as_mut() {
                                    blitz.end_selection();
                                    if let (
                                        Some((ox, oy)),
                                        Some((lx, ly)),
                                        Some((cx_css, cy_css)),
                                    ) = (origin, local, css_local)
                                    {
                                        let dist = ((lx - ox).powi(2) + (ly - oy).powi(2)).sqrt();
                                        if dist < 5.0 {
                                            clicked_link = blitz.link_at(cx_css, cy_css);
                                        }
                                    }
                                } else if let (
                                    Some((ox, oy)),
                                    Some((lx, ly)),
                                    Some((cx_css, cy_css)),
                                ) = (origin, local, css_local)
                                {
                                    let dist = ((lx - ox).powi(2) + (ly - oy).powi(2)).sqrt();
                                    if dist < 5.0 {
                                        clicked_link = pane
                                            .active_snapshot(None)
                                            .and_then(|s| s.link_at(cx_css, cy_css));
                                    }
                                }
                                if let Some(url) = clicked_link {
                                    let clean_url = strip_tracking_params(&url);
                                    open_external_url(&clean_url);
                                }
                                cx.notify();
                            });
                        })
                        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                            entity_up_out.update(cx, |pane, cx| {
                                if pane.clear_drag_if_unpressed(None) {
                                    cx.notify();
                                }
                            });
                        });

                    if hovered_link.is_some() {
                        surface_div = surface_div.cursor_pointer();
                    }

                    let selection_bg = tokens.accent.opacity(0.28);
                    let inv_css_per_px = if css_per_display_px > 0.0 {
                        1.0 / css_per_display_px
                    } else {
                        1.0
                    };
                    let tiles_inner = div()
                        .relative()
                        .min_h(px(48.0))
                        .flex()
                        .flex_col()
                        .when(needs_h_scroll && display_w > 0.0, |d| d.w(px(display_w)))
                        .when(!needs_h_scroll, |d| d.w_full())
                        .children(tiles.into_iter().map(|tile| {
                            let (tw, th, _) = tile_display_metrics(
                                tile.css_w,
                                tile.css_h,
                                measured_for_scale,
                                content_overflows_x,
                            );
                            img(tile.image).w(px(tw)).h(px(th))
                        }))
                        .children(selection_rects.into_iter().map(|r| {
                            div()
                                .absolute()
                                .left(px(r.x * inv_css_per_px))
                                .top(px(r.y * inv_css_per_px))
                                .w(px(r.w * inv_css_per_px))
                                .h(px(r.h * inv_css_per_px))
                                .rounded(px(2.0))
                                .bg(selection_bg)
                        }));

                    let tiles_column = div()
                        .w_full()
                        .on_children_prepainted(move |children_bounds, _, _| {
                            if let Some(first) = children_bounds.first() {
                                bounds_cell.set(Some(*first));
                            }
                        })
                        .child(tiles_inner);

                    let measured_surface = div()
                        .w_full()
                        .on_children_prepainted(move |children_bounds, window, _| {
                            if let Some(first) = children_bounds.first() {
                                let w = f32::from(first.size.width);
                                if w >= 64.0 {
                                    let changed = match width_cell.get() {
                                        None => true,
                                        Some(prev) => (w - prev).abs() > 1.0,
                                    };
                                    if changed {
                                        width_cell.set(Some(w));
                                        // Invalidate after paint, once the new pane belongs to its window.
                                        let pane = entity_resize.clone();
                                        window.on_next_frame(move |_, cx| {
                                            pane.update(cx, |_, cx| cx.notify())
                                        });
                                    }
                                }
                            }
                        })
                        .child(surface_div.child(tiles_column));

                    let mut wrapper = div()
                        .w_full()
                        .rounded(px(RADIUS_MD))
                        .overflow_hidden()
                        .border_1()
                        .border_color(tokens.border)
                        .bg(if dark_adapt {
                            tokens.surface(SurfaceLayer::Layer2)
                        } else {
                            tokens.surface(SurfaceLayer::Layer1)
                        })
                        .flex()
                        .flex_col()
                        .child(controls_bar)
                        .child(measured_surface);

                    if let Some(url) = hovered_link {
                        let clean_preview = strip_tracking_params(&url);
                        let short = if clean_preview.len() > 88 {
                            format!("{}…", &clean_preview[..88])
                        } else {
                            clean_preview
                        };
                        wrapper = wrapper.child(
                            div()
                                .w_full()
                                .px(px(SP_12))
                                .py(px(SP_4))
                                .border_t_1()
                                .border_color(tokens.border)
                                .bg(tokens.surface(SurfaceLayer::Layer1))
                                .text_size(px(TYPE_DETAIL))
                                .text_color(tokens.accent)
                                .truncate()
                                .child(short),
                        );
                    }

                    wrapper
                } else {
                    let plain_html = self.ensure_prepared_plain_html();
                    render_selectable_plain_text(&tokens, self.doc_revision, plain_html)
                }
            }
            ReaderMode::Clean => {
                let md = self.ensure_prepared_markdown();
                div()
                    .w_full()
                    .p(px(tokens.sp(SP_16)))
                    .rounded(px(RADIUS_MD))
                    .bg(tokens.surface(SurfaceLayer::Layer2))
                    .child(
                        div()
                            .w_full()
                            .max_w(px(tokens.reader_max_w()))
                            .mx_auto()
                            .text_color(tokens.text_primary)
                            .text_size(px(tokens.text(TYPE_BODY)))
                            .child(
                                TextView::markdown(("email-clean-md", self.doc_revision), md)
                                    .selectable(true)
                                    .scrollable(false),
                            ),
                    )
            }
            ReaderMode::Text => {
                let plain_html = self.ensure_prepared_plain_html();
                render_selectable_plain_text(&tokens, self.doc_revision, plain_html)
            }
        }
    }
}

/// Compute rendered tile display `(width, height, css_per_display_px)` so 16px-bucketed
/// tiles scale smoothly to fit the measured viewport while preserving exact CSS coordinate
/// mapping (`tile_css_w / display_w`). Only allows 1:1 horizontal overflow when the document
/// genuinely exceeds viewport width.
#[must_use]
pub fn tile_display_metrics(
    tile_css_w: f32,
    tile_css_h: f32,
    measured_w: f32,
    content_overflows_x: bool,
) -> (f32, f32, f32) {
    if tile_css_w <= 0.0 || measured_w <= 0.0 {
        return (tile_css_w.max(0.0), tile_css_h.max(0.0), 1.0);
    }
    let display_w = if content_overflows_x && tile_css_w > measured_w + 1.0 {
        tile_css_w
    } else {
        measured_w
    };
    let visual_scale = display_w / tile_css_w;
    let display_h = tile_css_h * visual_scale;
    let css_per_display_px = tile_css_w / display_w;
    (display_w, display_h, css_per_display_px)
}

fn render_selectable_plain_text(
    tokens: &S2Tokens,
    revision: u64,
    plain_html: SharedString,
) -> gpui_kit::Div {
    div()
        .w_full()
        .p(px(tokens.sp(SP_16)))
        .rounded(px(RADIUS_MD))
        .bg(tokens.surface(SurfaceLayer::Layer2))
        .child(
            div()
                .w_full()
                .max_w(px(tokens.reader_max_w()))
                .mx_auto()
                .text_color(tokens.text_primary)
                .text_size(px(tokens.text(TYPE_BODY_S)))
                .child(
                    TextView::html(("email-plain-text", revision), plain_html)
                        .selectable(true)
                        .scrollable(false),
                ),
        )
}

/// Convert plain text into clean, safely escaped HTML paragraphs & blockquotes so
/// `ReaderMode::Text` supports native click-drag text selection and `Ctrl+C` copy.
pub fn plain_text_to_selectable_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 64);
    let mut in_p = false;
    let mut in_quote = false;

    let close_blocks = |out: &mut String, in_p: &mut bool, in_quote: &mut bool| {
        if *in_p {
            out.push_str("</p>");
            *in_p = false;
        }
        if *in_quote {
            out.push_str("</blockquote>");
            *in_quote = false;
        }
    };

    for raw_line in text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            close_blocks(&mut out, &mut in_p, &mut in_quote);
            continue;
        }
        if raw_line.trim_start().starts_with('>') {
            if in_p {
                out.push_str("</p>");
                in_p = false;
            }
            if !in_quote {
                out.push_str("<blockquote>");
                in_quote = true;
            } else {
                out.push_str("<br>");
            }
            let stripped = raw_line.trim_start().trim_start_matches('>').trim_start();
            push_escaped_html(&mut out, stripped);
        } else {
            if in_quote {
                out.push_str("</blockquote>");
                in_quote = false;
            }
            if !in_p {
                out.push_str("<p>");
                in_p = true;
            } else {
                out.push_str("<br>");
            }
            push_escaped_html(&mut out, raw_line);
        }
    }
    close_blocks(&mut out, &mut in_p, &mut in_quote);
    if out.is_empty() {
        "<p>(No message body)</p>".to_owned()
    } else {
        out
    }
}

fn push_escaped_html(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
}

/// Write a sanitized CSP-hardened HTML email preview to a private temp file and open it
/// in the system web browser.
pub fn open_html_in_browser(raw: &str, images_allowed: bool, dark_mode: bool) {
    let doc = wrap_email_html(raw, images_allowed, dark_mode);
    let hash = fnv1a64(doc.as_bytes());
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let path = base.join(format!("megamail-preview-{hash:016x}.html"));
    if megamail_core::config::write_private_file(&path, &doc).is_ok() {
        let url = format!("file://{}", path.display());
        open_external_url(&url);
    }
}

/// Wrap incoming email HTML with a strict CSP and Spectrum 2 responsive stylesheet
/// (used for "Open in Browser" export).
pub fn wrap_email_html(raw: &str, images_allowed: bool, dark_mode: bool) -> String {
    let cleaned = sanitize_email_html(raw, SanitizePolicy::ExternalBrowser { images_allowed });
    let img_src = if images_allowed {
        "data: cid: https: http:"
    } else {
        "data: cid:"
    };
    let csp = format!(
        "default-src 'none'; style-src 'unsafe-inline'; img-src {img_src}; font-src data:;"
    );

    let lower = cleaned.to_ascii_lowercase();
    let has_authored_layout = lower.contains("<table")
        || lower.contains("bgcolor")
        || lower.contains("background-color")
        || lower.contains("background:")
        || lower.contains("<style");
    let effective_dark = dark_mode && !has_authored_layout;

    let (bg, card_bg, fg, muted, border, link, thumb, scheme) = if effective_dark {
        (
            "#242424", "#2C2C2C", "#EBEBEB", "#9A9A9A", "#393939", "#4F92FF", "#494949", "dark",
        )
    } else {
        (
            "#FFFFFF", "#F8F8F8", "#1D1D1F", "#636363", "#E1E1E1", "#1473E6", "#C6C6C6", "light",
        )
    };

    format!(
        "<!doctype html><html><head>\
         <meta charset=\"utf-8\">\
         <meta name=\"color-scheme\" content=\"{scheme}\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{csp}\">\
         <style>\
         :root {{ color-scheme: {scheme}; }}\
         * {{ box-sizing: border-box; }}\
         html, body {{ margin: 0; padding: 16px 20px; background: {bg}; color: {fg}; \
           font-family: -apple-system, BlinkMacSystemFont, 'Inter', 'Segoe UI', system-ui, sans-serif; \
           font-size: 14px; line-height: 1.58; word-break: break-word; overflow-wrap: anywhere; \
           -webkit-font-smoothing: antialiased; }}\
         body > * {{ max-width: 100%; }}\
         p {{ margin: 0 0 10px 0; }}\
         h1, h2, h3, h4 {{ margin: 16px 0 8px 0; line-height: 1.3; font-weight: 600; }}\
         img {{ max-width: 100%; height: auto; border-radius: 6px; }}\
         a {{ color: {link}; text-decoration: none; }}\
         a:hover {{ text-decoration: underline; }}\
         blockquote {{ margin: 12px 0; padding: 6px 14px; border-left: 3px solid {border}; \
           background: {card_bg}; border-radius: 0 6px 6px 0; color: {muted}; }}\
         pre, code {{ font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: 12.5px; }}\
         code {{ padding: 1px 5px; border-radius: 4px; background: {card_bg}; }}\
         pre {{ padding: 12px 14px; border-radius: 8px; overflow-x: auto; background: {card_bg}; border: 1px solid {border}; }}\
         pre code {{ padding: 0; background: transparent; }}\
         table {{ max-width: 100%; border-collapse: collapse; }}\
         hr {{ border: 0; border-top: 1px solid {border}; margin: 16px 0; }}\
         ::-webkit-scrollbar {{ width: 8px; height: 8px; }}\
         ::-webkit-scrollbar-track {{ background: transparent; }}\
         ::-webkit-scrollbar-thumb {{ background: {thumb}; border-radius: 4px; }}\
         </style></head><body>{cleaned}</body></html>"
    )
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_test_pane() -> HtmlPane {
        let (tx, _rx) = unbounded();
        HtmlPane {
            html_raw: None,
            text_body: "plain fallback".to_owned(),
            clean_markdown: String::new(),
            mode: ReaderMode::Original,
            images_allowed: true,
            prefs: UserPrefs::default(),
            snapshot: None,
            snapshot_doc_rev: 0,
            snapshot_key: 0,
            force_rerender: false,
            render_gen: 0,
            _render_task: None,
            pending_blitz_resize: None,
            _blitz_resize_task: None,
            blitz: None,
            hovered_link: None,
            auto_dark_enabled: true,
            zoom: 1.0,
            measured_width: Rc::new(Cell::new(None)),
            surface_bounds: Rc::new(Cell::new(None)),
            css_per_display_px: Rc::new(Cell::new(1.0)),
            net_wakeup_tx: tx,
            _net_wakeup_task: None,
            press_origin: None,
            last_drag_point: None,
            prepared_markdown: None,
            prepared_plain_html: None,
            doc_revision: 1,
        }
    }

    #[test]
    fn sanitize_removes_scripts_and_iframes() {
        let dirty = "<p>Hello</p><script>alert(1)</script><iframe src=\"x\"></iframe><p>World</p>";
        let clean = sanitize_email_html(
            dirty,
            SanitizePolicy::ExternalBrowser {
                images_allowed: true,
            },
        );
        assert_eq!(clean, "<p>Hello</p><p>World</p>");
    }

    #[test]
    fn sanitize_strips_event_handlers_and_javascript_urls() {
        let dirty = concat!(
            "<img src=\"x\" onerror=\"alert(1)\" alt=\"pic\">",
            "<div ONCLICK = 'evil()' onload=bad()>Hi</div>",
            "<a href=\"javascript:alert(2)\">Click</a>",
            "<a href=\"  VbScRiPt:msgbox(1)\">VB</a>",
            "<img src=\"java\tscript:alert(3)\" />",
            "<a href=\"https://example.com/café\">Safe</a>",
        );
        let clean = sanitize_email_html(
            dirty,
            SanitizePolicy::ExternalBrowser {
                images_allowed: false,
            },
        );
        let lower = clean.to_ascii_lowercase();
        assert!(!lower.contains("onerror="), "clean was: {clean}");
        assert!(!lower.contains("onclick"), "clean was: {clean}");
        assert!(!lower.contains("onload"), "clean was: {clean}");
        assert!(!lower.contains("javascript:"), "clean was: {clean}");
        assert!(!lower.contains("vbscript:"), "clean was: {clean}");
        assert!(clean.contains("alt=\"pic\""), "clean was: {clean}");
        assert!(
            clean.contains("<a href=\"https://example.com/café\">Safe</a>"),
            "clean was: {clean}"
        );
        assert!(
            clean.contains("<a href=\"#\">Click</a>"),
            "clean was: {clean}"
        );
    }

    #[test]
    fn wrap_html_enforces_image_csp() {
        let blocked = wrap_email_html("<p>Hi</p>", false, false);
        assert!(blocked.contains("img-src data: cid:;"));
        let allowed = wrap_email_html("<p>Hi</p>", true, true);
        assert!(allowed.contains("img-src data: cid: https: http:;"));
        assert!(allowed.contains("color-scheme: dark"));
        let branded = wrap_email_html(
            "<table bgcolor=\"#ffffff\"><tr><td>Hi</td></tr></table>",
            true,
            true,
        );
        assert!(branded.contains("color-scheme: light"));
    }

    #[test]
    fn html_pane_prefers_clean_markdown_when_present() {
        let mut pane = make_test_pane();
        assert_eq!(pane.effective_clean_markdown(), "plain fallback");

        pane.clean_markdown = "# Crisp Heading\n\nClean body".to_owned();
        assert_eq!(
            pane.effective_clean_markdown(),
            "# Crisp Heading\n\nClean body"
        );
    }

    #[test]
    fn active_snapshot_guard_blocks_stale_message_tiles_and_links() {
        let mut pane = make_test_pane();
        pane.snapshot = Some(BlitzSnapshot {
            key: 42,
            tiles: Vec::new(),
            css_height: 200.0,
            content_overflows_x: false,
            links: Vec::new(),
        });
        pane.snapshot_doc_rev = 1;
        pane.snapshot_key = 42;
        assert!(pane.active_snapshot(Some(42)).is_some());

        // Advancing doc_revision (as on message switch) must reject stale snapshot.
        pane.doc_revision = 2;
        assert!(pane.active_snapshot(None).is_none());
        assert!(pane.active_snapshot(Some(42)).is_none());

        // Zeroing snapshot_key also blocks stale snapshot display/hit-testing.
        pane.doc_revision = 1;
        pane.snapshot_key = 0;
        assert!(pane.active_snapshot(None).is_none());
    }

    #[test]
    fn tile_display_metrics_scales_proportionally_and_preserves_css_coords() {
        // Container narrower than 16px-bucketed tile -> scales down smoothly.
        let (dw, dh, ratio) = tile_display_metrics(720.0, 1024.0, 600.0, false);
        assert!((dw - 600.0).abs() < 0.01);
        assert!((dh - 1024.0 * (600.0 / 720.0)).abs() < 0.01);
        assert!((300.0 * ratio - 360.0).abs() < 0.01);

        // Container slightly wider within 16px bucket -> fits edge-to-edge proportionally.
        let (dw2, _, ratio2) = tile_display_metrics(720.0, 1024.0, 726.0, false);
        assert!((dw2 - 726.0).abs() < 0.01);
        assert!((dw2 * ratio2 - 720.0).abs() < 0.01);

        // Genuine horizontal overflow keeps 1:1 CSS width for horizontal scrolling.
        let (dw3, dh3, ratio3) = tile_display_metrics(1100.0, 1024.0, 720.0, true);
        assert!((dw3 - 1100.0).abs() < 0.01);
        assert!((dh3 - 1024.0).abs() < 0.01);
        assert!((ratio3 - 1.0).abs() < 0.0001);
    }

    #[test]
    fn clear_drag_if_unpressed_kills_stuck_drag_state() {
        let mut pane = make_test_pane();
        let theme = crate::ui::tokens::BlitzThemeColors {
            dark_ui: false,
            canvas: [255, 255, 255],
            surface_elevated: [245, 245, 245],
            fg: [20, 20, 20],
            fg_muted: [100, 100, 100],
            link: [20, 115, 230],
            border: [220, 220, 220],
        };
        let mut surface = BlitzEmailSurface::load_unpainted(
            "<p>Draggable text</p>",
            640.0,
            1.0,
            1.0,
            false,
            false,
            theme,
            None,
        );
        surface.begin_selection(20.0, 24.0);
        assert!(surface.is_dragging);
        pane.blitz = Some(surface);
        pane.press_origin = Some((20.0, 24.0));
        pane.last_drag_point = Some((80.0, 24.0));

        // While Left button is still pressed, drag state must remain intact.
        assert!(!pane.clear_drag_if_unpressed(Some(MouseButton::Left)));
        assert!(pane.press_origin.is_some());
        assert!(pane.blitz.as_ref().is_some_and(|b| b.is_dragging));

        // As soon as Left button is released (None or another button), all drag state clears.
        assert!(pane.clear_drag_if_unpressed(None));
        assert!(pane.press_origin.is_none());
        assert!(pane.last_drag_point.is_none());
        assert!(pane.blitz.as_ref().is_some_and(|b| !b.is_dragging));

        // Idempotent when already cleared.
        assert!(!pane.clear_drag_if_unpressed(None));
    }

    #[test]
    fn interactive_blitz_distinguishes_resize_from_appearance_changes() {
        let theme = crate::ui::tokens::BlitzThemeColors {
            dark_ui: false,
            canvas: [255, 255, 255],
            surface_elevated: [245, 245, 245],
            fg: [20, 20, 20],
            fg_muted: [100, 100, 100],
            link: [20, 115, 230],
            border: [220, 220, 220],
        };
        let surface = BlitzEmailSurface::load_unpainted(
            "<p>Resizable body</p>",
            640.0,
            1.0,
            1.0,
            false,
            false,
            theme,
            None,
        );
        assert!(!surface.needs_resize_update(640.0, 1.0));
        assert!(!surface.needs_appearance_update(1.0, false, theme));

        // Width change only -> resize path (debounced), not appearance path.
        assert!(surface.needs_resize_update(480.0, 1.0));
        assert!(!surface.needs_appearance_update(1.0, false, theme));

        // Narrow 180px split width is also accepted without clamping back up to 280px.
        let narrow = BlitzEmailSurface::load_unpainted(
            "<p>Narrow split</p>",
            180.0,
            1.0,
            1.0,
            false,
            false,
            theme,
            None,
        );
        assert_eq!(narrow.css_width, MIN_DOC_WIDTH_CSS);

        // Zoom/dark change -> appearance path (immediate).
        assert!(surface.needs_appearance_update(1.2, false, theme));
        assert!(surface.needs_appearance_update(1.0, true, theme));
    }
}
