//! The app's side of the reading history (#824): the place a message is
//! read in, finding a visit's message again, and opening it there.

use adw::prelude::*;
use relm4::prelude::*;

use crate::models::Message;
use crate::ui::keymap::{focus_in_compose, focus_is_text};
use crate::ui::message_list::MessageListInput;

use super::super::model::AppModel;
use super::super::msg::AppMsg;
use super::{HistoryStep, Place, Visit};

impl AppModel {
    /// The list on screen, as a place to come back to; None in a search
    /// (not opened again) or away from the mail.
    fn place_on_screen(&self) -> Option<Place> {
        if self.read_history.searching
            || self.showing_contacts
            || self.showing_calendar
            || self.showing_outbox
            || self.showing_gallery
        {
            return None;
        }
        if let Some(id) = &self.smart_view {
            return Some(Place::Smart(id.clone()));
        }
        if let Some((account, keyword)) = &self.tag_view {
            return Some(Place::Tag {
                account: *account,
                keyword: keyword.clone(),
            });
        }
        if self.unified {
            return Some(Place::Unified {
                view: self.unified_view,
                account: self.unified_account,
                own_row: self.starred_own_row,
            });
        }
        self.selected.as_ref().map(|s| Place::Folder {
            account_id: s.account_id,
            folder_id: s.folder_id,
        })
    }

    /// `m` was opened in the reader, or selected with the reader off.
    pub(in crate::app) fn note_read(&mut self, m: &Message) {
        if self.showing_outbox {
            return;
        }
        let place = self.place_on_screen().unwrap_or(Place::Folder {
            account_id: m.account_id,
            folder_id: m.folder_id,
        });
        tracing::debug!("history: read {:?} in {place:?}", (m.account_id, m.id));
        self.read_history.record(Visit::new(place, m));
    }

    /// Where `v`'s message is now: where it was, or, moved since, the
    /// folder it is listed in now (found by its Message-ID). A folder not
    /// listed this run is taken on trust; None when it is gone.
    fn locate(&self, v: &Visit) -> Option<Visit> {
        self.folder_by_id(v.account_id, v.folder_id)?;
        let Some(list) = self.message_cache.get(&(v.account_id, v.folder_id)) else {
            return Some(v.clone());
        };
        if list.iter().any(|m| m.id == v.id) {
            return Some(v.clone());
        }
        if v.message_id.is_empty() {
            return None;
        }
        self.message_cache
            .iter()
            .filter(|((a, _), _)| *a == v.account_id)
            .find_map(|(&(account_id, folder_id), list)| {
                list.iter()
                    .find(|m| m.message_id == v.message_id)
                    .map(|m| Visit {
                        place: Place::Folder {
                            account_id,
                            folder_id,
                        },
                        id: m.id,
                        folder_id,
                        ..v.clone()
                    })
            })
    }

    /// The keys, the toolbar button, the menu and the palette.
    pub(in crate::app) fn on_history(&mut self, step: HistoryStep, sender: ComponentSender<Self>) {
        // The phone layout's way back from a message (or a contact) to
        // the list comes first, as it always has.
        if step == HistoryStep::BackKey
            && self.phone.on
            && (self.phone.reading || self.showing_contacts)
        {
            self.set_phone_page(false);
            return;
        }
        if self.showing_contacts || self.showing_calendar {
            return;
        }
        if step == HistoryStep::Menu {
            self.show_recent_menu(&sender);
            return;
        }
        let mut history = std::mem::take(&mut self.read_history);
        history.refresh(|v| self.locate(v));
        let target = history.step(step);
        self.read_history = history;
        let Some(target) = target else {
            return;
        };
        tracing::debug!(
            "history: {step:?} to {:?} in {:?}",
            target.key(),
            target.place
        );
        if !self.open_place(&target.place, &sender) {
            self.read_history.forget(target.key());
            return;
        }
        self.message_list
            .emit(MessageListInput::SelectAndLoad(target.key()));
        self.set_phone_page(true);
    }

    /// Put `place`'s list on screen, the way the sidebar opens it, unless
    /// it is there already. False when it no longer exists.
    fn open_place(&mut self, place: &Place, sender: &ComponentSender<Self>) -> bool {
        if self.place_on_screen().as_ref() == Some(place) {
            return true;
        }
        let msg = match place.clone() {
            Place::Folder {
                account_id,
                folder_id,
            } => {
                let Some((name, path)) = self
                    .folder_by_id(account_id, folder_id)
                    .map(|f| (f.name.clone(), f.path.clone()))
                else {
                    return false;
                };
                AppMsg::FolderSelected {
                    account_id,
                    folder_id,
                    name,
                    path,
                }
            }
            Place::Unified {
                account: Some(account_id),
                own_row,
                ..
            } => AppMsg::AccountStarredSelected { account_id, own_row },
            Place::Unified { view, .. } => AppMsg::UnifiedSelected(view),
            Place::Tag { account, keyword } => AppMsg::TagSelected { keyword, account },
            Place::Smart(id) => {
                if !self.smart_folders.iter().any(|f| f.id == id) {
                    return false;
                }
                AppMsg::SmartSelected(id)
            }
        };
        // Handled now, so the list is the new one when the selection
        // below reaches it.
        self.route(msg, sender.clone());
        true
    }

    /// Alt+Left and Alt+Right, Ctrl+Tab, Ctrl+H or Ctrl+Shift+Tab, and the
    /// mouse's back and forward buttons. Alt+Left and the back button were
    /// the phone layout's way back to the list, and still are there.
    pub(in crate::app) fn install_history_keys(&self, root: &adw::ApplicationWindow) {
        let add = |keys: &gtk::ShortcutController, triggers: &[&str], step: HistoryStep| {
            let tab = triggers.iter().any(|t| t.contains("Tab"));
            let s = self.self_sender.clone();
            let window = root.clone();
            let trigger = triggers
                .iter()
                .filter_map(|t| gtk::ShortcutTrigger::parse_string(t))
                .reduce(|a, b| gtk::AlternativeTrigger::new(a, b).upcast());
            keys.add_shortcut(gtk::Shortcut::new(
                trigger,
                Some(gtk::CallbackAction::new(move |_, _| {
                    // A composer keeps its keys: Ctrl+Tab moves the focus
                    // out of the text, and a step would put the reply away.
                    if focus_in_compose(&window) || (tab && focus_is_text(&window)) {
                        return gtk::glib::Propagation::Proceed;
                    }
                    let _ = s.send(AppMsg::History(step));
                    gtk::glib::Propagation::Stop
                })),
            ));
        };
        let alt = gtk::ShortcutController::new();
        alt.set_scope(gtk::ShortcutScope::Global);
        add(&alt, &["<Alt>Left"], HistoryStep::BackKey);
        add(&alt, &["<Alt>Right"], HistoryStep::Forward);
        root.add_controller(alt);
        // Ctrl+Tab is the window's own key for moving the focus, which
        // takes it before a bubbling controller sees it: caught on the way
        // down instead, and let through to a composer or a text field.
        let tab = gtk::ShortcutController::new();
        tab.set_propagation_phase(gtk::PropagationPhase::Capture);
        add(&tab, &["<Control>Tab"], HistoryStep::Flip);
        add(
            &tab,
            &["<Control><Shift>Tab", "<Control><Shift>ISO_Left_Tab"],
            HistoryStep::Menu,
        );
        // H for history, as in browsers (#824).
        add(&tab, &["<Control>h"], HistoryStep::Menu);
        root.add_controller(tab);
        for (button, step) in [(8, HistoryStep::BackKey), (9, HistoryStep::Forward)] {
            let click = gtk::GestureClick::new();
            click.set_button(button);
            let s = self.self_sender.clone();
            click.connect_pressed(move |_, _, _, _| {
                let _ = s.send(AppMsg::History(step));
            });
            root.add_controller(click);
        }
    }
}
