//! Holo Mode's place in the app: when it goes on and off, and
//! keeping its stack the message list as that changes. The stage itself is
//! `ui::holo`.

use std::time::{Duration, Instant};

use adw::prelude::*;
use relm4::prelude::*;

use crate::config::{self, ToolbarItem};
use crate::i18n::i18n;
use crate::mail::verification_code::html_to_text;
use crate::ui::compose::{Compose, ComposeInput};
use crate::ui::context_menu::MenuEntry;
use crate::ui::holo::{Accounts, ActionGroup, DeskEnd, HoloEvent, HoloStage, Key, Leaf, Lives, Page, MAIL_WIDE};
use crate::ui::message_list::{MessageListInput, Stacked};
use crate::ui::message_view::{MessageViewInput, SheetActs};
use crate::ui::preferences::PrefInput;
use crate::ui::sidebar::{holo_came, holo_comes, OwnPage, SidebarInput};

use super::conversation::body_key;
use super::model::AppModel;
use super::theme::hold_for_holo;
use super::msg::AppMsg;
use super::AppModelWidgets;
use crate::models::{FolderKind, Message};

mod ahead;
mod answers;
mod mails;
mod shelf;
mod size;
mod wall;

pub(super) use size::size_is_lent;

#[derive(Debug)]
pub(crate) enum HoloMsg {
    Toggle,
    /// Shift was held on the rail's icon: come on, in slow motion.
    Slowly,
    Stage(HoloEvent),
    /// Write on in the draft or template in front.
    EditDraft,
    /// One of the buttons on the front sheet.
    Act(ToolbarItem),
    /// The menu of the front sheet, asked for on its header at this point of
    /// the window.
    SheetMenu(f64, f64),
    /// That of a card has gone.
    MenuClosed,
    /// See whether a message next in line is to be drawn.
    LookAhead,
    /// Tell the stage of the list as it is by now.
    Look,
    /// One is; whether all of it.
    DrawnAhead(bool),
    /// See whether a tile of the wall is without its mail.
    LookMails,
    /// The reader of this number has drawn one.
    MailDrawn(u64),
}

/// How long the list may take to have a message for the mode to begin with,
/// and how often it is looked at meanwhile.
const ROWS_MS: u128 = 6000;
const LOOK_MS: u64 = 40;

/// How long the buttons on a sheet take to fade in, a little over what the
/// style sheet says.
const ACTS_MS: u64 = 500;

/// How much of a body is looked through for the page's first lines.
const BODY_LIMIT: usize = 60_000;

#[derive(Default)]
pub(crate) struct Holo {
    /// Set in init.
    stage: Option<HoloStage>,
    /// What the stage takes from the window for the mail, likewise.
    mail: Option<Lives>,
    /// The window's sidebar, for the pieces it comes apart into.
    frame: Option<gtk::glib::WeakRef<gtk::Widget>>,
    /// The view of the window the stage has on its sheets.
    shelf: shelf::Shelf,
    /// What it has in front is a form, or the like.
    up_front: bool,
    /// Header bars on the front sheet that are without the window's buttons.
    bars: Vec<shelf::Bar>,
    pub(super) on: bool,
    pub(super) settings: config::HoloSettings,
    /// The menu's check item.
    action: Option<gtk::gio::SimpleAction>,
    /// The reader is on its sheet, so it is shown whatever the reading pane
    /// is set to.
    pub(super) reading: bool,
    /// The buttons the front sheet was last given.
    acts: Option<SheetActs>,
    /// They wait for the first sheet to lie still.
    veiled: bool,
    /// What the stage was last told.
    told: (Vec<(Key, i32)>, Accounts),
    /// The list was asked to open its first message, since none was.
    stepped: bool,
    /// Since when the mode is to come on, and whether another look at the
    /// list is due for it.
    since: Option<Instant>,
    looks: bool,
    /// The window as it was before the mode.
    before: Option<size::Before>,
    /// The composer that just sent its message, for the way its sheet goes.
    pub(super) sent: Option<u32>,
    /// Asked for on a card's menu, for when its message is in front.
    answer: Option<answers::Answer>,
    ahead: ahead::Ahead,
    wall: wall::WallRows,
    mails: mails::Mails,
}

/// libadwaita opens its preview of phones, a tool for developers, on the
/// mode's own key once that does nothing. The keys of the app come first.
fn keep_key_from_preview() -> gtk::ShortcutController {
    let keys = gtk::ShortcutController::new();
    keys.add_shortcut(gtk::Shortcut::new(
        gtk::ShortcutTrigger::parse_string("<Control><Shift>m"),
        Some(gtk::CallbackAction::new(|_, _| gtk::glib::Propagation::Stop)),
    ));
    keys
}

impl AppModel {
    /// Put the stage between the peek panel and the panes.
    pub(super) fn init_holo(
        &mut self,
        root: &adw::ApplicationWindow,
        widgets: &AppModelWidgets,
        sender: &ComponentSender<Self>,
    ) {
        let Some(panes) = widgets.peek_split.content() else {
            return;
        };
        widgets.peek_split.set_content(None::<&gtk::Widget>);
        self.holo.frame = widgets.sidebar_split.sidebar().map(|w| w.downgrade());
        let probe = self.message_list.model().row_probe();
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
        let s = sender.input_sender().clone();
        let mail = Lives {
            swap: self.reader_swap.clone(),
            home: widgets.reader_content_box.clone(),
            most: MAIL_WIDE,
            words: [i18n("Next message"), i18n("Previous message")],
            actions: i18n("Show message actions"),
            cards: false,
            beside: None,
            rows: std::rc::Rc::new(move |within| probe.rows(within)),
            cuts,
        };
        let stage = HoloStage::new(&panes, mail.clone(), move |event| {
            let _ = s.send(AppMsg::Holo(HoloMsg::Stage(event)));
        });
        self.holo.mail = Some(mail);
        widgets.peek_split.set_content(Some(stage.root()));
        root.add_controller(stage.key_controller());
        root.add_controller(keep_key_from_preview());
        // The last one added is the first to be asked.
        stage.watch(root);
        self.holo.settings = config::load_holo();
        stage.set_settings(&self.holo.settings);
        stage.want(self.holo.settings.views.mail);
        let action = gtk::gio::SimpleAction::new_stateful("holo-mode", None, &false.to_variant());
        let s = sender.clone();
        // The state follows the mode, which may not be able to start.
        action.connect_change_state(move |_, _| s.input(AppMsg::Holo(HoloMsg::Toggle)));
        relm4::main_application().add_action(&action);
        self.holo.action = Some(action);
        self.holo.stage = Some(stage);
        if !self.holo.settings.enabled {
            self.allow_holo(false);
        }
    }

    pub(super) fn on_holo(&mut self, msg: HoloMsg, sender: &ComponentSender<Self>) {
        match msg {
            HoloMsg::Toggle | HoloMsg::Slowly if self.holo.on => self.leave_holo(),
            // Its action is off then, but the click may have been on its way.
            HoloMsg::Toggle | HoloMsg::Slowly if !self.holo.settings.enabled => self.holo_is(false),
            HoloMsg::Toggle => self.enter_holo(false, sender),
            HoloMsg::Slowly => self.enter_holo(true, sender),
            HoloMsg::Stage(event) => self.on_holo_stage(event, sender),
            HoloMsg::LookAhead => self.on_look_ahead(),
            // Which every update of the app ends with.
            HoloMsg::Look => self.holo.looks = false,
            HoloMsg::DrawnAhead(whole) => self.on_drawn_ahead(whole),
            HoloMsg::LookMails => self.on_look_mails(),
            HoloMsg::MailDrawn(reader) => self.on_mail_drawn(reader),
            HoloMsg::Act(item) if self.holo.on && self.mail_on_screen() => self.on_sheet_act(item, sender),
            HoloMsg::SheetMenu(x, y) if self.holo.on => {
                if let Some((key, _)) = self.holo.told.0.iter().find(|(_, place)| *place == 0) {
                    self.open_card_menu(*key, (x, y));
                }
            }
            HoloMsg::Act(_) | HoloMsg::SheetMenu(..) => {}
            HoloMsg::MenuClosed => {
                if let Some(stage) = &self.holo.stage {
                    stage.menu_closed();
                }
            }
            HoloMsg::EditDraft => {
                if let Some(m) = self.reply_target_owned() {
                    self.open_draft(m, true, Default::default(), sender);
                }
            }
        }
    }

    fn on_holo_stage(&mut self, event: HoloEvent, sender: &ComponentSender<Self>) {
        match event {
            HoloEvent::Failed(why) => {
                self.holo_is(false);
                self.holo.reading = false;
                hold_for_holo(None, self.app_theme);
                self.take_back_sidebar();
                self.notice_error(
                    i18n("Holo Mode needs OpenGL, which could not be started: {error}")
                        .replace("{error}", &why),
                );
            }
            HoloEvent::TakenOver if self.holo.on => {
                holo_came();
                self.take_up();
                self.holo.reading = true;
                // Nothing in the window moves for the buttons: its picture is
                // taken by now, and the reader is out of sight on its sheet.
                self.message_view.emit(MessageViewInput::SetThemeSwitchShown(false));
                self.sync_sheet_acts();
                // With the reading pane off nothing was open, only selected.
                if self.pane() == config::ReadingPane::Off && self.mail_on_screen() {
                    self.open_selected();
                }
                self.compose_onto_desk();
                self.look_ahead();
            }
            HoloEvent::Gone => {
                self.end_ahead();
                self.take_back_sidebar();
                // Asked for again while it was on its way out.
                self.holo.told = Default::default();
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
                if !self.holo.on {
                    self.take_back_size();
                }
            }
            HoloEvent::Browse(false) => self.on_browse(false),
            HoloEvent::Menu(key, at) => self.open_card_menu(key, at),
            _ if !self.holo.on => {}
            HoloEvent::Step(delta) if !self.mail_on_screen() => {
                self.with_shelf(|s| s.step(delta));
            }
            HoloEvent::Open(key) if !self.mail_on_screen() => self.open_guest(key),
            HoloEvent::Tiles(range) if !self.mail_on_screen() => self.on_guest_tiles(range),
            HoloEvent::Mails if !self.mail_on_screen() => {}
            HoloEvent::InView(seen) => {
                self.with_shelf(|s| s.in_view(seen));
            }
            HoloEvent::Step(delta) => {
                self.holo.ahead.heading = delta.signum();
                self.message_list.emit(MessageListInput::StepConversation(delta));
            }
            HoloEvent::Open(key) => {
                self.message_list.emit(MessageListInput::SelectAndLoad(key));
            }
            // What is being written goes first, which asks whether to keep it.
            HoloEvent::Back if self.holo_writes() => self.to_desk_composer(ComposeInput::Cancel),
            HoloEvent::Back | HoloEvent::Leave => self.leave_holo(),
            HoloEvent::Sidebar { by_keys } => self.show_holo_sidebar(by_keys),
            HoloEvent::Actions => self.sync_holo_actions(sender),
            HoloEvent::Browse(on) => self.on_browse(on),
            HoloEvent::Tiles(range) => self.on_tiles(range),
            HoloEvent::Mails => self.look_mails(),
            HoloEvent::Theme(theme) => {
                self.set_holo_settings(config::HoloSettings { theme, ..self.holo.settings });
            }
            HoloEvent::Tune(tuned) => self.set_holo_settings(tuned.of(self.holo.settings)),
            HoloEvent::Settings => {
                sender.input(AppMsg::ShowSettingsPage(OwnPage::Holo.id().into()));
            }
            HoloEvent::View(view) => {
                let mut settings = self.holo.settings;
                *self.holo.shelf.view(&mut settings.views) = view;
                self.set_holo_settings(settings);
            }
            HoloEvent::Dark(dark) => {
                // Only until the mode ends: it always comes on as the window is.
                hold_for_holo(Some(dark), self.app_theme);
            }
            HoloEvent::DeskReady => {
                self.unveil_sheet_acts();
                self.to_desk_composer(ComposeInput::FocusInitial);
            }
            HoloEvent::Settled => {
                self.unveil_sheet_acts();
                self.lend_sidebar();
                self.look_ahead();
                // So that Space and Page Down scroll it.
                let in_drawer = self.holo.stage.as_ref().is_some_and(HoloStage::drawer_has_keys);
                let reads = self.mail_on_screen() && !self.holo_writes();
                if !in_drawer && reads && !crate::ui::keymap::focus_is_text(&self.window) {
                    self.message_view.emit(MessageViewInput::FocusBody);
                }
                self.answer_front(sender);
            }
            HoloEvent::TakenOver => {}
        }
    }

    /// The list makes it, as it does for its rows.
    fn open_card_menu(&self, key: Key, at: (f64, f64)) {
        if self.mail_on_screen() {
            self.message_list.emit(MessageListInput::CardMenu { key, at });
        } else {
            self.open_guest_menu(key, at);
        }
    }

    fn show_holo_sidebar(&mut self, by_keys: bool) {
        self.lend_sidebar();
        if let Some(stage) = &self.holo.stage {
            stage.show_side(by_keys);
        }
    }

    /// The sidebar button's key while the mode is on. `false` when it is
    /// not, and the key means what it always does.
    pub(super) fn toggle_holo_sidebar(&mut self) -> bool {
        if !self.holo.on {
            return false;
        }
        match &self.holo.stage {
            Some(stage) if stage.side_shown() => stage.close_drawers(),
            _ => self.show_holo_sidebar(true),
        }
        true
    }

    /// A click in the drawer left the keyboard on the row it picked: give the
    /// arrows back to the stack. `false` when the mode is off.
    pub(super) fn free_holo_keys(&self) -> bool {
        match &self.holo.stage {
            Some(stage) if self.holo.on => stage.free_keys(),
            _ => return false,
        }
        true
    }

    /// Put the floating sidebar's rows on the stage's glass, the account
    /// rail with them whichever layout the window has. Not before the room
    /// is up: they take a moment to be made, and the panel they come from
    /// may still be sliding away.
    fn lend_sidebar(&self) {
        let (Some(stage), Some(panel)) = (&self.holo.stage, self.peek_panel()) else {
            return;
        };
        if stage.has_side() {
            return;
        }
        panel.set_content(None::<&gtk::Widget>);
        stage.set_side(self.peek_sidebar.widget(), self.holo_sidebar_width());
        self.peek_sidebar.emit(SidebarInput::SetGlass(true));
        self.sync_module_sidebars();
    }

    /// Whether the floating sidebar is the drawer's.
    pub(super) fn holo_has_sidebar(&self) -> bool {
        self.holo.on && self.holo.stage.as_ref().is_some_and(HoloStage::has_side)
    }

    /// The search of a view beside the mail is in the drawer.
    pub(super) fn show_module_search(&mut self) {
        if self.holo.on && !self.mail_on_screen() {
            self.lend_sidebar();
            if let Some(stage) = &self.holo.stage {
                stage.search_side();
            }
        }
    }

    fn take_back_sidebar(&self) {
        let (Some(stage), Some(panel)) = (&self.holo.stage, self.peek_panel()) else {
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
    pub(super) fn size_holo_sidebar(&self) {
        if let Some(stage) = &self.holo.stage {
            stage.size_side(self.holo_sidebar_width());
        }
    }

    fn holo_is(&mut self, on: bool) {
        self.holo.on = on;
        holo_comes(on);
        self.holo.since = on.then(Instant::now);
        self.holo.answer = None;
        self.holo.stepped = false;
        self.holo.veiled = on;
        // On the way in the header stays as it is until the stage has taken
        // the window over.
        if !on {
            self.message_view.emit(MessageViewInput::SetThemeSwitchShown(self.theme_switch_on(true)));
            self.sync_sheet_acts();
        }
        if let Some(action) = &self.holo.action {
            action.set_state(&on.to_variant());
        }
        // Otherwise once that has put the window together again.
        if !on && !self.holo.stage.as_ref().is_some_and(HoloStage::up) {
            self.take_back_size();
        }
    }

    /// Whether a Light / Dark Mode switch is shown: as Settings has it, but
    /// not on a sheet, since the mode has a switch of its own.
    pub(super) fn theme_switch_on(&self, in_window: bool) -> bool {
        self.theme_switch && in_window
    }

    fn enter_holo(&mut self, slowly: bool, sender: &ComponentSender<Self>) {
        // Told again, or the menu's check mark would stay on.
        if self.holo.stage.as_ref().is_none_or(|s| s.up()) {
            self.holo_is(false);
            return;
        }
        if !self.shelf_has_any() {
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
        if let Some(stage) = &self.holo.stage {
            stage.light_lamp(adw::StyleManager::default().is_dark());
            stage.come_slowly(slowly);
        }
        self.lend_size();
        self.holo_is(true);
    }

    pub(super) fn leave_holo(&mut self) {
        if !self.holo.on {
            return;
        }
        self.holo_is(false);
        // For the window's sidebar to be whole in the picture taken of it.
        self.sync_module_sidebars();
        self.compose_off_desk();
        // It takes its picture of the message before that is cleared.
        if let Some(stage) = &self.holo.stage {
            stage.leave();
        }
        self.give_back();
        hold_for_holo(None, self.app_theme);
        if std::mem::take(&mut self.holo.reading) && self.pane() == config::ReadingPane::Off {
            self.blank_reader();
        }
    }

    fn mail_on_screen(&self) -> bool {
        !(self.showing_gallery || self.showing_contacts || self.showing_calendar)
    }

    /// Bring the stage in line with the app: the stack with the list, or with
    /// what the window shows in its place.
    pub(super) fn sync_holo(&mut self) {
        if !self.holo.on {
            return;
        }
        let Some(stage) = self.holo.stage.clone() else { return };
        self.sync_shelf();
        if !self.mail_on_screen() {
            self.sync_sheet_acts();
            self.sync_guest();
            return;
        }
        let (before, after) = HoloStage::REACH;
        let (stack, waiting, awaited) = {
            let list = self.message_list.model();
            (list.stack(before, after), list.has_rows() && list.settled(), list.awaits_rows())
        };
        self.sync_sheet_acts();
        self.sync_wall();
        if stack.is_empty() {
            if waiting && !self.holo.stepped {
                self.holo.stepped = true;
                self.message_list.emit(MessageListInput::StepConversation(1));
            }
        } else {
            self.holo.stepped = false;
        }
        if stack.is_empty() && !stage.up() {
            // Nothing to put on paper yet, or at all. Coming back from the
            // calendar, Contacts or Attachments the list is only being put
            // up again, and nothing says when it is.
            if awaited && self.holo.since.is_some_and(|s| s.elapsed().as_millis() < ROWS_MS) {
                self.holo.stepped = false;
                self.look_again();
            } else if !waiting {
                self.holo_is(false);
            }
            return;
        }
        // The message on its way to the reader is waited for, so that it is
        // what turns into paper.
        if !stage.up() && self.current.is_none() && self.pane() != config::ReadingPane::Off {
            return;
        }
        // It is the larger window that comes apart.
        if !stage.up() && self.grows() {
            self.look_again();
            return;
        }
        let keys: Vec<(Key, i32)> = stack
            .iter()
            .map(|s| ((s.message.account_id, s.message.id), s.place))
            .collect();
        let told = (keys, self.holo_accounts());
        if told == self.holo.told {
            return;
        }
        let pages = stack
            .iter()
            .map(|s| ((s.message.account_id, s.message.id), s))
            .filter(|(key, _)| !stage.knows(*key))
            .map(|(key, s)| (key, self.holo_page(s)))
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
        self.holo.told = told;
        self.look_ahead();
    }

    /// Look at the list again shortly.
    fn look_again(&mut self) {
        if std::mem::replace(&mut self.holo.looks, true) {
            return;
        }
        let s = self.self_sender.clone();
        gtk::glib::timeout_add_local_once(Duration::from_millis(LOOK_MS), move || {
            let _ = s.send(AppMsg::Holo(HoloMsg::Look));
        });
    }

    /// What the panel at the right offers for the message in front, while it
    /// is out: every action of the toolbar, whichever of them the toolbar
    /// itself shows.
    pub(super) fn sync_holo_actions(&self, sender: &ComponentSender<Self>) {
        use ToolbarItem as T;
        let Some(stage) = &self.holo.stage else { return };
        if let Some(groups) = self.with_shelf(|s| s.actions()) {
            stage.set_actions(groups);
            return;
        }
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
                let _ = s.send(AppMsg::Holo(HoloMsg::EditDraft));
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

    /// The buttons on the sheet of `m`.
    pub(super) fn sheet_acts(&self, m: &Message) -> SheetActs {
        let kind = self.folder_kind(m.account_id, m.folder_id);
        SheetActs { draft: matches!(kind, Some(FolderKind::Drafts | FolderKind::Templates)), starred: m.starred, veiled: false }
    }

    /// The front sheet's as its message is now. A message that is still to be
    /// sent has its own in the panel.
    fn sync_sheet_acts(&mut self) {
        let shows = self.holo.on && self.holo.reading && !self.showing_outbox && self.mail_on_screen();
        let target = self.reply_target().or_else(|| self.current.as_ref().map(std::borrow::Cow::Borrowed));
        let veiled = self.holo.veiled;
        let acts = target.filter(|_| shows).map(|m| SheetActs { veiled, ..self.sheet_acts(&m) });
        if acts != self.holo.acts {
            self.holo.acts = acts;
            self.message_view.emit(MessageViewInput::SetSheetActs(acts));
        }
    }

    /// The way in is over: the buttons fade in.
    fn unveil_sheet_acts(&mut self) {
        if !std::mem::take(&mut self.holo.veiled) {
            return;
        }
        self.sync_sheet_acts();
        if let Some(stage) = &self.holo.stage {
            stage.reader_changes(ACTS_MS);
        }
    }

    fn on_sheet_act(&mut self, item: ToolbarItem, sender: &ComponentSender<Self>) {
        sender.input(match item {
            ToolbarItem::Reply => AppMsg::Reply,
            ToolbarItem::ReplyAll => AppMsg::ReplyAll,
            ToolbarItem::Forward => AppMsg::Forward,
            ToolbarItem::Star => AppMsg::ToggleStar,
            ToolbarItem::Archive => AppMsg::Archive,
            ToolbarItem::Delete => AppMsg::Delete,
            _ => return,
        });
    }

    pub(super) fn holo_actions_shown(&self) -> bool {
        self.holo.stage.as_ref().is_some_and(HoloStage::actions_shown)
    }

    /// The widget a menu of the toolbar's opens at: its button, or the ⋯ the
    /// button has folded into, or in Holo Mode the panel's entry.
    pub(super) fn action_anchor(&self, button: &gtk::Button) -> gtk::Button {
        match &self.holo.stage {
            Some(stage) if self.holo.on && stage.up() => stage.anchor(),
            _ if button.is_mapped() => button.clone(),
            _ => self.reader_overflow_btn.clone(),
        }
    }

    /// The reader is about to show a message, or none: said before it does,
    /// while it still has the last one.
    pub(super) fn holo_reader_holds(&self, message: bool) {
        if let Some(stage) = self.holo.stage.as_ref().filter(|_| self.holo.on && self.mail_on_screen()) {
            stage.set_empty(!message);
        }
    }

    pub(super) fn set_holo_settings(&mut self, settings: config::HoloSettings) {
        if self.holo.settings == settings {
            return;
        }
        let was = std::mem::replace(&mut self.holo.settings, settings);
        config::save_holo(&settings);
        self.sync_lent();
        if was.enabled != settings.enabled {
            self.allow_holo(settings.enabled);
        }
        if let Some(stage) = &self.holo.stage {
            stage.set_settings(&settings);
        }
        if let Some(prefs) = &self.prefs {
            prefs.emit(PrefInput::SetHolo(settings));
        }
    }

    /// Turned off in Settings, the mode ends and nothing in the window starts
    /// it: not the rail, the menu, the keys or the command palette.
    fn allow_holo(&mut self, allowed: bool) {
        if !allowed {
            self.leave_holo();
        }
        if let Some(action) = &self.holo.action {
            action.set_enabled(allowed);
        }
        self.sidebars_emit(SidebarInput::SetHoloShown(allowed));
    }

    // ---- Writing ----

    /// Whether a composer opened now goes on a sheet of its own.
    pub(super) fn holo_desk(&self) -> bool {
        self.holo.on && self.holo.stage.as_ref().is_some_and(HoloStage::up)
    }

    /// Whether there is a composer on such a sheet.
    pub(super) fn holo_writes(&self) -> bool {
        self.holo.stage.as_ref().is_some_and(HoloStage::writing)
    }

    pub(super) fn put_on_desk(&self, composer: &Controller<Compose>) {
        composer.emit(ComposeInput::SetThemeSwitchShown(self.theme_switch_on(false)));
        if let Some(stage) = &self.holo.stage {
            stage.open_desk(composer.widget().upcast_ref());
        }
    }

    /// Take the composer off its sheet, if it is on one.
    pub(super) fn clear_desk(&self, end: DeskEnd) -> bool {
        self.holo.stage.as_ref().is_some_and(|s| s.end_desk(end).is_some())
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
        self.put_on_desk(&r.controller);
        self.reader_compose = Some(r);
    }

    /// What is being written stays open when the mode ends: over the reader,
    /// or with no reader beside the list, in a window of its own.
    fn compose_off_desk(&mut self) {
        if !self.holo_writes() {
            return;
        }
        self.clear_desk(DeskEnd::Dropped);
        let Some(r) = self.reader_compose.take_if(|r| r.window.is_none()) else {
            return;
        };
        r.controller.emit(ComposeInput::SetDecorations(true));
        r.controller.emit(ComposeInput::SetThemeSwitchShown(self.theme_switch_on(true)));
        // At once: the window is photographed next.
        let slot = self.compose_slot().clone();
        let slow = slot.transition_duration();
        slot.set_transition_duration(0);
        self.cover_with_composer(r.controller.widget());
        gtk::glib::timeout_add_local_once(Duration::from_millis(100), move || {
            slot.set_transition_duration(slow);
        });
        if self.pane() != config::ReadingPane::Right {
            self.self_sender.emit(AppMsg::ComposeToggleWindow(r.id));
        }
        self.reader_compose = Some(r);
    }

    fn holo_page(&self, s: &Stacked) -> Page {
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
            short: s.short.clone(),
            begins: one_line(&crate::models::preview_display(s.preview.as_ref().unwrap_or(&m.preview)), &text),
            text: if text.is_empty() {
                s.preview.clone().unwrap_or_else(|| m.preview.clone())
            } else {
                text
            },
            account: self.account_name(m.account_id),
            color: gtk::gdk::RGBA::parse(self.account_color(m.account_id))
                .unwrap_or(gtk::gdk::RGBA::BLACK),
            face: crate::ui::message_view::faces::known_texture(&address),
            marks: s.marks,
            leaf: Leaf::Mail,
        }
    }
}

/// What a row says of how a message begins, or with no preview its `text`.
fn one_line(preview: &str, text: &str) -> String {
    let from = if preview.trim().is_empty() { text } else { preview };
    from.split_whitespace().take(40).collect::<Vec<_>>().join(" ")
}

/// The words a body begins with, a line per block and no gaps where its
/// layout had some.
fn begins(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).take(80).collect();
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::{begins, one_line};

    #[test]
    fn a_slip_says_how_a_message_begins() {
        assert_eq!(one_line(" See  you\nthere ", "Other"), "See you there");
        assert_eq!(one_line(" ", "Hello\nWorld"), "Hello World");
    }

    #[test]
    fn a_page_begins_without_the_layout_s_gaps() {
        assert_eq!(begins("\n\n  Hello  \n \n\tWorld\n"), "Hello\nWorld");
        assert_eq!(begins(" \n "), "");
    }
}
