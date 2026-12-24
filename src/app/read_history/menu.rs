//! The Recently Read menu and the toolbar's Go Back button (#824).

use adw::prelude::*;
use relm4::prelude::*;

use crate::config::ToolbarItem;
use crate::i18n::i18n;
use crate::ui::keymap::{held_key, Command, Shortcut};
use crate::ui::context_menu::{hold_for_menu, show_context_menu_with_header, MenuEntry};

use super::super::model::AppModel;
use super::super::msg::AppMsg;
use super::{HistoryStep, Visit};

/// The Go Back button, in a Focus Mode revealer like the toolbar's others
/// (Settings → Appearance → Toolbar; hidden until put there). A click goes
/// back, a right-click or a held finger opens Recently Read.
pub(in crate::app) fn history_button(sender: &ComponentSender<AppModel>) -> gtk::Button {
    let button = gtk::Button::from_icon_name(ToolbarItem::Back.icon());
    button.add_css_class("flat");
    button.set_tooltip_text(Some(&i18n(ToolbarItem::Back.label())));
    let s = sender.input_sender().clone();
    button.connect_clicked(move |_| {
        let _ = s.send(AppMsg::History(HistoryStep::Back));
    });
    let menu = gtk::GestureClick::new();
    menu.set_button(gtk::gdk::BUTTON_SECONDARY);
    let s = sender.input_sender().clone();
    menu.connect_pressed(move |g, _, _, _| {
        g.set_state(gtk::EventSequenceState::Claimed);
        let _ = s.send(AppMsg::History(HistoryStep::Menu));
    });
    hold_for_menu(&button, &menu);
    button.add_controller(menu);
    let revealer = gtk::Revealer::new();
    revealer.set_transition_type(gtk::RevealerTransitionType::SlideRight);
    revealer.set_transition_duration(crate::ui::FOCUS_ANIM_MS);
    revealer.add_css_class("focus-fade");
    revealer.set_child(Some(&button));
    button
}

/// One message in the menu: its subject over its sender.
fn visit_entry(sender: &ComponentSender<AppModel>, n: usize, v: &Visit) -> MenuEntry {
    let subject = if v.subject.trim().is_empty() {
        i18n("(no subject)")
    } else {
        v.subject.clone()
    };
    let s = sender.input_sender().clone();
    MenuEntry::new(subject, move || {
        let _ = s.send(AppMsg::History(HistoryStep::To(n)));
    })
    .subtitle_markup(gtk::glib::markup_escape_text(&v.sender).to_string())
}

impl AppModel {
    /// Go Back and Go Forward, then the messages read lately.
    pub(in crate::app) fn history_sections(
        &self,
        sender: &ComponentSender<Self>,
    ) -> Vec<Vec<MenuEntry>> {
        let step = |label: String, icon: &str, key: Command, step: HistoryStep, on: bool| {
            let s = sender.input_sender().clone();
            MenuEntry::new(label, move || {
                let _ = s.send(AppMsg::History(step));
            })
            .icon(icon)
            .keys(held_key(Shortcut::Run(key)).map(|k| k.accel()).as_deref())
            .enabled(on)
        };
        let steps = vec![
            step(
                i18n("Go Back"),
                "go-previous-symbolic",
                Command::GoBack,
                HistoryStep::Back,
                self.read_history.can_go_back(),
            ),
            step(
                i18n("Go Forward"),
                "go-next-symbolic",
                Command::GoForward,
                HistoryStep::Forward,
                self.read_history.can_go_forward(),
            ),
        ];
        let recent: Vec<MenuEntry> = self
            .read_history
            .recent()
            .iter()
            .enumerate()
            .map(|(n, v)| visit_entry(sender, n, v))
            .collect();
        if recent.is_empty() {
            vec![steps]
        } else {
            vec![steps, recent]
        }
    }

    /// Recently Read, from the list's own button when that was clicked.
    /// Else from the Go Back button when the toolbar shows it, the list's
    /// button, or the top of the reader (or of the window).
    pub(in crate::app) fn show_recent_menu(&self, from_list: bool, sender: &ComponentSender<Self>) {
        let sections = self.history_sections(sender);
        tracing::debug!(
            "history: Recently Read with {} messages",
            self.read_history.recent().len()
        );
        let title = i18n("Recently Read");
        let header = self.reader_header.get().filter(|h| h.is_mapped());
        let in_list = self.list_recent_btn().filter(|b| b.is_mapped());
        let in_toolbar = Some(self.history_btn.clone().upcast())
            .filter(|b: &gtk::Widget| b.is_mapped() && !(from_list && in_list.is_some()));
        let (anchor, x, y): (gtk::Widget, f64, f64) = if let Some(b) = in_toolbar.or(in_list) {
            let (x, y) = (b.width() / 2, b.height());
            (b, x.into(), y.into())
        } else if let Some(h) = header {
            (h.clone().upcast(), (h.width() / 2).into(), h.height().into())
        } else {
            let w = &self.window;
            (w.clone().upcast(), (w.width() / 2).into(), 48.0)
        };
        show_context_menu_with_header(&anchor, x, y, Some(&title), sections);
    }

    /// The list header's Recently Read button, whether it shows or not.
    fn list_recent_btn(&self) -> Option<gtk::Widget> {
        self.list_header_widgets.get()?.recent.child()
    }

    /// The buttons grey out with nothing to go back to.
    pub(in crate::app) fn sync_history_buttons(&mut self) {
        self.read_history.closed = self.current.is_none();
        if let Some(b) = self.list_recent_btn() {
            let on = self.read_history.has_recent();
            if b.is_sensitive() != on {
                b.set_sensitive(on);
            }
        }
        let on = self.read_history.can_go_back();
        if self.history_btn.is_sensitive() != on {
            self.history_btn.set_sensitive(on);
        }
        let shown = self.toolbar_visible(ToolbarItem::Back);
        if self.history_btn.is_visible() != shown {
            self.history_btn.set_visible(shown);
        }
    }
}
