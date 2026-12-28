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

use crate::store::mass_mail::{
    MassCampaignRun, MassPacing, MassRecipient, MergeDiagnostics, RecipientSendState,
    ResolvedToken, VarSource, lint_campaign, parse_recipients_detailed,
};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::resizable::{ResizableState, h_resizable, resizable_panel};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{Disableable as _, IconName};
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
    RichComposeOptions, SendLaterPreset, TextAlign, compose_body_to_plain, compose_rich_to_html,
};
use crate::ui::atoms::{
    action_btn, hairline_h, hairline_v, input_shell, kit_btn, pill_tag, row_bond, row_peer,
    surface, toolbar_bar,
};
use crate::ui::icons;
use crate::ui::tokens::{
    ButtonTone, RADIUS_CONTAINER, RADIUS_MD, RADIUS_PILL, S2Tokens, SP_4, SP_6, SP_8, SP_12,
    SurfaceLayer, TYPE_BODY_S, TYPE_DETAIL, TYPE_TITLE_M, TYPE_TITLE_S, WEIGHT_BOLD, WEIGHT_MEDIUM,
};
use crate::views::blitz_pane::{RenderedTile, render_static_html_with_policy};
use crate::views::format_bytes;
use crate::views::signature_editor::{SignatureForm, make_timestamp_id};

/// Events emitted by [`ComposerView`] to [`WorkspaceView`].
#[derive(Clone, Debug)]
pub enum ComposerEvent {
    Send(Box<ComposeDraft>, Option<String>),
    Review(Option<String>),
    OpenAll,
    Maximize,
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

#[derive(Clone, Copy)]
enum Field {
    Subject,
    Body,
}

#[derive(Clone, PartialEq)]
struct PreviewKey {
    revision: u64,
    index: usize,
    email: Option<String>,
    mode: ComposerViewMode,
    width: f32,
    scale: f32,
    dark: bool,
    theme: crate::ui::tokens::BlitzThemeColors,
    signature: Option<String>,
    options: RichComposeOptions,
    store: u64,
    mass: bool,
}

fn recipient_seed(rows: &[MassRecipient]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let keys = rows
        .iter()
        .flat_map(|r| r.vars.keys())
        .collect::<std::collections::BTreeSet<_>>();
    let mut csv = String::from("email,name");
    let cell = |csv: &mut String, value: &str| {
        csv.push_str(",\"");
        csv.push_str(&value.replace('"', "\"\""));
        csv.push('"');
    };
    for key in &keys {
        cell(&mut csv, key);
    }
    for row in rows {
        csv.push('\n');
        csv.push_str(&row.email);
        cell(&mut csv, &row.name);
        for key in &keys {
            cell(&mut csv, row.vars.get(*key).map_or("", String::as_str));
        }
    }
    csv
}

pub(super) fn campaign_controls(
    run: &MassCampaignRun,
    store: &Entity<MailStore>,
    t: &S2Tokens,
) -> gpui_kit::Div {
    use RecipientSendState::*;
    let total = run.count(|s| !matches!(s, Skipped));
    let done = run.count(|s| !matches!(s, Queued | Sending { .. } | Skipped));
    let mut row = row_bond(t)
        .flex_wrap()
        .child(run.summary())
        .child(format!("{}s", run.started_at.elapsed().as_secs()));
    type CampaignAction = (&'static str, fn(&mut MailStore));
    let mut actions: Vec<CampaignAction> = Vec::new();
    if run.statuses.contains(&Queued) {
        if run.paused {
            actions.push(("Resume", MailStore::resume_campaign));
        } else {
            actions.push(("Pause", MailStore::pause_campaign));
        }
        actions.push(("Cancel", MailStore::cancel_campaign));
    } else if !run.pending() && run.count(|s| matches!(s, Failed(_))) > 0 {
        actions.push(("Retry Failed", MailStore::retry_failed_campaign));
    }
    for (i, (label, action)) in actions.into_iter().enumerate() {
        let store = store.clone();
        row = row.child(
            kit_btn(
                ("campaign-action", i),
                ButtonTone::Secondary,
                None,
                Some(label),
                None,
            )
            .xsmall()
            .on_click(move |_, _, cx| {
                store.update(cx, |s, cx| {
                    action(s);
                    cx.notify();
                })
            }),
        );
    }
    let mut detail = div()
        .id("delivery-problems")
        .max_h(px(90.))
        .flex()
        .flex_col();
    for (r, state) in run.draft.mass_recipients.iter().zip(&run.statuses) {
        if let Failed(reason) | Unconfirmed(reason) = state {
            detail = detail.child(format!("{} · {reason}", r.email));
        }
    }
    div()
        .flex()
        .flex_col()
        .p(px(SP_6))
        .text_size(px(TYPE_BODY_S))
        .child(row)
        .child(Progress::new("campaign-progress").value(100. * done as f32 / total.max(1) as f32))
        .child(detail.overflow_y_scrollbar())
}

pub struct ComposerView {
    saved: Option<ComposeDraft>,
    recipients: Vec<MassRecipient>,
    parsing: bool,
    last_paste: String,
    paste_task: Option<Task<()>>,
    paste_diag: MergeDiagnostics,
    diagnostics: MergeDiagnostics,
    lint_revision: Option<u64>,
    confirm_missing: Option<bool>,
    notice: Option<String>,
    drawer: bool,
    show_note: bool,
    note_input: Entity<InputState>,
    override_input: Entity<TextareaState>,
    override_subject: Entity<InputState>,
    last_focused_field: Field,
    pacing: MassPacing,
    revision: u64,
    preview_idx: usize,
    preview_key: Option<PreviewKey>,
    preview_tokens: Vec<ResolvedToken>,
    preview_subject: String,
    bounds: (f32, f32),
    split_state: Entity<ResizableState>,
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
    attachment_sizes: std::collections::HashMap<String, String>,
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

    preview_tiles: Vec<RenderedTile>,
    _preview_task: Option<Task<()>>,
    _obs: Vec<Subscription>,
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
        let mass_seed = recipient_seed(&draft.mass_recipients);
        let note_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Personal note · {note}")
                .default_value(
                    draft
                        .mass_recipients
                        .first()
                        .and_then(|r| r.vars.get("note"))
                        .cloned()
                        .unwrap_or_default(),
                )
        });
        let override_subject = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Personal subject")
                .default_value(
                    draft
                        .mass_recipients
                        .first()
                        .and_then(|r| r.subject_override.clone())
                        .unwrap_or_default(),
                )
        });
        let override_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .soft_wrap(true)
                .placeholder("Custom body for this recipient")
                .default_value(
                    draft
                        .mass_recipients
                        .first()
                        .and_then(|r| r.body_override.clone())
                        .unwrap_or_default(),
                )
        });
        let mass_recipients_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Paste Sheets, CSV, or Name <email> rows")
                .default_value(mass_seed.clone())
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
        } else if draft
            .mass_recipients
            .first()
            .is_some_and(|r| r.body_override.is_some())
        {
            override_input.update(cx, |s, cx| s.focus(window, cx));
        } else {
            body_input.update(cx, |s, cx| s.focus(window, cx));
        }

        let versions = |s: &MailStore| (s.composer_version(), s.campaign_version);
        let mut last = versions(store.read(cx));
        let obs = vec![
            cx.observe(&store, move |this, store, cx| {
                let next = versions(store.read(cx));
                if next.0 != last.0 || (this.mass_mode && next.1 != last.1) {
                    cx.notify();
                }
                last = next;
            }),
            cx.subscribe(&subject_input, |this, _, ev: &InputEvent, cx| match ev {
                InputEvent::Change => this.edited(cx),
                InputEvent::Focus => this.last_focused_field = Field::Subject,
                _ => {}
            }),
            cx.subscribe(&body_input, |this, _, ev: &InputEvent, cx| match ev {
                InputEvent::Change => this.edited(cx),
                InputEvent::Focus => this.last_focused_field = Field::Body,
                _ => {}
            }),
            cx.subscribe_in(
                &mass_recipients_input,
                window,
                |this, _, ev: &InputEvent, win, cx| {
                    if matches!(ev, InputEvent::Change) {
                        this.parse_paste(win, cx);
                    }
                },
            ),
            cx.subscribe(&note_input, |this, input, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change)
                    && let Some(r) = this.recipients.get_mut(this.preview_idx)
                {
                    r.vars
                        .insert("note".into(), input.read(cx).value().to_string());
                    this.edited(cx);
                }
            }),
            cx.subscribe(&override_input, |this, _, ev: &InputEvent, cx| match ev {
                InputEvent::Change => this.editor_changed(cx),
                InputEvent::Focus => this.last_focused_field = Field::Body,
                _ => {}
            }),
            cx.subscribe(&override_subject, |this, _, ev: &InputEvent, cx| match ev {
                InputEvent::Change => this.editor_changed(cx),
                InputEvent::Focus => this.last_focused_field = Field::Subject,
                _ => {}
            }),
        ];
        Self::measure_attachments(&draft.attachments, cx);
        let prefer_split = mass_mode || dock_mode == ComposerDockMode::Floating;
        Self {
            saved: draft.agent_draft_id.as_ref().map(|_| draft.clone()),
            recipients: draft.mass_recipients,
            last_paste: mass_seed,
            parsing: false,
            paste_task: None,
            paste_diag: Default::default(),
            diagnostics: Default::default(),
            lint_revision: None,
            confirm_missing: None,
            drawer: false,
            show_note: false,
            notice: None,
            note_input,
            override_input,
            override_subject,
            last_focused_field: Field::Body,
            pacing: draft.pacing,
            revision: 0,
            preview_idx: 0,
            preview_key: None,
            preview_tokens: vec![],
            preview_subject: String::new(),
            bounds: (0., 0.),
            split_state: cx.new(|_| ResizableState::default()),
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
            attachment_sizes: Default::default(),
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

            preview_tiles: Vec::new(),
            _preview_task: None,
            _obs: obs,
        }
    }

    pub(super) fn is_campaign(&self, id: &str) -> bool {
        self.draft_id == id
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
        self.body_editor().update(cx, |ta, cx| {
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
        self.editor_changed(cx);
    }

    fn insert_snippet(&mut self, snippet: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.body_editor().update(cx, |ta, cx| {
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
        self.editor_changed(cx);
    }

    fn measure_attachments(paths: &[String], cx: &mut Context<Self>) {
        if paths.is_empty() {
            return;
        }
        let paths = paths.to_vec();
        cx.spawn(async move |weak, cx| {
            let sizes = cx
                .background_executor()
                .spawn(async move {
                    paths
                        .into_iter()
                        .map(|p| {
                            let size = std::fs::metadata(&p)
                                .map(|m| format_bytes(m.len() as usize))
                                .unwrap_or_else(|_| "Unavailable".into());
                            (p, size)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.attachment_sizes.extend(sizes);
                cx.notify();
            });
        })
        .detach();
    }

    fn pick_attachments(&mut self, cx: &mut Context<Self>) {
        let entity = cx.entity();
        cx.spawn(async move |_, cx| {
            let paths = cx
                .background_executor()
                .spawn(async move { pick_files_native() })
                .await;
            if !paths.is_empty() {
                entity.update(cx, |this, cx| {
                    Self::measure_attachments(&paths, cx);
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
        ComposeDraft {
            id: self.draft_id.clone(),
            account_id: self.account_id.clone(),
            to: self.to_input.read(cx).value().to_string(),
            cc: self.cc_input.read(cx).value().to_string(),
            bcc: self.bcc_input.read(cx).value().to_string(),
            subject: self.subject_input.read(cx).value().to_string(),
            body: raw_body,
            html_body: String::new(),
            signature_id: self.signature_id.clone(),
            align: self.align,
            font: self.font,
            font_size_px: self.font_size_px,
            text_color_hex: self.text_color_hex.clone(),
            pacing: self.pacing,
            mass_recipients: if self.mass_mode {
                self.recipients.clone()
            } else {
                Vec::new()
            },
            agent_draft_id: self.agent_draft_id.clone(),
            archive_after_send,
            attachments: self.attachments.clone(),
            in_reply_to: self.in_reply_to.clone(),
            send_later: self.send_later,
            remind_if_no_reply: self.remind_if_no_reply,
            remind_at_ts: self.remind_at_ts,
        }
    }

    fn selected(&self) -> Option<&MassRecipient> {
        self.recipients
            .get(self.preview_idx)
            .filter(|_| self.mass_mode)
    }

    fn subject_editor(&self) -> &Entity<InputState> {
        if self
            .selected()
            .is_some_and(|r| r.subject_override.is_some())
        {
            &self.override_subject
        } else {
            &self.subject_input
        }
    }

    fn body_editor(&self) -> &Entity<TextareaState> {
        if self.selected().is_some_and(|r| r.body_override.is_some()) {
            &self.override_input
        } else {
            &self.body_input
        }
    }

    // Programmatic replace/set_value edits are silent in GPUI Kit. Keep the
    // selected row in sync for both keyboard edits and toolbar actions.
    fn editor_changed(&mut self, cx: &mut Context<Self>) {
        if self.mass_mode
            && let Some(r) = self.recipients.get_mut(self.preview_idx)
        {
            if let Some(subject) = &mut r.subject_override {
                *subject = self.override_subject.read(cx).value().to_string();
            }
            if let Some(body) = &mut r.body_override {
                *body = self.override_input.read(cx).value().to_string();
            }
        }
        self.edited(cx);
    }

    fn edited(&mut self, cx: &mut Context<Self>) {
        self.revision += 1;
        self.confirm_missing = None;
        self.error_message = None;
        cx.notify();
    }

    fn select_recipient(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.preview_idx = index.min(self.recipients.len().saturating_sub(1));
        let rec = self.recipients.get(self.preview_idx);
        let note = rec
            .and_then(|r| r.vars.get("note"))
            .cloned()
            .unwrap_or_default();
        let body = rec
            .and_then(|r| r.body_override.clone())
            .unwrap_or_default();
        self.note_input
            .update(cx, |s, cx| s.set_value(note, window, cx));
        let subject = rec
            .and_then(|r| r.subject_override.clone())
            .unwrap_or_default();
        self.override_subject
            .update(cx, |s, cx| s.set_value(subject, window, cx));
        self.override_input
            .update(cx, |s, cx| s.set_value(body, window, cx));
        cx.notify();
    }

    fn jump_missing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let missing = &self.diagnostics.missing_by_recipient;
        if let Some((&i, _)) = missing
            .range(self.preview_idx + 1..)
            .next()
            .or_else(|| missing.first_key_value())
        {
            self.select_recipient(i, window, cx);
        }
    }

    fn parse_paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.mass_recipients_input.read(cx).value();
        if raw.as_ref() == self.last_paste {
            return;
        }
        self.last_paste = raw.to_string();
        self.parsing = true;
        self.edited(cx);
        let bg = cx.background_executor().clone();
        self.paste_task = Some(cx.spawn_in(window, async move |weak, cx| {
            bg.timer(Duration::from_millis(70)).await;
            let parsed = bg
                .spawn(async move { parse_recipients_detailed(&raw) })
                .await;
            let _ = weak.update_in(cx, |this, window, cx| {
                let mut previous: std::collections::HashMap<_, _> = this
                    .recipients
                    .drain(..)
                    .map(|r| (r.email.to_ascii_lowercase(), r))
                    .collect();
                this.recipients = parsed.recipients;
                for r in &mut this.recipients {
                    if let Some(old) = previous.remove(&r.email.to_ascii_lowercase()) {
                        r.excluded = old.excluded;
                        r.subject_override = old.subject_override;
                        r.body_override = old.body_override;
                        for (key, val) in old.vars {
                            if !this.paste_diag.detected_columns.contains(&key) {
                                r.vars.entry(key).or_insert(val);
                            }
                        }
                    }
                }
                this.paste_diag = parsed.diagnostics;
                this.parsing = false;
                this.select_recipient(this.preview_idx, window, cx);
                this.edited(cx);
            });
        }));
    }

    pub fn enable_mass(&mut self, import: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.mass_mode = true;
        self.drawer = true;
        self.view_mode = ComposerViewMode::SplitLive;
        if import {
            let mut imported = Vec::new();
            let mut seen: std::collections::HashSet<_> = self
                .recipients
                .iter()
                .map(|r| r.email.to_lowercase())
                .collect();
            let mut skipped = 0;
            for ad in self.store.read(cx).agent_drafts() {
                if Some(ad.id.as_str()) == self.store.read(cx).pending_review_id() {
                    skipped += 1;
                    continue;
                }
                let rows = if ad.mass_recipients.is_empty() {
                    parse_recipients_detailed(&ad.to).recipients
                } else {
                    ad.mass_recipients.clone()
                };
                if rows.is_empty() {
                    skipped += 1;
                }
                for mut r in rows {
                    if !seen.insert(r.email.to_lowercase()) {
                        skipped += 1;
                        continue;
                    }
                    if !ad.note.is_empty() {
                        r.vars
                            .entry("note".into())
                            .or_insert_with(|| ad.note.clone());
                    }
                    r.subject_override.get_or_insert_with(|| ad.subject.clone());
                    r.body_override.get_or_insert_with(|| ad.body.clone());
                    imported.push(r);
                }
            }
            let count = imported.len();
            self.recipients.extend(imported);
            self.last_paste = recipient_seed(&self.recipients);
            self.mass_recipients_input
                .update(cx, |s, cx| s.set_value(self.last_paste.clone(), window, cx));
            self.paste_task = None;
            self.parsing = false;
            self.paste_diag = MergeDiagnostics::default();
            self.select_recipient(0, window, cx);
            self.body_editor()
                .update(cx, |state, cx| state.focus(window, cx));
            self.notice = Some(format!(
                "Imported {count} · skipped {skipped}. Check sender and shared attachments. Staged drafts are kept."
            ));
        }
        if !import {
            self.mass_recipients_input
                .update(cx, |s, cx| s.focus(window, cx));
        }
        self.edited(cx);
    }

    fn review_neighbor(&self, step: isize, cx: &Context<Self>) -> Option<String> {
        let store = self.store.read(cx);
        let drafts = store.agent_drafts();
        let i = drafts
            .iter()
            .position(|d| Some(&d.id) == self.agent_draft_id.as_ref())?;
        (1..drafts.len())
            .map(|n| {
                &drafts[(i as isize + step * n as isize).rem_euclid(drafts.len() as isize) as usize]
            })
            .find(|d| Some(d.id.as_str()) != store.pending_review_id())
            .map(|d| d.id.clone())
    }

    pub fn save_review(&mut self, cx: &mut Context<Self>) -> bool {
        if self.agent_draft_id.is_none() {
            return true;
        }
        if self.mass_mode && (self.parsing || !self.paste_diag.invalid_lines.is_empty()) {
            self.error_message =
                Some("Wait for recipient checks or correct invalid rows before leaving.".into());
            cx.notify();
            return false;
        }
        let draft = self.build_draft(false, cx);
        if self.saved.as_ref() == Some(&draft) {
            return true;
        }
        let result = self.store.update(cx, |s, cx| {
            let result = s.update_agent_draft_from_compose(&draft);
            cx.notify();
            result
        });
        if let Err(e) = result {
            self.error_message = Some(e);
            cx.notify();
            return false;
        }
        self.saved = Some(draft);
        true
    }

    fn review(&mut self, step: isize, discard: bool, cx: &mut Context<Self>) {
        let next = self.review_neighbor(step, cx);
        if discard {
            let Some(id) = self.agent_draft_id.as_deref() else {
                return;
            };
            let result = self.store.update(cx, |s, cx| {
                let result = s.discard_agent_draft(id);
                cx.notify();
                result
            });
            if let Err(e) = result {
                self.error_message = Some(e);
                cx.notify();
                return;
            }
        } else if !self.save_review(cx) || next.is_none() {
            return;
        }
        cx.emit(ComposerEvent::Review(next));
    }

    fn submit(&mut self, archive: bool, cx: &mut Context<Self>) {
        self.send(archive, false, false, cx);
    }

    fn send(&mut self, archive: bool, next: bool, confirmed: bool, cx: &mut Context<Self>) {
        let mut draft = self.build_draft(archive, cx);
        let next_after_mass = self.review_neighbor(1, cx);
        let result = (|| -> Result<(), String> {
            self.store.read(cx).validate_sender(&draft)?;
            if self.mass_mode {
                if self.parsing || !self.paste_diag.invalid_lines.is_empty() {
                    return Err("Finish correcting invalid recipients before sending.".into());
                }
                if self
                    .store
                    .read(cx)
                    .active_campaign
                    .as_ref()
                    .is_some_and(|run| run.draft.id == draft.id)
                {
                    return Err("This campaign has already started.".into());
                }
                if self.lint_revision != Some(self.revision) {
                    self.diagnostics =
                        lint_campaign(&draft.subject, &draft.body, &draft.mass_recipients);
                    self.lint_revision = Some(self.revision);
                }
                if !self.diagnostics.unresolved_tokens.is_empty() && !confirmed {
                    self.confirm_missing = Some(next);
                    return Err("Some variables would be blank.".into());
                }
                self.store.update(cx, |s, cx| {
                    let result = s.start_mass_campaign(draft);
                    cx.notify();
                    result
                })?;
                self.agent_draft_id = None;
                self.confirm_missing = None;
                if next {
                    cx.emit(ComposerEvent::Review(next_after_mass));
                }
            } else {
                if draft.to.trim().is_empty() {
                    return Err("Add at least one recipient in To.".into());
                }
                if !self.save_review(cx) {
                    return Err(self.error_message.clone().unwrap_or_default());
                }
                let sig = self.active_signature(cx);
                draft.html_body =
                    compose_rich_to_html(&draft.body, &self.rich_options(), sig.as_ref());
                draft.body = compose_body_to_plain(&draft.body, sig.as_ref());
                cx.emit(ComposerEvent::Send(
                    Box::new(draft),
                    if next {
                        self.review_neighbor(1, cx)
                    } else {
                        None
                    },
                ));
            }
            Ok(())
        })();
        self.error_message = result.err();
        cx.notify();
    }

    fn schedule_preview(
        &mut self,
        mode: ComposerViewMode,
        width: f32,
        tokens: &S2Tokens,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let signature_only = mode == ComposerViewMode::Write;
        let w = if signature_only {
            (width - 64.).clamp(180., 760.)
        } else if self.preview_measured_w.get() > 120. {
            self.preview_measured_w.get()
        } else if mode == ComposerViewMode::SplitLive {
            (width - 48.) * 0.5
        } else {
            width - 32.
        };
        let key = PreviewKey {
            revision: if signature_only && !self.mass_mode {
                0
            } else {
                self.revision
            },
            index: self.preview_idx,
            email: self
                .recipients
                .get(self.preview_idx)
                .map(|r| r.email.clone()),
            mode,
            width: w.clamp(180., 1200.).floor(),
            scale: window.scale_factor(),
            dark: signature_only && self.sig_footer_dark,
            theme: tokens.blitz_theme(),
            signature: self.signature_id.clone(),
            options: self.rich_options(),
            store: self.store.read(cx).composer_version().1,
            mass: self.mass_mode,
        };
        if self.preview_key.as_ref() == Some(&key) {
            return;
        }
        let needs_lint = key.mass && self.lint_revision != Some(key.revision);
        if !key.mass {
            self.lint_revision = None;
        }
        if self.preview_key.as_ref().is_some_and(|prev| {
            prev.index != key.index
                || prev.email != key.email
                || prev.mode != key.mode
                || prev.mass != key.mass
        }) {
            self.preview_tiles.clear();
        }
        self.preview_key = Some(key.clone());
        self.preview_tokens.clear();
        self.preview_subject.clear();
        let bg = cx.background_executor().clone();
        self._preview_task = Some(cx.spawn(async move |entity, cx| {
            bg.timer(Duration::from_millis(85)).await;
            let Ok((signature, subject, body, recipient, rows)) = entity.update(cx, |this, cx| {
                (
                    this.active_signature(cx),
                    this.subject_input.read(cx).value(),
                    this.body_input.read(cx).value(),
                    if key.mass {
                        this.recipients.get(key.index).cloned()
                    } else {
                        None
                    },
                    needs_lint.then(|| this.recipients.clone()),
                )
            }) else {
                return;
            };
            let job = key.clone();
            let (diag, subject, tokens, tiles) = bg
                .spawn(async move {
                    let diag = rows.map(|rows| lint_campaign(&subject, &body, &rows));
                    let mut tokens = Vec::new();
                    let (subject, raw) = if let Some(r) = recipient {
                        let (s, b) = r.render(&subject, &body);
                        tokens.extend(s.tokens);
                        tokens.extend(b.tokens);
                        (s.text.replace(['\r', '\n'], " "), b.text)
                    } else {
                        (subject.to_string(), body.to_string())
                    };
                    let html = if signature_only {
                        signature.map(|s| s.to_html()).unwrap_or_default()
                    } else {
                        compose_rich_to_html(&raw, &job.options, signature.as_ref())
                    };
                    let tiles = if html.is_empty() {
                        Vec::new()
                    } else {
                        render_static_html_with_policy(
                            &html, job.width, job.scale, job.dark, job.theme, false, None,
                        )
                    };
                    (diag, subject, tokens, tiles)
                })
                .await;
            let _ = entity.update(cx, |this, cx| {
                if this.preview_key.as_ref() == Some(&key) {
                    this.preview_tiles = tiles;
                    this.preview_tokens = tokens;
                    this.preview_subject = subject;
                    if let Some(diag) = diag {
                        this.diagnostics = diag;
                        this.lint_revision = Some(key.revision);
                    }
                    cx.notify();
                }
            });
        }));
    }
    fn queue_header(&self, t: &S2Tokens, cx: &mut Context<Self>) -> gpui_kit::Div {
        let drafts = self.store.read(cx).agent_drafts();
        let pos = drafts
            .iter()
            .position(|d| Some(&d.id) == self.agent_draft_id.as_ref())
            .map_or(0, |i| i + 1);
        let mut row = row_bond(t)
            .px(px(SP_8))
            .flex_wrap()
            .child(format!("Agent Draft {pos} / {}", drafts.len()));
        for (i, label) in [
            "Prev (Alt+[)",
            "Next (Alt+])",
            "Send & Next",
            "Discard & Next",
            "Open All as Mass",
        ]
        .into_iter()
        .enumerate()
        {
            row = row.child(
                kit_btn(
                    ("review", i),
                    ButtonTone::Secondary,
                    None,
                    Some(label),
                    None,
                )
                .xsmall()
                .on_click(cx.listener(move |this, _, _, cx| match i {
                    0 => this.review(-1, false, cx),
                    1 => this.review(1, false, cx),
                    2 => this.send(false, true, false, cx),
                    3 => this.review(1, true, cx),
                    _ => {
                        if this.save_review(cx) {
                            cx.emit(ComposerEvent::OpenAll);
                        }
                    }
                })),
            );
        }
        row.when(self.agent_note.is_some(), |r| {
            r.child(
                kit_btn(
                    "review-note",
                    ButtonTone::Quiet,
                    None,
                    Some("Agent note"),
                    None,
                )
                .xsmall()
                .selected(self.show_note)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.show_note = !this.show_note;
                    cx.notify();
                })),
            )
        })
    }

    fn drawer(&self, t: &S2Tokens, cx: &mut Context<Self>) -> gpui_kit::Div {
        let total = self.recipients.len();
        let active = self.recipients.iter().filter(|r| !r.excluded).count();
        let n = self.store.read(cx).agent_drafts().len();
        let invalid = self.paste_diag.invalid_lines.len() + self.diagnostics.invalid_lines.len();
        let missing = self.diagnostics.unresolved_tokens.len();
        let duplicates =
            self.paste_diag.duplicate_emails.len() + self.diagnostics.duplicate_emails.len();
        let health = if self.parsing || self.lint_revision != Some(self.revision) {
            Tag::info().child("Checking…")
        } else if invalid > 0 {
            Tag::danger().child(format!("{invalid} invalid"))
        } else if missing > 0 {
            Tag::warning().child(format!("{missing} missing vars"))
        } else if active == 0 {
            Tag::warning().child("No recipients")
        } else {
            Tag::success().child("Ready")
        };
        let paste = kit_btn(
            "paste",
            ButtonTone::Secondary,
            None,
            Some("Paste / CSV"),
            None,
        )
        .xsmall()
        .selected(self.drawer)
        .on_click(cx.listener(|this, _, _, cx| {
            this.drawer = !this.drawer;
            cx.notify();
        }));
        let import = kit_btn(
            "import",
            ButtonTone::Secondary,
            None,
            Some(&format!("Import Agent Drafts ({n})")),
            Some("Copy addresses, notes, subjects and bodies into this campaign"),
        )
        .xsmall()
        .disabled(n == 0 || self.parsing)
        .on_click(cx.listener(|this, _, window, cx| {
            if this.agent_draft_id.is_some() {
                if this.save_review(cx) {
                    cx.emit(ComposerEvent::OpenAll);
                }
            } else {
                this.enable_mass(true, window, cx);
            }
        }));
        let mut drawer = div()
            .w_full()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(SP_4))
            .px(px(SP_8))
            .py(px(SP_4))
            .child(
                row_bond(t)
                    .flex_wrap()
                    .child(format!("Recipients ({active} active / {total} total)"))
                    .child(paste)
                    .child(import)
                    .child(health)
                    .when_some(self.selected(), |row, r| {
                        let label = match (r.subject_override.is_some(), r.body_override.is_some())
                        {
                            (true, true) => "Personal subject & body",
                            (true, false) => "Personal subject",
                            (false, true) => "Personal body",
                            _ => return row,
                        };
                        row.child(
                            div()
                                .text_color(t.text_secondary)
                                .truncate()
                                .child(format!("{label} · {}", r.email)),
                        )
                    })
                    .when(duplicates > 0, |r| {
                        r.child(Tag::warning().child(format!("{duplicates} duplicates")))
                    }),
            );
        if self.drawer {
            if let Some(line) = self.paste_diag.invalid_lines.first() {
                drawer = drawer.child(
                    div()
                        .truncate()
                        .text_color(t.negative)
                        .child(format!("Check row · {line}")),
                );
            }
            let mut chips = div()
                .id("mass-rows")
                .flex()
                .flex_wrap()
                .gap(px(SP_4))
                .max_h(px(76.))
                .flex_1()
                .min_w_0();
            for (idx, r) in self.recipients.iter().enumerate() {
                let name = if r.name.is_empty() { &r.email } else { &r.name };
                let company = r.resolve_var("company").0;
                let label = if company.is_empty() {
                    name.clone()
                } else {
                    format!("{name} · {company}")
                };
                chips = chips.child(
                    row_bond(t)
                        .when(
                            self.diagnostics.missing_by_recipient.contains_key(&idx),
                            |row| row.child(div().text_color(t.notice).child("●")),
                        )
                        .child(
                            kit_btn(
                                ("recipient", idx),
                                ButtonTone::Secondary,
                                None,
                                Some(&label),
                                Some(&r.email),
                            )
                            .xsmall()
                            .selected(idx == self.preview_idx)
                            .on_click(cx.listener(
                                move |this, _, window, cx| this.select_recipient(idx, window, cx),
                            )),
                        )
                        .child(
                            kit_btn(
                                ("exclude", idx),
                                ButtonTone::Quiet,
                                None,
                                Some(if r.excluded { "Include" } else { "×" }),
                                Some("Toggle exclusion"),
                            )
                            .xsmall()
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if let Some(row) = this.recipients.get_mut(idx) {
                                        row.excluded = !row.excluded;
                                        this.edited(cx);
                                    }
                                },
                            )),
                        ),
                );
            }
            drawer = drawer.child(
                row_peer(t)
                    .w_full()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Textarea::new(&self.mass_recipients_input).h(px(72.))),
                    )
                    .child(chips.overflow_y_scrollbar()),
            );
            if let Some(r) = self.recipients.get(self.preview_idx) {
                let custom = r.body_override.is_some();
                drawer = drawer.child(
                    row_bond(t)
                        .child("VIP")
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(Input::new(&self.note_input).xsmall()),
                        )
                        .child(
                            kit_btn(
                                "body-override",
                                ButtonTone::Secondary,
                                None,
                                Some(if custom {
                                    "Reset to template"
                                } else {
                                    "Custom body"
                                }),
                                None,
                            )
                            .xsmall()
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    if let Some(r) = this.recipients.get_mut(this.preview_idx) {
                                        r.body_override = r
                                            .body_override
                                            .is_none()
                                            .then(|| this.body_input.read(cx).value().to_string());
                                        this.select_recipient(this.preview_idx, window, cx);
                                        this.edited(cx);
                                    }
                                },
                            )),
                        )
                        .when(r.subject_override.is_some(), |el| {
                            el.child(
                                kit_btn(
                                    "subject-reset",
                                    ButtonTone::Quiet,
                                    None,
                                    Some("Use template subject"),
                                    None,
                                )
                                .xsmall()
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        if let Some(r) = this.recipients.get_mut(this.preview_idx) {
                                            r.subject_override = None;
                                            this.edited(cx);
                                        }
                                    },
                                )),
                            )
                        }),
                );
            }
        }
        drawer
    }

    fn variable_strip(&self, t: &S2Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let mut vars: Vec<String> = [
            "{first-name}",
            "{full-name}",
            "{company}",
            "{first-name | there}",
            "{?company}…{/company}",
            "{note}",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        for key in self
            .diagnostics
            .detected_columns
            .union(&self.paste_diag.detected_columns)
        {
            let token = format!("{{{}}}", key.replace('_', "-"));
            if !vars.contains(&token) {
                vars.push(token);
            }
        }
        let mut strip = row_bond(t)
            .id("variables")
            .w_full()
            .px(px(SP_8))
            .flex_shrink_0()
            .h(px(30.));
        for (i, token) in vars.into_iter().enumerate() {
            strip = strip.child(
                kit_btn(("var", i), ButtonTone::Secondary, None, Some(&token), None)
                    .xsmall()
                    .flex_shrink_0()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if matches!(this.last_focused_field, Field::Body)
                            && this.view_mode == ComposerViewMode::Preview
                        {
                            this.view_mode = ComposerViewMode::SplitLive;
                        }
                        match this.last_focused_field {
                            Field::Subject => this.subject_editor().update(cx, |s, cx| {
                                s.replace(token.clone(), window, cx);
                                s.focus(window, cx);
                            }),
                            Field::Body => this.body_editor().update(cx, |s, cx| {
                                s.replace(token.clone(), window, cx);
                                s.focus(window, cx);
                            }),
                        }
                        this.editor_changed(cx);
                    })),
            );
        }
        strip.overflow_x_scrollbar()
    }

    fn scrubber(&self, t: &S2Tokens, cx: &mut Context<Self>) -> gpui_kit::Div {
        let n = self.recipients.len();
        let Some(r) = self.recipients.get(self.preview_idx) else {
            return div();
        };
        let mut tokens = row_bond(t)
            .id("resolved")
            .w_full()
            .h(px(28.))
            .flex_shrink_0();
        let mut seen = std::collections::HashSet::new();
        for token in &self.preview_tokens {
            if !seen.insert((&token.key, &token.value)) {
                continue;
            }
            let tag = match token.source {
                VarSource::Explicit => Tag::success(),
                VarSource::Derived => Tag::info(),
                VarSource::Fallback => Tag::warning(),
                VarSource::Missing => Tag::danger(),
            };
            tokens = tokens.child(tag.outline().child(format!(
                "{} → {} · {:?}",
                token.raw, token.value, token.source
            )));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(SP_4))
            .w_full()
            .flex_shrink_0()
            .text_size(px(TYPE_BODY_S))
            .child(
                row_bond(t)
                    .child(
                        kit_btn(
                            "prev",
                            ButtonTone::Quiet,
                            None,
                            Some("‹"),
                            Some("Previous preview"),
                        )
                        .xsmall()
                        .on_click(cx.listener(|this, _, window, cx| {
                            let n = this.recipients.len().max(1);
                            this.select_recipient((this.preview_idx + n - 1) % n, window, cx);
                        })),
                    )
                    .child(format!("{} / {n}", self.preview_idx + 1))
                    .child(
                        kit_btn(
                            "next",
                            ButtonTone::Quiet,
                            None,
                            Some("›"),
                            Some("Next preview"),
                        )
                        .xsmall()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.select_recipient(
                                (this.preview_idx + 1) % this.recipients.len().max(1),
                                window,
                                cx,
                            )
                        })),
                    )
                    .when(!self.diagnostics.missing_by_recipient.is_empty(), |el| {
                        el.child(
                            kit_btn(
                                "jump",
                                ButtonTone::Secondary,
                                None,
                                Some("Next missing"),
                                None,
                            )
                            .xsmall()
                            .on_click(
                                cx.listener(|this, _, window, cx| this.jump_missing(window, cx)),
                            ),
                        )
                    }),
            )
            .child(format!(
                "To: {}{}",
                r.email,
                if r.excluded { " (excluded)" } else { "" }
            ))
            .child(format!("Subject: {}", self.preview_subject))
            .when(!self.preview_tokens.is_empty(), |el| {
                el.child(tokens.overflow_x_scrollbar())
            })
    }

    fn mass_actions(&self, t: &S2Tokens, cx: &mut Context<Self>) -> gpui_kit::Div {
        let mut row = row_bond(t).flex_wrap();
        if let Some(next) = self.confirm_missing {
            row = row
                .child(
                    kit_btn(
                        "fix-missing",
                        ButtonTone::Secondary,
                        None,
                        Some("Fix missing"),
                        None,
                    )
                    .xsmall()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.confirm_missing = None;
                        this.drawer = true;
                        this.view_mode = if this.bounds.0 >= SPLIT_MIN_VIEWPORT_W {
                            ComposerViewMode::SplitLive
                        } else {
                            ComposerViewMode::Preview
                        };
                        this.error_message = None;
                        this.jump_missing(window, cx);
                        cx.notify();
                    })),
                )
                .child(
                    kit_btn(
                        "anyway",
                        ButtonTone::Negative,
                        None,
                        Some("Send anyway"),
                        None,
                    )
                    .xsmall()
                    .on_click(cx.listener(move |this, _, _, cx| this.send(false, next, true, cx))),
                );
        }
        row.child(
            TabBar::new("pace")
                .segmented()
                .xsmall()
                .children(["Instant", "Gentle 2–4s", "Careful 5–10s"].map(|s| Tab::new().label(s)))
                .selected_index(self.pacing as usize)
                .on_click(cx.listener(|this, &i, _, cx| {
                    this.pacing = [MassPacing::Instant, MassPacing::Gentle, MassPacing::Careful][i];
                    cx.notify();
                })),
        )
        .child(
            kit_btn(
                "test-self",
                ButtonTone::Secondary,
                None,
                Some("Send Test"),
                Some("Send only to the selected sender"),
            )
            .xsmall()
            .disabled(self.parsing || self.recipients.is_empty())
            .on_click(cx.listener(|this, _, _, cx| {
                let draft = this.build_draft(false, cx);
                match this
                    .store
                    .update(cx, |s, _| s.send_test_to_self(&draft, this.preview_idx))
                {
                    Ok(msg) => {
                        this.notice = Some(msg);
                        this.error_message = None;
                    }
                    Err(e) => this.error_message = Some(e),
                }
                cx.notify();
            })),
        )
    }
    fn on_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.agent_draft_id.is_some()
            && ev.keystroke.modifiers.alt
            && matches!(ev.keystroke.key.as_str(), "[" | "]")
        {
            cx.stop_propagation();
            self.review(if ev.keystroke.key == "[" { -1 } else { 1 }, false, cx);
        } else if ev.keystroke.key == "escape" {
            cx.stop_propagation();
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
    tiles: &[RenderedTile],
    dark_preview: bool,
    entity: Entity<ComposerView>,
) -> gpui_kit::Div {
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
                        e_edit.update(cx, |this, cx| {
                            if let Some(s) = this.active_signature(cx) {
                                this.sig_form.load(&s, window, cx);
                            }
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

    let live_surface = div()
        .id("write-signature")
        .max_h(px(140.))
        .w_full()
        .flex()
        .flex_col()
        .children(tiles.iter().map(|tile| {
            gpui_kit::img(tile.image.clone())
                .flex_shrink_0()
                .w(px(tile.css_w))
                .h(px(tile.css_h))
        }))
        .overflow_scrollbar();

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
        let tokens = S2Tokens::from_prefs(window, store.prefs());
        let dialog_w = self.bounds.0;
        let allow_split = dialog_w >= SPLIT_MIN_VIEWPORT_W;
        let effective_mode = if !allow_split && self.view_mode == ComposerViewMode::SplitLive {
            ComposerViewMode::Write
        } else {
            self.view_mode
        };
        let compact_toolbar = dialog_w < TOOLBAR_FULL_MIN_W;
        let entity = cx.entity();
        self.schedule_preview(effective_mode, dialog_w, &tokens, window, cx);
        let store = self.store.read(cx);
        let accounts = store.accounts();
        let has_accounts = !accounts.is_empty();
        let active_sig = store
            .signatures()
            .iter()
            .find(|s| Some(&s.id) == self.signature_id.as_ref());
        let active_count = self.recipients.iter().filter(|r| !r.excluded).count();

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
            .unwrap_or_else(|| "Choose sender".into());

        let send_label = if self.mass_mode {
            match self.send_later {
                Some(preset) => format!("Schedule {} · {}", active_count, preset.label()),
                None => format!("Send to {}", active_count),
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
                        let source = self.store.clone();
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
                            for sn in source.read(_cx).snippets() {
                                let sn_clone = sn.clone();
                                let e_p = e_sn.clone();
                                menu = menu.item(PopupMenuItem::new(sn.name.clone()).on_click(
                                    move |_, window, cx| {
                                        let sn_c = sn_clone.clone();
                                        e_p.update(cx, |this, cx| {
                                            if this
                                                .subject_editor()
                                                .read(cx)
                                                .value()
                                                .trim()
                                                .is_empty()
                                                && !sn_c.subject.trim().is_empty()
                                            {
                                                let subj = sn_c.subject.clone();
                                                this.subject_editor().update(cx, |i, cx| {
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
                                                    .body_editor()
                                                    .read(cx)
                                                    .value()
                                                    .trim()
                                                    .is_empty()
                                            {
                                                let b = sn_c.body.clone();
                                                this.body_editor().update(cx, |i, cx| {
                                                    i.set_value(b, window, cx);
                                                });
                                                this.view_mode = ComposerViewMode::SplitLive;
                                                this.editor_changed(cx);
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
                        let source = self.store.clone();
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
                            let sigs = source.read(_cx).signatures();
                            for sig in sigs {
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
                let size_lbl = self
                    .attachment_sizes
                    .get(path_str)
                    .cloned()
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

        let preview_pane = |this: &Self, cx: &mut Context<Self>| {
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

            // The measurable viewport must be independent of the rendered tile and
            // token widths, otherwise a long email can cause repeated resize renders.
            let content = div()
                .id("composer-preview-scroll")
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .flex_col()
                .when(this.mass_mode, |el| el.child(this.scrubber(&tokens, cx)))
                .child(div().flex().flex_col().flex_shrink_0().w_full().children(
                    this.preview_tiles.iter().map(|tile| {
                        gpui_kit::img(tile.image.clone())
                            .flex_shrink_0()
                            .w(px(tile.css_w))
                            .h(px(tile.css_h))
                    }),
                ))
                .overflow_scrollbar();
            div()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .w_full()
                .p(px(SP_12))
                .flex()
                .flex_col()
                .child(width_probe)
                .child(content)
        };
        let editor_area = match effective_mode {
            ComposerViewMode::Preview => div()
                .id("preview-pane")
                .flex_1()
                .w_full()
                .min_h_0()
                .flex()
                .flex_col()
                .child(preview_pane(self, cx)),
            ComposerViewMode::SplitLive => div()
                .id("composer-split-live")
                .flex_1()
                .min_h_0()
                .w_full()
                .child(
                    h_resizable("compose-split")
                        .with_state(&self.split_state)
                        .child(
                            resizable_panel()
                                .size(px(dialog_w * 0.5))
                                .size_range(px(240.)..px(4000.))
                                .child(
                                    div().size_full().p(px(SP_8)).child(
                                        Textarea::new(self.body_editor())
                                            .appearance(false)
                                            .bordered(false)
                                            .size_full(),
                                    ),
                                ),
                        )
                        .child(
                            resizable_panel().size_range(px(240.)..px(4000.)).child(
                                div()
                                    .size_full()
                                    .flex()
                                    .flex_col()
                                    .child(preview_pane(self, cx)),
                            ),
                        ),
                ),
            ComposerViewMode::Write => {
                let sig_card = active_sig.filter(|_| self.bounds.1 >= 570.).map(|sig| {
                    render_signature_preview(
                        &tokens,
                        sig,
                        &self.preview_tiles,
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
                            Textarea::new(self.body_editor())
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
                    .when(is_floating && dialog_w > 960., |el| {
                        el.child(
                            div()
                                .text_size(px(tokens.text(TYPE_DETAIL)))
                                .text_color(tokens.text_muted)
                                .child("Drag to move"),
                        )
                    })
                    .when(has_accounts, |el| {
                        let source = self.store.clone();
                        let cur_id = self.account_id.clone();
                        let e_acc = entity.clone();
                        el.child(
                            kit_btn(
                                "composer-from-picker",
                                ButtonTone::Secondary,
                                Some(icons::user()),
                                (!compact_toolbar).then_some(active_account_label.as_str()),
                                Some(&active_account_label),
                            )
                            .xsmall()
                            .dropdown_caret(true)
                            .dropdown_menu(
                                move |mut menu, _window, _cx| {
                                    for acct in source.read(_cx).accounts() {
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
                    .when(!self.mass_mode, |r| {
                        r.child({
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
                                this.drawer = this.mass_mode;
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
                            (!compact_toolbar).then_some(dock_mode_now.label()),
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
                    .when(is_floating, |el| {
                        el.child(
                            kit_btn(
                                "maximize",
                                ButtonTone::Quiet,
                                None,
                                Some("⛶"),
                                Some("Maximize / Restore"),
                            )
                            .xsmall()
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(ComposerEvent::Maximize))),
                        )
                    })
                    .child({
                        let e = entity.clone();
                        kit_btn(
                            "composer-close",
                            ButtonTone::Quiet,
                            Some(icons::close()),
                            None,
                            Some("Close (Esc)"),
                        )
                        .xsmall()
                        .on_click(move |_, _, cx| {
                            e.update(cx, |_, cx| cx.emit(ComposerEvent::Discard))
                        })
                    }),
            );

        let metadata = div().flex().flex_col().w_full().text_size(px(TYPE_BODY_S))
            .when(self.agent_draft_id.is_some(),|el| el.child(self.queue_header(&tokens,cx)))
            .when(self.show_note,|el|el.when_some(self.agent_note.clone(),|el,note|el.child(div().px(px(SP_8)).bg(tokens.accent_soft).child(note))))
            .when(!self.mass_mode, |el| {
                el.child(field_row(&tokens, "To", &self.to_input))
                    .child(hairline_h(&tokens))
            })
            .when(self.mass_mode, |el|el.child(self.drawer(&tokens,cx)).child(hairline_h(&tokens)))
            .when(self.show_cc_bcc && !self.mass_mode, |el| {
                el.child(field_row(&tokens, "Cc", &self.cc_input))
                    .child(hairline_h(&tokens))
                    .child(field_row(&tokens, "Bcc", &self.bcc_input))
                    .child(hairline_h(&tokens))
            })
            .child(field_row(&tokens, "Subject", self.subject_editor()))
            .child(hairline_h(&tokens))
            .when(self.mass_mode,|el|el.child(self.variable_strip(&tokens,cx)))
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
                                            subject: this.subject_editor().read(cx).value().to_string(),
                                            body: this.body_editor().read(cx).value().to_string(),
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
            ;
        let metadata = div()
            .id("compose-metadata")
            .w_full()
            .max_h(px((self.bounds.1 - 190.).max(44.)))
            .min_h_0()
            .h_auto()
            .child(metadata)
            .overflow_y_scroll();
        let body = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .child(metadata)
            .child(editor_area.min_h(px(60.)))
            .when_some(self.notice.clone(), |el, msg| {
                el.child(
                    div()
                        .px(px(SP_8))
                        .text_size(px(TYPE_DETAIL))
                        .text_color(tokens.text_secondary)
                        .child(msg),
                )
            })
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
                el.child(hairline_h(&tokens))
                    .child(strip.max_h(px(56.)).overflow_y_scrollbar())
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
                    .when(self.mass_mode,|el|el.child(self.mass_actions(&tokens,cx)))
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
                    .when(!self.mass_mode, |row|row.child({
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
                    }))
                    .when(!self.mass_mode && self.remind_if_no_reply, |el| {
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
                    Some(if self.agent_draft_id.is_some() {"Close"}else{"Discard"}),
                    None,
                    false,
                    move |_, cx| e.update(cx, |_, cx| cx.emit(ComposerEvent::Discard)),
                )
            })
            .into_any_element();

        let footer = if let Some(run) = self
            .store
            .read(cx)
            .active_campaign
            .as_ref()
            .filter(|r| r.draft.id == self.draft_id)
        {
            campaign_controls(run, &self.store, &tokens).into_any_element()
        } else {
            footer
        };
        let footer = div()
            .id("composer-footer")
            .w_full()
            .max_h(px((self.bounds.1 * 0.3).clamp(48., 130.)))
            .h_auto()
            .child(footer)
            .overflow_y_scroll();
        let entity_probe = cx.entity();
        let bounds_probe = canvas(
            move |bounds, window, cx| {
                let size = (
                    f32::from(bounds.size.width).floor(),
                    f32::from(bounds.size.height).floor(),
                );
                if entity_probe.read(cx).bounds != size {
                    let e = entity_probe.clone();
                    window.defer(cx, move |_, cx| {
                        e.update(cx, |this, cx| {
                            this.bounds = size;
                            cx.notify();
                        })
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        if is_floating {
            surface(&tokens, SurfaceLayer::Elevated)
                .id("composer-floating")
                .size_full()
                .rounded(px(RADIUS_CONTAINER))
                .overflow_hidden()
                .flex()
                .flex_col()
                .track_focus(&self.focus_handle)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .on_click(|_, _, cx| cx.stop_propagation())
                .on_key_down(cx.listener(Self::on_key_down))
                .relative()
                .child(bounds_probe)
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
                .relative()
                .child(bounds_probe)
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
