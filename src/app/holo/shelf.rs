//! The views of the window beside the mail, in Holo Mode: the contacts, the
//! files and the calendar are each what the stage has on its sheets for as
//! long as the window shows them. How they do it they say themselves, as
//! `ui::holo::Shelved`.

use std::ops::Range;

use adw::prelude::*;
use relm4::prelude::*;

use super::super::calendar::window_control_headers;
use super::super::model::AppModel;
use super::super::msg::AppMsg;
use super::{HoloMsg, ROWS_MS};
use crate::config::{HoloView, HoloViews};
use crate::ui::context_menu::show_context_menu_popover;
use crate::ui::holo::{Accounts, HoloStage, Key, Shelved};

/// How many tiles from its end more of a list is asked for.
const NEAR_END: usize = 40;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Shelf {
    #[default]
    Mail,
    People,
    Files,
    Days,
}

impl Shelf {
    /// How it stood when it was last there.
    pub(super) fn view(self, views: &mut HoloViews) -> &mut HoloView {
        match self {
            Shelf::Mail => &mut views.mail,
            Shelf::People => &mut views.contacts,
            Shelf::Files => &mut views.attachments,
            Shelf::Days => &mut views.calendar,
        }
    }
}

/// A header bar on the front sheet, and whether it had the window's buttons
/// at its start and its end.
pub(crate) type Bar = (adw::HeaderBar, bool, bool);

impl AppModel {
    /// What the window shows.
    pub(super) fn shelf_shown(&self) -> Shelf {
        if self.showing_contacts {
            Shelf::People
        } else if self.showing_gallery {
            Shelf::Files
        } else if self.showing_calendar {
            Shelf::Days
        } else {
            Shelf::Mail
        }
    }

    /// `None` for the mail, which the message list tells the stage of.
    pub(super) fn with_shelf<T>(&self, f: impl FnOnce(&dyn Shelved) -> T) -> Option<T> {
        self.on_shelf(self.shelf_shown(), f)
    }

    fn on_shelf<T>(&self, shelf: Shelf, f: impl FnOnce(&dyn Shelved) -> T) -> Option<T> {
        match shelf {
            Shelf::Mail => None,
            Shelf::People => Some(f(&*self.contacts_page.model())),
            Shelf::Files => Some(f(&*self.gallery.model())),
            Shelf::Days => Some(f(&*self.calendar_page.model())),
        }
    }

    /// Have the stage show what the window does.
    pub(super) fn sync_shelf(&mut self) {
        let now = self.shelf_shown();
        let Some(stage) = self.holo.stage.clone() else { return };
        if self.holo.shelf == now {
            return;
        }
        // Another view has its sheets, or the mode is only coming on.
        self.give_back();
        let was = std::mem::replace(&mut self.holo.shelf, now);
        if was == Shelf::Mail {
            self.end_ahead();
        }
        let Some(mut lives) = self.with_shelf(|s| s.lives()).or_else(|| self.holo.mail.clone()) else { return };
        if now != Shelf::Mail {
            lives.cuts.extend(self.holo.frame.clone());
            stage.listen(&lives.swap);
        }
        self.holo.told = Default::default();
        self.holo.stepped = false;
        self.holo.up_front = false;
        self.holo.wall.heads.clear();
        stage.free_keys();
        stage.want(*now.view(&mut self.holo.settings.views));
        stage.house(lives);
        if stage.up() {
            if now == Shelf::Mail {
                stage.set_empty(self.current.is_none());
                self.look_ahead();
            } else {
                self.take_up();
            }
            stage.hang();
        }
    }

    /// The live widget goes onto the sheet: without the window's buttons.
    pub(super) fn take_up(&mut self) {
        let host = self.with_shelf(|s| {
            s.staged(true, true);
            s.lives().swap.host().clone()
        });
        let Some(host) = host else { return };
        let mut bars = Vec::new();
        window_control_headers(host.upcast_ref(), &mut bars);
        self.holo.bars = bars.into_iter().map(|b| (b.clone(), b.shows_start_title_buttons(), true)).collect();
        for (bar, ..) in &self.holo.bars {
            bar.set_show_start_title_buttons(false);
            bar.set_show_end_title_buttons(false);
        }
    }

    /// And back where it was.
    pub(super) fn give_back(&mut self) {
        let seen = self.holo.stage.as_ref().is_some_and(HoloStage::shows_front);
        self.on_shelf(self.holo.shelf, |s| s.staged(false, seen));
        for (bar, start, end) in std::mem::take(&mut self.holo.bars) {
            bar.set_show_start_title_buttons(start);
            bar.set_show_end_title_buttons(end);
        }
    }

    /// Whether the mode can come on over what the window shows.
    pub(super) fn shelf_has_any(&self) -> bool {
        self.with_shelf(|s| s.count() > 0 || s.loose().is_some() || s.awaited()).unwrap_or(true)
    }

    /// Bring the stage in line with a view that is not the mail.
    pub(super) fn sync_guest(&mut self) {
        let Some(stage) = self.holo.stage.clone() else { return };
        let (before, after) = HoloStage::REACH;
        let accounts: Accounts = self.holo_accounts();
        let told = self.with_shelf(|s| {
            let stack = s.stack(before as usize, after as usize);
            if stack.is_empty() {
                return Err(s.awaited() || s.count() > 0);
            }
            let page = |key: Key, index: Option<usize>| match index {
                Some(i) => s.page_at(i),
                None => s.loose().filter(|(k, _)| *k == key).map(|(_, p)| p),
            };
            let (mut new, mut other) = (Vec::new(), Vec::new());
            for &(key, _, index) in &stack {
                match stage.page_mark(key) {
                    None => new.extend(page(key, index).map(|p| (key, p))),
                    Some(mark) if index.is_some_and(|i| s.mark_at(i) != mark) => {
                        other.extend(page(key, index).map(|p| (key, p)));
                    }
                    Some(_) => {}
                }
            }
            stage.add_pages(new);
            if !other.is_empty() {
                stage.renew_pages(other);
            }
            stage.set_caption(&s.caption());
            Ok(stack.into_iter().map(|(key, place, _)| (key, place)).collect::<Vec<_>>())
        });
        let stack = match told {
            Some(Ok(stack)) => stack,
            Some(Err(awaited)) if !stage.up() => {
                let patient = self.holo.since.is_some_and(|s| s.elapsed().as_millis() < ROWS_MS);
                if awaited && patient {
                    self.look_again();
                } else {
                    self.holo_is(false);
                }
                return;
            }
            // Nothing is listed, or what is has yet to be opened.
            _ => Vec::new(),
        };
        if stack.is_empty() {
            self.with_shelf(|s| stage.set_caption(&s.caption()));
        }
        if !stage.up() {
            // It is the larger window that comes apart.
            if self.grows() {
                self.look_again();
                return;
            }
            stage.enter(stack.clone(), accounts.clone());
            self.holo.told = (stack, accounts);
            return;
        }
        // First the list, which goes to where the one in front is on it.
        self.sync_guest_wall(&stage);
        let told = (stack, accounts);
        if told != self.holo.told {
            stage.set_stack(&told.0, told.1.clone());
            stage.set_empty(told.0.is_empty());
            self.holo.told = told;
        }
        let up_front = self.with_shelf(|s| s.is_up_front()) == Some(true);
        if up_front && !std::mem::replace(&mut self.holo.up_front, up_front) {
            stage.lower_wall();
        }
        self.holo.up_front = up_front;
        stage.set_beside(self.with_shelf(|s| s.has_beside()) == Some(true));
        if self.with_shelf(|s| s.is_ready()) == Some(true) {
            stage.guest_ready();
        }
    }

    fn sync_guest_wall(&self, stage: &HoloStage) {
        if !self.holo.wall.on {
            return;
        }
        self.with_shelf(|s| {
            let count = s.count();
            stage.set_wall(count, s.front().filter(|_| s.loose().is_none()), |i| if i < count { s.key_at(i) } else { None });
            let other: Vec<_> = stage
                .known_tiles()
                .into_iter()
                .filter(|(i, key, mark)| *i < count && s.key_at(*i) == Some(*key) && s.mark_at(*i) != *mark)
                .filter_map(|(i, key, _)| Some((i, key, s.page_at(i)?)))
                .collect();
            if !other.is_empty() {
                stage.renew_tiles(other);
            }
        });
    }

    pub(super) fn on_guest_tiles(&self, range: Range<usize>) {
        let Some(stage) = &self.holo.stage else { return };
        self.with_shelf(|s| {
            if range.end + NEAR_END > s.count() {
                s.want_more();
            }
            stage.add_tiles(range.filter_map(|i| Some((i, s.key_at(i)?, s.page_at(i)?))).collect());
        });
    }

    pub(super) fn open_guest(&self, key: Key) {
        self.with_shelf(|s| s.index_of(key).map(|i| s.pick(i)));
    }

    /// The menu of a card, at a point of the window.
    pub(super) fn open_guest_menu(&self, key: Key, at: (f64, f64)) {
        let menu = self.with_shelf(|s| s.index_of(key).map(|i| s.menu(i))).flatten().unwrap_or_default();
        let s = self.self_sender.clone();
        let closed = move || {
            let _ = s.send(AppMsg::Holo(HoloMsg::MenuClosed));
        };
        if menu.iter().all(Vec::is_empty) {
            closed();
            return;
        }
        let shown = show_context_menu_popover(&self.window, at.0, at.1, None, menu);
        shown.connect_closed(closed);
    }

    /// The accounts and the color of each.
    pub(super) fn holo_accounts(&self) -> Accounts {
        self.accounts
            .iter()
            .filter_map(|a| Some((a.id, gtk::gdk::RGBA::parse(self.account_color(a.id)).ok()?)))
            .collect()
    }
}
