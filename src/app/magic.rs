//! Magic Focus Mode's place in the app: when it goes on and off, and
//! keeping its stack the message list as that changes. The stage itself is
//! `ui::magic`.

use adw::prelude::*;
use relm4::prelude::*;

use crate::config;
use crate::i18n::i18n;
use crate::mail::verification_code::html_to_text;
use crate::ui::magic::{Accounts, Key, MagicEvent, MagicStage, Measured, Page};
use crate::ui::message_list::{MessageListInput, Stacked};
use crate::ui::message_view::MessageViewInput;

use super::conversation::body_key;
use super::model::AppModel;
use super::msg::AppMsg;
use super::AppModelWidgets;

#[derive(Debug)]
pub(crate) enum MagicMsg {
    Toggle,
    Stage(MagicEvent),
}

/// How much of a body is looked through for the page's first lines.
const BODY_LIMIT: usize = 60_000;

#[derive(Default)]
pub(crate) struct Magic {
    /// Set in init.
    stage: Option<MagicStage>,
    pub(super) on: bool,
    /// The menu's check item.
    action: Option<gtk::gio::SimpleAction>,
    /// The reader is on its sheet, so it is shown whatever the reading pane
    /// is set to.
    pub(super) reading: bool,
    /// What the stage was last told.
    told: (Vec<(Key, i32)>, Accounts),
    /// The list was asked to open its first message, since none was.
    stepped: bool,
}

impl AppModel {
    /// Put the stage between the peek panel and the panes, so the sidebar
    /// slides out over the room as it does over the panes.
    pub(super) fn init_magic(
        &mut self,
        root: &adw::ApplicationWindow,
        widgets: &AppModelWidgets,
        sender: &ComponentSender<Self>,
    ) {
        let Some(panes) = widgets.peek_split.content() else {
            return;
        };
        widgets.peek_split.set_content(None::<&gtk::Widget>);
        let probe = self.message_list.model().row_probe();
        let reader = self.reader_swap.host().clone();
        let cuts: Vec<gtk::glib::WeakRef<gtk::Widget>> = [
            widgets.sidebar_split.sidebar(),
            Some(widgets.list_header.clone().upcast()),
            widgets.mail_split.start_child(),
            Some(widgets.reader_header.clone().upcast()),
            Some(widgets.reader_bin.clone().upcast()),
        ]
        .into_iter()
        .flatten()
        .map(|w: gtk::Widget| w.downgrade())
        .collect();
        let measure = move |within: &gtk::Widget| Measured {
            reader: Some(&reader).filter(|r| r.is_mapped()).and_then(|r| r.compute_bounds(within)),
            rows: probe.rows(within),
            panes: cuts
                .iter()
                .filter_map(|w| w.upgrade().filter(|w| w.is_mapped())?.compute_bounds(within))
                .collect(),
        };
        let s = sender.input_sender().clone();
        let stage = MagicStage::new(
            &panes,
            &widgets.reader_content_box,
            &self.reader_swap,
            measure,
            move |event| {
                let _ = s.send(AppMsg::Magic(MagicMsg::Stage(event)));
            },
        );
        widgets.peek_split.set_content(Some(stage.root()));
        root.add_controller(stage.key_controller());
        let action = gtk::gio::SimpleAction::new_stateful("magic-focus", None, &false.to_variant());
        let s = sender.clone();
        // The state follows the mode, which may not be able to start.
        action.connect_change_state(move |_, _| s.input(AppMsg::Magic(MagicMsg::Toggle)));
        relm4::main_application().add_action(&action);
        self.magic.action = Some(action);
        self.magic.stage = Some(stage);
    }

    pub(super) fn on_magic(&mut self, msg: MagicMsg) {
        match msg {
            MagicMsg::Toggle if self.magic.on => self.leave_magic(),
            MagicMsg::Toggle => self.enter_magic(),
            MagicMsg::Stage(event) => self.on_magic_stage(event),
        }
    }

    fn on_magic_stage(&mut self, event: MagicEvent) {
        match event {
            MagicEvent::Failed(why) => {
                self.magic_is(false);
                self.magic.reading = false;
                self.notice_error(
                    i18n("Magic Focus Mode needs OpenGL, which could not be started: {error}")
                        .replace("{error}", &why),
                );
            }
            MagicEvent::TakenOver if self.magic.on => {
                self.magic.reading = true;
                // With the reading pane off nothing was open, only selected.
                if self.pane() == config::ReadingPane::Off {
                    self.open_selected();
                }
            }
            MagicEvent::Gone => {
                // Asked for again while it was on its way out.
                self.magic.told = Default::default();
                // The reader lost the keyboard on its way back.
                if self.reader_compose.is_none() && self.mail_on_screen() {
                    if self.pane() == config::ReadingPane::Off {
                        self.message_list.emit(MessageListInput::FocusList);
                    } else {
                        self.message_view.emit(MessageViewInput::FocusBody);
                    }
                }
            }
            _ if !self.magic.on => {}
            MagicEvent::Step(delta) => {
                self.message_list.emit(MessageListInput::StepConversation(delta));
            }
            MagicEvent::Open(key) => {
                self.message_list.emit(MessageListInput::SelectAndLoad(key));
            }
            // An open sidebar goes first.
            MagicEvent::Leave if self.sidebar_peek => self.close_sidebar_peek(),
            MagicEvent::Leave => self.leave_magic(),
            MagicEvent::Sidebar => self.show_magic_sidebar(),
            MagicEvent::Settled => {
                // So that Space and Page Down scroll it.
                if !self.sidebar_peek && !crate::ui::keymap::focus_is_text(&self.window) {
                    self.message_view.emit(MessageViewInput::FocusBody);
                }
            }
            MagicEvent::TakenOver => {}
        }
    }

    fn show_magic_sidebar(&mut self) {
        if !self.sidebar_peek {
            self.rail_active = false;
            self.set_sidebar_peek(true, true);
            self.peek_by_hover = true;
        }
    }

    /// The sidebar button's key while the mode is on. `false` when it is
    /// not, and the key means what it always does.
    pub(super) fn toggle_magic_sidebar(&mut self) -> bool {
        if !self.magic.on {
            return false;
        }
        if self.sidebar_peek {
            self.close_sidebar_peek();
        } else {
            self.show_magic_sidebar();
        }
        true
    }

    fn magic_is(&mut self, on: bool) {
        self.magic.on = on;
        self.magic.stepped = false;
        if let Some(action) = &self.magic.action {
            action.set_state(&on.to_variant());
        }
    }

    fn enter_magic(&mut self) {
        // Told again, or the menu's check mark would stay on.
        if self.magic.stage.as_ref().is_none_or(|s| s.up()) || !self.mail_on_screen() {
            self.magic_is(false);
            return;
        }
        // A reply begun in the reader goes on in its own window.
        self.release_reader_compose();
        if self.sidebar_peek {
            self.close_sidebar_peek();
        }
        self.magic_is(true);
    }

    pub(super) fn leave_magic(&mut self) {
        if !self.magic.on {
            return;
        }
        self.magic_is(false);
        if self.sidebar_peek {
            self.close_sidebar_peek();
        }
        // It takes its picture of the message before that is cleared.
        if let Some(stage) = &self.magic.stage {
            stage.leave();
        }
        if std::mem::take(&mut self.magic.reading) && self.pane() == config::ReadingPane::Off {
            self.blank_reader();
        }
    }

    fn mail_on_screen(&self) -> bool {
        !(self.showing_gallery || self.showing_contacts || self.showing_calendar)
    }

    /// Bring the stage in line with the app: the stack with the list, and
    /// the mode off once something else needs the window.
    pub(super) fn sync_magic(&mut self) {
        if !self.magic.on {
            return;
        }
        let Some(stage) = self.magic.stage.clone() else { return };
        if self.reader_compose.is_some() || !self.mail_on_screen() {
            self.leave_magic();
            return;
        }
        let (before, after) = MagicStage::REACH;
        let (stack, waiting) = {
            let list = self.message_list.model();
            (list.stack(before, after), list.has_rows() && list.settled())
        };
        if stack.is_empty() {
            if waiting && !self.magic.stepped {
                self.magic.stepped = true;
                self.message_list.emit(MessageListInput::StepConversation(1));
            }
        } else {
            self.magic.stepped = false;
        }
        if stack.is_empty() && !stage.up() {
            // Nothing to put on paper yet, or at all.
            if !waiting {
                self.magic_is(false);
            }
            return;
        }
        // The message on its way to the reader is waited for, so that it is
        // what turns into paper.
        if !stage.up() && self.current.is_none() && self.pane() != config::ReadingPane::Off {
            return;
        }
        let keys: Vec<(Key, i32)> = stack
            .iter()
            .map(|s| ((s.message.account_id, s.message.id), s.place))
            .collect();
        let accounts: Accounts = self
            .accounts
            .iter()
            .filter_map(|a| Some((a.id, gtk::gdk::RGBA::parse(self.account_color(a.id)).ok()?)))
            .collect();
        let told = (keys, accounts);
        if told == self.magic.told {
            return;
        }
        let pages = stack
            .iter()
            .map(|s| ((s.message.account_id, s.message.id), s))
            .filter(|(key, _)| !stage.knows(*key))
            .map(|(key, s)| (key, self.magic_page(s)))
            .collect();
        stage.add_pages(pages);
        let front = stack.iter().find(|s| s.place == 0);
        stage.set_caption(&front.map_or_else(
            || i18n("No messages"),
            |s| s.date.clone().unwrap_or_else(|| s.message.datetime_list()),
        ));
        if stage.up() {
            stage.set_stack(&told.0, told.1.clone());
        } else {
            stage.enter(told.0.clone(), told.1.clone());
        }
        self.magic.told = told;
    }

    fn magic_page(&self, s: &Stacked) -> Page {
        let m = &s.message;
        let (name, address) = s
            .from
            .clone()
            .unwrap_or_else(|| (m.from_name.clone(), m.from_addr.clone()));
        // The row speaks for the conversation's newest message, of which only
        // the preview is known here.
        let newer = address != m.from_addr;
        let body = if newer {
            ""
        } else if m.body.is_empty() {
            self.body_cache.get(&body_key(m)).map(String::as_str).unwrap_or_default()
        } else {
            &m.body
        };
        let body = &body[..body.floor_char_boundary(BODY_LIMIT)];
        let text = begins(&html_to_text(body));
        Page {
            sender: if name.trim().is_empty() { address.clone() } else { name },
            subject: if m.subject.trim().is_empty() {
                i18n("(no subject)")
            } else {
                m.subject.clone()
            },
            date: s.date.clone().unwrap_or_else(|| m.datetime_list()),
            text: if text.is_empty() {
                s.preview.clone().unwrap_or_else(|| m.preview.clone())
            } else {
                text
            },
            account: self.account_name(m.account_id),
            color: gtk::gdk::RGBA::parse(self.account_color(m.account_id))
                .unwrap_or(gtk::gdk::RGBA::BLACK),
            face: crate::ui::message_view::faces::known_texture(&address),
        }
    }
}

/// The words a body begins with, a line per block and no gaps where its
/// layout had some.
fn begins(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).take(80).collect();
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::begins;

    #[test]
    fn a_page_begins_without_the_layout_s_gaps() {
        assert_eq!(begins("\n\n  Hello  \n \n\tWorld\n"), "Hello\nWorld");
        assert_eq!(begins(" \n "), "");
    }
}
