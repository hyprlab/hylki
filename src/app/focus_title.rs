//! The sidebar's heading: the app's name, or "Focus Mode" while the mode is
//! on, which turns into a Disable pill under the pointer so the way out is
//! where the mode names itself.

use adw::prelude::*;
use relm4::prelude::*;

use crate::i18n::i18n;
use crate::ui::preferences::PrefOutput;

use super::model::AppModel;
use super::msg::AppMsg;

/// Set on the heading while Focus Mode is on: only then does it turn into
/// the pill.
const FOCUS_ON: &str = "focus-on";

/// A heading for the docked sidebar or the floating one. The name and the
/// pill cross-fade in one slot sized for the wider of the two, so the
/// header does not move as they swap.
pub(super) fn sidebar_title() -> gtk::Stack {
    let stack = gtk::Stack::new();
    stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    stack.set_transition_duration(180);
    stack.set_hhomogeneous(true);
    stack.set_vhomogeneous(true);
    let label = gtk::Label::new(Some(crate::APP_NAME));
    label.add_css_class("app-title");
    stack.add_named(&label, Some("title"));
    let pill = gtk::Button::with_label(&i18n("Disable"));
    pill.add_css_class("focus-disable-pill");
    pill.set_valign(gtk::Align::Center);
    pill.set_tooltip_text(Some(&i18n("Turn Focus Mode Off")));
    stack.add_named(&pill, Some("disable"));
    stack.set_visible_child_name("title");
    let motion = gtk::EventControllerMotion::new();
    motion.connect_enter(|motion, _, _| {
        if let Some(stack) = motion.widget().and_downcast::<gtk::Stack>() {
            if stack.has_css_class(FOCUS_ON) {
                stack.set_visible_child_name("disable");
            }
        }
    });
    motion.connect_leave(|motion| {
        if let Some(stack) = motion.widget().and_downcast::<gtk::Stack>() {
            stack.set_visible_child_name("title");
        }
    });
    stack.add_controller(motion);
    stack
}

impl AppModel {
    /// Both headings' pills end Focus Mode, as the menu's item does.
    pub(super) fn init_focus_titles(&self, sender: &ComponentSender<Self>) {
        for stack in [&self.sidebar_title, &self.peek_title] {
            let Some(pill) = stack.child_by_name("disable").and_downcast::<gtk::Button>() else {
                continue;
            };
            let s = sender.input_sender().clone();
            pill.connect_clicked(move |_| {
                let mut focus = crate::config::load_focus_mode();
                focus.enabled = false;
                let _ = s.send(AppMsg::Pref(PrefOutput::SetFocusMode(focus)));
            });
        }
        self.sync_focus_title();
    }

    /// The headings say "Focus Mode" in place of the app's name while the
    /// mode is on, docked and floating alike, so it is clear why the window
    /// looks as it does; off, the name is back and hovering does nothing.
    pub(super) fn sync_focus_title(&self) {
        let on = self.focus.enabled;
        let title = if on {
            i18n("Focus Mode")
        } else {
            crate::APP_NAME.to_string()
        };
        for stack in [&self.sidebar_title, &self.peek_title] {
            if let Some(label) = stack.child_by_name("title").and_downcast::<gtk::Label>() {
                label.set_label(&title);
            }
            if on {
                stack.add_css_class(FOCUS_ON);
            } else {
                stack.remove_css_class(FOCUS_ON);
                stack.set_visible_child_name("title");
            }
        }
    }
}
