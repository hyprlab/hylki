//! Magic Focus Mode's place in the app: when it goes on and off, and
//! keeping its stack the message list as that changes. The stage itself is
//! `ui::magic`.

use adw::prelude::*;
use relm4::prelude::*;

use crate::config::{self, ToolbarItem};
use crate::i18n::i18n;
use crate::mail::verification_code::html_to_text;
use crate::ui::compose::ComposeInput;
use crate::ui::context_menu::MenuEntry;
use crate::ui::magic::{Accounts, ActionGroup, DeskEnd, Key, MagicEvent, MagicStage, Measured, Page};
use crate::ui::message_list::{MessageListInput, Stacked};
use crate::ui::message_view::MessageViewInput;
use crate::ui::sidebar::SidebarInput;

use super::conversation::body_key;
use super::model::AppModel;
use super::msg::AppMsg;
use super::AppModelWidgets;
use crate::models::FolderKind;

mod ahead;

#[derive(Debug)]
pub(crate) enum MagicMsg {
    Toggle,
    Stage(MagicEvent),
    /// Write on in the draft or template in front.
    EditDraft,
    /// See whether a message next in line is to be drawn.
    LookAhead,
    /// One is; whether all of it.
    DrawnAhead(bool),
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
    /// The composer that just sent its message, for the way its sheet goes.
    pub(super) sent: Option<u32>,
    ahead: ahead::Ahead,
}

impl AppModel {
    /// Put the stage between the peek panel and the panes.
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
        stage.set_backdrop(self.focus.magic_backdrop);
        let action = gtk::gio::SimpleAction::new_stateful("magic-focus", None, &false.to_variant());
        let s = sender.clone();
        // The state follows the mode, which may not be able to start.
        action.connect_change_state(move |_, _| s.input(AppMsg::Magic(MagicMsg::Toggle)));
        relm4::main_application().add_action(&action);
        self.magic.action = Some(action);
        self.magic.stage = Some(stage);
    }

    pub(super) fn on_magic(&mut self, msg: MagicMsg, sender: &ComponentSender<Self>) {
        match msg {
            MagicMsg::Toggle if self.magic.on => self.leave_magic(),
            MagicMsg::Toggle => self.enter_magic(sender),
            MagicMsg::Stage(event) => self.on_magic_stage(event, sender),
            MagicMsg::LookAhead => self.on_look_ahead(),
            MagicMsg::DrawnAhead(whole) => self.on_drawn_ahead(whole),
            MagicMsg::EditDraft => {
                if let Some(m) = self.reply_target_owned() {
                    self.open_draft(m, true, Default::default(), sender);
                }
            }
        }
    }

    fn on_magic_stage(&mut self, event: MagicEvent, sender: &ComponentSender<Self>) {
        match event {
            MagicEvent::Failed(why) => {
                self.magic_is(false);
                self.magic.reading = false;
                self.take_back_sidebar();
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
                self.compose_onto_desk();
                self.look_ahead();
            }
            MagicEvent::Gone => {
                self.end_ahead();
                self.take_back_sidebar();
                // Asked for again while it was on its way out.
                self.magic.told = Default::default();
                // The reader lost the keyboard on its way back.
                if self.reader_compose.is_none() && self.mail_on_screen() {
                    if self.pane() == config::ReadingPane::Off {
                        self.message_list.emit(MessageListInput::FocusList);
                    } else {
                        self.message_view.emit(MessageViewInput::FocusBody);
                        // A draft was read as a message. In the window it
                        // is open for writing.
                        let draft = self.current.as_ref().filter(|m| self.is_drafts_folder(m.account_id, m.folder_id));
                        if let Some(key) = draft.map(|m| (m.account_id, m.id)) {
                            self.message_list.emit(MessageListInput::SelectAndLoad(key));
                        }
                    }
                }
            }
            _ if !self.magic.on => {}
            MagicEvent::Step(delta) => {
                self.magic.ahead.heading = delta.signum();
                self.message_list.emit(MessageListInput::StepConversation(delta));
            }
            MagicEvent::Open(key) => {
                self.message_list.emit(MessageListInput::SelectAndLoad(key));
            }
            // What is being written goes first, which asks whether to keep it.
            MagicEvent::Back if self.magic_writes() => self.to_desk_composer(ComposeInput::Cancel),
            MagicEvent::Back | MagicEvent::Leave => self.leave_magic(),
            MagicEvent::Sidebar { by_keys } => self.show_magic_sidebar(by_keys),
            MagicEvent::Actions => self.sync_magic_actions(sender),
            MagicEvent::DeskReady => self.to_desk_composer(ComposeInput::FocusInitial),
            MagicEvent::Settled => {
                self.lend_sidebar();
                self.look_ahead();
                // So that Space and Page Down scroll it.
                let in_drawer = self.magic.stage.as_ref().is_some_and(MagicStage::drawer_has_keys);
                if !in_drawer && !self.magic_writes() && !crate::ui::keymap::focus_is_text(&self.window) {
                    self.message_view.emit(MessageViewInput::FocusBody);
                }
            }
            MagicEvent::TakenOver => {}
        }
    }

    fn show_magic_sidebar(&mut self, by_keys: bool) {
        self.lend_sidebar();
        if let Some(stage) = &self.magic.stage {
            stage.show_side(by_keys);
        }
    }

    /// The sidebar button's key while the mode is on. `false` when it is
    /// not, and the key means what it always does.
    pub(super) fn toggle_magic_sidebar(&mut self) -> bool {
        if !self.magic.on {
            return false;
        }
        match &self.magic.stage {
            Some(stage) if stage.side_shown() => stage.close_drawers(),
            _ => self.show_magic_sidebar(true),
        }
        true
    }

    /// A click in the drawer left the keyboard on the row it picked: give the
    /// arrows back to the stack. `false` when the mode is off.
    pub(super) fn free_magic_keys(&self) -> bool {
        match &self.magic.stage {
            Some(stage) if self.magic.on => stage.free_keys(),
            _ => return false,
        }
        true
    }

    /// Put the floating sidebar's rows on the stage's glass, the account
    /// rail with them whichever layout the window has. Not before the room
    /// is up: they take a moment to be made, and the panel they come from
    /// may still be sliding away.
    fn lend_sidebar(&self) {
        let (Some(stage), Some(panel)) = (&self.magic.stage, self.peek_panel()) else {
            return;
        };
        if stage.has_side() {
            return;
        }
        panel.set_content(None::<&gtk::Widget>);
        stage.set_side(self.peek_sidebar.widget(), self.magic_sidebar_width());
        self.peek_sidebar.emit(SidebarInput::SetGlass(true));
    }

    fn take_back_sidebar(&self) {
        let (Some(stage), Some(panel)) = (&self.magic.stage, self.peek_panel()) else {
            return;
        };
        if let Some(sidebar) = stage.take_side() {
            panel.set_content(Some(&sidebar));
            self.peek_sidebar.emit(SidebarInput::SetGlass(false));
        }
    }

    fn peek_panel(&self) -> Option<adw::ToolbarView> {
        self.peek_split.as_ref()?.sidebar().and_downcast()
    }

    /// Keep the drawer as wide as the text needs it.
    pub(super) fn size_magic_sidebar(&self) {
        if let Some(stage) = &self.magic.stage {
            stage.size_side(self.magic_sidebar_width());
        }
    }

    fn magic_is(&mut self, on: bool) {
        self.magic.on = on;
        self.magic.stepped = false;
        if let Some(action) = &self.magic.action {
            action.set_state(&on.to_variant());
        }
    }

    fn enter_magic(&mut self, sender: &ComponentSender<Self>) {
        // Told again, or the menu's check mark would stay on.
        if self.magic.stage.as_ref().is_none_or(|s| s.up()) {
            self.magic_is(false);
            return;
        }
        if !self.mail_on_screen() {
            self.return_to_mail(sender);
        }
        // A sent reply still on its way into the conversation lands at once.
        self.send_morph.finish();
        // What is being written in the reader goes along, onto a sheet of its
        // own. With no message open there would be none to come out of, and a
        // draft is read as a message first.
        if let Some(r) = self.reader_compose.as_ref().filter(|r| r.window.is_none()) {
            let (id, draft) = (r.id, r.list_draft);
            if let Some(key) = draft {
                self.release_reader_compose();
                self.message_list.emit(MessageListInput::SelectAndLoad(key));
            } else if self.current.is_none() {
                self.self_sender.emit(AppMsg::ComposeToggleWindow(id));
            }
        }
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
        self.compose_off_desk();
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
        if !self.mail_on_screen() {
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
        self.look_ahead();
    }

    /// What the panel at the right offers for the message in front, while it
    /// is out: every action of the toolbar, whichever of them the toolbar
    /// itself shows.
    pub(super) fn sync_magic_actions(&self, sender: &ComponentSender<Self>) {
        use ToolbarItem as T;
        let Some(stage) = &self.magic.stage else { return };
        let has_current = self.current.is_some();
        let group = |closes: bool, entries: Vec<MenuEntry>| ActionGroup { closes, entries };
        if self.showing_outbox {
            let sections = self.outbox_overflow_sections(has_current, true, sender);
            stage.set_actions(sections.into_iter().map(|s| group(false, s)).collect());
            return;
        }
        let of = |items: &[T]| {
            self.toolbar_sections(&[items], has_current, sender).into_iter().flatten().collect::<Vec<_>>()
        };
        let editable = self.reply_target().is_some_and(|m| {
            matches!(
                self.folder_kind(m.account_id, m.folder_id),
                Some(FolderKind::Drafts | FolderKind::Templates)
            )
        });
        let write = if editable {
            let s = sender.input_sender().clone();
            vec![MenuEntry::new(i18n("Edit"), move || {
                let _ = s.send(AppMsg::Magic(MagicMsg::EditDraft));
            })
            .icon("document-edit-symbolic")]
        } else {
            of(&[T::Reply, T::ReplyAll, T::Forward])
        };
        stage.set_actions(vec![
            group(true, write),
            group(false, of(&[T::Star, T::ReadUnread, T::Tags])),
            group(false, of(&[T::Archive, T::Snooze, T::MoveTo, T::Spam, T::Delete])),
            group(true, of(&[T::Find, T::Print])),
        ]);
    }

    pub(super) fn magic_actions_shown(&self) -> bool {
        self.magic.stage.as_ref().is_some_and(MagicStage::actions_shown)
    }

    /// The widget a menu of the toolbar's opens at: its button, or the ⋯ the
    /// button has folded into, or in Magic Focus Mode the panel's entry.
    pub(super) fn action_anchor(&self, button: &gtk::Button) -> gtk::Button {
        match &self.magic.stage {
            Some(stage) if self.magic.on && stage.up() => stage.anchor(),
            _ if button.is_mapped() => button.clone(),
            _ => self.reader_overflow_btn.clone(),
        }
    }

    /// The reader is about to show a message, or none: said before it does,
    /// while it still has the last one.
    pub(super) fn magic_reader_holds(&self, message: bool) {
        if let Some(stage) = self.magic.stage.as_ref().filter(|_| self.magic.on) {
            stage.set_empty(!message);
        }
    }

    pub(super) fn set_magic_backdrop(&self, on: bool) {
        if let Some(stage) = &self.magic.stage {
            stage.set_backdrop(on);
        }
    }

    // ---- Writing ----

    /// Whether a composer opened now goes on a sheet of its own.
    pub(super) fn magic_desk(&self) -> bool {
        self.magic.on && self.magic.stage.as_ref().is_some_and(MagicStage::up) && self.mail_on_screen()
    }

    /// Whether there is a composer on such a sheet.
    pub(super) fn magic_writes(&self) -> bool {
        self.magic.stage.as_ref().is_some_and(MagicStage::writing)
    }

    pub(super) fn put_on_desk(&self, composer: &impl IsA<gtk::Widget>, account_id: u32) {
        if let Some(stage) = &self.magic.stage {
            stage.open_desk(composer.upcast_ref(), account_id);
        }
    }

    /// Take the composer off its sheet, if it is on one.
    pub(super) fn clear_desk(&self, end: DeskEnd) -> bool {
        self.magic.stage.as_ref().is_some_and(|s| s.end_desk(end).is_some())
    }

    fn to_desk_composer(&self, input: ComposeInput) {
        if let Some(r) = self.reader_compose.as_ref().filter(|r| r.window.is_none()) {
            r.controller.emit(input);
        }
    }

    /// What was being written in the reader when the mode came on.
    fn compose_onto_desk(&mut self) {
        let Some(r) = self.reader_compose.take_if(|r| r.window.is_none()) else {
            return;
        };
        self.clear_compose_slots();
        r.controller.emit(ComposeInput::SetDecorations(false));
        let account_id = r.answering.map_or_else(|| self.active_account(), |(account, _)| account);
        self.put_on_desk(r.controller.widget(), account_id);
        self.reader_compose = Some(r);
    }

    /// What is being written stays open when the mode ends: over the reader,
    /// or with no reader beside the list, in a window of its own.
    fn compose_off_desk(&mut self) {
        if !self.magic_writes() {
            return;
        }
        self.clear_desk(DeskEnd::Dropped);
        let Some(r) = self.reader_compose.take_if(|r| r.window.is_none()) else {
            return;
        };
        r.controller.emit(ComposeInput::SetDecorations(true));
        // At once: the window is photographed next.
        let slot = self.compose_slot().clone();
        let slow = slot.transition_duration();
        slot.set_transition_duration(0);
        self.cover_with_composer(r.controller.widget());
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(100), move || {
            slot.set_transition_duration(slow);
        });
        if self.pane() != config::ReadingPane::Right {
            self.self_sender.emit(AppMsg::ComposeToggleWindow(r.id));
        }
        self.reader_compose = Some(r);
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
            address: address.clone(),
            sent: m.datetime_full(),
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
