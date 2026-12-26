//! The window's own actions run from the keyboard, whether by the key held
//! with Ctrl they came with or by a single one given to them in Settings.

use adw::prelude::*;
use relm4::prelude::*;

use crate::i18n::i18n;
use crate::ui::keymap::{keys_tooltip, Command, Shortcut};

use super::filter_run::FilterScope;
use super::read_history::HistoryStep;
use super::{AppModel, AppMsg, AppModelWidgets};

/// The tooltips of the buttons that have a key.
pub(super) fn name_keys(widgets: &AppModelWidgets) {
    if let Some(button) = widgets.lh_search.child() {
        keys_tooltip(
            &button,
            Shortcut::Search,
            i18n("Search messages (Ctrl+F)"),
            i18n("Search Messages"),
        );
    }
    if let Some(button) = widgets.lh_recent.child() {
        keys_tooltip(
            &button,
            Shortcut::RecentlyRead,
            i18n("Recently Read (Ctrl+H)"),
            i18n("Recently Read"),
        );
    }
    if let Some(button) = widgets.tb_find.child() {
        keys_tooltip(
            &button,
            Shortcut::Search,
            i18n("Find in message (Ctrl+F)"),
            i18n("Find in Message"),
        );
    }
    if let Some(button) = widgets.tb_print.child() {
        keys_tooltip(
            &button,
            Shortcut::Run(Command::PrintPreview),
            i18n("Print Preview (Ctrl+Shift+P)"),
            i18n("Print Preview"),
        );
    }
    keys_tooltip(
        &widgets.tasks_btn,
        Shortcut::Run(Command::TaskPanel),
        i18n("Task Panel (Ctrl+Shift+O)"),
        i18n("Task Panel"),
    );
    keys_tooltip(
        &widgets.day_btn,
        Shortcut::Run(Command::DayPanel),
        i18n("Day Panel (Ctrl+Shift+D)"),
        i18n("Day Panel"),
    );
}

impl AppModel {
    pub(super) fn run_command(&self, command: Command, sender: &ComponentSender<Self>) {
        // Those the menus have too go through the menus' actions, which
        // keep the check marks and know when they are greyed out.
        let action = |name: &str| {
            let window = self.window.upcast_ref::<gtk::Widget>();
            let (name, target) = match name.split_once("::") {
                Some((name, target)) => (name, Some(target.to_variant())),
                None => (name, None),
            };
            if let Err(e) = window.activate_action(name, target.as_ref()) {
                tracing::warn!("keys: {name}: {e}");
            }
        };
        let msg = match command {
            Command::GoBack => AppMsg::History(HistoryStep::BackKey),
            Command::GoForward => AppMsg::History(HistoryStep::Forward),
            Command::SwitchBack => AppMsg::History(HistoryStep::Flip),
            Command::ViewSource => AppMsg::ViewSource,
            Command::PlainText => AppMsg::TogglePlainText,
            Command::RemoteContent => AppMsg::LoadRemoteContent,
            Command::ApplyFilters => AppMsg::ApplyFilters(FilterScope::OnShow),
            Command::Print => AppMsg::PrintMessage,
            Command::PrintPreview => AppMsg::PrintPreview,
            Command::NewFromTemplate => AppMsg::NewFromTemplate,
            Command::Palette(actions) => AppMsg::CommandPalette(actions),
            Command::Settings => AppMsg::OpenSettings,
            Command::OpenFile => AppMsg::PickMessageFile,
            Command::Grouping => AppMsg::ToggleThreading,
            Command::Sidebar => AppMsg::ToggleSidebar,
            Command::Console => AppMsg::OpenConsole,
            Command::DayPanel => AppMsg::ToggleDayPanel,
            Command::TaskPanel => AppMsg::ToggleTaskPanel,
            Command::Zoom(step) => AppMsg::ZoomKey(step),
            Command::StatusBar => AppMsg::ToggleNotifications,
            Command::Accounts => return action("app.show-accounts"),
            Command::ComposeButton => return action("app.compose-button"),
            Command::ClassicLayout => return action("app.classic-layout"),
            Command::FocusMode => return action("app.focus-mode"),
            Command::Fullscreen => return action("win.fullscreen"),
            Command::Pane(pane) => return action(&format!("app.reading-pane::{}", pane.key())),
        };
        sender.input(msg);
    }
}
