//! Spectrum 2 Command Palette (`Ctrl+K`) driven by a static [`CommandSpec`] catalog.

use gpui_kit::component::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};

use crate::store::triage::{parse_natural_datetime, unix_now};
use crate::store::{Density, FolderKind, SnoozePreset, SortMode, ThemePreset, UiScale, UserPrefs};
use crate::ui::atoms::{
    DialogAlign, DialogBodyMode, DialogConfig, DialogHeight, dialog_shell, kbd_hint,
};
use crate::ui::icons;
use crate::ui::motion;
use crate::ui::tokens::{
    RADIUS_MD, S2Tokens, SP_4, SP_8, SP_12, TYPE_BODY_S, TYPE_DETAIL, WEIGHT_MEDIUM,
};

/// Command triggered from the palette.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaletteCommand {
    Compose,
    ComposeMass,
    OpenFirstAgentDraft,
    OpenAgentDraftQueue,
    ImportAgentDraftsToMass,
    Reply,
    ReplyAll,
    Forward,
    Archive,
    Trash,
    ToggleStar,
    TogglePin,
    ToggleVip,
    ToggleRead,
    Snooze(SnoozePreset),
    SnoozeNatural(String),
    RemindNatural(String),
    SortBy(SortMode),
    SweepSender { keep_latest: bool, trash: bool },
    Unsubscribe,
    ScreenerAllow,
    ScreenerBlock,
    OpenFolder(FolderKind),
    OpenFiles,
    OpenSubscriptions,
    CycleLayout,
    CycleReaderMode,
    ToggleNav,
    ToggleDarkMode,
    SetThemePreset(ThemePreset),
    SetDensity(Density),
    SetUiScale(UiScale),
    SelectAllVisible,
    OpenSettings,
    OpenAddAccount,
    SyncNow,
    RunAutoOrganize,
    Undo,
    ToggleShortcuts,
}

/// Events emitted by [`CommandPaletteView`] back to [`WorkspaceView`].
#[derive(Clone, Debug)]
pub enum PaletteEvent {
    Execute(PaletteCommand),
    Close,
}

/// Static descriptor for a built-in command palette entry and shortcut reference.
#[derive(Clone)]
pub struct CommandSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub subtitle: &'static str,
    pub shortcut: Option<&'static str>,
    pub category: &'static str,
    pub icon: IconName,
    pub action: PaletteCommand,
}

const fn spec(
    id: &'static str,
    label: &'static str,
    subtitle: &'static str,
    shortcut: Option<&'static str>,
    category: &'static str,
    icon: IconName,
    action: PaletteCommand,
) -> CommandSpec {
    CommandSpec {
        id,
        label,
        subtitle,
        shortcut,
        category,
        icon,
        action,
    }
}

/// Canonical static command catalog shared by [`CommandPaletteView`],
/// [`SettingsModal`](super::settings_modal::SettingsModal), and workspace shortcut help.
#[rustfmt::skip]
pub const STATIC_COMMANDS: &[CommandSpec] = {
    use Density as D;
    use FolderKind as F;
    use IconName as I;
    use PaletteCommand as C;
    use SnoozePreset as Sn;
    use ThemePreset as Th;
    use UiScale as Sc;
    &[
        spec("compose", "Compose new message", "Open blank email composer", Some("C"), "Compose", I::Plus, C::Compose),
        spec("compose-mass", "New Mass Email / Mail-Merge Campaign", "Send individualized 1:1 emails", None, "Compose", I::ArrowUp, C::ComposeMass),
        spec("agent-queue", "Review Agent Draft Queue", "Review all staged drafts", None, "Compose", I::Asterisk, C::OpenAgentDraftQueue),
        spec("import-agent-drafts", "Import Agent Drafts to Mass Mail", "Create an individualized campaign", None, "Compose", I::ArrowUp, C::ImportAgentDraftsToMass),
        spec("agent-draft", "Open latest AI Agent Review Draft", "Review pending agent draft", None, "Compose", I::Asterisk, C::OpenFirstAgentDraft),
        spec("reply", "Reply to sender", "Reply to active message", Some("R"), "Compose", I::Undo2, C::Reply),
        spec("reply-all", "Reply all", "Reply to all participants", Some("A"), "Compose", I::Undo2, C::ReplyAll),
        spec("forward", "Forward thread", "Forward active conversation", Some("F"), "Compose", I::Redo2, C::Forward),
        spec("archive", "Archive thread", "Move thread(s) to Archive", Some("E"), "Triage", I::FolderClosed, C::Archive),
        spec("trash", "Move to Trash", "Delete selected thread(s)", Some("#"), "Triage", I::Delete, C::Trash),
        spec("star", "Toggle star", "Star or unstar thread", Some("S"), "Triage", I::Star, C::ToggleStar),
        spec("pin", "Pin / Unpin thread to top", "Keep thread pinned in list", Some("P"), "Triage", I::Asterisk, C::TogglePin),
        spec("vip", "Toggle VIP priority for sender", "Prioritize messages from sender", None, "Triage", I::Star, C::ToggleVip),
        spec("read", "Toggle read / unread", "Mark thread read or unread", Some("U"), "Triage", I::Inbox, C::ToggleRead),
        spec("snooze-later", "Snooze: Later today", "Return to inbox later today", None, "Snooze", I::Calendar, C::Snooze(Sn::LaterToday)),
        spec("snooze-tomorrow", "Snooze: Tomorrow morning", "Return tomorrow morning", None, "Snooze", I::Calendar, C::Snooze(Sn::TomorrowMorning)),
        spec("snooze-week", "Snooze: Next week", "Return next Monday morning", None, "Snooze", I::Calendar, C::Snooze(Sn::NextWeek)),
        spec("snooze-3d", "Snooze: 3 days", "Return in three days", None, "Snooze", I::Calendar, C::Snooze(Sn::ThreeDays)),
        spec("screener-allow", "Screener: Allow sender", "Approve sender into Inbox", Some("Y"), "Screener", I::Check, C::ScreenerAllow),
        spec("screener-block", "Screener: Block sender", "Block future mail from sender", Some("N"), "Screener", I::Close, C::ScreenerBlock),
        spec("unsubscribe", "Unsubscribe from sender", "Run one-click unsubscribe", Some("Ctrl+U"), "Triage", I::Bell, C::Unsubscribe),
        spec("undo", "Undo last action", "Revert previous triage action", Some("Z"), "Triage", I::Undo2, C::Undo),
        spec("nav-inbox", "Go to Inbox", "Open primary inbox", None, "Navigate", I::Inbox, C::OpenFolder(F::Inbox)),
        spec("nav-important", "Go to Important", "Open important threads", None, "Navigate", I::Asterisk, C::OpenFolder(F::Important)),
        spec("nav-paper-trail", "Go to Paper Trail (Receipts & Orders)", "Open receipts and orders", None, "Navigate", I::FileText, C::OpenFolder(F::PaperTrail)),
        spec("nav-files", "Open Files (Attachment Gallery)", "Browse attachments", None, "Navigate", I::File, C::OpenFiles),
        spec("sort-sender", "Sort: Group by sender", "Cluster threads by sender", None, "View", I::User, C::SortBy(SortMode::GroupBySender)),
        spec("sweep-all", "Sweep: Archive all from selected sender", "Archive all mail from sender", None, "Triage", I::FolderClosed, C::SweepSender { keep_latest: false, trash: false }),
        spec("sweep-older", "Sweep: Keep latest & archive older from sender", "Keep newest message only", None, "Triage", I::FolderClosed, C::SweepSender { keep_latest: true, trash: false }),
        spec("nav-all", "Go to All Mail", "Show every folder", None, "Navigate", I::FolderOpen, C::OpenFolder(F::AllMail)),
        spec("nav-starred", "Go to Starred", "Show starred threads", None, "Navigate", I::Star, C::OpenFolder(F::Starred)),
        spec("nav-snoozed", "Go to Snoozed", "Show snoozed threads", None, "Navigate", I::Calendar, C::OpenFolder(F::Snoozed)),
        spec("nav-sent", "Go to Sent", "Show sent messages", None, "Navigate", I::ArrowUp, C::OpenFolder(F::Sent)),
        spec("nav-drafts", "Go to Drafts", "Show saved drafts", None, "Navigate", I::FileText, C::OpenFolder(F::Drafts)),
        spec("nav-archive", "Go to Archive", "Show archived threads", None, "Navigate", I::FolderClosed, C::OpenFolder(F::Archive)),
        spec("nav-subs", "Manage Subscriptions (Mass Unsubscriber)", "Audit mailing lists", None, "Navigate", I::Bell, C::OpenSubscriptions),
        spec("cycle-layout", "Cycle layout (Full / Right / Below)", "Switch split pane layout", Some("F8"), "View", I::LayoutDashboard, C::CycleLayout),
        spec("cycle-reader", "Cycle reader mode (Original / Clean / Text)", "Switch message renderer", Some("V"), "View", I::Eye, C::CycleReaderMode),
        spec("toggle-nav", "Toggle navigation rail", "Collapse or expand sidebar", Some("Ctrl+B"), "View", I::PanelLeft, C::ToggleNav),
        spec("toggle-dark", "Toggle Light / Dark theme", "Switch color scheme", None, "Theme", I::Palette, C::ToggleDarkMode),
        spec("theme-spectrum", "Theme: Spectrum (Adobe Neutral)", "Switch to Spectrum preset", None, "Theme", I::Palette, C::SetThemePreset(Th::Spectrum)),
        spec("theme-superhuman", "Theme: Superhuman (Obsidian Violet)", "Switch to Superhuman preset", None, "Theme", I::Palette, C::SetThemePreset(Th::Superhuman)),
        spec("theme-paper", "Theme: Paper (Warm Linen)", "Switch to Paper preset", None, "Theme", I::Palette, C::SetThemePreset(Th::Paper)),
        spec("theme-midnight", "Theme: Midnight (Deep Slate)", "Switch to Midnight preset", None, "Theme", I::Palette, C::SetThemePreset(Th::Midnight)),
        spec("density-compact", "Density: Compact", "Tighter row spacing", None, "View", I::Settings2, C::SetDensity(D::Compact)),
        spec("density-comfortable", "Density: Comfortable", "Balanced row spacing", None, "View", I::Settings2, C::SetDensity(D::Comfortable)),
        spec("density-spacious", "Density: Spacious", "Relaxed row spacing", None, "View", I::Settings2, C::SetDensity(D::Spacious)),
        spec("scale-small", "UI Scale: Small (90%)", "90% typography scale", None, "View", I::Settings2, C::SetUiScale(Sc::Small)),
        spec("scale-default", "UI Scale: Default (100%)", "100% typography scale", None, "View", I::Settings2, C::SetUiScale(Sc::Default)),
        spec("scale-large", "UI Scale: Large (112%)", "112% typography scale", None, "View", I::Settings2, C::SetUiScale(Sc::Large)),
        spec("select-all", "Select all visible threads", "Check every thread in list", Some("Ctrl+A"), "Bulk", I::Check, C::SelectAllVisible),
        spec("sync-now", "Sync all accounts now", "Fetch new mail immediately", Some("Ctrl+R"), "Mail", I::RefreshCw, C::SyncNow),
        spec("auto-organize", "Auto-Organize & Clean All Mailboxes", "Run live IMAP bot trash, Gmail Important hygiene & category labels", None, "Triage", I::Asterisk, C::RunAutoOrganize),
        spec("add-account", "Add email account", "Connect IMAP/SMTP account", None, "Account", I::User, C::OpenAddAccount),
        spec("settings", "Open Settings", "Theme, signatures & templates", Some("Ctrl+,"), "App", I::Settings, C::OpenSettings),
        spec("shortcuts", "Show keyboard shortcuts", "Open shortcut cheat sheet", Some("?"), "Help", I::Info, C::ToggleShortcuts),
    ]
};

pub struct CommandPaletteView {
    focus_handle: FocusHandle,
    query_input: Entity<InputState>,
    dynamic_items: Vec<(String, &'static str, IconName, PaletteCommand)>,
    filtered: Vec<usize>,
    selected_idx: usize,
    executed: bool,
    prefs: UserPrefs,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<PaletteEvent> for CommandPaletteView {}

impl CommandPaletteView {
    pub fn new(prefs: UserPrefs, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query_input = cx
            .new(|cx| InputState::new(window, cx).placeholder("Type a command or search actions…"));
        let filtered: Vec<usize> = (0..STATIC_COMMANDS.len()).collect();
        query_input.update(cx, |input, cx| input.focus(window, cx));

        let sub = cx.subscribe_in(
            &query_input,
            window,
            |this, input, ev: &InputEvent, _, cx| match ev {
                InputEvent::Change => {
                    let q = input.read(cx).value().to_string();
                    this.apply_filter(&q);
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => this.execute_selected(cx),
                _ => {}
            },
        );

        Self {
            focus_handle: cx.focus_handle(),
            query_input,
            dynamic_items: Vec::new(),
            filtered,
            selected_idx: 0,
            executed: false,
            prefs,
            _subscriptions: vec![sub],
        }
    }

    fn apply_filter(&mut self, query: &str) {
        let needle = query.trim().to_ascii_lowercase();
        self.dynamic_items.clear();
        if let Some((_, nice)) = parse_natural_datetime(&needle, unix_now()) {
            let snooze = (
                format!("Snooze thread until {nice}"),
                "Smart Date",
                icons::clock(),
                PaletteCommand::SnoozeNatural(needle.clone()),
            );
            let remind = (
                format!("Remind if no reply by {nice}"),
                "Smart Date",
                icons::bell(),
                PaletteCommand::RemindNatural(needle.clone()),
            );
            if needle.starts_with("remind") {
                self.dynamic_items.extend([remind, snooze]);
            } else {
                self.dynamic_items.extend([snooze, remind]);
            }
        }
        self.filtered = if needle.is_empty() {
            (0..STATIC_COMMANDS.len()).collect()
        } else {
            STATIC_COMMANDS
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    c.label.to_ascii_lowercase().contains(&needle)
                        || c.category.to_ascii_lowercase().contains(&needle)
                        || c.subtitle.to_ascii_lowercase().contains(&needle)
                })
                .map(|(i, _)| i)
                .collect()
        };
        self.selected_idx = 0;
    }

    fn total_visible(&self) -> usize {
        self.dynamic_items.len() + self.filtered.len()
    }

    fn execute_selected(&mut self, cx: &mut Context<Self>) {
        if self.executed {
            return;
        }
        let cmd = if let Some((_, _, _, cmd)) = self.dynamic_items.get(self.selected_idx) {
            Some(cmd.clone())
        } else {
            let pos = self.selected_idx.saturating_sub(self.dynamic_items.len());
            self.filtered
                .get(pos)
                .map(|&idx| STATIC_COMMANDS[idx].action.clone())
        };
        if let Some(cmd) = cmd {
            self.executed = true;
            cx.emit(PaletteEvent::Execute(cmd));
        }
    }

    fn on_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let total = self.total_visible();
        match ev.keystroke.key.as_str() {
            "escape" => cx.emit(PaletteEvent::Close),
            "down" if total > 0 => {
                self.selected_idx = (self.selected_idx + 1) % total;
                cx.notify();
            }
            "up" if total > 0 => {
                self.selected_idx = self.selected_idx.checked_sub(1).unwrap_or(total - 1);
                cx.notify();
            }
            "enter" => self.execute_selected(cx),
            _ => {}
        }
    }
}

impl Focusable for CommandPaletteView {
    fn focus_handle(&self, _cx: &gpui_kit::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

#[allow(clippy::too_many_arguments)]
fn palette_row(
    id: impl Into<ElementId>,
    tokens: &S2Tokens,
    selected: bool,
    accent_meta: bool,
    icon: IconName,
    title: impl Into<gpui_kit::SharedString>,
    category: &'static str,
    shortcut: Option<String>,
    cmd: PaletteCommand,
    entity: Entity<CommandPaletteView>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let meta_fg = if selected {
        tokens.selected_fg
    } else if accent_meta {
        tokens.accent
    } else {
        tokens.text_muted
    };
    let hover_bg = tokens.hover_bg;

    div()
        .id(id)
        .w_full()
        .h(px(34.0))
        .px(px(SP_8))
        .rounded(px(RADIUS_MD))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(SP_8))
        .cursor_pointer()
        .when(selected, |el| {
            el.bg(tokens.selected_bg).text_color(tokens.selected_fg)
        })
        .when(!selected, |el| {
            el.text_color(tokens.text_primary)
                .hover(move |s| s.bg(hover_bg))
        })
        .on_click(move |_, _, cx| {
            let cmd = cmd.clone();
            entity.update(cx, |_, cx| cx.emit(PaletteEvent::Execute(cmd)));
        })
        .child(icons::icon(icon, 14.0, meta_fg))
        .child(
            div()
                .flex_1()
                .truncate()
                .text_size(px(tokens.text(TYPE_BODY_S)))
                .font_weight(WEIGHT_MEDIUM)
                .child(title.into()),
        )
        .child(
            div()
                .text_size(px(tokens.text(TYPE_DETAIL)))
                .text_color(if accent_meta {
                    tokens.accent
                } else {
                    tokens.text_muted
                })
                .child(category),
        )
        .when_some(shortcut, |el, k| el.child(kbd_hint(tokens, &k)))
}

impl Render for CommandPaletteView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = S2Tokens::from_prefs(window, &self.prefs);
        let entity = cx.entity();
        let reduced = motion::prefers_reduced(self.prefs.reduced_motion, cx);

        let header = div()
            .w_full()
            .px(px(SP_12))
            .py(px(SP_8))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(SP_8))
            .child(icons::icon(icons::search(), 15.0, tokens.text_muted))
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&self.query_input)
                        .appearance(false)
                        .bordered(false),
                ),
            )
            .child(kbd_hint(&tokens, "Esc"));

        let mut list = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(SP_4 / 2.0))
            .p(px(SP_4));

        if self.dynamic_items.is_empty() && self.filtered.is_empty() {
            list = list.child(
                div()
                    .w_full()
                    .py(px(24.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(tokens.text(TYPE_BODY_S)))
                    .text_color(tokens.text_muted)
                    .child("No matching commands (tip: try 'snooze next tuesday 9am')"),
            );
        } else {
            for (pos, (title, group, icon, cmd)) in self.dynamic_items.iter().enumerate() {
                list = list.child(palette_row(
                    ("palette-dyn-row", pos),
                    &tokens,
                    pos == self.selected_idx,
                    true,
                    icon.clone(),
                    title.clone(),
                    group,
                    None,
                    cmd.clone(),
                    entity.clone(),
                ));
            }
            let dyn_offset = self.dynamic_items.len();
            for (pos, &idx) in self.filtered.iter().enumerate() {
                let item = &STATIC_COMMANDS[idx];
                let effective_shortcut = self
                    .prefs
                    .effective_shortcut(item.id, item.shortcut)
                    .map(|k| crate::views::display_keystroke(&k));
                list = list.child(palette_row(
                    item.id,
                    &tokens,
                    (pos + dyn_offset) == self.selected_idx,
                    false,
                    item.icon.clone(),
                    item.label,
                    item.category,
                    effective_shortcut,
                    item.action.clone(),
                    entity.clone(),
                ));
            }
        }

        dialog_shell(
            &tokens,
            window,
            &self.focus_handle,
            DialogConfig {
                id: "palette-modal",
                max_w: 540.0,
                max_h: 420.0,
                align: DialogAlign::Top,
                height: DialogHeight::Intrinsic,
                body_mode: DialogBodyMode::Scroll,
                reduced_motion: reduced,
            },
            header,
            list,
            None,
            cx.listener(Self::on_key_down),
            cx.listener(|_, _, _, cx| cx.emit(PaletteEvent::Close)),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::STATIC_COMMANDS;

    #[test]
    fn static_commands_have_unique_ids_and_non_empty_metadata() {
        let mut ids = HashSet::new();
        assert!(STATIC_COMMANDS.len() >= 50);
        for spec in STATIC_COMMANDS {
            assert!(!spec.id.is_empty(), "empty command id");
            assert!(ids.insert(spec.id), "duplicate command id: {}", spec.id);
            assert!(!spec.label.is_empty(), "empty label for {}", spec.id);
            assert!(!spec.subtitle.is_empty(), "empty subtitle for {}", spec.id);
            assert!(!spec.category.is_empty(), "empty category for {}", spec.id);
        }
    }
}
