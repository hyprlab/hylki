//! What the sidebar lists: accounts, their folders in the chosen order,
//! and the folder choices the account editor offers.

use relm4::prelude::*;

use crate::config::{self, AccountConfig};
use crate::models::Folder;
use crate::ui::attachments_gallery::GalleryInput;
use crate::ui::message_list::MessageListInput;
use crate::ui::sidebar::{SectionData, SidebarInput};

use super::model::AppModel;

/// The settings the sidebar is drawn from, as they stand right now. Focus Mode
/// replaces all of them while it is on, so comparing two of these says whether
/// a change of mode has to redraw the sidebar at once.
#[derive(PartialEq)]
pub(super) struct SidebarShape {
    show_unified: bool,
    unified_on: bool,
    unified_kinds: config::UnifiedKinds,
    show_accounts: bool,
    account_rail: bool,
    unified_chips: config::UnifiedChips,
    account_click_folds: bool,
    rail_dots: bool,
    unread_counts: bool,
    message_totals: bool,
    rail_fold: config::RailFold,
    section_style: config::SectionStyle,
    filtered_placement: config::SectionPlacement,
    tags_placement: config::SectionPlacement,
    favorites_placement: config::SectionPlacement,
    contacts_placement: config::SectionPlacement,
}

impl AppModel {
    /// The Special Folders choices per account email (#82): every folder of
    /// every configured account, for the settings editor's combos.
    pub(super) fn folder_choice_map(
        &self,
    ) -> std::collections::HashMap<String, Vec<(String, String)>> {
        let mut map = std::collections::HashMap::new();
        // The demo's accounts live only at the backend, so give the
        // Accounts panel's stand-in configs their folders as well.
        let cfgs: &[AccountConfig] = self.effective_config();
        for (i, cfg) in cfgs.iter().enumerate() {
            let id = i as u32 + 1;
            let list = self
                .folders
                .get(&id)
                .map(|fs| {
                    fs.iter()
                        .map(|f| (f.path.clone(), f.name.clone()))
                        .collect()
                })
                .unwrap_or_default();
            map.insert(cfg.email.clone(), list);
        }
        map
    }

    /// [`folder_choice_map`], but with `account_id`'s list taken from `fresh`
    /// (a SetFolders payload not yet stored on self).
    pub(super) fn folder_choice_map_with(
        &self,
        account_id: u32,
        fresh: &[Folder],
    ) -> std::collections::HashMap<String, Vec<(String, String)>> {
        let mut map = self.folder_choice_map();
        if let Some(cfg) = self.config.get(account_id as usize - 1) {
            map.insert(
                cfg.email.clone(),
                fresh
                    .iter()
                    .map(|f| (f.path.clone(), f.name.clone()))
                    .collect(),
            );
        }
        map
    }

    /// What the sidebar is drawn from: Focus Mode's own choices while it is
    /// on, else the settings.
    pub(super) fn sidebar_shape(&self) -> SidebarShape {
        // Count enabled accounts from config, not just the workers that have
        // reported in: at startup the accounts stream in one by one, and
        // counting only the connected ones made the first sidebar build look
        // single-account — its default selection then landed on that account's
        // inbox (possibly inside a collapsed section, so nothing visibly
        // highlighted) instead of the "All Inboxes" the app should open with.
        let unified_on = self.unified_on();
        let show_unified = self.unified_inboxes_shown();
        // The other unified rows are as pointless with one account, and
        // go with the section when its switch is off.
        let unified_kinds = if unified_on {
            self.unified_kinds_listed()
        } else {
            config::UnifiedKinds::NONE
        };
        let rail_dots = self.rail_dots_now();
        let focus = &self.focus;
        if focus.enabled {
            // Favorites, Filters and Tags across accounts go with the
            // unified section; each account keeps its own.
            let placed = |on: bool| config::FocusMode::section_placement(on && unified_on);
            SidebarShape {
                show_unified,
                unified_on,
                unified_kinds,
                // Its own switch hides them, by the sliding way (`SetFocus`).
                show_accounts: true,
                account_rail: false,
                unified_chips: focus.unified_chips(),
                account_click_folds: focus.click_folds,
                rail_dots,
                unread_counts: focus.unread_counts,
                message_totals: self.message_totals_now(),
                rail_fold: focus.rail_fold(),
                section_style: config::SectionStyle::Unified,
                filtered_placement: placed(focus.show_filters),
                tags_placement: placed(focus.show_tags),
                favorites_placement: placed(focus.show_favorites),
                contacts_placement: self.contacts_placement_now(),
            }
        } else {
            SidebarShape {
                show_unified,
                unified_on,
                unified_kinds,
                show_accounts: self.show_accounts_now(),
                account_rail: self.account_rail,
                unified_chips: self.unified_chips,
                account_click_folds: self.account_click_folds,
                rail_dots,
                unread_counts: true,
                message_totals: self.message_totals_now(),
                rail_fold: self.rail_fold,
                section_style: self.section_style,
                filtered_placement: self.filtered_placement_now(),
                tags_placement: self.tags_placement_now(),
                favorites_placement: self.favorites_placement_now(),
                contacts_placement: self.contacts_placement_now(),
            }
        }
    }

    /// Where Filters is in the sidebar outside Focus Mode: nowhere while
    /// its switch is off, or the unified section is (each account keeps
    /// its own).
    pub(super) fn filtered_placement_now(&self) -> config::SectionPlacement {
        section_now(self.filters_enabled && self.unified_on(), self.filtered_placement)
    }

    pub(super) fn tags_placement_now(&self) -> config::SectionPlacement {
        section_now(self.tags_enabled && self.unified_on(), self.tags_placement)
    }

    pub(super) fn favorites_placement_now(&self) -> config::SectionPlacement {
        section_now(self.favorites_enabled && self.unified_on(), self.favorites_placement)
    }

    /// Whether folder rows show their message totals (#720): the setting,
    /// except in Focus Mode, which decides its own layout and offers none.
    pub(super) fn message_totals_now(&self) -> bool {
        self.message_totals && !self.focus.enabled
    }

    /// Where Contacts is in the sidebar, besides the footer it is always
    /// in: with the account rail, nowhere else (the sidebar lists its books
    /// while it is open); otherwise last in the unified section, or with
    /// none, below the folders. Focus Mode decides its own.
    pub(super) fn contacts_placement_now(&self) -> config::SectionPlacement {
        if !self.contacts_enabled {
            // Switched off in Settings → Contacts: nowhere, in any layout.
            config::SectionPlacement::Off
        } else if self.focus.enabled {
            self.focus.contacts_placement()
        } else if self.account_rail {
            config::SectionPlacement::Footer
        } else if self.has_unified_section() {
            config::SectionPlacement::AboveAccounts
        } else {
            config::SectionPlacement::BelowAccounts
        }
    }

    /// Whether the Attachments row shows: Focus Mode's switch while it is on,
    /// else the setting.
    pub(super) fn attachments_row_now(&self) -> bool {
        if self.focus.enabled {
            self.focus.show_attachments
        } else {
            self.show_attachments
        }
    }

    /// Ctrl+F in the gallery or the calendar: its own search opens, not
    /// the message list's. False when neither is showing.
    pub(super) fn open_module_search(&self) -> bool {
        if self.showing_gallery {
            self.gallery
                .emit(crate::ui::attachments_gallery::GalleryInput::OpenSearch);
        } else if self.showing_calendar {
            self.calendar_page.model().open_search();
        } else {
            return false;
        }
        true
    }

    /// Beside the account rail the modules' controls are the sidebar's:
    /// the calendars and the gallery's footer, and each one's search under
    /// the heading. A phone keeps them where they were.
    pub(super) fn sync_module_sidebars(&self) {
        let on = self.account_rail_now() && !self.phone.on;
        self.calendar_page.model().set_calendars_in_sidebar(on);
        self.gallery.emit(GalleryInput::ControlsInSidebar(on));
        self.contacts_page
            .emit(crate::ui::contacts_page::ContactsPageInput::SearchInSidebar(on));
        self.sync_module_holder();
    }

    /// Push the current accounts + folders to the sidebar, in the user's chosen
    /// order and with each account's collapsed state.
    pub(super) fn rebuild_sidebar(&self) {
        self.sync_module_sidebars();
        // The accounts are being redrawn because something about them changed;
        // the faces their own mail wears follow from the same place (#189).
        self.refresh_own_faces();
        let order = self.ordered_emails();
        let sections: Vec<SectionData> = order
            .iter()
            .filter_map(|email| self.section_data(email))
            .collect();
        let shape = self.sidebar_shape();
        self.sync_show_accounts_allowed();
        self.snoozed_row.set(shape.unified_kinds.snoozed);
        let unified_unread = self.unified_inboxes_unread();
        let unified_folders = self.unified_folder_refs();
        let favorite_folders = self.favorite_folder_refs();
        self.sidebars_emit(SidebarInput::SetContents {
            sections,
            show_unified: shape.show_unified,
            unified_on: shape.unified_on,
            unified_kinds: shape.unified_kinds,
            show_accounts: shape.show_accounts,
            account_rail: shape.account_rail,
            unified_chips: shape.unified_chips,
            chevrons_left: self.chevrons_left,
            account_click_folds: shape.account_click_folds,
            rail_dots: shape.rail_dots,
            unread_counts: shape.unread_counts,
            message_totals: shape.message_totals,
            rail_fold: shape.rail_fold,
            unified_unread,
            unified_folders,
            favorite_folders,
            tags: self.tags.clone(),
            section_style: shape.section_style,
            filtered_placement: shape.filtered_placement,
            tags_placement: shape.tags_placement,
            favorites_placement: shape.favorites_placement,
            contacts_placement: shape.contacts_placement,
            smart_folders: self
                .smart_folders
                .iter()
                .map(|f| (f.id.clone(), f.name.clone()))
                .collect(),
        });

        self.sync_list_accounts();
    }

    /// What the sidebar draws for the account `email`: its folders with
    /// the server's unread counts, its look, its tree's folded nodes and
    /// order, and its place in the unified section.
    fn section_data(&self, email: &str) -> Option<SectionData> {
        let account = self.accounts.iter().find(|a| a.email == email)?.clone();
        // Use the server-side unread count (accurate beyond the loaded
        // window) for each folder's badge.
        let folders: Vec<Folder> = self
            .folders
            .get(&account.id)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|mut f| {
                if let Some(n) = self.folder_unread.get(&(account.id, f.id)) {
                    f.unread = *n;
                }
                f
            })
            .collect();
        let color = self.account_color(account.id);
        let emoji = self.account_emoji(account.id);
        let avatar = self.account_avatar(account.id);
        // This account's collapsed tree nodes, keyed "email\tpath".
        let prefix = format!("{email}\t");
        let tree_collapsed = self
            .tree_collapsed
            .iter()
            .filter_map(|k| k.strip_prefix(&prefix).map(String::from))
            .collect();
        let folder_order = self
            .folder_order
            .iter()
            .filter_map(|k| k.strip_prefix(&prefix).map(String::from))
            .collect();
        let folder_sort = self.folder_sort_of(account.id);
        let own_folder_sort = self.own_folder_sort(account.id);
        let hierarchy = self.drawn_hierarchy(account.id);
        // Ancestors the server keeps as non-mailbox containers (Dovecot's
        // shared mailboxes): rows the sidebar draws as inert tree parents,
        // so the mailboxes under them nest the way folders' children do.
        let containers = crate::ui::sidebar::container_ancestors(&folders, &hierarchy);
        let container_paths = containers.iter().map(|f| f.path.clone()).collect();
        let folders = {
            let mut all = folders;
            all.extend(containers);
            all
        };
        let filtered = self.account_filtered_folders(account.id);
        let has_filters = self
            .filters
            .iter()
            .any(|r| r.account_email.eq_ignore_ascii_case(&account.email));
        let gmail = self.gmail_labels(account.id);
        Some(SectionData {
            gmail,
            in_unified: self.in_unified(account.id),
            has_filters,
            collapsed: self.collapsed.iter().any(|e| e == email),
            custom_expanded: self.folders_expanded.iter().any(|e| e == email),
            tags_expanded: self.tags_expanded_accounts.iter().any(|e| e == email),
            color,
            emoji,
            avatar,
            account,
            folders,
            filtered,
            tree_collapsed,
            containers: container_paths,
            folder_order,
            hierarchy,
            folder_sort,
            own_folder_sort,
            default_folder_sort: self.folder_sort,
        })
    }

    /// Keep the list's per-account tint colors in sync, and what its
    /// Account and Due columns need to know (#334).
    fn sync_list_accounts(&self) {
        let colors: std::collections::HashMap<u32, String> = self
            .accounts
            .iter()
            .map(|a| (a.id, self.account_color(a.id)))
            .collect();
        self.message_list
            .emit(MessageListInput::SetAccountColors(colors));
        // The column is narrow: the nickname alone, which an address would
        // only push out of view.
        let names: std::collections::HashMap<u32, String> = self
            .accounts
            .iter()
            .map(|a| {
                let nickname = self
                    .account_config(a.id)
                    .map(|c| c.display_label())
                    .unwrap_or_else(|| a.label.clone());
                (a.id, nickname)
            })
            .collect();
        let graph: std::collections::HashSet<u32> = self
            .accounts
            .iter()
            .filter(|a| {
                self.saved_account_config(a.id)
                    .is_some_and(|c| c.protocol == config::Protocol::Graph)
            })
            .map(|a| a.id)
            .collect();
        self.message_list
            .emit(MessageListInput::SetAccountNames { names, graph });
    }
}

/// A section's place: `placement`, or none while its switch is off.
fn section_now(on: bool, placement: config::SectionPlacement) -> config::SectionPlacement {
    if on {
        placement
    } else {
        config::SectionPlacement::Off
    }
}
