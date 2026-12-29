//! Retained editor, outbound proof and campaign review share one draft.
mod formatting;
use crate::store::ReaderMode;
use crate::views::html_pane::HtmlPane;
use formatting::{decorations, mark_at, toggle_mark};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Editor, EditorState, TextDecorationCollection};
use std::path::Path;
use std::time::Duration;

use crate::store::mass_mail::{
    MassCampaignRun, MassPacing, MassRecipient, MergeDiagnostics, RecipientSendState,
    ResolvedToken, VarSource, lint_campaign, parse_recipients_detailed,
};
use gpui_kit::component::Disableable as _;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::resizable::{ResizableState, h_resizable, resizable_panel};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{Selectable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window, canvas, div, px,
};

use crate::store::{
    ComposeDraft, ComposeFont, ComposerDockMode, EmailSignature, MailStore, QuickSnippet,
    RichComposeOptions, SendLaterPreset, TextAlign, compose_rich_to_html,
};
use crate::ui::atoms::{hairline_h, input_shell, kit_btn, row_bond, row_peer, surface};
use crate::ui::icons;
use crate::ui::tokens::{
    ButtonTone, RADIUS_PILL, S2Tokens, SP_2, SP_4, SP_6, SP_8, SP_12, SurfaceLayer, TYPE_BODY_S,
    TYPE_DETAIL, TYPE_TITLE_S, WEIGHT_BOLD, WEIGHT_MEDIUM,
};

use crate::views::format_bytes;
use crate::views::signature_editor::{SignatureForm, make_timestamp_id};

/// Events emitted by [`ComposerView`] to [`WorkspaceView`].
#[derive(Clone, Debug)]
pub enum ComposerEvent {
    Send(Box<ComposeDraft>, Option<String>),
    Review(Option<String>),
    OpenAll,
    Minimize,
    Close,
    Discard,
    SetDockMode(ComposerDockMode),
}

const SPLIT_MIN_VIEWPORT_W: f32 = 820.0;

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
    icon: Option<IconName>,
    secondary: bool,
    action: FormatAction,
}

const fn fmt_spec(
    id: &'static str,
    label: &'static str,
    tooltip: &'static str,
    icon: Option<IconName>,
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
        fmt_spec("fmt-bold", "B", "Bold · Ctrl+B", None, false, A::Wrap { prefix: "**", suffix: "**", placeholder: "bold" }),
        fmt_spec("fmt-italic", "I", "Italic · Ctrl+I", None, false, A::Wrap { prefix: "*", suffix: "*", placeholder: "italic" }),
        fmt_spec("fmt-under", "U", "Underline · Ctrl+U", None, false, A::Wrap { prefix: "__", suffix: "__", placeholder: "underlined" }),
        fmt_spec("fmt-h2", "H", "Heading (## )", None, false, A::LinePrefix { prefix: "## ", placeholder: "Heading" }),
        fmt_spec("fmt-code", "</>", "Inline code (`code`)", None, false, A::Wrap { prefix: "`", suffix: "`", placeholder: "code" }),
        fmt_spec("fmt-list", "•", "Bulleted list", None, false, A::LinePrefix { prefix: "- ", placeholder: "" }),
        fmt_spec("fmt-link", "Link", "Insert link", Some(IconName::Link), false, A::Wrap { prefix: "[", suffix: "](https://)", placeholder: "link" }),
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

fn can_import_draft(
    draft: &crate::store::agent_drafts::AgentDraft,
    store: &MailStore,
    account: &str,
) -> bool {
    !draft.id.starts_with("local-")
        && draft.context.source.is_none()
        && draft.context.reply_target.is_none()
        && draft.context.in_reply_to.is_none()
        && !store.draft_submitted(&draft.id)
        && !account.is_empty()
        && draft.sender_id(store.accounts()) == account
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
        .child(format!(
            "{}s",
            (crate::store::triage::unix_now() - run.started_at).max(0)
        ))
        .child(format!("{} · {}", run.sender, run.draft.subject));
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
    for (idx, state) in run.statuses.iter().enumerate() {
        let email = &run.draft.mass_recipients[idx].email;
        match state {
            Unconfirmed(reason) => {
                detail = detail.child(format!("{email} · {reason} · {}", run.message_id(idx)));
            }
            Failed(reason) => detail = detail.child(format!("{email} · {reason}")),
            _ => {}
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

struct PendingSend {
    draft: ComposeDraft,
    signature: Option<EmailSignature>,
    next: bool,
    missing_confirmed: bool,
}

fn writing_input(
    body: String,
    placeholder: &'static str,
    window: &mut Window,
    cx: &mut Context<ComposerView>,
) -> (Entity<EditorState>, TextDecorationCollection) {
    let editor = cx.new(|cx| {
        EditorState::new(window, cx)
            .placeholder(placeholder)
            .line_number(false)
            .folding(false)
            .auto_close(false)
            .smart_indent(false)
            .indent_with_tab(false)
            .soft_wrap(true)
            .default_value(body)
    });
    let styles = editor.update(cx, |editor, cx| {
        editor.create_decorations_collection(Vec::new(), cx)
    });
    (editor, styles)
}

pub struct ComposerView {
    saved: Option<ComposeDraft>,
    references: String,
    source: Option<crate::store::MessageSource>,
    reply_target: Option<String>,
    reply_warning: Option<String>,
    original_addresses: [String; 3],
    quote: Option<String>,
    include_quote: bool,
    pending_send: Option<PendingSend>,
    minimized: bool,
    show_addresses: bool,
    show_source: bool,
    message_signature: Option<EmailSignature>,
    body_styles: TextDecorationCollection,
    override_styles: TextDecorationCollection,
    preview: Entity<HtmlPane>,
    preview_ready: bool,
    style_key: Option<(u64, usize, bool, bool, gpui_kit::Hsla)>,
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
    override_input: Entity<EditorState>,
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
    body_input: Entity<EditorState>,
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
    show_sig_studio: bool,
    sig_form: SignatureForm,
    show_tpl_save: bool,
    tpl_save_name_input: Entity<InputState>,
    tpl_save_default: bool,
    send_later: Option<SendLaterPreset>,
    show_reminder: bool,
    remind_if_no_reply: bool,
    remind_custom_input: Entity<InputState>,
    remind_preset_label: Option<String>,
    remind_at_ts: Option<i64>,
    error_message: Option<String>,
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
        // Keep the potentially very long original out of editor layout, undo and templates.
        let (answer, quote) = if draft.reply_target.is_some()
            || draft.in_reply_to.is_some()
            || draft.reply_warning.is_some()
        {
            crate::store::reply::split_quote(&draft.body)
        } else {
            (draft.body.as_str(), None)
        };
        let quote = quote.map(str::to_owned);
        let (body_input, body_styles) = writing_input(
            answer.to_owned(),
            if quote.is_some() {
                "Write your reply…"
            } else {
                "Write your message…"
            },
            window,
            cx,
        );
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
        let (override_input, override_styles) = writing_input(
            draft
                .mass_recipients
                .first()
                .and_then(|r| r.body_override.clone())
                .unwrap_or_default(),
            "Custom body for this recipient",
            window,
            cx,
        );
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
        let mut obs = vec![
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
        for input in [&to_input, &cc_input, &bcc_input] {
            obs.push(cx.subscribe(input, |this, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.edited(cx);
                }
            }));
        }
        for input in [&body_input, &override_input] {
            let mut selection = input.read(cx).selected_range();
            obs.push(cx.observe(input, move |_, input, cx| {
                let next = input.read(cx).selected_range();
                if next != selection {
                    selection = next;
                    cx.notify();
                }
            }));
        }
        sig_form.observe_changes(&mut obs, cx);
        Self::measure_attachments(&draft.attachments, cx);
        let prefer_split = mass_mode;
        let show_addresses =
            draft.to.is_empty() || (draft.in_reply_to.is_none() && draft.reply_target.is_none());
        let show_source = draft.body.trim_start().starts_with('<');
        Self {
            saved: Some(draft.clone()),
            original_addresses: [draft.to, draft.cc, draft.bcc],
            quote,
            include_quote: true,
            references: draft.references,
            source: draft.source,
            reply_target: draft.reply_target,
            reply_warning: draft.reply_warning,
            body_styles,
            override_styles,
            show_addresses,
            show_source,
            minimized: false,
            pending_send: None,
            message_signature: draft.message_signature,
            preview: cx.new(HtmlPane::new),
            preview_ready: false,
            style_key: None,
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

            show_sig_studio: false,
            sig_form,
            show_tpl_save: false,
            tpl_save_name_input,
            tpl_save_default: false,
            send_later: draft.send_later,
            show_reminder: false,
            remind_if_no_reply: draft.remind_if_no_reply,
            remind_custom_input,
            remind_preset_label: draft.remind_if_no_reply.then(|| "3d".into()),
            remind_at_ts: draft.remind_at_ts,
            error_message: None,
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
            self.minimized = false;
            cx.notify();
        }
    }

    pub fn set_minimized(&mut self, minimized: bool, cx: &mut Context<Self>) {
        self.minimized = minimized;
        cx.notify();
    }
    pub fn focus_body(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.view_mode == ComposerViewMode::Preview
            || self.pending_send.is_some()
            || self.show_sig_studio
        {
            self.focus_handle.focus(window, cx);
        } else {
            self.body_editor().update(cx, |s, cx| s.focus(window, cx));
        }
    }
    fn active_signature<'a>(&'a self, cx: &'a Context<Self>) -> Option<&'a EmailSignature> {
        self.message_signature.as_ref().or_else(|| {
            let id = self.signature_id.as_deref()?;
            self.store.read(cx).signatures().iter().find(|s| s.id == id)
        })
    }

    /// Apply a [`FormatAction`] around the current selection (or insert a selected placeholder)
    /// via [`EditorState::replace`] so caret position and atomic undo history are preserved.
    fn apply_format(&mut self, action: FormatAction, window: &mut Window, cx: &mut Context<Self>) {
        self.body_editor().update(cx, |ta, cx| {
            let sel = ta.selected_range();
            let selected = ta.selected_value().to_string();
            let full = ta.value();
            let need_nl = sel.start > 0 && full.as_bytes().get(sel.start - 1) != Some(&b'\n');

            let (replacement, inner_range) = match action {
                FormatAction::Wrap { prefix, suffix, .. } if prefix == suffix => {
                    let (range, text, selection) = toggle_mark(&full, sel, prefix);
                    ta.set_selected_range(range, cx);
                    (text, selection)
                }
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
                    this.edited(cx);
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

    fn outgoing_body(&self, cx: &Context<Self>) -> String {
        let mut body = self.body_input.read(cx).value().to_string();
        if self.include_quote
            && !self.mass_mode
            && let Some(quote) = &self.quote
        {
            body.push_str("\n\n");
            body.push_str(quote);
        }
        body
    }

    pub fn build_draft(&self, archive_after_send: bool, cx: &Context<Self>) -> ComposeDraft {
        let raw_body = self.outgoing_body(cx);
        ComposeDraft {
            message_signature: self.message_signature.clone(),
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
            references: self.references.clone(),
            source: self.source.clone(),
            reply_target: self.reply_target.clone(),
            reply_warning: self.reply_warning.clone(),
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

    fn body_editor(&self) -> &Entity<EditorState> {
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
        self.pending_send = None;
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
        if self.is_reply() || self.source.is_some() {
            self.notice = Some(
                "Start a new message to send a campaign. Replies and forwards stay private.".into(),
            );
            cx.notify();
            return;
        }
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
            let store = self.store.read(cx);
            for ad in store.agent_drafts() {
                if !can_import_draft(ad, store, &self.account_id) {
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
            .find(|d| !store.draft_submitted(&d.id))
            .map(|d| d.id.clone())
    }

    fn save_review(&mut self, cx: &mut Context<Self>) -> bool {
        self.agent_draft_id.is_none() || self.park_draft(cx)
    }

    pub fn park_draft(&mut self, cx: &mut Context<Self>) -> bool {
        if self.mass_mode && (self.parsing || !self.paste_diag.invalid_lines.is_empty()) {
            self.error_message =
                Some("Wait for recipient checks or correct invalid rows before leaving.".into());
            cx.notify();
            return false;
        }
        let mut draft = self.build_draft(false, cx);
        draft.reply_warning = self.recipient_warning(cx);
        if self.saved.as_ref() == Some(&draft) {
            return true;
        }
        let result = self.store.update(cx, |s, cx| {
            let result = s.update_agent_draft_from_compose(&draft);
            cx.notify();
            result
        });
        match result {
            Err(e) => {
                self.error_message = Some(e);
                cx.notify();
                return false;
            }
            Ok(id) => {
                self.agent_draft_id = Some(id.clone());
                draft.agent_draft_id = Some(id);
            }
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

    fn is_reply(&self) -> bool {
        self.in_reply_to.is_some() || self.reply_target.is_some() || self.reply_warning.is_some()
    }
    fn recipient_warning(&self, cx: &Context<Self>) -> Option<String> {
        let changed = self.is_reply()
            && (self.mass_mode
                || [&self.to_input, &self.cc_input, &self.bcc_input]
                    .iter()
                    .zip(&self.original_addresses)
                    .any(|(input, before)| input.read(cx).value().trim() != before.trim()));
        match (&self.reply_warning, changed) {
            (Some(warning), true) => Some(format!("Recipients changed. {warning}")),
            (Some(warning), false) => Some(warning.clone()),
            (None, true) => {
                Some("Reply recipients changed. Check who will see the original message.".into())
            }
            (None, false) => None,
        }
    }

    fn send(&mut self, archive: bool, next: bool, confirmed: bool, cx: &mut Context<Self>) {
        self.send_checked(archive, next, confirmed, None, cx);
    }

    fn send_checked(
        &mut self,
        archive: bool,
        next: bool,
        confirmed: bool,
        approval: Option<PendingSend>,
        cx: &mut Context<Self>,
    ) {
        let mut draft = self.build_draft(archive, cx);
        let next_after_mass = self.review_neighbor(1, cx);
        let result = (|| -> Result<(), String> {
            self.store.read(cx).validate_sender(&draft)?;
            if self.is_reply()
                && self
                    .body_input
                    .read(cx)
                    .value()
                    .trim_matches(|c: char| c.is_whitespace() || matches!(c, '*' | '_' | '`'))
                    .is_empty()
            {
                return Err("Write a reply above the quoted message.".into());
            }
            if self.recipient_warning(cx).is_some() {
                let signature = self.active_signature(cx).cloned();
                if !approval.is_some_and(|p| {
                    p.draft == draft
                        && p.signature == signature
                        && p.next == next
                        && p.missing_confirmed == confirmed
                }) {
                    self.pending_send = Some(PendingSend {
                        draft,
                        signature,
                        next,
                        missing_confirmed: confirmed,
                    });
                    return Ok(());
                }
            }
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
                // The journal now owns the source. Dismiss without parking a second,
                // sendable copy in Review. Progress remains in the workspace.
                cx.emit(ComposerEvent::Review(if next {
                    next_after_mass
                } else {
                    None
                }));
            } else {
                if draft.to.trim().is_empty() {
                    return Err("Add at least one recipient in To.".into());
                }
                // Persist the editable source before the window closes. Undo and
                // retry must never re-parse a rendered, already signed envelope.
                draft.reply_warning = self.recipient_warning(cx);
                let id = self.store.update(cx, |s, cx| {
                    let result = s.update_agent_draft_from_compose(&draft);
                    cx.notify();
                    result
                })?;
                self.agent_draft_id = Some(id.clone());
                draft.agent_draft_id = Some(id);
                let sig = self.active_signature(cx);
                draft.html_body = compose_rich_to_html(&draft.body, &self.rich_options(), sig);
                draft.message_signature = sig.cloned();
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

    fn schedule_preview(&mut self, mode: ComposerViewMode, cx: &mut Context<Self>) {
        if mode == ComposerViewMode::Write && !self.mass_mode {
            self.preview_key = None;
            self._preview_task = None;
            self.preview_ready = false;
            return;
        }
        let key = PreviewKey {
            revision: self.revision,
            index: self.preview_idx,
            email: self.selected().map(|r| r.email.clone()),
            mode,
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
        self.preview_ready = false;
        self.preview_key = Some(key.clone());
        self.preview_tokens.clear();
        self.preview_subject.clear();
        let bg = cx.background_executor().clone();
        self._preview_task = Some(cx.spawn(async move |entity, cx| {
            bg.timer(Duration::from_millis(85)).await;
            let Ok((signature, subject, body, recipient, rows)) = entity.update(cx, |this, cx| {
                (
                    this.active_signature(cx).cloned(),
                    this.subject_input.read(cx).value(),
                    this.outgoing_body(cx),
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
            let (diag, subject, tokens, html) = bg
                .spawn(async move {
                    let diag = rows.map(|rows| lint_campaign(&subject, &body, &rows));
                    let mut tokens = Vec::new();
                    let (subject, raw) = if let Some(r) = recipient {
                        let (s, b) = r.render(&subject, &body);
                        tokens.extend(s.tokens);
                        tokens.extend(b.tokens);
                        (s.text.replace(['\r', '\n'], " "), b.text)
                    } else {
                        (subject.to_string(), body)
                    };
                    let html = (job.mode != ComposerViewMode::Write)
                        .then(|| compose_rich_to_html(&raw, &job.options, signature.as_ref()));
                    (diag, subject, tokens, html)
                })
                .await;
            let _ = entity.update(cx, |this, cx| {
                if this.preview_key.as_ref() == Some(&key) {
                    if let Some(html) = html {
                        let prefs = this.store.read(cx).prefs().clone();
                        this.preview.update(cx, |pane, cx| {
                            pane.set_content(
                                Some(html),
                                String::new(),
                                String::new(),
                                ReaderMode::Original,
                                false,
                                prefs,
                                cx,
                            )
                        });
                        this.preview_ready = true;
                    }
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
            .child(format!("Draft {pos} / {}", drafts.len()));
        let local = self
            .agent_draft_id
            .as_deref()
            .is_some_and(|id| id.starts_with("local-"));
        for (i, label) in [
            "Previous",
            "Next",
            "Send & Next",
            "Discard & Next",
            "Import eligible drafts",
        ]
        .into_iter()
        .enumerate()
        {
            if local && i >= 2 || i == 4 && (self.is_reply() || self.source.is_some()) {
                continue;
            }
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
        row.when(!local && self.agent_note.is_some(), |r| {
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
        let store = self.store.read(cx);
        let n = store
            .agent_drafts()
            .iter()
            .filter(|draft| can_import_draft(draft, store, &self.account_id))
            .count();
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

    fn capture_shortcuts(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = &ev.keystroke;
        if self.show_tpl_save
            || self.show_reminder
            || self.minimized
            || self.show_sig_studio
            || self.pending_send.is_some()
            || key.modifiers.alt
        {
            return;
        }
        let command = key.modifiers.control || key.modifiers.platform;
        if command && key.key == "enter" && !ev.prefer_character_input {
            cx.stop_propagation();
            if !ev.is_held {
                self.submit(key.modifiers.shift, cx);
            }
            return;
        }
        let proof = self.view_mode == ComposerViewMode::Preview
            && self.preview_ready
            && self.focus_handle.is_focused(window);
        if proof && command && key.key == "c" {
            if let Some(text) = self.preview.read(cx).selected_text() {
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
                cx.stop_propagation();
            }
            return;
        }
        if self.show_source || ev.prefer_character_input {
            return;
        }
        let format = match (command, key.key.as_str()) {
            (true, "b") => Some(0),
            (true, "i") => Some(1),
            (true, "u") => Some(2),
            _ => None,
        };
        if proof && !self.mass_mode {
            let typed = key
                .key_char
                .as_deref()
                .filter(|s| !command && !s.is_empty() && !s.contains(char::is_control));
            if format.is_none() && typed.is_none() {
                return;
            }
            cx.stop_propagation();
            // Blitz displays the whole envelope. Only map an unambiguous body
            // selection back to the editor. Never rewrite the signature or quote.
            let body = self.body_input.read(cx).value();
            let range = if let Some(text) = self.preview.read(cx).selected_text() {
                let signature = self
                    .active_signature(cx)
                    .map(|s| s.to_plain_text())
                    .unwrap_or_default();
                let Some(start) = body.find(&text).filter(|i| {
                    body.rfind(&text) == Some(*i)
                        && !signature.contains(&text)
                        && !self
                            .quote
                            .as_ref()
                            .is_some_and(|quote| quote.contains(&text))
                }) else {
                    self.notice = Some("Select the text in Edit to change it. Quoted and repeated text stays protected.".into());
                    cx.notify();
                    return;
                };
                start..start + text.len()
            } else {
                let caret = self.body_input.read(cx).selected_range().end;
                caret..caret
            };
            self.change_mode(ComposerViewMode::Write, window, cx);
            self.body_input.update(cx, |editor, cx| {
                editor.set_selected_range(range, cx);
                if let Some(text) = typed {
                    editor.replace(text.to_owned(), window, cx);
                }
            });
            if typed.is_some() {
                self.editor_changed(cx);
            }
        } else if !self
            .body_editor()
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
        {
            return;
        }
        if let Some(i) = format {
            cx.stop_propagation();
            if !ev.is_held {
                self.apply_format(FORMAT_SPECS[i].action, window, cx);
            }
        }
    }
    fn on_key_down(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.agent_draft_id.is_some()
            && ev.keystroke.modifiers.alt
            && matches!(ev.keystroke.key.as_str(), "[" | "]")
        {
            cx.stop_propagation();
            self.review(if ev.keystroke.key == "[" { -1 } else { 1 }, false, cx);
        } else if ev.keystroke.key == "escape" {
            cx.stop_propagation();

            if self.pending_send.take().is_some() {
                self.change_mode(ComposerViewMode::Write, window, cx);
            } else if self.show_sig_studio || self.show_tpl_save || self.show_reminder {
                self.show_sig_studio = false;
                self.show_tpl_save = false;
                self.show_reminder = false;
                cx.notify();
            } else if self.view_mode == ComposerViewMode::Preview {
                self.view_mode = ComposerViewMode::Write;
                self.focus_body(window, cx);
                cx.notify();
            } else {
                cx.emit(ComposerEvent::Close);
            }
        }
    }

    fn change_mode(&mut self, mode: ComposerViewMode, window: &mut Window, cx: &mut Context<Self>) {
        self.notice = None;
        self.view_mode = mode;
        self.focus_body(window, cx);
        cx.notify();
    }

    fn template_form(&self, tokens: &S2Tokens, cx: &mut Context<Self>) -> gpui_kit::Div {
        row_bond(tokens)
            .w_full()
            .flex_wrap()
            .px(px(SP_8))
            .py(px(SP_6))
            .child(input_shell(
                tokens,
                Input::new(&self.tpl_save_name_input)
                    .appearance(false)
                    .bordered(false),
            ))
            .child(
                kit_btn(
                    "tpl-save-default-toggle",
                    ButtonTone::Secondary,
                    None,
                    Some("Auto-fill on compose"),
                    Some("Use this template for new messages from this account"),
                )
                .xsmall()
                .selected(self.tpl_save_default)
                .toggled(self.tpl_save_default)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.tpl_save_default = !this.tpl_save_default;
                    cx.notify();
                })),
            )
            .child(
                kit_btn(
                    "tpl-save-commit",
                    ButtonTone::Accent,
                    Some(IconName::Check),
                    Some("Save template"),
                    None,
                )
                .xsmall()
                .on_click(cx.listener(|this, _, window, cx| {
                    let name = this.tpl_save_name_input.read(cx).value();
                    let template = QuickSnippet {
                        id: make_timestamp_id("tpl"),
                        name: if name.trim().is_empty() {
                            "Reusable Body".into()
                        } else {
                            name.trim().to_owned()
                        },
                        subject: this.subject_editor().read(cx).value().to_string(),
                        body: this.body_editor().read(cx).value().to_string(),
                        align: this.align,
                        font: this.font,
                        font_size_px: this.font_size_px,
                        text_color_hex: this.text_color_hex.clone(),
                    };
                    let account = this.tpl_save_default.then_some(this.account_id.as_str());
                    let result = this.store.update(cx, |store, cx| {
                        store.save_snippet(template, account)?;
                        cx.notify();
                        Ok(())
                    });
                    this.error_message = result.err();
                    if this.error_message.is_some() {
                        cx.notify();
                        return;
                    }
                    this.tpl_save_name_input
                        .update(cx, |s, cx| s.set_value("", window, cx));
                    this.show_tpl_save = false;
                    this.tpl_save_default = false;
                    cx.notify();
                })),
            )
            .child(
                kit_btn(
                    "tpl-save-cancel",
                    ButtonTone::Quiet,
                    Some(IconName::Close),
                    None,
                    Some("Cancel"),
                )
                .xsmall()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.show_tpl_save = false;
                    this.tpl_save_default = false;
                    cx.notify();
                })),
            )
    }

    fn signature_actions(&self, t: &S2Tokens, cx: &mut Context<Self>) -> gpui_kit::Div {
        let saved = self.sig_form.sig_edit_id.as_ref().is_some_and(|id| {
            self.store
                .read(cx)
                .signatures()
                .iter()
                .any(|sig| sig.id == *id)
        });
        row_bond(t)
            .flex_wrap()
            .when(!self.mass_mode, |row| {
                row.child(
                    kit_btn(
                        "sig-message",
                        ButtonTone::Accent,
                        None,
                        Some("This message"),
                        Some("Use these edits only in this email"),
                    )
                    .xsmall()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.message_signature = Some(this.sig_form.to_signature(cx));
                        this.signature_id = None;
                        this.show_sig_studio = false;
                        this.edited(cx);
                    })),
                )
            })
            .children(
                [
                    "Save as new",
                    "Save changes",
                    "Make account default",
                    "Delete",
                ]
                .into_iter()
                .enumerate()
                .filter(|(i, _)| saved || *i == 0)
                .map(|(i, label)| {
                    kit_btn(
                        ("sig-action", i),
                        if i == 3 {
                            ButtonTone::Negative
                        } else {
                            ButtonTone::Secondary
                        },
                        None,
                        Some(label),
                        None,
                    )
                    .xsmall()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let mut sig = this.sig_form.to_signature(cx);
                        if i == 0 {
                            sig.id = make_timestamp_id("sig");
                        }
                        let id = sig.id.clone();
                        this.store.update(cx, |store, cx| {
                            if i == 3 {
                                store.delete_signature(&id);
                            } else {
                                store.save_signature(sig);
                                if i == 2 {
                                    store.set_default_signature(&this.account_id, Some(id.clone()));
                                }
                            }
                            cx.notify();
                        });
                        this.signature_id = (i != 3).then_some(id);
                        this.message_signature = None;
                        this.show_sig_studio = false;
                        this.edited(cx);
                    }))
                }),
            )
    }

    fn send_options(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let e = cx.entity();
        let reply = self.is_reply() && !self.mass_mode;
        let mass = self.mass_mode;
        let schedule = self.send_later;
        let remind = self.remind_if_no_reply;
        let local = self
            .agent_draft_id
            .as_deref()
            .is_some_and(|id| id.starts_with("local-"));
        let discard_label = if self.agent_draft_id.is_some() && !local {
            "Discard changes"
        } else {
            "Discard draft"
        };
        kit_btn(
            "send-options",
            ButtonTone::Accent,
            Some(IconName::ChevronDown),
            None,
            Some("Send options"),
        )
        .dropdown_caret(false)
        .dropdown_menu(move |mut menu, window, cx| {
            if reply {
                let e = e.clone();
                menu = menu.item(
                    PopupMenuItem::new("Send & archive")
                        .icon(IconName::Archive)
                        .on_click(move |_, _, cx| e.update(cx, |this, cx| this.submit(true, cx))),
                );
            }
            let later = e.clone();
            menu = menu.submenu("Send later", window, cx, move |mut menu, _, _| {
                for preset in
                    std::iter::once(None).chain(SendLaterPreset::ALL.into_iter().map(Some))
                {
                    let e = later.clone();
                    menu = menu.item(
                        PopupMenuItem::new(preset.map_or("Send now", |p| p.label()))
                            .checked(schedule == preset)
                            .on_click(move |_, _, cx| {
                                e.update(cx, |this, cx| {
                                    this.send_later = preset;
                                    this.edited(cx);
                                });
                            }),
                    );
                }
                menu
            });
            if !mass {
                let rem = e.clone();
                menu = menu.submenu("Remind if no reply", window, cx, move |mut menu, _, _| {
                    for (label, expr) in [
                        ("In 1 day", "in 1 day"),
                        ("In 3 days", "in 3 days"),
                        ("In 1 week", "in 1 week"),
                        ("Tomorrow 9am", "tomorrow 9am"),
                        ("Next Monday 9am", "next monday 9am"),
                    ] {
                        let e = rem.clone();
                        menu = menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                            e.update(cx, |this, cx| this.set_reminder(expr, cx))
                        }));
                    }
                    let custom = rem.clone();
                    let off = rem.clone();
                    menu.item(
                        PopupMenuItem::new("Custom time…").on_click(move |_, window, cx| {
                            custom.update(cx, |this, cx| {
                                this.show_reminder = true;
                                this.remind_custom_input
                                    .update(cx, |s, cx| s.focus(window, cx));
                                cx.notify();
                            })
                        }),
                    )
                    .item(
                        PopupMenuItem::new("Off")
                            .checked(!remind)
                            .on_click(move |_, _, cx| {
                                off.update(cx, |this, cx| {
                                    this.remind_if_no_reply = false;
                                    this.remind_at_ts = None;
                                    this.remind_preset_label = None;
                                    this.show_reminder = false;
                                    this.edited(cx);
                                })
                            }),
                    )
                });
            }
            let discard = e.clone();
            menu.separator().item(
                PopupMenuItem::new(discard_label)
                    .icon(IconName::Trash)
                    .on_click(move |_, _, cx| {
                        discard.update(cx, |this, cx| {
                            if local {
                                this.review(1, true, cx);
                            } else {
                                cx.emit(ComposerEvent::Discard);
                            }
                        })
                    }),
            )
        })
    }
    fn set_reminder(&mut self, expr: &str, cx: &mut Context<Self>) {
        if let Some((ts, label)) =
            crate::store::triage::parse_natural_datetime(expr, crate::store::triage::unix_now())
        {
            self.remind_if_no_reply = true;
            self.remind_at_ts = Some(ts);
            self.remind_preset_label = Some(label);
            self.show_reminder = false;
            self.edited(cx);
        } else {
            self.error_message = Some("Try tomorrow 8am or in 2 days.".into());
            cx.notify();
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

        let compact_toolbar = dialog_w < 820.;
        let entity = cx.entity();
        let is_floating = self.dock_mode == ComposerDockMode::Floating;
        self.schedule_preview(effective_mode, cx);
        let custom = self.selected().is_some_and(|r| r.body_override.is_some());
        let key = (
            self.revision,
            self.preview_idx,
            custom,
            self.show_source,
            tokens.text_primary,
        );
        if self.style_key != Some(key) {
            let collection = if custom {
                &self.override_styles
            } else {
                &self.body_styles
            };
            let spans = if self.show_source {
                Vec::new()
            } else {
                decorations(&self.body_editor().read(cx).value(), &tokens)
            };
            collection.set(spans, cx);
            self.style_key = Some(key);
        }
        let sig_btn_label = self
            .active_signature(cx)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "No signature".into());
        let store = self.store.read(cx);
        let accounts = store.accounts();
        let has_accounts = !accounts.is_empty();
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

        let review = self.agent_draft_id.as_deref().is_some_and(|id| {
            !id.starts_with("local-") || self.store.read(cx).agent_drafts().len() > 1
        });
        let title = if review {
            "Agent Draft Review"
        } else if self.mass_mode {
            "Mass Campaign"
        } else if self.is_reply() {
            "Reply"
        } else {
            "New Message"
        };

        let previewing = effective_mode == ComposerViewMode::Preview;
        let recipient = self.to_input.read(cx).value();
        let summary = if self.mass_mode || recipient.trim().is_empty() {
            title.to_owned()
        } else {
            format!(
                "To   {recipient}{}",
                if !self.cc_input.read(cx).value().is_empty()
                    || !self.bcc_input.read(cx).value().is_empty()
                {
                    "  + Cc/Bcc"
                } else {
                    ""
                }
            )
        };
        let header = row_bond(&tokens)
            .w_full()
            .flex_shrink_0()
            .h(px(36.))
            .px(px(SP_8))
            .child(
                div()
                    .id("recipient-summary")
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(SP_6))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.minimized {
                            cx.emit(ComposerEvent::Minimize);
                            return;
                        }
                        this.show_addresses = !this.show_addresses;
                        if this.show_addresses && !this.mass_mode {
                            this.to_input.update(cx, |s, cx| s.focus(window, cx));
                        } else {
                            this.focus_body(window, cx);
                        }
                        cx.notify();
                    }))
                    .child(icons::icon(
                        if self.is_reply() {
                            IconName::Reply
                        } else {
                            IconName::SquarePen
                        },
                        14.,
                        tokens.text_secondary,
                    ))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(tokens.text(TYPE_TITLE_S)))
                            .text_color(tokens.text_primary)
                            .font_weight(WEIGHT_MEDIUM)
                            .child(summary),
                    )
                    .child(icons::icon(
                        if self.show_addresses {
                            IconName::ChevronUp
                        } else {
                            IconName::ChevronDown
                        },
                        12.,
                        tokens.text_muted,
                    )),
            )
            .when(has_accounts && !self.minimized, |el| {
                let source = self.store.clone();
                let cur_id = self.account_id.clone();
                let e_acc = entity.clone();
                el.child(
                    kit_btn(
                        "composer-from-picker",
                        ButtonTone::Quiet,
                        Some(IconName::User),
                        (!compact_toolbar && active_account_label.chars().count() < 35)
                            .then_some(active_account_label.as_str()),
                        Some(&active_account_label),
                    )
                    .dropdown_caret(!compact_toolbar)
                    .dropdown_menu(move |mut menu, _window, _cx| {
                        for acct in source.read(_cx).accounts() {
                            let aid = acct.id.clone();
                            let checked = cur_id == acct.id;
                            let e_set = e_acc.clone();
                            menu = menu.item(
                                PopupMenuItem::new(format!("{} · {}", acct.label, acct.email))
                                    .checked(checked)
                                    .on_click(move |_, _, cx| {
                                        let id = aid.clone();
                                        e_set.update(cx, |this, cx| {
                                            if this.account_id == id {
                                                return;
                                            }
                                            this.account_id = id.clone();
                                            this.message_signature = None;
                                            let store_r = this.store.read(cx);
                                            this.signature_id = store_r
                                                .default_signature_for(&id)
                                                .map(|s| s.id.clone());
                                            let default_tpl =
                                                store_r.default_snippet_for(&id).cloned();
                                            let _ = store_r;
                                            if this.body_input.read(cx).value().trim().is_empty()
                                                && let Some(tpl) = default_tpl
                                            {
                                                this.align = tpl.align;
                                                this.font = tpl.font;
                                                if tpl.font_size_px >= 11 {
                                                    this.font_size_px =
                                                        tpl.font_size_px.clamp(12, 22);
                                                }
                                            }
                                            this.edited(cx);
                                        });
                                    }),
                            );
                        }
                        menu
                    }),
                )
            })
            .when(
                !self.minimized && !self.show_sig_studio && self.pending_send.is_none(),
                |el| {
                    el.child(
                        kit_btn(
                            "composer-proof",
                            ButtonTone::Quiet,
                            Some(if previewing {
                                IconName::SquarePen
                            } else {
                                IconName::Eye
                            }),
                            if previewing {
                                Some("Edit")
                            } else {
                                (dialog_w >= 615.).then_some("Recipient view")
                            },
                            Some(if previewing {
                                "Return to editing"
                            } else {
                                "Recipient view"
                            }),
                        )
                        .selected(previewing)
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.change_mode(
                                    if previewing {
                                        ComposerViewMode::Write
                                    } else {
                                        ComposerViewMode::Preview
                                    },
                                    window,
                                    cx,
                                )
                            },
                        )),
                    )
                },
            )
            .child(
                kit_btn(
                    "composer-dock",
                    ButtonTone::Quiet,
                    Some(if is_floating {
                        IconName::ArrowDown
                    } else {
                        IconName::ExternalLink
                    }),
                    (dialog_w >= 505.).then_some(if is_floating { "Dock" } else { "Pop out" }),
                    Some(if is_floating {
                        "Dock below message"
                    } else {
                        "Pop out into a window"
                    }),
                )
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(ComposerEvent::SetDockMode(if is_floating {
                        ComposerDockMode::DockedBelow
                    } else {
                        ComposerDockMode::Floating
                    }))
                })),
            )
            .child(
                kit_btn(
                    "composer-minimize",
                    ButtonTone::Quiet,
                    None,
                    Some(if self.minimized { "Restore" } else { "−" }),
                    Some(if self.minimized {
                        "Restore draft"
                    } else {
                        "Minimize draft"
                    }),
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ComposerEvent::Minimize))),
            )
            .child(
                kit_btn(
                    "composer-close",
                    ButtonTone::Quiet,
                    Some(IconName::Close),
                    None,
                    Some("Close draft (Esc)"),
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ComposerEvent::Close))),
            );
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

        let container = surface(&tokens, SurfaceLayer::Layer2)
            .id(if is_floating {
                "composer-floating"
            } else {
                "composer-docked"
            })
            .size_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .track_focus(&self.focus_handle)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .capture_key_down(cx.listener(Self::capture_shortcuts))
            .on_key_down(cx.listener(Self::on_key_down))
            .relative()
            .child(bounds_probe)
            .child(header)
            .child(hairline_h(&tokens));
        if self.minimized {
            return container;
        }
        if let Some(pending) = &self.pending_send {
            let draft = &pending.draft;
            let action = if self.mass_mode {
                "Confirm campaign"
            } else if draft.send_later.is_some() {
                "Confirm schedule"
            } else if draft.archive_after_send {
                "Confirm send & archive"
            } else if pending.next {
                "Confirm send & next"
            } else {
                "Confirm send"
            };
            let mut addresses = div()
                .id("review-recipients")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(SP_12))
                .text_size(px(tokens.text(TYPE_BODY_S)))
                .text_color(tokens.text_primary)
                .child(
                    div()
                        .font_weight(WEIGHT_BOLD)
                        .text_color(tokens.notice)
                        .child(
                            self.recipient_warning(cx)
                                .unwrap_or_else(|| "Review recipients before sending".into()),
                        ),
                )
                .child(div().child(format!("From   {active_account_label}")));
            if self.mass_mode {
                for r in draft.mass_recipients.iter().filter(|r| !r.excluded) {
                    addresses = addresses.child(div().child(r.email.clone()));
                }
            } else {
                for (label, value) in [("To", &draft.to), ("Cc", &draft.cc), ("Bcc", &draft.bcc)] {
                    if !value.is_empty() {
                        addresses = addresses.child(div().child(format!("{label}   {value}")));
                    }
                }
            }
            return container.child(addresses).child(
                row_bond(&tokens)
                    .p(px(SP_8))
                    .flex_shrink_0()
                    .child(
                        kit_btn(
                            "back-to-edit",
                            ButtonTone::Secondary,
                            None,
                            Some("Edit"),
                            None,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.pending_send = None;
                            this.change_mode(ComposerViewMode::Write, window, cx);
                        })),
                    )
                    .child(
                        kit_btn("confirm-send", ButtonTone::Accent, None, Some(action), None)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(p) = this.pending_send.take() {
                                    this.send_checked(
                                        p.draft.archive_after_send,
                                        p.next,
                                        p.missing_confirmed,
                                        Some(p),
                                        cx,
                                    );
                                }
                            })),
                    ),
            );
        }

        if self.show_sig_studio {
            let e_st = entity.clone();
            let e_col = entity.clone();
            let e_new = entity.clone();
            let e_close = entity.clone();

            let studio = div()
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
                                .child(icons::icon(IconName::Sparkles, 14.0, tokens.accent))
                                .child(
                                    div()
                                        .text_size(px(tokens.text(TYPE_TITLE_S)))
                                        .font_weight(WEIGHT_BOLD)
                                        .text_color(tokens.text_primary)
                                        .child("Edit signature"),
                                )
                                .child(self.sig_form.render_style_picker(
                                    "sig-style",
                                    &tokens,
                                    move |st, cx| {
                                        e_st.update(cx, |this, cx| {
                                            this.sig_form.style = st;
                                            this.sig_form.show_html_code =
                                                st == crate::store::SignatureStyle::CustomHtml;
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
                                        Some(IconName::SquarePen),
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
                                        Some(IconName::Close),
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
                        (dialog_w - 64.0).clamp(180.0, 720.0),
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
                        .child(self.signature_actions(&tokens, cx)),
                );
            return container.child(
                div()
                    .id("composer-signature-sheet")
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(studio),
            );
        }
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
                        .child(icons::icon(IconName::Paperclip, 12.0, tokens.text_muted))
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
                                Some(IconName::Close),
                                None,
                                Some("Remove attachment"),
                            )
                            .xsmall()
                            .on_click(move |_, _, cx| {
                                let p = p_rm.clone();
                                e_rm.update(cx, |this, cx| {
                                    this.attachments.retain(|x| x != &p);
                                    this.edited(cx);
                                });
                            }),
                        ),
                );
            }
            strip
        });

        let edit = div().size_full().px(px(SP_8)).py(px(SP_4)).child(
            Editor::new(self.body_editor())
                .appearance(false)
                .bordered(false)
                .aria_label(if self.show_source {
                    "Message source"
                } else {
                    "Write message"
                })
                .size_full()
                .when(!self.show_source, |el| {
                    el.font_family(match self.font {
                        ComposeFont::Sans => "sans-serif",
                        ComposeFont::Serif => "serif",
                        ComposeFont::Mono => "monospace",
                    })
                    .text_size(px(tokens.text(self.font_size_px as f32)))
                    .line_height(gpui_kit::relative(1.5))
                }),
        );
        let proof = div()
            .id("composer-proof-scroll")
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if this.view_mode == ComposerViewMode::Preview {
                        this.focus_handle.focus(window, cx);
                    }
                }),
            )
            .size_full()
            .overflow_y_scroll()
            .when(self.mass_mode, |el| el.child(self.scrubber(&tokens, cx)))
            .when(self.preview_ready, |el| el.child(self.preview.clone()))
            .when(!self.preview_ready, |el| {
                el.child(
                    div()
                        .p(px(SP_12))
                        .text_size(px(TYPE_BODY_S))
                        .text_color(tokens.text_secondary)
                        .child("Preparing recipient view…"),
                )
            });
        let editor_area =
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_hidden()
                .child(match effective_mode {
                    ComposerViewMode::Write => edit.into_any_element(),
                    ComposerViewMode::Preview => proof.into_any_element(),
                    ComposerViewMode::SplitLive => h_resizable("compose-split")
                        .with_state(&self.split_state)
                        .child(
                            resizable_panel()
                                .size(px(dialog_w * 0.5))
                                .size_range(px(240.)..px(4000.))
                                .child(edit),
                        )
                        .child(
                            resizable_panel()
                                .size_range(px(240.)..px(4000.))
                                .child(proof),
                        )
                        .into_any_element(),
                });
        let metadata = div()
            .flex()
            .flex_col()
            .w_full()
            .text_size(px(TYPE_BODY_S))
            .when(review, |el| el.child(self.queue_header(&tokens, cx)))
            .when(self.show_note, |el| {
                el.when_some(self.agent_note.clone(), |el, note| {
                    el.child(div().px(px(SP_8)).bg(tokens.accent_soft).child(note))
                })
            })
            .when(!self.mass_mode && self.show_addresses, |el| {
                el.child(
                    row_bond(&tokens)
                        .w_full()
                        .child(div().flex_1().min_w_0().child(field_row(
                            &tokens,
                            "To",
                            &self.to_input,
                        )))
                        .child(
                            kit_btn("cc-bcc", ButtonTone::Quiet, None, Some("Cc / Bcc"), None)
                                .xsmall()
                                .selected(self.show_cc_bcc)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.show_cc_bcc = !this.show_cc_bcc;
                                    cx.notify();
                                })),
                        ),
                )
                .child(hairline_h(&tokens))
                .when(self.show_cc_bcc, |el| {
                    el.child(field_row(&tokens, "Cc", &self.cc_input))
                        .child(hairline_h(&tokens))
                        .child(field_row(&tokens, "Bcc", &self.bcc_input))
                        .child(hairline_h(&tokens))
                })
            })
            .when(self.mass_mode, |el| {
                el.child(self.drawer(&tokens, cx))
                    .child(hairline_h(&tokens))
            })
            .when(self.show_addresses || self.mass_mode, |el| {
                el.child(field_row(&tokens, "Subject", self.subject_editor()))
                    .child(hairline_h(&tokens))
            })
            .when(self.mass_mode, |el| {
                el.child(self.variable_strip(&tokens, cx))
            });
        let mut metadata = metadata
            .when(self.show_tpl_save, |el| {
                el.child(self.template_form(&tokens, cx))
                    .child(hairline_h(&tokens))
            })
            .when_some(attachment_strip, |el, strip| {
                el.child(strip).child(hairline_h(&tokens))
            });

        if self.show_reminder {
            metadata = metadata.child(
                row_bond(&tokens)
                    .px(px(SP_8))
                    .child(
                        div()
                            .flex_1()
                            .child(Input::new(&self.remind_custom_input).xsmall()),
                    )
                    .child(
                        kit_btn(
                            "apply-reminder",
                            ButtonTone::Secondary,
                            None,
                            Some("Set reminder"),
                            None,
                        )
                        .xsmall()
                        .on_click(cx.listener(|this, _, _, cx| {
                            let expr = this.remind_custom_input.read(cx).value();
                            this.set_reminder(&expr, cx);
                        })),
                    ),
            );
        }
        let container = container.when_some(self.recipient_warning(cx), |el, msg| {
            el.child(
                row_bond(&tokens)
                    .bg(tokens.notice_soft)
                    .px(px(SP_8))
                    .py(px(SP_4))
                    .flex_shrink_0()
                    .child(icons::icon(IconName::ShieldAlert, 14., tokens.notice))
                    .child(
                        div()
                            .text_size(px(tokens.text(TYPE_BODY_S)))
                            .text_color(tokens.text_primary)
                            .min_w_0()
                            .truncate()
                            .child(msg),
                    ),
            )
        });
        let body = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .when(
                self.show_addresses
                    || review
                    || self.mass_mode
                    || !self.attachments.is_empty()
                    || self.show_tpl_save
                    || self.show_reminder,
                |el| {
                    el.child(
                        div()
                            .id("compose-details")
                            .max_h(px((self.bounds.1 - 155.).max(42.)))
                            .min_h_0()
                            .w_full()
                            .overflow_y_scroll()
                            .child(metadata),
                    )
                },
            )
            .child(editor_area)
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
                        .rounded(px(tokens.radius_md()))
                        .bg(tokens.negative_soft)
                        .text_color(tokens.negative)
                        .text_size(px(tokens.text(TYPE_BODY_S)))
                        .child(msg.clone()),
                )
            });

        let full = dialog_w >= 820.;
        let visible = move |s: &FormatSpec| {
            !s.secondary
                && match s.id {
                    "fmt-bold" | "fmt-italic" | "fmt-under" => dialog_w >= 390.,
                    "fmt-list" => dialog_w >= 450.,
                    "fmt-link" => dialog_w >= 540.,
                    _ => full,
                }
        };
        let mut tools = row_bond(&tokens).gap(px(SP_2));
        if !previewing {
            let editor = self.body_editor().read(cx);
            let value = editor.value();
            let selection = editor.selected_range();
            for spec in FORMAT_SPECS.iter().filter(|s| visible(s)) {
                let active = matches!(
                    spec.action, FormatAction::Wrap {prefix, suffix, ..}
                    if prefix==suffix && mark_at(&value, &selection, prefix).is_some()
                );
                let icon = spec.icon;
                let label = icon.is_none().then_some(spec.label);
                tools = tools.child(
                    kit_btn(spec.id, ButtonTone::Quiet, icon, label, Some(spec.tooltip))
                        .accessibility_label(spec.tooltip)
                        .when(spec.id == "fmt-bold", |el| el.font_weight(WEIGHT_BOLD))
                        .when(spec.id == "fmt-italic", |el| el.italic())
                        .when(spec.id == "fmt-under", |el| el.underline())
                        .toggled(active)
                        .selected(active)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.apply_format(spec.action, window, cx)
                        })),
                );
            }
        }
        let more = entity.clone();
        let mass = self.mass_mode;
        let source = self.show_source;
        let align = self.align;
        let font = self.font;
        let size = self.font_size_px;
        let dock = self.dock_mode;
        tools = tools.child(
            kit_btn(
                "fmt-more",
                ButtonTone::Quiet,
                Some(IconName::Ellipsis),
                None,
                Some("Formatting and message options"),
            )
            .dropdown_caret(false)
            .dropdown_menu(move |mut menu, window, cx| {
                let edit = more.clone();
                menu = menu.item(PopupMenuItem::new("Raw source").checked(source).on_click(
                    move |_, win, cx| {
                        edit.update(cx, |this, cx| {
                            this.show_source = !this.show_source;
                            this.change_mode(ComposerViewMode::Write, win, cx);
                        })
                    },
                ));
                if allow_split {
                    let e = more.clone();
                    menu = menu.item(
                        PopupMenuItem::new("Split recipient view")
                            .checked(effective_mode == ComposerViewMode::SplitLive)
                            .on_click(move |_, win, cx| {
                                e.update(cx, |this, cx| {
                                    this.change_mode(
                                        if effective_mode == ComposerViewMode::SplitLive {
                                            ComposerViewMode::Write
                                        } else {
                                            ComposerViewMode::SplitLive
                                        },
                                        win,
                                        cx,
                                    )
                                })
                            }),
                    );
                }
                if !previewing {
                    for spec in FORMAT_SPECS
                        .iter()
                        .filter(|s| !visible(s) && !matches!(s.action, FormatAction::Block { .. }))
                    {
                        let e = more.clone();
                        menu = menu.item(PopupMenuItem::new(spec.tooltip).on_click(
                            move |_, w, cx| {
                                e.update(cx, |this, cx| this.apply_format(spec.action, w, cx))
                            },
                        ));
                    }
                }
                let advanced = more.clone();
                menu = menu.submenu(
                    "Typography and blocks",
                    window,
                    cx,
                    move |mut menu, _, _| {
                        for a in TextAlign::ALL {
                            let e = advanced.clone();
                            menu = menu.item(
                                PopupMenuItem::new(format!("Align {}", a.label()))
                                    .checked(align == a)
                                    .on_click(move |_, _, cx| {
                                        e.update(cx, |this, cx| {
                                            this.align = a;
                                            this.edited(cx);
                                        })
                                    }),
                            );
                        }
                        for f in [ComposeFont::Sans, ComposeFont::Serif, ComposeFont::Mono] {
                            let e = advanced.clone();
                            menu = menu.item(
                                PopupMenuItem::new(f.label()).checked(font == f).on_click(
                                    move |_, _, cx| {
                                        e.update(cx, |this, cx| {
                                            this.font = f;
                                            this.edited(cx);
                                        })
                                    },
                                ),
                            );
                        }
                        for n in [13, 15, 17] {
                            let e = advanced.clone();
                            menu = menu.item(
                                PopupMenuItem::new(format!("{n} px"))
                                    .checked(size == n)
                                    .on_click(move |_, _, cx| {
                                        e.update(cx, |this, cx| {
                                            this.font_size_px = n;
                                            this.edited(cx);
                                        })
                                    }),
                            );
                        }
                        if !previewing {
                            for spec in FORMAT_SPECS
                                .iter()
                                .filter(|s| matches!(s.action, FormatAction::Block { .. }))
                            {
                                let e = advanced.clone();
                                menu = menu.item(PopupMenuItem::new(spec.tooltip).on_click(
                                    move |_, w, cx| {
                                        e.update(cx, |this, cx| {
                                            this.apply_format(spec.action, w, cx)
                                        })
                                    },
                                ));
                            }
                        }
                        menu
                    },
                );
                let e = more.clone();
                menu =
                    menu.separator()
                        .item(PopupMenuItem::new("Mass send").checked(mass).on_click(
                            move |_, win, cx| {
                                e.update(cx, |this, cx| {
                                    if this.mass_mode {
                                        this.mass_mode = false;
                                        this.drawer = false;
                                        this.edited(cx);
                                    } else {
                                        this.enable_mass(false, win, cx);
                                    }
                                })
                            },
                        ));
                for placement in [ComposerDockMode::DockedBelow, ComposerDockMode::DockedAbove] {
                    let e = more.clone();
                    menu = menu.item(
                        PopupMenuItem::new(placement.label())
                            .checked(dock == placement)
                            .on_click(move |_, _, cx| {
                                e.update(cx, |_, cx| cx.emit(ComposerEvent::SetDockMode(placement)))
                            }),
                    );
                }
                menu
            }),
        );
        if !previewing {
            tools = tools.child({
                let source = self.store.clone();
                let e_sn = entity.clone();
                let e_save_open = entity.clone();
                kit_btn(
                    "fmt-snippets",
                    ButtonTone::Quiet,
                    Some(IconName::FileText),
                    (dialog_w >= 580.).then_some("Templates"),
                    Some("Insert or save reusable email body template"),
                )
                .dropdown_caret(false)
                .dropdown_menu(move |mut menu, _window, _cx| {
                    for sn in source.read(_cx).snippets() {
                        let sn_clone = sn.clone();
                        let e_p = e_sn.clone();
                        menu = menu.item(PopupMenuItem::new(sn.name.clone()).on_click(
                            move |_, window, cx| {
                                let sn_c = sn_clone.clone();
                                e_p.update(cx, |this, cx| {
                                    if this.subject_editor().read(cx).value().trim().is_empty()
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
                                        && this.body_editor().read(cx).value().trim().is_empty()
                                    {
                                        let b = sn_c.body.clone();
                                        this.body_editor().update(cx, |i, cx| {
                                            i.set_value(b, window, cx);
                                        });
                                        this.show_source = true;
                                        this.view_mode = if this.bounds.0 >= SPLIT_MIN_VIEWPORT_W {
                                            ComposerViewMode::SplitLive
                                        } else {
                                            ComposerViewMode::Preview
                                        };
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
                            .icon(IconName::SquarePen)
                            .on_click(move |_, _, cx| {
                                e_so.update(cx, |this, cx| {
                                    this.show_tpl_save = !this.show_tpl_save;
                                    cx.notify();
                                });
                            }),
                    )
                })
            });
        }
        tools = tools.child({
            let e = entity.clone();
            kit_btn(
                "fmt-attach",
                ButtonTone::Quiet,
                Some(IconName::Paperclip),
                full.then_some("Attach"),
                Some("Attach file(s)"),
            )
            .on_click(move |_, _, cx| e.update(cx, |this, cx| this.pick_attachments(cx)))
        });
        let with_quote = self.quote.is_some() && !self.mass_mode;
        let signature = row_bond(&tokens).child({
            let source = self.store.clone();
            let active_sig_id = self.signature_id.clone();
            let one_off = self.message_signature.is_some();
            let e_sig = entity.clone();
            kit_btn(
                "composer-sig-menu",
                ButtonTone::Quiet,
                Some(IconName::Signature),
                if with_quote && dialog_w >= 340. {
                    Some(if sig_btn_label.chars().count() <= 19 {
                        sig_btn_label.as_str()
                    } else {
                        "Signature"
                    })
                } else {
                    (dialog_w >= 665. && sig_btn_label.chars().count() <= 19)
                        .then_some(sig_btn_label.as_str())
                },
                Some(&format!("Signature · {sig_btn_label}")),
            )
            .dropdown_caret(false)
            .dropdown_menu(move |mut menu, _window, _cx| {
                let e_none = e_sig.clone();
                menu = menu.item(
                    PopupMenuItem::new("No signature")
                        .checked(!one_off && active_sig_id.is_none())
                        .on_click(move |_, _, cx| {
                            e_none.update(cx, |this, cx| {
                                this.signature_id = None;
                                this.message_signature = None;
                                this.edited(cx);
                            });
                        }),
                );
                let sigs = source.read(_cx).signatures();
                for sig in sigs {
                    let sid = sig.id.clone();
                    let checked = active_sig_id.as_deref() == Some(sig.id.as_str());
                    let e_pick = e_sig.clone();
                    menu = menu.item(
                        PopupMenuItem::new(format!("{} · {}", sig.name, sig.style.label()))
                            .icon(IconName::Sparkles)
                            .checked(checked)
                            .on_click(move |_, _, cx| {
                                let id = sid.clone();
                                e_pick.update(cx, |this, cx| {
                                    this.signature_id = Some(id);
                                    this.message_signature = None;
                                    this.edited(cx);
                                });
                            }),
                    );
                }
                let e_studio = e_sig.clone();

                menu.separator().item(
                    PopupMenuItem::new("Edit signature…")
                        .icon(IconName::SlidersHorizontal)
                        .on_click(move |_, window, cx| {
                            e_studio.update(cx, |this, cx| {
                                if let Some(s) = this.active_signature(cx).cloned() {
                                    this.sig_form.load(&s, window, cx);
                                } else {
                                    this.sig_form.start_new(window, cx);
                                }
                                this.show_sig_studio = !this.show_sig_studio;
                                cx.notify();
                            });
                        }),
                )
            })
        });

        let body = if with_quote {
            body.child(
                row_bond(&tokens)
                    .flex_shrink_0()
                    .px(px(SP_8))
                    .py(px(SP_2))
                    .child(signature)
                    .child(
                        kit_btn(
                            "include-quote",
                            ButtonTone::Quiet,
                            Some(IconName::Reply),
                            Some(if self.include_quote {
                                "Original included"
                            } else {
                                "Add original"
                            }),
                            Some("Include the original message below your reply"),
                        )
                        .selected(self.include_quote)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.include_quote = !this.include_quote;
                            this.edited(cx);
                        })),
                    ),
            )
        } else {
            tools = tools.child(signature);
            body
        };
        let footer = row_bond(&tokens)
            .w_full()
            .justify_between()
            .px(px(SP_8))
            .py(px(SP_6))
            .child(tools)
            .child(
                row_bond(&tokens)
                    .gap(px(SP_2))
                    .when(self.remind_if_no_reply, |el| {
                        el.child(
                            kit_btn(
                                "reminder",
                                ButtonTone::Quiet,
                                Some(IconName::Bell),
                                None,
                                self.remind_preset_label.as_deref(),
                            )
                            .selected(true)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_reminder = !this.show_reminder;
                                cx.notify();
                            })),
                        )
                    })
                    .child(
                        kit_btn(
                            "composer-send",
                            ButtonTone::Accent,
                            Some(IconName::Send),
                            Some(if dialog_w < 490. && self.send_later.is_some() {
                                "Schedule"
                            } else {
                                &send_label
                            }),
                            Some(&format!("{send_label} · Ctrl+Enter")),
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.submit(false, cx))),
                    )
                    .child(self.send_options(cx)),
            )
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

        container
            .child(body)
            .child(hairline_h(&tokens))
            .when(
                self.mass_mode
                    && self
                        .store
                        .read(cx)
                        .active_campaign
                        .as_ref()
                        .is_none_or(|r| r.draft.id != self.draft_id),
                |el| {
                    el.child(
                        div()
                            .id("campaign-actions")
                            .max_h(px(75.))
                            .overflow_y_scroll()
                            .child(self.mass_actions(&tokens, cx)),
                    )
                },
            )
            .child(div().flex_shrink_0().w_full().child(footer))
    }
}
