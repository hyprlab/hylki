//! Applying sidebar settings.

use adw::prelude::*;
use relm4::prelude::*;

use crate::ui::preferences::{PrefInput, PrefOutput};

use super::model::AppModel;

impl AppModel {
    /// The settings changes the router sends here (see `AppModel::route`).
    pub(super) fn on_prefs_sidebar_pref(&mut self, pref: PrefOutput) {
        match pref {
            PrefOutput::SetFolderSort(sort) => {
                if pref!(self.folder_sort = sort) {
                    self.rebuild_sidebar();
                }
            }

            PrefOutput::SetSidebarHoverExpand(on) => {
                pref!(self.sidebar_hover_expand = on);
            }

            PrefOutput::SetRememberSidebar(on) => {
                pref!(self.remember_sidebar = on);
            }

            PrefOutput::SetRememberRail(on) => {
                pref!(self.remember_rail = on);
            }

            PrefOutput::SetSeenCounts(on) => {
                if pref!(self.seen_counts = on) {
                    // What is unread now counts as looked at: only mail
                    // from here on is new.
                    self.unread_seen.borrow_mut().clear();
                    self.push_unread_counts();
                }
            }

            PrefOutput::SetMessageTotals(on) => {
                if pref!(self.message_totals = on) {
                    self.rebuild_sidebar();
                }
            }

            PrefOutput::SetTrashJunkUnread(on) => {
                if pref!(self.trash_junk_unread = on) {
                    self.rebuild_sidebar();
                }
            }

            PrefOutput::SetRailDots(on) => {
                if pref!(self.rail_dots = on) {
                    self.rebuild_sidebar();
                }
            }

            PrefOutput::SetRefreshBottom(bottom) => {
                if pref!(self.refresh_bottom = bottom) {
                    self.compact_sidebar_header(self.docked_rail());
                    self.show_header_refresh();
                    self.rebuild_sidebar();
                }
            }

            PrefOutput::SetRailHoldLists(on) => {
                if pref!(self.rail_hold_lists = on) {
                    self.rebuild_sidebar();
                }
            }

            PrefOutput::SetRailFold(fold) => {
                if pref!(self.rail_fold = fold) {
                    // The sidebar folds (or reopens) the sections concerned
                    // itself if the rail is up.
                    self.rebuild_sidebar();
                }
            }

            PrefOutput::SetShowUnified(show) => {
                if pref!(self.show_unified_pref = show) {
                    // Rebuilds the sidebar with or without the unified section.
                    self.rebuild_sidebar();
                }
            }

            PrefOutput::SetUnifiedEnabled(on) => {
                if pref!(self.unified_enabled = on) {
                    // Rebuilds the sidebar with or without the unified
                    // section; one of its views left open moves to an inbox.
                    self.rebuild_sidebar();
                }
            }

            PrefOutput::SetUnifiedChips(chips) => {
                if pref!(self.unified_chips = chips) {
                    self.rebuild_sidebar();
                }
            }

            PrefOutput::SetUnifiedKinds(kinds) => {
                if pref!(self.unified_kinds = kinds) {
                    self.rebuild_sidebar();
                }
            }

            PrefOutput::SetAccountRail(on) => self.on_account_rail_pref(on),

            PrefOutput::SetComposeButton(on) => {
                if pref!(self.compose_button = on) {
                    self.rebuild_sidebar();
                }
                // The menu item and the Settings switch stay in step.
                if self.compose_button_action.state().and_then(|v| v.get::<bool>()) != Some(on) {
                    self.compose_button_action.set_state(&on.to_variant());
                }
                if let Some(p) = &self.prefs {
                    p.emit(PrefInput::SetComposeButton(on));
                }
            }

            PrefOutput::SetShowAccounts(show) => {
                if pref!(self.show_accounts = show) {
                    self.rebuild_sidebar();
                }
                // Both places that offer the switch stay in step.
                if self
                    .show_accounts_action
                    .state()
                    .and_then(|v| v.get::<bool>())
                    != Some(show)
                {
                    self.show_accounts_action.set_state(&show.to_variant());
                }
                if let Some(p) = &self.prefs {
                    p.emit(PrefInput::SetShowAccounts(show));
                }
            }

            PrefOutput::SetFavoritesEnabled(on) => {
                if pref!(self.favorites_enabled = on) {
                    self.rebuild_sidebar();
                }
            }

            PrefOutput::SetFiltersEnabled(on) => {
                if pref!(self.filters_enabled = on) {
                    self.rebuild_sidebar();
                }
            }

            PrefOutput::SetTagsEnabled(on) => {
                if pref!(self.tags_enabled = on) {
                    self.rebuild_sidebar();
                }
            }

            PrefOutput::SetContactsEnabled(on) => {
                if pref!(self.contacts_enabled = on) {
                    self.rebuild_sidebar();
                }
            }

            PrefOutput::SetStartView(view) => {
                pref!(self.start_view = view);
            }

            PrefOutput::SetChevronsLeft(left) => {
                if pref!(self.chevrons_left = left) {
                    self.rebuild_sidebar();
                }
            }

            PrefOutput::SetAccountClickFolds(on) => {
                if pref!(self.account_click_folds = on) {
                    self.rebuild_sidebar();
                }
            }
            _ => unreachable!("not routed to on_prefs_sidebar_pref"),
        }
    }
}
