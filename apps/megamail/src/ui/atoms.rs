//! Adobe Spectrum 2 atomic UI primitives built on GPUI Kit.

use std::path::Path;
use std::rc::Rc;

use gpui_kit::component::avatar::Avatar;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::empty::{
    Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyMediaVariant, EmptyTitle,
};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{IconName, Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, FocusHandle, Hsla, ImageSource,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Window, div, hsla, px,
};

use crate::ui::icons::{self, icon as render_icon};
use crate::ui::motion;
use crate::ui::tokens::{
    ButtonTone, RADIUS_CONTAINER, RADIUS_MD, RADIUS_PILL, RADIUS_SM, S2Tokens, SP_4, SP_6, SP_8,
    SP_12, SP_16, SP_24, SurfaceLayer, TYPE_BODY_S, TYPE_DETAIL, TYPE_TITLE_M, TYPE_TITLE_S,
    WEIGHT_BOLD, WEIGHT_MEDIUM, WEIGHT_REGULAR,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrustLevel {
    Verified,
    Neutral,
    Warning,
    Suspicious,
}

/// Opaque Spectrum 2 surface container bound to one of the 4 elevation layers.
pub fn surface(tokens: &S2Tokens, layer: SurfaceLayer) -> Div {
    let base = div()
        .bg(tokens.surface(layer))
        .text_color(tokens.text_primary);
    match layer {
        SurfaceLayer::Elevated => base
            .border_1()
            .border_color(tokens.border)
            .shadow(tokens.shadow_elevated()),
        _ => base,
    }
}

/// Rounded surface card for grouped panels, popovers, or elevated containers.
pub fn container_card(tokens: &S2Tokens, layer: SurfaceLayer) -> Div {
    let card = surface(tokens, layer)
        .rounded(px(RADIUS_CONTAINER))
        .p(px(SP_12));
    match layer {
        SurfaceLayer::Elevated => card,
        _ => card.border_1().border_color(tokens.border),
    }
}

/// 1px horizontal Spectrum hairline divider.
pub fn hairline_h(tokens: &S2Tokens) -> Div {
    div().w_full().h(px(1.0)).bg(tokens.border).flex_shrink_0()
}

/// 1px vertical hairline separating unrelated toolbar clusters (Gestalt grouping).
pub fn hairline_v(tokens: &S2Tokens) -> Div {
    div()
        .w(px(1.0))
        .h(px(16.0))
        .mx(px(2.0))
        .bg(tokens.border)
        .flex_shrink_0()
}

/// Normalized top toolbar bar with intrinsic height and semantic cluster spacing.
pub fn toolbar_bar(tokens: &S2Tokens) -> Div {
    div()
        .w_full()
        .h(px(tokens.toolbar_height()))
        .px(px(tokens.pad_x()))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(tokens.gap_section()))
}

/// Tightly bonded horizontal group of closely related elements (`gap_bond`).
pub fn row_bond(tokens: &S2Tokens) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(tokens.gap_bond()))
}

/// Horizontal cluster of peer controls (`gap_peer`).
pub fn row_peer(tokens: &S2Tokens) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(tokens.gap_peer()))
}

/// Compact normalized semantic pill badge backed by GPUI Kit [`Tag`].
pub fn pill_tag(tokens: &S2Tokens, bg: Hsla, fg: Hsla, label: impl Into<SharedString>) -> Div {
    div().flex_shrink_0().child(
        Tag::custom(bg, fg, bg)
            .xsmall()
            .rounded(px(RADIUS_PILL))
            .text_size(px(tokens.text(TYPE_DETAIL)))
            .font_weight(WEIGHT_MEDIUM)
            .child(label.into()),
    )
}

/// Spectrum 2 action button enforcing neutral-by-default attention hierarchy.
#[allow(clippy::too_many_arguments)]
pub fn action_btn(
    id: impl Into<ElementId>,
    tokens: &S2Tokens,
    tone: ButtonTone,
    icon: Option<IconName>,
    label: Option<&str>,
    kbd: Option<&str>,
    active: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let clear = hsla(0.0, 0.0, 0.0, 0.0);
    let (bg, fg, border, hover_bg, active_bg) = match tone {
        ButtonTone::Quiet if active => (
            tokens.selected_bg,
            tokens.selected_fg,
            clear,
            tokens.hover_bg,
            tokens.active_bg,
        ),
        ButtonTone::Quiet => (
            clear,
            tokens.text_primary,
            clear,
            tokens.hover_bg,
            tokens.active_bg,
        ),
        ButtonTone::Secondary if active => (
            tokens.selected_bg,
            tokens.selected_fg,
            tokens.border_strong,
            tokens.gray_200,
            tokens.gray_300,
        ),
        ButtonTone::Secondary => (
            tokens.gray_100,
            tokens.text_primary,
            tokens.border,
            tokens.gray_200,
            tokens.gray_300,
        ),
        ButtonTone::Primary => (
            tokens.gray_800,
            tokens.gray_25,
            tokens.gray_800,
            tokens.gray_900,
            tokens.gray_700,
        ),
        ButtonTone::Accent => (
            tokens.accent,
            tokens.on_accent,
            tokens.accent,
            tokens.accent_hover,
            tokens.accent_hover,
        ),
        ButtonTone::Negative => (
            tokens.negative_soft,
            tokens.negative,
            tokens.negative,
            tokens.hover_bg,
            tokens.active_bg,
        ),
    };
    let has_border = !matches!(tone, ButtonTone::Quiet);
    let pad_x = if label.is_some() { SP_12 } else { SP_6 };

    div()
        .id(id)
        .h(px(30.0))
        .px(px(pad_x))
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(SP_6))
        .rounded(px(RADIUS_MD))
        .bg(bg)
        .text_color(fg)
        .text_size(px(TYPE_BODY_S))
        .font_weight(WEIGHT_MEDIUM)
        .cursor_pointer()
        .when(has_border, |el| el.border_1().border_color(border))
        .hover(move |s| s.bg(hover_bg))
        .active(move |s| s.bg(active_bg))
        .when_some(icon, |el, ic| el.child(render_icon(ic, 14.0, fg)))
        .when_some(label, |el, text| el.child(text.to_owned()))
        .when_some(kbd, |el, keys| el.child(kbd_hint(tokens, keys)))
        .on_click(move |_ev, window, cx| {
            cx.stop_propagation();
            on_click(window, cx);
        })
}

/// Idiomatic GPUI Kit 1.1 button mapped to Spectrum 2 attention hierarchy.
///
/// Returns [`Button`] directly so callers can chain `.dropdown_caret(true)`,
/// `.dropdown_menu(...)`, `.selected(...)`, `.on_click(...)`, `.xsmall()`, etc.
pub fn kit_btn(
    id: impl Into<ElementId>,
    tone: ButtonTone,
    icon: Option<IconName>,
    label: Option<&str>,
    tooltip: Option<&str>,
) -> Button {
    let base = Button::new(id);
    let styled = match tone {
        ButtonTone::Quiet => base.ghost(),
        ButtonTone::Secondary => base.outline(),
        ButtonTone::Primary => base.outline(),
        ButtonTone::Accent => base.primary(),
        ButtonTone::Negative => base.danger(),
    };
    styled
        .small()
        .compact()
        .when_some(icon, |b, ic| b.icon(ic))
        .when_some(label, |b, text| b.label(text.to_owned()))
        .when_some(tooltip, |b, tip| b.tooltip(tip.to_owned()))
}

/// Side navigation rail item with neutral selected state and optional collapsed mode.
#[allow(clippy::too_many_arguments)]
pub fn nav_item(
    id: impl Into<ElementId>,
    tokens: &S2Tokens,
    icon: IconName,
    label: &str,
    count: usize,
    selected: bool,
    collapsed: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let clear = hsla(0.0, 0.0, 0.0, 0.0);
    let (bg, fg, count_fg) = if selected {
        (tokens.selected_bg, tokens.selected_fg, tokens.selected_fg)
    } else {
        (clear, tokens.text_secondary, tokens.text_muted)
    };
    let (hover_bg, active_bg) = (tokens.hover_bg, tokens.active_bg);

    div()
        .id(id)
        .h(px(tokens.nav_item_height()))
        .w_full()
        .px(px(if collapsed { SP_4 } else { tokens.sp(SP_8) }))
        .flex()
        .flex_row()
        .items_center()
        .when(collapsed, |el| el.justify_center())
        .when(!collapsed, |el| el.justify_between())
        .gap(px(tokens.sp(SP_8)))
        .rounded(px(RADIUS_MD))
        .bg(bg)
        .text_color(fg)
        .text_size(px(tokens.text(TYPE_TITLE_S)))
        .font_weight(if selected { WEIGHT_BOLD } else { WEIGHT_MEDIUM })
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .active(move |s| s.bg(active_bg))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(tokens.sp(SP_8)))
                .min_w_0()
                .child(render_icon(icon, (15.0 * tokens.scale()).round(), fg))
                .when(!collapsed, |el| {
                    el.child(div().truncate().child(label.to_owned()))
                }),
        )
        .when(!collapsed && count > 0, |el| {
            el.child(
                div()
                    .text_size(px(tokens.text(TYPE_DETAIL)))
                    .font_weight(WEIGHT_MEDIUM)
                    .text_color(count_fg)
                    .child(count.to_string()),
            )
        })
        .on_click(move |_ev, window, cx| {
            cx.stop_propagation();
            on_click(window, cx);
        })
}

/// Idiomatic GPUI Kit 1.1 circular avatar supporting real cached PFP/brand PNGs
/// with automatic initials fallback and a subtle 1px neutral border.
pub fn sender_avatar(
    tokens: &S2Tokens,
    name: &str,
    email: &str,
    avatar_path: Option<&Path>,
    size_px: f32,
) -> impl IntoElement {
    let display_name = if !name.trim().is_empty() {
        name.trim()
    } else if !email.trim().is_empty() {
        email.trim()
    } else {
        "?"
    };

    Avatar::new()
        .with_size(Size::Size(px(size_px)))
        .name(display_name.to_owned())
        .bg(tokens.gray_100)
        .border_color(tokens.border)
        .when_some(avatar_path, |av, path| {
            av.src(ImageSource::from(path.to_path_buf()))
        })
}

/// Spectrum 2 inbox date section header (`Today`, `Yesterday`, `This Week`, `Earlier`).
pub fn date_group_header(tokens: &S2Tokens, label: &str, count: usize) -> Div {
    div()
        .w_full()
        .h(px(tokens.date_header_height()))
        .px(px(tokens.sp(SP_12)))
        .bg(tokens.surface(SurfaceLayer::Layer1))
        .border_b_1()
        .border_color(tokens.border)
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .flex_shrink_0()
        .child(
            div()
                .text_size(px(tokens.text(TYPE_DETAIL)))
                .font_weight(WEIGHT_BOLD)
                .text_color(tokens.text_muted)
                .child(label.to_uppercase()),
        )
        .when(count > 0, |el| {
            el.child(
                div()
                    .px(px(SP_6))
                    .py(px(1.0))
                    .rounded(px(RADIUS_PILL))
                    .bg(tokens.gray_100)
                    .text_size(px(tokens.text(TYPE_DETAIL)))
                    .font_weight(WEIGHT_MEDIUM)
                    .text_color(tokens.text_secondary)
                    .child(count.to_string()),
            )
        })
}

/// Semantic sender-trust pill badge backed by GPUI Kit [`Tag`].
pub fn trust_badge(tokens: &S2Tokens, trust: TrustLevel) -> Div {
    let (bg, fg, text, ic) = match trust {
        TrustLevel::Verified => (
            tokens.positive_soft,
            tokens.positive,
            "Verified",
            IconName::CircleCheck,
        ),
        TrustLevel::Neutral => (
            tokens.gray_100,
            tokens.text_secondary,
            "Standard",
            IconName::Info,
        ),
        TrustLevel::Warning => (
            tokens.notice_soft,
            tokens.notice,
            "Unverified",
            IconName::TriangleAlert,
        ),
        TrustLevel::Suspicious => (
            tokens.negative_soft,
            tokens.negative,
            "Suspicious",
            IconName::CircleX,
        ),
    };

    div().flex_shrink_0().child(
        Tag::custom(bg, fg, bg)
            .xsmall()
            .rounded(px(RADIUS_PILL))
            .gap(px(SP_4))
            .text_size(px(tokens.text(TYPE_DETAIL)))
            .font_weight(WEIGHT_MEDIUM)
            .child(render_icon(ic, 12.0, fg))
            .child(text),
    )
}

/// Unread signal dot: rendered ONLY when unread (caller conditionally mounts it so read
/// rows nudge cleanly flush-left with zero wasted dead gap).
pub fn status_dot(tokens: &S2Tokens) -> Div {
    div()
        .w(px(6.0))
        .h(px(6.0))
        .flex_shrink_0()
        .rounded(px(RADIUS_PILL))
        .bg(tokens.accent)
}

/// Compact inline keyboard shortcut chip backed by GPUI Kit `Kbd`.
pub fn kbd_hint(tokens: &S2Tokens, keys: &str) -> Div {
    div().flex_shrink_0().child(
        Kbd::label(keys.to_owned())
            .px(px(SP_4))
            .py(px(1.0))
            .rounded(px(RADIUS_SM))
            .bg(tokens.gray_100)
            .border_1()
            .border_color(tokens.border)
            .text_size(px(TYPE_DETAIL))
            .font_weight(WEIGHT_MEDIUM)
            .text_color(tokens.text_secondary),
    )
}

/// Subtle uppercase section label for navigation and settings groups.
pub fn section_header(tokens: &S2Tokens, title: &str) -> Div {
    div()
        .px(px(SP_8))
        .pt(px(SP_12))
        .pb(px(SP_4))
        .text_size(px(TYPE_DETAIL))
        .font_weight(WEIGHT_BOLD)
        .text_color(tokens.text_muted)
        .child(title.to_uppercase())
}

/// Centered empty-state placeholder backed by GPUI Kit [`Empty`].
pub fn empty_state(tokens: &S2Tokens, icon: IconName, title: &str, subtitle: &str) -> Div {
    div()
        .w_full()
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .child(
            Empty::new().p(px(SP_24)).header(
                EmptyHeader::new()
                    .media(
                        EmptyMedia::new()
                            .with_variant(EmptyMediaVariant::Icon)
                            .bg(tokens.gray_100)
                            .rounded(px(RADIUS_CONTAINER))
                            .child(render_icon(icon, 20.0, tokens.text_muted)),
                    )
                    .title(
                        EmptyTitle::new()
                            .text_size(px(TYPE_TITLE_M))
                            .font_weight(WEIGHT_BOLD)
                            .text_color(tokens.text_primary)
                            .child(title.to_owned()),
                    )
                    .description(
                        EmptyDescription::new()
                            .text_size(px(TYPE_BODY_S))
                            .font_weight(WEIGHT_REGULAR)
                            .text_color(tokens.text_muted)
                            .child(subtitle.to_owned()),
                    ),
            ),
        )
}

/// Callback signature for optional toast primary/recovery actions.
pub type ToastActionCallback = Box<dyn Fn(&mut Window, &mut App) + 'static>;

/// Elevated Spectrum 2 undo toast bar with explicit Undo, optional primary action
/// (e.g. "Send now"), and Dismiss actions.
pub fn undo_toast(
    tokens: &S2Tokens,
    message: &str,
    primary_action: Option<(&str, ToastActionCallback)>,
    on_undo: impl Fn(&mut Window, &mut App) + 'static,
    on_dismiss: impl Fn(&mut Window, &mut App) + 'static,
) -> Div {
    surface(tokens, SurfaceLayer::Elevated)
        .px(px(SP_16))
        .py(px(SP_8))
        .rounded(px(RADIUS_CONTAINER))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(SP_12))
        .child(
            div()
                .text_size(px(TYPE_BODY_S))
                .font_weight(WEIGHT_MEDIUM)
                .text_color(tokens.text_primary)
                .child(message.to_owned()),
        )
        .when_some(primary_action, |el, (label, on_primary)| {
            el.child(action_btn(
                "s2-toast-primary",
                tokens,
                ButtonTone::Accent,
                Some(icons::send()),
                Some(label),
                None,
                false,
                move |w, cx| on_primary(w, cx),
            ))
        })
        .child(action_btn(
            "s2-toast-undo",
            tokens,
            ButtonTone::Secondary,
            Some(IconName::Undo2),
            Some("Undo"),
            None,
            false,
            on_undo,
        ))
        .child(action_btn(
            "s2-toast-dismiss",
            tokens,
            ButtonTone::Quiet,
            Some(IconName::Close),
            None,
            None,
            false,
            on_dismiss,
        ))
}

/// Elevated Spectrum 2 delivery status toast (Sending / Sent / Queued / Failed / Unconfirmed)
/// with optional recovery action (e.g. "Reopen draft" on failure).
#[allow(clippy::too_many_arguments)]
pub fn delivery_notice_toast(
    tokens: &S2Tokens,
    icon: IconName,
    tone_color: Hsla,
    message: &str,
    action_label: Option<&str>,
    on_action: Option<ToastActionCallback>,
    on_dismiss: impl Fn(&mut Window, &mut App) + 'static,
) -> Div {
    surface(tokens, SurfaceLayer::Elevated)
        .px(px(SP_16))
        .py(px(SP_8))
        .rounded(px(RADIUS_CONTAINER))
        .border_1()
        .border_color(tone_color)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(SP_12))
        .child(render_icon(icon, 15.0, tone_color))
        .child(
            div()
                .text_size(px(TYPE_BODY_S))
                .font_weight(WEIGHT_MEDIUM)
                .text_color(tokens.text_primary)
                .child(message.to_owned()),
        )
        .when_some(action_label.zip(on_action), |el, (label, cb)| {
            el.child(action_btn(
                "s2-delivery-action",
                tokens,
                ButtonTone::Secondary,
                Some(icons::compose()),
                Some(label),
                None,
                false,
                move |w, cx| cb(w, cx),
            ))
        })
        .child(action_btn(
            "s2-delivery-dismiss",
            tokens,
            ButtonTone::Quiet,
            Some(IconName::Close),
            None,
            None,
            false,
            on_dismiss,
        ))
}

/// Vertical placement of an elevated dialog inside the viewport backdrop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogAlign {
    Center,
    Top,
}

/// Height sizing policy for [`dialog_shell`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogHeight {
    /// Content-driven height that shrinks to fit and caps at viewport `max_h`.
    Intrinsic,
    /// Fills viewport-clamped `max_h` so flex writing/preview panes expand naturally.
    Fill,
}

/// Body container policy inside [`dialog_shell`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogBodyMode {
    /// Single vertical scroll container (`flex_1().min_h_0().overflow_y_scroll()`).
    Scroll,
    /// Non-scrolling flex column (`flex_1().min_h_0().overflow_hidden()`) for inner split panes.
    #[allow(dead_code)]
    FlexPane,
}

/// Layout configuration for [`dialog_shell`].
#[derive(Clone, Copy, Debug)]
pub struct DialogConfig {
    pub id: &'static str,
    pub max_w: f32,
    pub max_h: f32,
    pub align: DialogAlign,
    pub height: DialogHeight,
    pub body_mode: DialogBodyMode,
    pub reduced_motion: bool,
}

/// Compute viewport-responsive `(width, max_height)` with gutters that shrink cleanly
/// on narrow screens so dialogs never overflow small windows.
#[inline]
pub fn dialog_bounds_for_viewport(vw: f32, vh: f32, max_w: f32, max_h: f32) -> (f32, f32) {
    let gutter_x = if vw < 520.0 {
        16.0
    } else if vw < 760.0 {
        24.0
    } else {
        48.0
    };
    let gutter_y = if vh < 520.0 {
        16.0
    } else if vh < 760.0 {
        24.0
    } else {
        48.0
    };
    let w = (vw - gutter_x).max(0.0).min(max_w);
    let h = (vh - gutter_y).max(0.0).min(max_h);
    (w, h)
}

/// Compute viewport-responsive `(width, max_height)` for the active window.
#[inline]
pub fn dialog_bounds(window: &Window, max_w: f32, max_h: f32) -> (f32, f32) {
    let vp = window.viewport_size();
    dialog_bounds_for_viewport(f32::from(vp.width), f32::from(vp.height), max_w, max_h)
}

/// Shared intrinsic Spectrum 2 modal shell: backdrop + animated elevated card + pinned
/// header + scroll/flex body + optional pinned footer.
#[allow(clippy::too_many_arguments)]
pub fn dialog_shell(
    tokens: &S2Tokens,
    window: &Window,
    focus_handle: &FocusHandle,
    cfg: DialogConfig,
    header: impl IntoElement,
    body: impl IntoElement,
    footer: Option<AnyElement>,
    on_key_down: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
    on_backdrop_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let (dialog_w, dialog_max_h) = dialog_bounds(window, cfg.max_w, cfg.max_h);
    let top_pad = if f32::from(window.viewport_size().height) < 560.0 {
        SP_16
    } else {
        72.0
    };

    let body_wrap = match cfg.body_mode {
        DialogBodyMode::Scroll => div()
            .id((cfg.id, 1usize))
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .child(body),
        DialogBodyMode::FlexPane => div()
            .id((cfg.id, 1usize))
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(body),
    };

    let card = container_card(tokens, SurfaceLayer::Elevated)
        .id((cfg.id, 2usize))
        .w(px(dialog_w))
        .max_h(px(dialog_max_h))
        .when(cfg.height == DialogHeight::Fill, |el| {
            el.h(px(dialog_max_h))
        })
        .p_0()
        .overflow_hidden()
        .flex()
        .flex_col()
        .occlude()
        .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation()
        })
        .on_mouse_down(gpui_kit::MouseButton::Right, |_, _, cx| {
            cx.stop_propagation()
        })
        .on_mouse_move(|_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(div().w_full().flex_shrink_0().child(header))
        .child(hairline_h(tokens))
        .child(body_wrap)
        .when_some(footer, |el, foot| {
            el.child(hairline_h(tokens))
                .child(div().w_full().flex_shrink_0().child(foot))
        });

    div()
        .id(cfg.id)
        .absolute()
        .inset_0()
        .flex()
        .justify_center()
        .when(cfg.align == DialogAlign::Center, |el| el.items_center())
        .when(cfg.align == DialogAlign::Top, |el| {
            el.items_start().pt(px(top_pad))
        })
        .bg(tokens.active_bg)
        .occlude()
        .track_focus(focus_handle)
        .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation()
        })
        .on_mouse_move(|_, _, cx| cx.stop_propagation())
        .on_key_down(on_key_down)
        .on_click(on_backdrop_click)
        .child(motion::reveal_modal(
            card,
            (cfg.id, 3usize),
            cfg.reduced_motion,
        ))
}

/// Normalized bordered input container for inline editors and modal forms.
pub fn input_shell(tokens: &S2Tokens, child: impl IntoElement) -> Div {
    div()
        .flex_1()
        .min_w(px(160.0))
        .px(px(SP_8))
        .py(px(2.0))
        .rounded(px(RADIUS_MD))
        .bg(tokens.surface(SurfaceLayer::Layer2))
        .border_1()
        .border_color(tokens.border)
        .child(child)
}

/// Responsive key/description + control row used across Settings and per-account defaults.
pub fn setting_row(
    tokens: &S2Tokens,
    title: &str,
    description: &str,
    control: impl IntoElement,
) -> Div {
    div()
        .w_full()
        .py(px(tokens.sp(SP_8)))
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(SP_12))
        .child(
            div()
                .flex_1()
                .min_w(px(180.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(tokens.text(TYPE_BODY_S)))
                        .font_weight(WEIGHT_MEDIUM)
                        .text_color(tokens.text_primary)
                        .child(title.to_owned()),
                )
                .child(
                    div()
                        .text_size(px(tokens.text(TYPE_DETAIL)))
                        .text_color(tokens.text_muted)
                        .child(description.to_owned()),
                ),
        )
        .child(div().flex_shrink_0().child(control))
}

/// Per-account default picker row shared by Spark Signatures and Reusable Templates tabs.
#[allow(clippy::too_many_arguments)]
pub fn account_default_row(
    id: impl Into<ElementId>,
    tokens: &S2Tokens,
    email: &str,
    subtitle: &str,
    icon: Option<IconName>,
    none_label: &str,
    tooltip: &str,
    assigned_id: Option<String>,
    options: Vec<(String, String)>,
    on_select: impl Fn(Option<String>, &mut App) + 'static,
) -> Div {
    let assigned_label = assigned_id
        .as_deref()
        .and_then(|id| {
            options
                .iter()
                .find(|(opt_id, _)| opt_id == id)
                .map(|(_, lbl)| lbl.clone())
        })
        .unwrap_or_else(|| none_label.to_owned());
    let none_owned = none_label.to_owned();
    let cb = Rc::new(on_select);

    let picker = kit_btn(
        id,
        ButtonTone::Secondary,
        icon,
        Some(&assigned_label),
        Some(tooltip),
    )
    .xsmall()
    .dropdown_caret(true)
    .dropdown_menu(move |mut menu, _window, _cx| {
        let cb_none = cb.clone();
        menu = menu.item(
            PopupMenuItem::new(none_owned.clone())
                .checked(assigned_id.is_none())
                .on_click(move |_, _, cx| cb_none(None, cx)),
        );
        for (opt_id, opt_label) in &options {
            let id_pick = opt_id.clone();
            let cb_pick = cb.clone();
            let is_cur = assigned_id.as_deref() == Some(opt_id.as_str());
            menu = menu.item(
                PopupMenuItem::new(opt_label.clone())
                    .checked(is_cur)
                    .on_click(move |_, _, cx| cb_pick(Some(id_pick.clone()), cx)),
            );
        }
        menu
    });

    setting_row(tokens, email, subtitle, picker)
}

/// Shared card renderer for saved Signatures and Reusable Templates library entries.
#[allow(clippy::too_many_arguments)]
pub fn library_item_card(
    id_prefix: &'static str,
    idx: usize,
    tokens: &S2Tokens,
    accent_bar: Option<Hsla>,
    title: &str,
    badge: (&str, Hsla, Hsla),
    subtitle: &str,
    delete_tooltip: &str,
    on_edit: impl Fn(&mut Window, &mut App) + 'static,
    on_delete: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let (badge_label, badge_bg, badge_fg) = badge;
    let text_col = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            row_bond(tokens)
                .child(
                    div()
                        .text_size(px(tokens.text(TYPE_BODY_S)))
                        .font_weight(WEIGHT_BOLD)
                        .text_color(tokens.text_primary)
                        .child(title.to_owned()),
                )
                .child(pill_tag(tokens, badge_bg, badge_fg, badge_label.to_owned())),
        )
        .child(
            div()
                .truncate()
                .text_size(px(tokens.text(TYPE_DETAIL)))
                .text_color(tokens.text_muted)
                .child(subtitle.to_owned()),
        );

    let leading = if let Some(accent) = accent_bar {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_row()
            .items_stretch()
            .gap(px(SP_8))
            .child(div().w(px(3.0)).rounded(px(RADIUS_PILL)).bg(accent))
            .child(text_col)
    } else {
        text_col
    };

    div()
        .id((id_prefix, idx * 3))
        .w_full()
        .p(px(SP_8))
        .rounded(px(RADIUS_MD))
        .bg(tokens.surface(SurfaceLayer::Layer1))
        .border_1()
        .border_color(tokens.border)
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(SP_8))
        .child(leading)
        .child(
            row_bond(tokens)
                .child(
                    kit_btn(
                        (id_prefix, idx * 3 + 1),
                        ButtonTone::Secondary,
                        None,
                        Some("Edit"),
                        None,
                    )
                    .xsmall()
                    .on_click(move |_, window, cx| on_edit(window, cx)),
                )
                .child(
                    kit_btn(
                        (id_prefix, idx * 3 + 2),
                        ButtonTone::Quiet,
                        Some(icons::trash()),
                        None,
                        Some(delete_tooltip),
                    )
                    .xsmall()
                    .on_click(move |_, window, cx| on_delete(window, cx)),
                ),
        )
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use gpui_kit::Hsla;

    use crate::ui::tokens::{
        RADIUS_CARD, RADIUS_CONTAINER, RADIUS_MD, S2Tokens, SP_4, SurfaceLayer, ThemeMode,
        nested_radius,
    };

    fn channel_linear(c: f32) -> f64 {
        let c = f64::from(c.clamp(0.0, 1.0));
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    fn contrast_ratio(fg: Hsla, bg: Hsla) -> f64 {
        let lum = |col: Hsla| {
            let r = col.to_rgb();
            0.2126 * channel_linear(r.r)
                + 0.7152 * channel_linear(r.g)
                + 0.0722 * channel_linear(r.b)
        };
        let (hi, lo) = {
            let (a, b) = (lum(fg), lum(bg));
            if a >= b { (a, b) } else { (b, a) }
        };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn text_contrast_meets_wcag_aa_on_all_layers() {
        use crate::store::{Density, ThemePreset, UiScale};
        let layers = [
            SurfaceLayer::Base,
            SurfaceLayer::Layer1,
            SurfaceLayer::Layer2,
            SurfaceLayer::Elevated,
        ];
        for preset in ThemePreset::ALL {
            for mode in [ThemeMode::Light, ThemeMode::Dark] {
                let t = S2Tokens::for_preset(mode, preset, Density::Comfortable, UiScale::Default);
                for layer in layers {
                    let bg = t.surface(layer);
                    for (name, fg) in [
                        ("primary", t.text_primary),
                        ("secondary", t.text_secondary),
                        ("muted", t.text_muted),
                    ] {
                        let ratio = contrast_ratio(fg, bg);
                        assert!(
                            ratio >= 4.5,
                            "{preset:?}/{mode:?}/{layer:?} {name} contrast {ratio:.2} < 4.5"
                        );
                    }
                }
                assert!(
                    contrast_ratio(t.on_accent, t.accent) >= 4.5,
                    "{preset:?}/{mode:?} on_accent/accent < 4.5"
                );
                assert!(
                    contrast_ratio(t.on_accent, t.accent_hover) >= 4.5,
                    "{preset:?}/{mode:?} on_accent/accent_hover < 4.5"
                );
                assert!(
                    contrast_ratio(t.accent, t.surface(SurfaceLayer::Layer2)) >= 4.5,
                    "{preset:?}/{mode:?} accent/Layer2 < 4.5"
                );
                assert!(
                    contrast_ratio(t.selected_fg, t.selected_bg) >= 4.5,
                    "{preset:?}/{mode:?} selected_fg/selected_bg < 4.5"
                );
                assert!(
                    contrast_ratio(t.text_muted, t.selected_bg) >= 4.5,
                    "{preset:?}/{mode:?} text_muted/selected_bg contrast {:.2} < 4.5",
                    contrast_ratio(t.text_muted, t.selected_bg)
                );
            }
        }
    }

    #[test]
    fn proximity_ladder_and_derived_row_height_are_strict_and_monotonic() {
        use crate::store::{Density, ThemePreset, UiScale};
        for scale in UiScale::ALL {
            let mut prev_row_h = 0.0_f32;
            for density in Density::ALL {
                let t =
                    S2Tokens::for_preset(ThemeMode::Light, ThemePreset::Spectrum, density, scale);
                assert!(
                    t.gap_bond() < t.gap_peer()
                        && t.gap_peer() < t.gap_group()
                        && t.gap_group() < t.gap_section(),
                    "proximity ladder not strictly increasing for {density:?}/{scale:?}: {} {} {} {}",
                    t.gap_bond(),
                    t.gap_peer(),
                    t.gap_group(),
                    t.gap_section(),
                );
                let rh = t.row_height();
                let avatar_floor = t.avatar_row_size() + t.pad_y() * 2.0;
                assert!(
                    rh >= avatar_floor,
                    "row_height {rh} < avatar_floor {avatar_floor} for {density:?}/{scale:?}"
                );
                assert!(
                    rh > prev_row_h,
                    "row_height not monotonic across density for {scale:?}: {rh} <= {prev_row_h}"
                );
                prev_row_h = rh;
            }
        }
    }

    #[test]
    fn dialog_bounds_never_overflow_narrow_viewports() {
        use super::dialog_bounds_for_viewport;
        for (vw, vh) in [
            (320.0, 480.0),
            (420.0, 500.0),
            (640.0, 600.0),
            (1440.0, 900.0),
        ] {
            let (w, h) = dialog_bounds_for_viewport(vw, vh, 860.0, 820.0);
            assert!(w <= vw - 16.0, "width {w} overflows viewport {vw}");
            assert!(h <= vh - 16.0, "height {h} overflows viewport {vh}");
            assert!(w <= 860.0 && h <= 820.0);
        }
    }

    #[test]
    fn nested_radius_is_monotonic_and_clamped() {
        let (r_card, r_container, r_md, r_zero) = (
            nested_radius(RADIUS_CARD, SP_4),
            nested_radius(RADIUS_CONTAINER, SP_4),
            nested_radius(RADIUS_MD, SP_4),
            nested_radius(SP_4, RADIUS_MD),
        );
        assert!(r_card > r_container && r_container > r_md && r_md > r_zero);
        assert_eq!(f32::from(r_zero), 0.0);
    }

    fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    collect_rs(&p, out);
                } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
                    out.push(p);
                }
            }
        }
    }

    #[test]
    fn views_directory_uses_no_raw_color_literals() {
        let views_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views");
        if !views_dir.exists() {
            return;
        }
        let mut files = Vec::new();
        collect_rs(&views_dir, &mut files);
        let mut violations = Vec::new();
        for file in files {
            if let Ok(content) = fs::read_to_string(&file) {
                for (idx, line) in content.lines().enumerate() {
                    let code = line.split("//").next().unwrap_or("");
                    if code.contains("hsla(") || code.contains("rgb(") {
                        violations.push(format!("{}:{}: {}", file.display(), idx + 1, line.trim()));
                    }
                }
            }
        }
        assert!(
            violations.is_empty(),
            "raw color literals found in src/views/:\n{}",
            violations.join("\n")
        );
    }
}
