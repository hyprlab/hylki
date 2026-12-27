//! Intrinsic, keyboard-native Spectrum 2 / Superhuman Elevated Email Composer:
//! - Account "From" switcher, Cc/Bcc, Subject, Mass Mail-Merge (`{{first_name}}`)
//! - Data-driven formatting toolbar (`FormatSpec`) with selection wrapping, caret
//!   preservation, atomic undo, and `"More"` overflow on narrow viewports (< 760px)
//! - Native file attachment picker with removable chips
//! - Reusable Signatures + shared [`SignatureForm`] inline studio + live preview card
//! - Intrinsic `flex_1().min_h_0()` writing & measured (`canvas`) off-thread Blitz HTML
//!   preview panes, auto-collapsing `SplitLive` below 820px viewport width
//! - Send Later presets & Remind-if-no-reply with natural-date parsing

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::IconName;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{Selectable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Pixels,
    Point, Render, StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window,
    canvas, div, px,
};

use crate::store::{
    ComposeDraft, ComposeFont, ComposerDockMode, EmailSignature, MailStore, QuickSnippet,
    RichComposeOptions, SendLaterPreset, TextAlign, apply_merge_vars, compose_body_to_plain,
    compose_rich_to_html, parse_mass_recipients,
};
use crate::ui::atoms::{
    action_btn, dialog_bounds, hairline_h, hairline_v, input_shell, kit_btn, pill_tag, row_bond,
    row_peer, surface, toolbar_bar,
};
use crate::ui::icons;
use crate::ui::tokens::{
    ButtonTone, RADIUS_CONTAINER, RADIUS_MD, RADIUS_PILL, S2Tokens, SP_4, SP_6, SP_8, SP_12,
    SurfaceLayer, TYPE_BODY_S, TYPE_DETAIL, TYPE_TITLE_M, TYPE_TITLE_S, WEIGHT_BOLD, WEIGHT_MEDIUM,
};
use crate::views::blitz_pane::{
    RenderedTile, blitz_cache_key, lookup_cached_snapshot, render_static_preview_tiles,
};
use crate::views::format_bytes;
use crate::views::signature_editor::{
    SignatureForm, make_timestamp_id, render_live_signature_surface,
};

/// Events emitted by [`ComposerView`] to [`WorkspaceView`].
#[derive(Clone, Debug)]
pub enum ComposerEvent {
    Send(ComposeDraft),
    Discard,
    SetDockMode(ComposerDockMode),
    StartDrag(Point<Pixels>),
}

const SPLIT_MIN_VIEWPORT_W: f32 = 820.0;
const TOOLBAR_FULL_MIN_W: f32 = 760.0;

#[derive(Clone, Copy, Debug)]
enum FormatAction {
    Wrap {
        prefix: &'static str,
        suffix: &'static str,
        placeholder: &'static str,
    },
    LinePrefix {
        prefix: &'static str,
        placeholder: &'static str,
    },
    Block {
        open: &'static str,
        close: &'static str,
        placeholder: &'static str,
    },
}

#[derive(Clone, Copy)]
struct FormatSpec {
    id: &'static str,
    label: &'static str,
    tooltip: &'static str,
    icon: Option<fn() -> IconName>,
    secondary: bool,
    action: FormatAction,
}

const fn fmt_spec(
    id: &'static str,
    label: &'static str,
    tooltip: &'static str,
    icon: Option<fn() -> IconName>,
    secondary: bool,
    action: FormatAction,
) -> FormatSpec {
    FormatSpec {
        id,
        label,
        tooltip,
        icon,
        secondary,
        action,
    }
}

#[rustfmt::skip]
const FORMAT_SPECS: &[FormatSpec] = {
    use FormatAction as A;
    &[
        fmt_spec("fmt-bold", "B", "Bold (**text**)", None, false, A::Wrap { prefix: "**", suffix: "**", placeholder: "bold" }),
        fmt_spec("fmt-italic", "I", "Italic (*text*)", None, false, A::Wrap { prefix: "*", suffix: "*", placeholder: "italic" }),
        fmt_spec("fmt-under", "U", "Underline (__text__)", None, false, A::Wrap { prefix: "__", suffix: "__", placeholder: "underlined" }),
        fmt_spec("fmt-h2", "H", "Heading (## )", None, false, A::LinePrefix { prefix: "## ", placeholder: "Heading" }),
        fmt_spec("fmt-code", "</>", "Inline code (`code`)", None, false, A::Wrap { prefix: "`", suffix: "`", placeholder: "code" }),
        fmt_spec("fmt-list", "•", "Bulleted list", None, false, A::LinePrefix { prefix: "- ", placeholder: "" }),
        fmt_spec("fmt-link", "Link", "Insert link", Some(icons::external_link), false, A::Wrap { prefix: "[", suffix: "](https://)", placeholder: "link" }),
        fmt_spec("fmt-numlist", "1.", "Numbered list", None, true, A::LinePrefix { prefix: "1. ", placeholder: "" }),
        fmt_spec("fmt-quote", "❝", "Block quote", None, true, A::LinePrefix { prefix: "> ", placeholder: "" }),
        fmt_spec("fmt-cta", "CTA", "Insert styled CTA button", None, true, A::Block { open: "[btn: ", close: "](https://example.com)", placeholder: "View Details" }),
        fmt_spec("fmt-card", "Card", "Insert styled CSS callout card (:::card)", None, true, A::Block { open: ":::card\n", close: "\n:::", placeholder: "**Highlight**\nKey details go here." }),
        fmt_spec("fmt-center-blk", "Center", "Insert centered CSS section (:::center)", None, true, A::Block { open: ":::center\n", close: "\n:::", placeholder: "Centered text or CTA" }),
    ]
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ComposerViewMode {
    #[default]
    Write,
    SplitLive,
    Preview,
}

impl ComposerViewMode {
    fn index(self, allow_split: bool) -> usize {
        match (self, allow_split) {
            (Self::Write, _) => 0,
            (Self::SplitLive, true) => 1,
            (Self::SplitLive, false) => 0,
            (Self::Preview, true) => 2,
            (Self::Preview, false) => 1,
        }
    }

    fn from_index(idx: usize, allow_split: bool) -> Self {
        match (idx, allow_split) {
            (1, true) => Self::SplitLive,
            (2, true) | (1, false) => Self::Preview,
            _ => Self::Write,
        }
    }
}

pub struct ComposerView {
    focus_handle: FocusHandle,
    store: Entity<MailStore>,
    draft_id: String,
    account_id: String,
    in_reply_to: Option<String>,
    dock_mode: ComposerDockMode,
    agent_draft_id: Option<String>,
    agent_note: Option<String>,
    to_input: Entity<InputState>,
    cc_input: Entity<InputState>,
    bcc_input: Entity<InputState>,
    subject_input: Entity<InputState>,
    body_input: Entity<TextareaState>,
    mass_mode: bool,
    mass_recipients_input: Entity<TextareaState>,
    show_cc_bcc: bool,
    view_mode: ComposerViewMode,
    align: TextAlign,
    font: ComposeFont,
    font_size_px: u16,
    text_color_hex: Option<String>,
    attachments: Vec<String>,
    signature_id: Option<String>,
    sig_footer_dark: bool,
    show_sig_studio: bool,
    sig_form: SignatureForm,
    show_tpl_save: bool,
    tpl_save_name_input: Entity<InputState>,
    tpl_save_default: bool,
    send_later: Option<SendLaterPreset>,
    show_send_later_menu: bool,
    remind_if_no_reply: bool,
    remind_custom_input: Entity<InputState>,
    remind_preset_label: Option<String>,
    remind_at_ts: Option<i64>,
    error_message: Option<String>,
    preview_measured_w: Rc<Cell<f32>>,
    preview_cache_key: u64,
    preview_tiles: Vec<RenderedTile>,
    _preview_task: Option<Task<()>>,
    _obs: Subscription,
}

impl EventEmitter<ComposerEvent> for ComposerView {}

impl ComposerView {
    pub fn new(
        draft: ComposeDraft,
        dock_mode: ComposerDockMode,
        store: Entity<MailStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let show_cc_bcc = !draft.cc.trim().is_empty() || !draft.bcc.trim().is_empty();
        let to_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("recipient@example.com")
                .default_value(draft.to.clone())
        });
        let cc_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Cc recipients")
                .default_value(draft.cc.clone())
        });
        let bcc_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Bcc recipients")
                .default_value(draft.bcc.clone())
        });
        let subject_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Subject")
                .default_value(draft.subject.clone())
        });
        let body_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Write your message… (Markdown supported: **bold**, *italic*, - list, [link](url))")
                .soft_wrap(true)
                .default_value(draft.body.clone())
        });

        let initial_sig = store
            .read(cx)
            .signatures()
            .iter()
            .find(|s| Some(s.id.as_str()) == draft.signature_id.as_deref())
            .cloned()
            .unwrap_or_default();

        let mass_mode = !draft.mass_recipients.is_empty();
        let mass_seed: String = draft
            .mass_recipients
            .iter()
            .map(|r| {
                if r.name.trim().is_empty() {
                    r.email.clone()
                } else {
                    format!("{}, {}", r.email, r.name)
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let mass_recipients_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("One recipient per line: alice@domain.com, Alice  (or Alice <alice@domain.com>)")
                .default_value(mass_seed)
        });
        let agent_note = draft.agent_draft_id.as_deref().and_then(|aid| {
            store
                .read(cx)
                .agent_drafts()
                .iter()
                .find(|d| d.id == aid)
                .map(|d| d.note.clone())
                .filter(|n| !n.trim().is_empty())
        });

        let mut sig_form = SignatureForm::new(window, cx);
        sig_form.load(&initial_sig, window, cx);

        let tpl_save_name_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Template name (e.g. Launch Outreach, Support Reply)")
        });
        let remind_custom_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("e.g. next tuesday 9am"));

        if draft.to.trim().is_empty() {
            to_input.update(cx, |s, cx| s.focus(window, cx));
        } else {
            body_input.update(cx, |s, cx| s.focus(window, cx));
        }

        let obs = cx.observe(&store, |_, _, cx| cx.notify());

        let wide_viewport = f32::from(window.viewport_size().width) >= 960.0;
        let prefer_split = mass_mode || (dock_mode == ComposerDockMode::Floating && wide_viewport);
        Self {
            focus_handle: cx.focus_handle(),
            store,
            draft_id: draft.id,
            account_id: draft.account_id,
            in_reply_to: draft.in_reply_to,
            dock_mode,
            agent_draft_id: draft.agent_draft_id,
            agent_note,
            to_input,
            cc_input,
            bcc_input,
            subject_input,
            body_input,
            mass_mode,
            mass_recipients_input,
            show_cc_bcc,
            view_mode: if prefer_split {
                ComposerViewMode::SplitLive
            } else {
                ComposerViewMode::Write
            },
            align: draft.align,
            font: draft.font,
            font_size_px: draft.font_size_px.clamp(12, 22),
            text_color_hex: draft.text_color_hex,
            attachments: draft.attachments,
            signature_id: draft.signature_id,
            sig_footer_dark: false,
            show_sig_studio: false,
            sig_form,
            show_tpl_save: false,
            tpl_save_name_input,
            tpl_save_default: false,
            send_later: draft.send_later,
            show_send_later_menu: false,
            remind_if_no_reply: draft.remind_if_no_reply,
            remind_custom_input,
            remind_preset_label: draft.remind_if_no_reply.then(|| "3d".into()),
            remind_at_ts: draft.remind_at_ts,
            error_message: None,
            preview_measured_w: Rc::new(Cell::new(0.0)),
            preview_cache_key: 0,
            preview_tiles: Vec::new(),
            _preview_task: None,
            _obs: obs,
        }
    }

    pub fn set_dock_mode(&mut self, mode: ComposerDockMode, cx: &mut Context<Self>) {
        if self.dock_mode != mode {
            self.dock_mode = mode;
            cx.notify();
        }
    }

    fn active_signature(&self, cx: &Context<Self>) -> Option<EmailSignature> {
        let id = self.signature_id.as_deref()?;
        self.store
            .read(cx)
            .signatures()
            .iter()
            .find(|s| s.id == id)
            .cloned()
    }

    /// Apply a [`FormatAction`] around the current selection (or insert a selected placeholder)
    /// via [`TextareaState::replace`] so caret position and atomic undo history are preserved.
    fn apply_format(&mut self, action: FormatAction, window: &mut Window, cx: &mut Context<Self>) {
        self.body_input.update(cx, |ta, cx| {
            let sel = ta.selected_range();
            let selected = ta.selected_value().to_string();
            let full = ta.value();
            let need_nl = sel.start > 0 && full.as_bytes().get(sel.start - 1) != Some(&b'\n');

            let (replacement, inner_range) = match action {
                FormatAction::Wrap {
                    prefix,
                    suffix,
                    placeholder,
                } => {
                    let body = if selected.is_empty() {
                        placeholder
                    } else {
                        selected.as_str()
                    };
                    let start = sel.start + prefix.len();
                    (
                        format!("{prefix}{body}{suffix}"),
                        start..(start + body.len()),
                    )
                }
                FormatAction::LinePrefix {
                    prefix,
                    placeholder,
                } => {
                    if !selected.is_empty() {
                        let prefixed = selected
                            .lines()
                            .map(|line| format!("{prefix}{line}"))
                            .collect::<Vec<_>>()
                            .join("\n");
                        let end = sel.start + prefixed.len();
                        (prefixed, sel.start..end)
                    } else {
                        let lead = if need_nl { "\n" } else { "" };
                        let start = sel.start + lead.len() + prefix.len();
                        (
                            format!("{lead}{prefix}{placeholder}"),
                            start..(start + placeholder.len()),
                        )
                    }
                }
                FormatAction::Block {
                    open,
                    close,
                    placeholder,
                } => {
                    let lead = if need_nl { "\n" } else { "" };
                    let body = if selected.is_empty() {
                        placeholder
                    } else {
                        selected.as_str()
                    };
                    let start = sel.start + lead.len() + open.len();
                    (
                        format!("{lead}{open}{body}{close}\n"),
                        start..(start + body.len()),
                    )
                }
            };

            ta.replace(replacement, window, cx);
            ta.set_selected_range(inner_range, cx);
            ta.focus(window, cx);
        });
        cx.notify();
    }

    fn insert_snippet(&mut self, snippet: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.body_input.update(cx, |ta, cx| {
            let sel = ta.selected_range();
            let full = ta.value();
            let prev = sel
                .start
                .checked_sub(1)
                .and_then(|i| full.as_bytes().get(i))
                .copied();
            let text = if sel.start == 0
                || matches!(prev, Some(b'\n' | b' '))
                || snippet.starts_with('\n')
            {
                snippet.to_owned()
            } else {
                format!(" {snippet}")
            };
            ta.replace(text, window, cx);
            ta.focus(window, cx);
        });
        cx.notify();
    }

    fn pick_attachments(&mut self, cx: &mut Context<Self>) {
        let entity = cx.entity();
        cx.spawn(async move |_, cx| {
            let paths = cx
                .background_executor()
                .spawn(async move { pick_files_native() })
                .await;
            if !paths.is_empty() {
                let _ = entity.update(cx, |this, cx| {
                    for p in paths {
                        if !this.attachments.contains(&p) {
                            this.attachments.push(p);
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn rich_options(&self) -> RichComposeOptions {
        RichComposeOptions {
            align: self.align,
            font: self.font,
            font_size_px: self.font_size_px,
            text_color_hex: self.text_color_hex.clone(),
        }
    }

    fn build_draft(&self, archive_after_send: bool, cx: &Context<Self>) -> ComposeDraft {
        let raw_body = self.body_input.read(cx).value().to_string();
        let active_sig = self.active_signature(cx);
        let opts = self.rich_options();
        let mass_recipients = if self.mass_mode {
            parse_mass_recipients(self.mass_recipients_input.read(cx).value().as_ref())
        } else {
            Vec::new()
        };
        let plain = if mass_recipients.is_empty() {
            compose_body_to_plain(&raw_body, active_sig.as_ref())
        } else {
            raw_body.clone()
        };
        let html = compose_rich_to_html(&raw_body, &opts, active_sig.as_ref());

        ComposeDraft {
            id: self.draft_id.clone(),
            account_id: self.account_id.clone(),
            to: self.to_input.read(cx).value().to_string(),
            cc: self.cc_input.read(cx).value().to_string(),
            bcc: self.bcc_input.read(cx).value().to_string(),
            subject: self.subject_input.read(cx).value().to_string(),
            body: plain,
            html_body: html,
            signature_id: self.signature_id.clone(),
            align: self.align,
            font: self.font,
            font_size_px: self.font_size_px,
            text_color_hex: self.text_color_hex.clone(),
            mass_recipients,
            agent_draft_id: self.agent_draft_id.clone(),
            archive_after_send,
            attachments: self.attachments.clone(),
            in_reply_to: self.in_reply_to.clone(),
            send_later: self.send_later,
            remind_if_no_reply: self.remind_if_no_reply,
            remind_at_ts: self.remind_at_ts,
        }
    }

    fn submit(&mut self, archive_after_send: bool, cx: &mut Context<Self>) {
        let draft = self.build_draft(archive_after_send, cx);
        if self.mass_mode {
            if draft.mass_recipients.is_empty() {
                self.error_message = Some(
                    "Paste at least one valid email recipient (one per line: email, Name).".into(),
                );
                cx.notify();
                return;
            }
        } else if draft.to.trim().is_empty() {
            self.error_message = Some("Add at least one recipient in To.".into());
            cx.notify();
            return;
        }
        self.error_message = None;
        cx.emit(ComposerEvent::Send(draft));
    }

    fn on_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if ev.keystroke.key == "escape" {
            if self.show_sig_studio {
                self.show_sig_studio = false;
                cx.notify();
            } else {
                cx.emit(ComposerEvent::Discard);
            }
        } else if ev.keystroke.key == "enter"
            && (ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform)
        {
            self.submit(ev.keystroke.modifiers.shift, cx);
        }
    }
}

impl Focusable for ComposerView {
    fn focus_handle(&self, _cx: &gpui_kit::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn pick_files_native() -> Vec<String> {
    for (bin, args) in [
        (
            "zenity",
            &["--file-selection", "--multiple", "--separator=\n"][..],
        ),
        (
            "kdialog",
            &["--getopenfilename", "--multiple", "--separate-output"][..],
        ),
    ] {
        if let Ok(out) = std::process::Command::new(bin).args(args).output()
            && out.status.success()
        {
            return String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_owned)
                .collect();
        }
    }
    Vec::new()
}

fn field_row(tokens: &S2Tokens, label: &str, input: &Entity<InputState>) -> gpui_kit::Div {
    div()
        .w_full()
        .h(px((32.0 * tokens.scale()).round()))
        .px(px(tokens.pad_x() + 4.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(tokens.gap_peer()))
        .child(
            div()
                .w(px(54.0))
                .text_size(px(tokens.text(TYPE_DETAIL)))
                .font_weight(WEIGHT_MEDIUM)
                .text_color(tokens.text_muted)
                .child(label.to_owned()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(Input::new(input).appearance(false).bordered(false)),
        )
}

fn render_signature_preview(
    tokens: &S2Tokens,
    sig: &EmailSignature,
    preview_width: f32,
    scale: f32,
    dark_preview: bool,
    entity: Entity<ComposerView>,
) -> gpui_kit::Div {
    let sig_edit = sig.clone();
    let e_edit = entity.clone();
    let e_dark = entity.clone();

    let header_bar = div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(SP_8))
        .child(
            row_bond(tokens)
                .child(
                    div()
                        .text_size(px(tokens.text(TYPE_DETAIL)))
                        .font_weight(WEIGHT_MEDIUM)
                        .text_color(tokens.text_muted)
                        .child("FOOTER"),
                )
                .child(pill_tag(
                    tokens,
                    tokens.gray_100,
                    tokens.text_secondary,
                    sig.name.clone(),
                )),
        )
        .child(
            row_bond(tokens)
                .child(
                    kit_btn(
                        "sig-preview-paper-toggle",
                        ButtonTone::Quiet,
                        None,
                        Some(if dark_preview { "Dark" } else { "Light" }),
                        Some("Toggle light vs dark email paper preview for footer"),
                    )
                    .xsmall()
                    .on_click(move |_, _, cx| {
                        e_dark.update(cx, |this, cx| {
                            this.sig_footer_dark = !this.sig_footer_dark;
                            cx.notify();
                        });
                    }),
                )
                .child(
                    kit_btn(
                        "sig-preview-edit",
                        ButtonTone::Quiet,
                        Some(icons::sliders()),
                        Some("Edit"),
                        Some("Customize signature in live studio"),
                    )
                    .xsmall()
                    .on_click(move |_, window, cx| {
                        let s = sig_edit.clone();
                        e_edit.update(cx, |this, cx| {
                            this.sig_form.load(&s, window, cx);
                            this.show_sig_studio = true;
                            cx.notify();
                        });
                    }),
                )
                .child(
                    kit_btn(
                        "sig-preview-off",
                        ButtonTone::Quiet,
                        Some(icons::close()),
                        None,
                        Some("Remove signature from this email"),
                    )
                    .xsmall()
                    .on_click(move |_, _, cx| {
                        entity.update(cx, |this, cx| {
                            this.signature_id = None;
                            cx.notify();
                        });
                    }),
                ),
        );

    let live_surface =
        render_live_signature_surface(sig, tokens, preview_width, scale, dark_preview, 190.0);

    div()
        .w_full()
        .flex_shrink_0()
        .px(px(SP_8))
        .py(px(SP_6))
        .rounded(px(RADIUS_MD))
        .bg(tokens.surface(SurfaceLayer::Layer1))
        .border_1()
        .border_color(tokens.border)
        .flex()
        .flex_col()
        .gap(px(SP_6))
        .child(header_bar)
        .child(live_surface)
}

impl Render for ComposerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = self.store.read(cx);
        let prefs = store.prefs().clone();
        let accounts = store.accounts().to_vec();
        let signatures = store.signatures().to_vec();
        let snippets = store.snippets().to_vec();
        let _ = store;

        let tokens = S2Tokens::from_prefs(window, &prefs);
        let entity = cx.entity();
        let active_sig = self.active_signature(cx);

        let vp_w = f32::from(window.viewport_size().width);
        let allow_split = vp_w >= SPLIT_MIN_VIEWPORT_W;
        let effective_mode = if !allow_split && self.view_mode == ComposerViewMode::SplitLive {
            ComposerViewMode::Write
        } else {
            self.view_mode
        };
        let max_w = if effective_mode == ComposerViewMode::SplitLive {
            1160.0
        } else {
            860.0
        };
        let (dialog_w, _) = dialog_bounds(window, max_w, 820.0);
        let compact_toolbar = dialog_w < TOOLBAR_FULL_MIN_W;

        let parsed_mass = if self.mass_mode {
            parse_mass_recipients(self.mass_recipients_input.read(cx).value().as_ref())
        } else {
            Vec::new()
        };

        let active_account_label = accounts
            .iter()
            .find(|a| a.id == self.account_id)
            .map(|a| {
                if a.label.trim().is_empty() || a.label.eq_ignore_ascii_case(&a.email) {
                    a.email.clone()
                } else {
                    format!("{} <{}>", a.label, a.email)
                }
            })
            .or_else(|| accounts.first().map(|a| a.email.clone()))
            .unwrap_or_else(|| "Default Account".into());

        let send_label = if self.mass_mode {
            match self.send_later {
                Some(preset) => format!("Schedule {} · {}", parsed_mass.len(), preset.label()),
                None => format!("Send to {}", parsed_mass.len()),
            }
        } else {
            match self.send_later {
                Some(preset) => format!("Schedule · {}", preset.label()),
                None => "Send".to_owned(),
            }
        };

        let title = if self.agent_draft_id.is_some() {
            "Agent Draft Review"
        } else if self.mass_mode {
            "Mass Campaign"
        } else if self.in_reply_to.is_some() {
            "Reply"
        } else {
            "New Message"
        };

        // Data-driven formatting toolbar (secondary tools collapse into "More" below 760px)
        let mut fmt_left = row_bond(&tokens).flex_wrap();
        for spec in FORMAT_SPECS.iter().filter(|s| !s.secondary) {
            let e = entity.clone();
            let act = spec.action;
            let icon = spec.icon.map(|f| f());
            let label = icon.is_none().then_some(spec.label);
            fmt_left = fmt_left.child(
                kit_btn(spec.id, ButtonTone::Quiet, icon, label, Some(spec.tooltip))
                    .xsmall()
                    .on_click(move |_, window, cx| {
                        e.update(cx, |this, cx| this.apply_format(act, window, cx));
                    }),
            );
        }

        fmt_left = fmt_left
            .child(hairline_v(&tokens))
            .children(TextAlign::ALL.into_iter().map(|al| {
                let e = entity.clone();
                let active = self.align == al;
                kit_btn(
                    ("fmt-align", al as usize),
                    if active {
                        ButtonTone::Secondary
                    } else {
                        ButtonTone::Quiet
                    },
                    None,
                    Some(al.short()),
                    Some(&format!("Align {}", al.label())),
                )
                .xsmall()
                .on_click(move |_, _, cx| {
                    e.update(cx, |this, cx| {
                        this.align = al;
                        cx.notify();
                    });
                })
            }))
            .child(hairline_v(&tokens))
            .child({
                let e = entity.clone();
                let next_font = match self.font {
                    ComposeFont::Sans => ComposeFont::Serif,
                    ComposeFont::Serif => ComposeFont::Mono,
                    ComposeFont::Mono => ComposeFont::Sans,
                };
                kit_btn(
                    "fmt-font",
                    ButtonTone::Quiet,
                    None,
                    Some(self.font.label()),
                    Some("Cycle font (Sans / Serif / Mono)"),
                )
                .xsmall()
                .on_click(move |_, _, cx| {
                    e.update(cx, |this, cx| {
                        this.font = next_font;
                        cx.notify();
                    });
                })
            })
            .child({
                let e = entity.clone();
                let next_sz = match self.font_size_px {
                    ..=13 => 15,
                    14..=15 => 17,
                    _ => 13,
                };
                let sz_label = format!("{}px", self.font_size_px);
                kit_btn(
                    "fmt-size",
                    ButtonTone::Quiet,
                    None,
                    Some(&sz_label),
                    Some("Cycle font size (13 / 15 / 17px)"),
                )
                .xsmall()
                .on_click(move |_, _, cx| {
                    e.update(cx, |this, cx| {
                        this.font_size_px = next_sz;
                        cx.notify();
                    });
                })
            })
            .child(hairline_v(&tokens));

        if compact_toolbar {
            let e_more = entity.clone();
            fmt_left = fmt_left.child(
                kit_btn(
                    "fmt-more",
                    ButtonTone::Quiet,
                    Some(icons::more()),
                    Some("More"),
                    Some("More formatting blocks"),
                )
                .xsmall()
                .dropdown_caret(true)
                .dropdown_menu(move |mut menu, _window, _cx| {
                    for spec in FORMAT_SPECS.iter().filter(|s| s.secondary) {
                        let e_item = e_more.clone();
                        let act = spec.action;
                        menu = menu.item(
                            PopupMenuItem::new(format!("{} — {}", spec.label, spec.tooltip))
                                .on_click(move |_, window, cx| {
                                    e_item
                                        .update(cx, |this, cx| this.apply_format(act, window, cx));
                                }),
                        );
                    }
                    menu
                }),
            );
        } else {
            for spec in FORMAT_SPECS.iter().filter(|s| s.secondary) {
                let e = entity.clone();
                let act = spec.action;
                fmt_left = fmt_left.child(
                    kit_btn(
                        spec.id,
                        ButtonTone::Quiet,
                        None,
                        Some(spec.label),
                        Some(spec.tooltip),
                    )
                    .xsmall()
                    .on_click(move |_, window, cx| {
                        e.update(cx, |this, cx| this.apply_format(act, window, cx));
                    }),
                );
            }
        }

        let format_toolbar = toolbar_bar(&tokens)
            .min_h(px(tokens.toolbar_height()))
            .h_auto()
            .py(px(SP_4))
            .flex_wrap()
            .flex_shrink_0()
            .bg(tokens.surface(SurfaceLayer::Layer1))
            .child(
                fmt_left
                    .child({
                        let snips = snippets.clone();
                        let e_sn = entity.clone();
                        let e_save_open = entity.clone();
                        kit_btn(
                            "fmt-snippets",
                            ButtonTone::Quiet,
                            None,
                            Some("Templates"),
                            Some("Insert or save reusable email body template"),
                        )
                        .xsmall()
                        .dropdown_caret(true)
                        .dropdown_menu(move |mut menu, _window, _cx| {
                            for sn in &snips {
                                let sn_clone = sn.clone();
                                let e_p = e_sn.clone();
                                menu = menu.item(PopupMenuItem::new(sn.name.clone()).on_click(
                                    move |_, window, cx| {
                                        let sn_c = sn_clone.clone();
                                        e_p.update(cx, |this, cx| {
                                            if this.subject_input.read(cx).value().trim().is_empty()
                                                && !sn_c.subject.trim().is_empty()
                                            {
                                                let subj = sn_c.subject.clone();
                                                this.subject_input.update(cx, |i, cx| {
                                                    i.set_value(subj, window, cx);
                                                });
                                            }
                                            this.align = sn_c.align;
                                            this.font = sn_c.font;
                                            if sn_c.font_size_px >= 11 {
                                                this.font_size_px = sn_c.font_size_px.clamp(12, 22);
                                            }
                                            if sn_c.body.trim_start().starts_with('<')
                                                && this
                                                    .body_input
                                                    .read(cx)
                                                    .value()
                                                    .trim()
                                                    .is_empty()
                                            {
                                                let b = sn_c.body.clone();
                                                this.body_input.update(cx, |i, cx| {
                                                    i.set_value(b, window, cx);
                                                });
                                                this.view_mode = ComposerViewMode::SplitLive;
                                                cx.notify();
                                            } else {
                                                this.insert_snippet(&sn_c.body, window, cx);
                                            }
                                        });
                                    },
                                ));
                            }
                            let e_so = e_save_open.clone();
                            menu.separator().item(
                                PopupMenuItem::new("Save current body as Template…")
                                    .icon(icons::compose())
                                    .on_click(move |_, _, cx| {
                                        e_so.update(cx, |this, cx| {
                                            this.show_tpl_save = !this.show_tpl_save;
                                            cx.notify();
                                        });
                                    }),
                            )
                        })
                    })
                    .child(hairline_v(&tokens))
                    .child({
                        let e = entity.clone();
                        kit_btn(
                            "fmt-attach",
                            ButtonTone::Quiet,
                            Some(icons::attachment()),
                            Some("Attach"),
                            Some("Attach file(s)"),
                        )
                        .xsmall()
                        .on_click(move |_, _, cx| {
                            e.update(cx, |this, cx| this.pick_attachments(cx))
                        })
                    }),
            )
            .child(
                row_peer(&tokens)
                    .child({
                        let sigs = signatures.clone();
                        let active_sig_id = self.signature_id.clone();
                        let e_sig = entity.clone();
                        let sig_btn_label = active_sig
                            .as_ref()
                            .map(|s| s.name.clone())
                            .unwrap_or_else(|| "No signature".into());
                        kit_btn(
                            "composer-sig-menu",
                            ButtonTone::Secondary,
                            Some(icons::sparkles()),
                            Some(&sig_btn_label),
                            Some("Choose or edit fancy email signature"),
                        )
                        .xsmall()
                        .dropdown_caret(true)
                        .dropdown_menu(move |mut menu, _window, _cx| {
                            let e_none = e_sig.clone();
                            menu = menu.item(
                                PopupMenuItem::new("No signature")
                                    .checked(active_sig_id.is_none())
                                    .on_click(move |_, _, cx| {
                                        e_none.update(cx, |this, cx| {
                                            this.signature_id = None;
                                            cx.notify();
                                        });
                                    }),
                            );
                            for sig in &sigs {
                                let sid = sig.id.clone();
                                let checked = active_sig_id.as_deref() == Some(sig.id.as_str());
                                let e_pick = e_sig.clone();
                                menu = menu.item(
                                    PopupMenuItem::new(format!(
                                        "{} · {}",
                                        sig.name,
                                        sig.style.label()
                                    ))
                                    .icon(icons::sparkles())
                                    .checked(checked)
                                    .on_click(
                                        move |_, _, cx| {
                                            let id = sid.clone();
                                            e_pick.update(cx, |this, cx| {
                                                this.signature_id = Some(id);
                                                cx.notify();
                                            });
                                        },
                                    ),
                                );
                            }
                            let e_studio = e_sig.clone();
                            let first_sig = sigs.first().cloned();
                            menu.separator().item(
                                PopupMenuItem::new("Signature Studio…")
                                    .icon(icons::sliders())
                                    .on_click(move |_, window, cx| {
                                        let fallback = first_sig.clone();
                                        e_studio.update(cx, |this, cx| {
                                            if let Some(s) = this.active_signature(cx).or(fallback)
                                            {
                                                this.sig_form.load(&s, window, cx);
                                            }
                                            this.show_sig_studio = !this.show_sig_studio;
                                            cx.notify();
                                        });
                                    }),
                            )
                        })
                    })
                    .child({
                        let e = entity.clone();
                        let tabs = if allow_split {
                            vec![
                                Tab::new().label("Write"),
                                Tab::new().label("Split"),
                                Tab::new().label("Preview"),
                            ]
                        } else {
                            vec![Tab::new().label("Write"), Tab::new().label("Preview")]
                        };
                        TabBar::new("composer-mode-tabs")
                            .segmented()
                            .xsmall()
                            .selected_index(effective_mode.index(allow_split))
                            .on_click(move |&idx, _, cx| {
                                e.update(cx, |this, cx| {
                                    this.view_mode = ComposerViewMode::from_index(idx, allow_split);
                                    cx.notify();
                                });
                            })
                            .children(tabs)
                    }),
            );

        // Inline Signature Studio powered by shared SignatureForm
        let sig_studio = self.show_sig_studio.then(|| {
            let e_st = entity.clone();
            let e_col = entity.clone();
            let e_new = entity.clone();
            let e_save = entity.clone();
            let e_del = entity.clone();
            let e_close = entity.clone();

            div()
                .w_full()
                .flex_shrink_0()
                .px(px(SP_12))
                .py(px(SP_8))
                .bg(tokens.surface(SurfaceLayer::Layer1))
                .flex()
                .flex_col()
                .gap(px(SP_6))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(SP_6))
                        .child(
                            row_peer(&tokens)
                                .flex_wrap()
                                .child(icons::icon(icons::sparkles(), 14.0, tokens.accent))
                                .child(
                                    div()
                                        .text_size(px(tokens.text(TYPE_TITLE_S)))
                                        .font_weight(WEIGHT_BOLD)
                                        .text_color(tokens.text_primary)
                                        .child("Signature Studio"),
                                )
                                .child(self.sig_form.render_style_picker(
                                    "sig-style",
                                    &tokens,
                                    move |st, cx| {
                                        e_st.update(cx, |this, cx| {
                                            this.sig_form.style = st;
                                            cx.notify();
                                        });
                                    },
                                )),
                        )
                        .child(
                            row_bond(&tokens)
                                .child(
                                    kit_btn(
                                        "sig-studio-new",
                                        ButtonTone::Secondary,
                                        Some(icons::compose()),
                                        Some("New"),
                                        Some("Create a fresh signature preset"),
                                    )
                                    .xsmall()
                                    .on_click(
                                        move |_, window, cx| {
                                            e_new.update(cx, |this, cx| {
                                                this.sig_form.start_new(window, cx);
                                                cx.notify();
                                            });
                                        },
                                    ),
                                )
                                .child(
                                    kit_btn(
                                        "sig-studio-close",
                                        ButtonTone::Quiet,
                                        Some(icons::close()),
                                        None,
                                        Some("Close Signature Studio"),
                                    )
                                    .xsmall()
                                    .on_click(
                                        move |_, _, cx| {
                                            e_close.update(cx, |this, cx| {
                                                this.show_sig_studio = false;
                                                cx.notify();
                                            });
                                        },
                                    ),
                                ),
                        ),
                )
                .child({
                    let e_dk = entity.clone();
                    let e_cd = entity.clone();
                    self.sig_form.render_live_studio(
                        "composer-sig-live",
                        &tokens,
                        window,
                        cx,
                        (dialog_w - 64.0).clamp(360.0, 720.0),
                        110.0,
                        move |cx| {
                            e_dk.update(cx, |this, cx| {
                                this.sig_form.preview_dark = !this.sig_form.preview_dark;
                                cx.notify();
                            });
                        },
                        move |cx| {
                            e_cd.update(cx, |this, cx| {
                                this.sig_form.show_html_code = !this.sig_form.show_html_code;
                                cx.notify();
                            });
                        },
                    )
                })
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(SP_8))
                        .child(self.sig_form.render_accent_picker(
                            "sig-color",
                            &tokens,
                            move |hex, cx| {
                                e_col.update(cx, |this, cx| {
                                    this.sig_form.accent_hex = hex;
                                    cx.notify();
                                });
                            },
                        ))
                        .child(
                            row_bond(&tokens)
                                .child(
                                    kit_btn(
                                        "sig-studio-delete",
                                        ButtonTone::Negative,
                                        Some(icons::trash()),
                                        Some("Delete"),
                                        Some("Delete this signature"),
                                    )
                                    .xsmall()
                                    .on_click(
                                        move |_, _, cx| {
                                            e_del.update(cx, |this, cx| {
                                                if let Some(id) = this.sig_form.sig_edit_id.clone()
                                                {
                                                    this.store.update(cx, |s, cx| {
                                                        s.delete_signature(&id);
                                                        cx.notify();
                                                    });
                                                    if this.signature_id.as_deref()
                                                        == Some(id.as_str())
                                                    {
                                                        this.signature_id = this
                                                            .store
                                                            .read(cx)
                                                            .signatures()
                                                            .first()
                                                            .map(|s| s.id.clone());
                                                    }
                                                }
                                                this.show_sig_studio = false;
                                                cx.notify();
                                            });
                                        },
                                    ),
                                )
                                .child(
                                    kit_btn(
                                        "sig-studio-save",
                                        ButtonTone::Accent,
                                        Some(icons::check()),
                                        Some("Save & Use"),
                                        Some("Save signature and set default for this account"),
                                    )
                                    .xsmall()
                                    .on_click(
                                        move |_, _, cx| {
                                            e_save.update(cx, |this, cx| {
                                                let sig = this.sig_form.to_signature(cx);
                                                let id = sig.id.clone();
                                                let acc = this.account_id.clone();
                                                this.store.update(cx, |s, cx| {
                                                    s.save_signature(sig);
                                                    s.set_default_signature(&acc, Some(id.clone()));
                                                    cx.notify();
                                                });
                                                this.signature_id = Some(id);
                                                this.show_sig_studio = false;
                                                cx.notify();
                                            });
                                        },
                                    ),
                                ),
                        ),
                )
        });

        // Attachment chip strip
        let attachment_strip = (!self.attachments.is_empty()).then(|| {
            let mut strip = div()
                .w_full()
                .flex_shrink_0()
                .px(px(tokens.pad_x() + 4.0))
                .py(px(SP_6))
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(SP_6));
            for (idx, path_str) in self.attachments.iter().enumerate() {
                let path = Path::new(path_str);
                let fname = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(path_str)
                    .to_owned();
                let size_lbl = std::fs::metadata(path)
                    .map(|m| format_bytes(m.len() as usize))
                    .unwrap_or_default();
                let e_rm = entity.clone();
                let p_rm = path_str.clone();
                strip = strip.child(
                    div()
                        .px(px(SP_8))
                        .py(px(3.0))
                        .rounded(px(RADIUS_PILL))
                        .bg(tokens.surface(SurfaceLayer::Layer1))
                        .border_1()
                        .border_color(tokens.border)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(SP_4))
                        .child(icons::icon(icons::attachment(), 12.0, tokens.text_muted))
                        .child(
                            div()
                                .text_size(px(tokens.text(TYPE_DETAIL)))
                                .font_weight(WEIGHT_MEDIUM)
                                .text_color(tokens.text_primary)
                                .child(fname),
                        )
                        .when(!size_lbl.is_empty(), |el| {
                            el.child(
                                div()
                                    .text_size(px(tokens.text(TYPE_DETAIL)))
                                    .text_color(tokens.text_muted)
                                    .child(size_lbl),
                            )
                        })
                        .child(
                            kit_btn(
                                ("att-rm", idx),
                                ButtonTone::Quiet,
                                Some(icons::close()),
                                None,
                                Some("Remove attachment"),
                            )
                            .xsmall()
                            .on_click(move |_, _, cx| {
                                let p = p_rm.clone();
                                e_rm.update(cx, |this, cx| {
                                    this.attachments.retain(|x| x != &p);
                                    cx.notify();
                                });
                            }),
                        ),
                );
            }
            strip
        });

        // Measured off-thread debounced Blitz HTML preview pane (uses `canvas` Rc<Cell<f32>> width!)
        let schedule_preview = |fallback_w: f32, this: &mut Self, cx: &mut Context<Self>| {
            let measured = this.preview_measured_w.get();
            let preview_w = if measured >= 120.0 {
                measured
            } else {
                fallback_w
            }
            .clamp(180.0, 960.0);
            let raw_body = this.body_input.read(cx).value().to_string();
            let merged_body = if let Some(first) = parsed_mass.first() {
                apply_merge_vars(&raw_body, first)
            } else {
                raw_body
            };
            let preview_html =
                compose_rich_to_html(&merged_body, &this.rich_options(), active_sig.as_ref());
            let theme = tokens.blitz_theme();
            let scale = window.scale_factor();
            let key = blitz_cache_key(&preview_html, preview_w, scale, 1.0, true, false, theme);
            if this.preview_cache_key != key {
                this.preview_cache_key = key;
                if let Some(hit) = lookup_cached_snapshot(key) {
                    this.preview_tiles = hit.tiles;
                    this._preview_task = None;
                } else {
                    let bg = cx.background_executor().clone();
                    let debounce_ms = if this.preview_tiles.is_empty() { 0 } else { 85 };
                    this._preview_task = Some(cx.spawn(async move |entity, cx| {
                        if debounce_ms > 0 {
                            bg.timer(Duration::from_millis(debounce_ms)).await;
                        }
                        let tiles = bg
                            .spawn(async move {
                                render_static_preview_tiles(
                                    &preview_html,
                                    preview_w,
                                    scale,
                                    false,
                                    theme,
                                )
                            })
                            .await;
                        let _ = entity.update(cx, |view, cx| {
                            if view.preview_cache_key == key {
                                view.preview_tiles = tiles;
                                cx.notify();
                            }
                        });
                    }));
                }
            }

            let width_cell = this.preview_measured_w.clone();
            let entity_probe = cx.entity();
            let width_probe = canvas(
                move |bounds, window, cx| {
                    let w = f32::from(bounds.size.width).floor();
                    if w >= 120.0 && (w - width_cell.get()).abs() >= 4.0 {
                        width_cell.set(w);
                        let ent = entity_probe.clone();
                        window.defer(cx, move |_, cx| {
                            ent.update(cx, |_, cx| cx.notify());
                        });
                    }
                },
                |_, _, _, _| {},
            )
            .w_full()
            .h(px(0.0));

            let tiles = this.preview_tiles.clone();
            div()
                .id("composer-preview-scroll")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .p(px(SP_12))
                .flex()
                .flex_col()
                .child(width_probe)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w_full()
                        .rounded(px(RADIUS_MD))
                        .border_1()
                        .border_color(tokens.border)
                        .overflow_hidden()
                        .children(tiles.into_iter().map(|tile| {
                            gpui_kit::img(tile.image)
                                .w(px(tile.css_w))
                                .h(px(tile.css_h))
                        })),
                )
        };

        // Intrinsic `flex_1().min_h_0()` writing & preview panes (zero hardcoded textarea heights)
        let editor_area = match effective_mode {
            ComposerViewMode::Preview => schedule_preview((dialog_w - 32.0).max(200.0), self, cx),
            ComposerViewMode::SplitLive => {
                let preview_pane = schedule_preview(((dialog_w - 48.0) * 0.5).max(200.0), self, cx);
                div()
                    .id("composer-split-live")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .flex_row()
                    .child(
                        div()
                            .id("composer-write-half")
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .h_full()
                            .px(px(tokens.pad_x() + 4.0))
                            .py(px(SP_8))
                            .border_r_1()
                            .border_color(tokens.border)
                            .flex()
                            .flex_col()
                            .child(
                                Textarea::new(&self.body_input)
                                    .appearance(false)
                                    .bordered(false)
                                    .flex_1()
                                    .w_full()
                                    .h_full(),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .child(preview_pane),
                    )
            }
            ComposerViewMode::Write => {
                let sig_card = active_sig.as_ref().map(|sig| {
                    render_signature_preview(
                        &tokens,
                        sig,
                        (dialog_w - 64.0).clamp(360.0, 760.0),
                        window.scale_factor(),
                        self.sig_footer_dark,
                        entity.clone(),
                    )
                });
                div()
                    .id("composer-write-pane")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .px(px(tokens.pad_x() + 4.0))
                    .py(px(SP_8))
                    .flex()
                    .flex_col()
                    .gap(px(SP_8))
                    .child(
                        div().flex_1().min_h_0().w_full().flex().flex_col().child(
                            Textarea::new(&self.body_input)
                                .appearance(false)
                                .bordered(false)
                                .flex_1()
                                .w_full()
                                .h_full(),
                        ),
                    )
                    .when_some(sig_card, |el, card| el.child(card))
            }
        };

        let is_floating = self.dock_mode == ComposerDockMode::Floating;
        let dock_mode_now = self.dock_mode;
        let e_drag = entity.clone();

        let header = toolbar_bar(&tokens)
            .when(is_floating, |el| {
                el.cursor_grab()
                    .on_mouse_down(MouseButton::Left, move |ev, _, cx| {
                        cx.stop_propagation();
                        e_drag.update(cx, |_, cx| {
                            cx.emit(ComposerEvent::StartDrag(ev.position));
                        });
                    })
            })
            .child(
                row_peer(&tokens)
                    .child(
                        div()
                            .text_size(px(tokens.text(TYPE_TITLE_M)))
                            .font_weight(WEIGHT_BOLD)
                            .text_color(tokens.text_primary)
                            .child(title),
                    )
                    .when(is_floating, |el| {
                        el.child(
                            div()
                                .text_size(px(tokens.text(TYPE_DETAIL)))
                                .text_color(tokens.text_muted)
                                .child("Drag to move"),
                        )
                    })
                    .when(!accounts.is_empty(), |el| {
                        let accts = accounts.clone();
                        let cur_id = self.account_id.clone();
                        let e_acc = entity.clone();
                        el.child(
                            kit_btn(
                                "composer-from-picker",
                                ButtonTone::Secondary,
                                Some(icons::user()),
                                Some(&active_account_label),
                                Some("Choose sending account"),
                            )
                            .xsmall()
                            .dropdown_caret(true)
                            .dropdown_menu(
                                move |mut menu, _window, _cx| {
                                    for acct in &accts {
                                        let aid = acct.id.clone();
                                        let checked = cur_id == acct.id;
                                        let e_set = e_acc.clone();
                                        menu = menu.item(
                                            PopupMenuItem::new(format!(
                                                "{} · {}",
                                                acct.label, acct.email
                                            ))
                                            .checked(checked)
                                            .on_click(move |_, _, cx| {
                                                let id = aid.clone();
                                                e_set.update(cx, |this, cx| {
                                                    this.account_id = id.clone();
                                                    let store_r = this.store.read(cx);
                                                    this.signature_id = store_r
                                                        .default_signature_for(&id)
                                                        .map(|s| s.id.clone());
                                                    let default_tpl =
                                                        store_r.default_snippet_for(&id).cloned();
                                                    let _ = store_r;
                                                    if this
                                                        .body_input
                                                        .read(cx)
                                                        .value()
                                                        .trim()
                                                        .is_empty()
                                                        && let Some(tpl) = default_tpl
                                                    {
                                                        this.align = tpl.align;
                                                        this.font = tpl.font;
                                                        if tpl.font_size_px >= 11 {
                                                            this.font_size_px =
                                                                tpl.font_size_px.clamp(12, 22);
                                                        }
                                                    }
                                                    cx.notify();
                                                });
                                            }),
                                        );
                                    }
                                    menu
                                },
                            ),
                        )
                    }),
            )
            .child(
                row_bond(&tokens)
                    .child({
                        let e = entity.clone();
                        kit_btn(
                            "composer-cc-toggle",
                            ButtonTone::Quiet,
                            None,
                            Some(if self.show_cc_bcc {
                                "Hide Cc"
                            } else {
                                "Cc / Bcc"
                            }),
                            Some("Toggle Cc and Bcc fields"),
                        )
                        .xsmall()
                        .selected(self.show_cc_bcc)
                        .on_click(move |_, _, cx| {
                            e.update(cx, |this, cx| {
                                this.show_cc_bcc = !this.show_cc_bcc;
                                cx.notify();
                            });
                        })
                    })
                    .child({
                        let e = entity.clone();
                        let mass = self.mass_mode;
                        kit_btn(
                            "composer-mass-toggle",
                            ButtonTone::Secondary,
                            Some(icons::send()),
                            Some(if mass { "Mass Send ✓" } else { "Mass Send" }),
                            Some("Individualized 1:1 mail-merge with {{first_name}}"),
                        )
                        .xsmall()
                        .selected(mass)
                        .on_click(move |_, _, cx| {
                            e.update(cx, |this, cx| {
                                this.mass_mode = !this.mass_mode;
                                if this.mass_mode {
                                    this.view_mode = ComposerViewMode::SplitLive;
                                }
                                cx.notify();
                            });
                        })
                    })
                    .child({
                        let e_dock = entity.clone();
                        let dock_icon = match dock_mode_now {
                            ComposerDockMode::DockedBelow => icons::arrow_down(),
                            ComposerDockMode::DockedAbove => icons::arrow_up(),
                            ComposerDockMode::Floating => icons::external_link(),
                        };
                        kit_btn(
                            "composer-dock-menu",
                            ButtonTone::Quiet,
                            Some(dock_icon),
                            Some(dock_mode_now.label()),
                            Some("Move composer: Below email, Above email, or Draggable floating"),
                        )
                        .xsmall()
                        .dropdown_caret(true)
                        .dropdown_menu(move |menu, _window, _cx| {
                            let e1 = e_dock.clone();
                            let e2 = e_dock.clone();
                            let e3 = e_dock.clone();
                            menu.item(
                                PopupMenuItem::new("Dock below email")
                                    .icon(icons::arrow_down())
                                    .checked(dock_mode_now == ComposerDockMode::DockedBelow)
                                    .on_click(move |_, _, cx| {
                                        e1.update(cx, |this, cx| {
                                            this.dock_mode = ComposerDockMode::DockedBelow;
                                            cx.emit(ComposerEvent::SetDockMode(
                                                ComposerDockMode::DockedBelow,
                                            ));
                                            cx.notify();
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new("Dock above email")
                                    .icon(icons::arrow_up())
                                    .checked(dock_mode_now == ComposerDockMode::DockedAbove)
                                    .on_click(move |_, _, cx| {
                                        e2.update(cx, |this, cx| {
                                            this.dock_mode = ComposerDockMode::DockedAbove;
                                            cx.emit(ComposerEvent::SetDockMode(
                                                ComposerDockMode::DockedAbove,
                                            ));
                                            cx.notify();
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new("Pop out (Draggable)")
                                    .icon(icons::external_link())
                                    .checked(dock_mode_now == ComposerDockMode::Floating)
                                    .on_click(move |_, _, cx| {
                                        e3.update(cx, |this, cx| {
                                            this.dock_mode = ComposerDockMode::Floating;
                                            cx.emit(ComposerEvent::SetDockMode(
                                                ComposerDockMode::Floating,
                                            ));
                                            cx.notify();
                                        });
                                    }),
                            )
                        })
                    })
                    .child({
                        let e = entity.clone();
                        kit_btn(
                            "composer-close",
                            ButtonTone::Quiet,
                            Some(icons::close()),
                            None,
                            Some("Discard (Esc)"),
                        )
                        .xsmall()
                        .on_click(move |_, _, cx| {
                            e.update(cx, |_, cx| cx.emit(ComposerEvent::Discard))
                        })
                    }),
            );

        let body = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .when_some(self.agent_note.clone(), |el, note| {
                let e_disc = entity.clone();
                let aid = self.agent_draft_id.clone();
                el.child(
                    div()
                        .w_full()
                        .flex_shrink_0()
                        .px(px(SP_12))
                        .py(px(SP_6))
                        .bg(tokens.accent_soft)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(SP_8))
                        .child(
                            row_peer(&tokens)
                                .child(icons::icon(icons::sparkles(), 14.0, tokens.accent))
                                .child(
                                    div()
                                        .text_size(px(tokens.text(TYPE_DETAIL)))
                                        .text_color(tokens.text_primary)
                                        .child(format!("Agent Draft: {note}")),
                                ),
                        )
                        .when_some(aid, |r, id| {
                            r.child(
                                kit_btn("discard-agent-draft", ButtonTone::Quiet, None, Some("Delete Draft"), None)
                                    .xsmall()
                                    .on_click(move |_, _, cx| {
                                        let id = id.clone();
                                        e_disc.update(cx, |this, cx| {
                                            this.store.update(cx, |s, cx| {
                                                s.discard_agent_draft(&id);
                                                cx.notify();
                                            });
                                            cx.emit(ComposerEvent::Discard);
                                        });
                                    }),
                            )
                        }),
                )
                .child(hairline_h(&tokens))
            })
            .when(!self.mass_mode, |el| {
                el.child(field_row(&tokens, "To", &self.to_input))
                    .child(hairline_h(&tokens))
            })
            .when(self.mass_mode, |el| {
                let e_var = entity.clone();
                el.child(
                    div()
                        .w_full()
                        .flex_shrink_0()
                        .px(px(SP_12))
                        .py(px(SP_6))
                        .bg(tokens.surface(SurfaceLayer::Layer1))
                        .flex()
                        .flex_col()
                        .gap(px(SP_4))
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(tokens.text(TYPE_DETAIL)))
                                        .font_weight(WEIGHT_MEDIUM)
                                        .text_color(tokens.text_secondary)
                                        .child(format!(
                                            "Mass Recipients ({} parsed · individualized private 1:1 emails)",
                                            parsed_mass.len()
                                        )),
                                )
                                .child(
                                    kit_btn("insert-merge-name", ButtonTone::Secondary, None, Some("+ {{first_name}}"), Some("Insert recipient first-name merge variable"))
                                        .xsmall()
                                        .on_click(move |_, window, cx| {
                                            e_var.update(cx, |this, cx| {
                                                this.insert_snippet("{{first_name}}", window, cx);
                                            });
                                        }),
                                ),
                        )
                        .child(Textarea::new(&self.mass_recipients_input).h(px(68.0))),
                )
                .child(hairline_h(&tokens))
            })
            .when(self.show_cc_bcc, |el| {
                el.child(field_row(&tokens, "Cc", &self.cc_input))
                    .child(hairline_h(&tokens))
                    .child(field_row(&tokens, "Bcc", &self.bcc_input))
                    .child(hairline_h(&tokens))
            })
            .child(field_row(&tokens, "Subject", &self.subject_input))
            .child(hairline_h(&tokens))
            .child(format_toolbar)
            .child(hairline_h(&tokens))
            .when_some(sig_studio, |el, panel| {
                el.child(panel).child(hairline_h(&tokens))
            })
            .when(self.show_tpl_save, |el| {
                let e_def = entity.clone();
                let e_save_tpl = entity.clone();
                let e_cancel_tpl = entity.clone();
                let make_def = self.tpl_save_default;
                el.child(
                    div()
                        .w_full()
                        .flex_shrink_0()
                        .px(px(SP_12))
                        .py(px(SP_8))
                        .bg(tokens.surface(SurfaceLayer::Layer1))
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(SP_8))
                        .child(
                            div()
                                .text_size(px(tokens.text(TYPE_DETAIL)))
                                .font_weight(WEIGHT_BOLD)
                                .text_color(tokens.text_primary)
                                .child("Save Reusable Body:"),
                        )
                        .child(input_shell(
                            &tokens,
                            Input::new(&self.tpl_save_name_input).appearance(false).bordered(false),
                        ))
                        .child(action_btn(
                            "tpl-save-default-toggle",
                            &tokens,
                            ButtonTone::Secondary,
                            None,
                            Some(if make_def { "Auto-fill for this account ✓" } else { "Auto-fill on Compose" }),
                            Some("Automatically pre-fill this body every time you compose from this account"),
                            make_def,
                            move |_, cx| {
                                e_def.update(cx, |this, cx| {
                                    this.tpl_save_default = !this.tpl_save_default;
                                    cx.notify();
                                });
                            },
                        ))
                        .child(
                            kit_btn("tpl-save-commit", ButtonTone::Accent, Some(icons::check()), Some("Save Template"), Some("Save current body + formatting as reusable template"))
                                .xsmall()
                                .on_click(move |_, window, cx| {
                                    e_save_tpl.update(cx, |this, cx| {
                                        let raw_name = this.tpl_save_name_input.read(cx).value().trim().to_owned();
                                        let id = make_timestamp_id("tpl");
                                        let tpl = QuickSnippet {
                                            id: id.clone(),
                                            name: if raw_name.is_empty() { "Reusable Body".into() } else { raw_name },
                                            subject: this.subject_input.read(cx).value().to_string(),
                                            body: this.body_input.read(cx).value().to_string(),
                                            align: this.align,
                                            font: this.font,
                                            font_size_px: this.font_size_px,
                                            text_color_hex: this.text_color_hex.clone(),
                                        };
                                        let acc = this.account_id.clone();
                                        let set_def = this.tpl_save_default;
                                        this.store.update(cx, |s, cx| {
                                            s.save_snippet(tpl);
                                            if set_def {
                                                s.set_default_snippet(&acc, Some(id));
                                            }
                                            cx.notify();
                                        });
                                        this.tpl_save_name_input.update(cx, |i, cx| i.set_value("", window, cx));
                                        this.show_tpl_save = false;
                                        this.tpl_save_default = false;
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            kit_btn("tpl-save-cancel", ButtonTone::Quiet, Some(icons::close()), None, Some("Cancel"))
                                .xsmall()
                                .on_click(move |_, _, cx| {
                                    e_cancel_tpl.update(cx, |this, cx| {
                                        this.show_tpl_save = false;
                                        cx.notify();
                                    });
                                }),
                        ),
                )
                .child(hairline_h(&tokens))
            })
            .when_some(attachment_strip, |el, strip| {
                el.child(strip).child(hairline_h(&tokens))
            })
            .child(editor_area)
            .when_some(self.error_message.as_ref(), |el, msg| {
                el.child(
                    div()
                        .flex_shrink_0()
                        .mx(px(SP_12))
                        .mb(px(SP_6))
                        .px(px(SP_12))
                        .py(px(SP_6))
                        .rounded(px(RADIUS_MD))
                        .bg(tokens.negative_soft)
                        .text_color(tokens.negative)
                        .text_size(px(tokens.text(TYPE_BODY_S)))
                        .child(msg.clone()),
                )
            })
            .when(self.show_send_later_menu, |el| {
                let mut strip = div()
                    .w_full()
                    .flex_shrink_0()
                    .px(px(SP_12))
                    .py(px(SP_6))
                    .bg(tokens.surface(SurfaceLayer::Layer1))
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(SP_6))
                    .child(
                        div()
                            .text_size(px(tokens.text(TYPE_DETAIL)))
                            .font_weight(WEIGHT_MEDIUM)
                            .text_color(tokens.text_muted)
                            .child("Send later:"),
                    )
                    .child({
                        let e_now = entity.clone();
                        action_btn(
                            "send-later-now",
                            &tokens,
                            ButtonTone::Secondary,
                            None,
                            Some("Send now"),
                            None,
                            self.send_later.is_none(),
                            move |_, cx| {
                                e_now.update(cx, |this, cx| {
                                    this.send_later = None;
                                    this.show_send_later_menu = false;
                                    cx.notify();
                                });
                            },
                        )
                    });
                for preset in SendLaterPreset::ALL {
                    let e_p = entity.clone();
                    strip = strip.child(action_btn(
                        ("send-later-preset", preset as usize),
                        &tokens,
                        ButtonTone::Secondary,
                        None,
                        Some(preset.label()),
                        None,
                        self.send_later == Some(preset),
                        move |_, cx| {
                            e_p.update(cx, |this, cx| {
                                this.send_later = Some(preset);
                                this.show_send_later_menu = false;
                                cx.notify();
                            });
                        },
                    ));
                }
                el.child(hairline_h(&tokens)).child(strip)
            });

        let footer = div()
            .w_full()
            .px(px(SP_12))
            .py(px(SP_8))
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(SP_8))
            .child(
                row_peer(&tokens)
                    .flex_wrap()
                    .child({
                        let e = entity.clone();
                        action_btn(
                            "composer-send",
                            &tokens,
                            ButtonTone::Accent,
                            Some(icons::send()),
                            Some(&send_label),
                            Some("Ctrl+Enter"),
                            false,
                            move |_, cx| e.update(cx, |this, cx| this.submit(false, cx)),
                        )
                    })
                    .when(!self.mass_mode && self.in_reply_to.is_some(), |row| {
                        let e = entity.clone();
                        row.child(action_btn(
                            "composer-send-archive",
                            &tokens,
                            ButtonTone::Secondary,
                            Some(icons::archive()),
                            Some("Send & Archive"),
                            Some("Ctrl+Shift+Enter"),
                            false,
                            move |_, cx| e.update(cx, |this, cx| this.submit(true, cx)),
                        ))
                    })
                    .child({
                        let e = entity.clone();
                        action_btn(
                            "composer-send-later",
                            &tokens,
                            ButtonTone::Secondary,
                            Some(icons::clock()),
                            Some("Send Later"),
                            None,
                            self.send_later.is_some() || self.show_send_later_menu,
                            move |_, cx| {
                                e.update(cx, |this, cx| {
                                    this.show_send_later_menu = !this.show_send_later_menu;
                                    cx.notify();
                                });
                            },
                        )
                    })
                    .child({
                        let e = entity.clone();
                        let active = self.remind_if_no_reply;
                        let label = if let Some(lbl) = &self.remind_preset_label && active {
                            format!("Remind ({lbl})")
                        } else if active {
                            "Remind (3d)".into()
                        } else {
                            "Remind if no reply".into()
                        };
                        kit_btn("composer-remind-pill", ButtonTone::Secondary, Some(icons::bell()), Some(&label), Some("Auto-bump to Inbox if no reply arrives"))
                            .selected(active)
                            .dropdown_caret(true)
                            .dropdown_menu(move |mut menu, _window, _cx| {
                                for (title, expr) in [
                                    ("In 1 day", "in 1 day"),
                                    ("In 3 days", "in 3 days"),
                                    ("In 1 week", "in 1 week"),
                                    ("Tomorrow 9am", "tomorrow 9am"),
                                    ("Next Monday 9am", "next monday 9am"),
                                ] {
                                    let e_p = e.clone();
                                    let expr_s = expr.to_owned();
                                    let title_s = title.to_owned();
                                    menu = menu.item(
                                        PopupMenuItem::new(title)
                                            .icon(icons::bell())
                                            .on_click(move |_, _, cx| {
                                                let now = crate::store::triage::unix_now();
                                                let parsed = crate::store::triage::parse_natural_datetime(&expr_s, now);
                                                e_p.update(cx, |this, cx| {
                                                    this.remind_if_no_reply = true;
                                                    this.remind_at_ts = parsed.map(|(ts, _)| ts);
                                                    this.remind_preset_label = Some(title_s.clone());
                                                    cx.notify();
                                                });
                                            }),
                                    );
                                }
                                let e_off = e.clone();
                                menu.separator().item(
                                    PopupMenuItem::new("Turn off reminder")
                                        .icon(icons::close())
                                        .on_click(move |_, _, cx| {
                                            e_off.update(cx, |this, cx| {
                                                this.remind_if_no_reply = false;
                                                this.remind_at_ts = None;
                                                this.remind_preset_label = None;
                                                cx.notify();
                                            });
                                        }),
                                )
                            })
                    })
                    .when(self.remind_if_no_reply, |el| {
                        let e = entity.clone();
                        let custom_in = self.remind_custom_input.clone();
                        el.child(
                            div().w(px(155.0)).child(
                                Input::new(&self.remind_custom_input)
                                    .xsmall()
                                    .appearance(true)
                                    .bordered(true),
                            ),
                        )
                        .child(
                            kit_btn("composer-remind-apply", ButtonTone::Quiet, Some(icons::check()), None, Some("Parse natural date (e.g. 'next tuesday 9am')"))
                                .xsmall()
                                .on_click(move |_, _, cx| {
                                    let raw = custom_in.read(cx).value().to_string();
                                    let now = crate::store::triage::unix_now();
                                    if let Some((ts, nice)) = crate::store::triage::parse_natural_datetime(&raw, now) {
                                        e.update(cx, |this, cx| {
                                            this.remind_if_no_reply = true;
                                            this.remind_at_ts = Some(ts);
                                            this.remind_preset_label = Some(nice);
                                            this.error_message = None;
                                            cx.notify();
                                        });
                                    } else {
                                        e.update(cx, |this, cx| {
                                            this.error_message = Some(
                                                "Try e.g. 'next tuesday 9am', 'in 2 days', or 'tomorrow 8am'".into(),
                                            );
                                            cx.notify();
                                        });
                                    }
                                }),
                        )
                    }),
            )
            .child({
                let e = entity;
                action_btn(
                    "composer-discard",
                    &tokens,
                    ButtonTone::Quiet,
                    Some(icons::trash()),
                    Some("Discard"),
                    None,
                    false,
                    move |_, cx| e.update(cx, |_, cx| cx.emit(ComposerEvent::Discard)),
                )
            })
            .into_any_element();

        if is_floating {
            let (float_w, float_h) = dialog_bounds(window, max_w.min(720.0), 600.0);
            surface(&tokens, SurfaceLayer::Elevated)
                .id("composer-floating")
                .w(px(float_w))
                .h(px(float_h))
                .rounded(px(RADIUS_CONTAINER))
                .overflow_hidden()
                .flex()
                .flex_col()
                .track_focus(&self.focus_handle)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .on_click(|_, _, cx| cx.stop_propagation())
                .on_key_down(cx.listener(Self::on_key_down))
                .child(div().w_full().flex_shrink_0().child(header))
                .child(hairline_h(&tokens))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .child(body),
                )
                .child(hairline_h(&tokens))
                .child(div().w_full().flex_shrink_0().child(footer))
        } else {
            surface(&tokens, SurfaceLayer::Layer1)
                .id("composer-docked")
                .size_full()
                .overflow_hidden()
                .flex()
                .flex_col()
                .track_focus(&self.focus_handle)
                .on_key_down(cx.listener(Self::on_key_down))
                .child(div().w_full().flex_shrink_0().child(header))
                .child(hairline_h(&tokens))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .child(body),
                )
                .child(hairline_h(&tokens))
                .child(div().w_full().flex_shrink_0().child(footer))
        }
    }
}
