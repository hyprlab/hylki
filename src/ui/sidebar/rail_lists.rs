//! The lists a long press opens under an item of the collapsed account
//! rail (Settings → Sidebar → Show folders on long press in rail): an
//! account's folders under its circle, each inbox under the
//! unified button, as the classic icon rail opens them under its avatars
//! and its Inboxes row.
//! The strip alone has no sidebar beside it to list them in.

use super::account_rail::edge_marked;
use super::dnd::folder_drop_target;
use super::tree::hidden_by_collapse;
use super::widgets::{
    build_folder_row, build_unified_inbox_row, filter_icon, pin_icon_size, with_unread_overlay,
    FolderRow,
};
use super::*;

/// What a row of those lists does.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum RailListItem {
    /// A folder or an inbox: opens it.
    Open(Sel),
    /// An account's Folders (or Labels) row: shows or hides its own
    /// folders under it.
    Folders(u32),
}

impl RailListItem {
    /// What activating its row does.
    pub(super) fn input(&self) -> SidebarInput {
        match self {
            RailListItem::Open(sel) => SidebarInput::RailListPick(sel.clone()),
            RailListItem::Folders(id) => SidebarInput::ToggleRailCustom(*id),
        }
    }
}

impl Sidebar {
    /// Whether the strip offers the lists: Settings has them on and the
    /// sidebar is collapsed to the strip.
    fn rail_lists_on(&self) -> bool {
        self.rail_hold_lists && self.account_rail && self.collapsed
    }

    /// Whether `scope`'s list shows under its strip item.
    fn rail_list_open(&self, scope: RailScope) -> bool {
        self.rail_lists_on() && self.rail_lists_open.contains(&scope)
    }

    /// Whether a touch held on an account's circle opens its list rather
    /// than its menu, which a right click still opens.
    pub(super) fn rail_hold_opens_list(&self) -> bool {
        self.rail_lists_on()
    }

    /// Give a strip item the long press that opens or folds its list. In
    /// the capture phase, and claimed there, so the release does not also
    /// pick the item.
    pub(super) fn hold_for_rail_list(
        &self,
        row: &gtk::ListBoxRow,
        scope: RailScope,
        sender: &ComponentSender<Self>,
    ) {
        if !self.rail_lists_on() {
            return;
        }
        let hold = gtk::GestureLongPress::new();
        hold.set_touch_only(false);
        hold.set_propagation_phase(gtk::PropagationPhase::Capture);
        let s = sender.input_sender().clone();
        hold.connect_pressed(move |g, _, _| {
            g.set_state(gtk::EventSequenceState::Claimed);
            let _ = s.send(SidebarInput::ToggleRailList(scope));
        });
        row.add_controller(hold);
    }

    /// Add `scope`'s list to the strip's `list`, right under its item,
    /// while it is open.
    pub(super) fn build_rail_list(
        &mut self,
        list: &gtk::ListBox,
        scope: RailScope,
        sender: &ComponentSender<Self>,
    ) {
        if !self.rail_list_open(scope) {
            return;
        }
        match scope {
            RailScope::Unified => self.build_rail_inboxes(list, sender),
            RailScope::Account(id) => {
                let Some(section) = self.sections.iter().find(|s| s.account.id == id).cloned()
                else {
                    return;
                };
                self.build_rail_folders(list, &section, sender);
            }
        }
    }

    /// Each inbox of the accounts All Inboxes gathers, as the classic
    /// Inboxes row lists them.
    fn build_rail_inboxes(&mut self, list: &gtk::ListBox, sender: &ComponentSender<Self>) {
        let sections: Vec<SectionData> = self
            .sections
            .iter()
            .filter(|s| s.in_unified)
            .cloned()
            .collect();
        for section in &sections {
            let Some(inbox) = section.folders.iter().find(|f| f.kind == FolderKind::Inbox) else {
                continue;
            };
            let aid = section.account.id;
            let (row, badge) = build_unified_inbox_row(section, inbox, true, false, false);
            row.add_controller(folder_drop_target(aid, inbox.path.clone(), sender));
            self.rail_list_badges.push(((aid, inbox.id), badge));
            // The row under All Inboxes, which the sidebar has only while
            // All Inboxes is shown; else the account's own inbox.
            let sel = if self.show_unified {
                Sel::UnifiedInbox(aid)
            } else {
                Sel::Folder(aid, inbox.path.clone())
            };
            self.append_rail_list_row(list, row, RailListItem::Open(sel));
        }
    }

    /// An account's main folders, then its own folders behind a Folders
    /// row, open or folded as in the sidebar until that row is used.
    fn build_rail_folders(
        &mut self,
        list: &gtk::ListBox,
        section: &SectionData,
        sender: &ComponentSender<Self>,
    ) {
        let id = section.account.id;
        let (main, custom): (Vec<&Folder>, Vec<&Folder>) = section
            .folders
            .iter()
            .partition(|f| f.kind != FolderKind::Custom);
        for folder in main {
            self.append_rail_folder(list, section, folder, sender);
        }
        if custom.is_empty() {
            return;
        }
        let open = section.custom_expanded != self.rail_custom_flip.contains(&id);
        let img = gtk::Image::from_icon_name("folder-symbolic");
        img.add_css_class("folder-icon");
        pin_icon_size(&img);
        let (overlay, badge) = with_unread_overlay(&img, 0);
        let hb = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        hb.add_css_class("folder-row");
        hb.set_halign(gtk::Align::Center);
        hb.append(&overlay);
        let row = gtk::ListBoxRow::new();
        row.set_child(Some(&hb));
        row.set_tooltip_text(Some(
            if section.gmail {
                i18n("Labels")
            } else {
                i18n("Folders")
            }
            .as_str(),
        ));
        // Folded, it counts the unread mail of the folders it hides, as
        // the sidebar's Folders heading does (#722).
        if open {
            badge.set_visible(false);
        } else {
            let keys: Vec<(u32, u32)> = custom
                .iter()
                .filter(|f| self.counts_unread(f.kind))
                .map(|f| (id, f.id))
                .collect();
            let unread: u32 = custom
                .iter()
                .filter(|f| self.counts_unread(f.kind))
                .map(|f| f.unread)
                .sum();
            badge.set_text(&unread.to_string());
            badge.set_visible(unread > 0);
            self.rail_list_heading_badges.push((badge, keys));
        }
        self.append_rail_list_row(list, row, RailListItem::Folders(id));
        if !open {
            return;
        }
        let folded = self.tree_collapsed.get(&id).cloned().unwrap_or_default();
        for folder in custom {
            if !hidden_by_collapse(&folder.path, &folded, &section.hierarchy) {
                self.append_rail_folder(list, section, folder, sender);
            }
        }
    }

    fn append_rail_folder(
        &mut self,
        list: &gtk::ListBox,
        section: &SectionData,
        folder: &Folder,
        sender: &ComponentSender<Self>,
    ) {
        let id = section.account.id;
        let FolderRow { row, badge, .. } = build_folder_row(
            folder,
            true,
            0,
            None,
            false,
            filter_icon(section, folder),
            &section.hierarchy,
            false,
            self.counts_unread(folder.kind),
        );
        // The flagged-mail Starred row (`add_flag_starred`) has no folder
        // to count or to drop on.
        if !folder.path.is_empty() {
            row.add_controller(folder_drop_target(id, folder.path.clone(), sender));
            if let Some(badge) = badge {
                self.rail_list_badges.push(((id, folder.id), badge));
            }
        }
        let item = RailListItem::Open(Sel::Folder(id, folder.path.clone()));
        self.append_rail_list_row(list, row, item);
    }

    fn append_rail_list_row(
        &mut self,
        list: &gtk::ListBox,
        row: gtk::ListBoxRow,
        item: RailListItem,
    ) {
        row.add_css_class("account-rail-row");
        row.add_css_class("rail-list-row");
        edge_marked(&row);
        list.append(&row);
        self.rail_list_rows.push((item, row));
    }

    /// Mark the row of the view on screen, as the strip marks its items.
    pub(super) fn mark_rail_lists(&self) {
        for (item, row) in &self.rail_list_rows {
            if matches!(item, RailListItem::Open(sel) if *sel == self.selected) {
                row.add_css_class("rail-sub-picked");
            } else {
                row.remove_css_class("rail-sub-picked");
            }
        }
    }

    /// Keep the lists' counts current between rebuilds.
    pub(super) fn update_rail_list_badges(&self, folders: &HashMap<(u32, u32), u32>) {
        for (key, label) in &self.rail_list_badges {
            let n = folders.get(key).copied().unwrap_or(0);
            label.set_text(&n.to_string());
            label.set_visible(n > 0);
        }
        for (label, keys) in &self.rail_list_heading_badges {
            let n: u32 = keys.iter().filter_map(|k| folders.get(k)).sum();
            label.set_text(&n.to_string());
            label.set_visible(n > 0);
        }
    }

    /// A long press on a strip item: open or fold its list.
    pub(super) fn on_toggle_rail_list(
        &mut self,
        scope: RailScope,
        widgets: &SidebarWidgets,
        sender: &ComponentSender<Self>,
    ) {
        if !self.rail_lists_on() {
            return;
        }
        if !self.rail_lists_open.remove(&scope) {
            self.rail_lists_open.insert(scope);
        }
        self.rebuild(widgets, sender);
    }

    /// The Folders row under an account: show or hide its own folders.
    pub(super) fn on_toggle_rail_custom(
        &mut self,
        id: u32,
        widgets: &SidebarWidgets,
        sender: &ComponentSender<Self>,
    ) {
        if !self.rail_custom_flip.remove(&id) {
            self.rail_custom_flip.insert(id);
        }
        self.rebuild(widgets, sender);
    }

    /// A folder or an inbox in the lists was picked: the strip moves to
    /// its account (or the unified views) and the folder opens, leaving
    /// Contacts, the calendar or the gallery if one is open.
    pub(super) fn on_rail_list_pick(
        &mut self,
        sel: Sel,
        widgets: &SidebarWidgets,
        sender: &ComponentSender<Self>,
    ) {
        let Some(scope) = sel.rail_scope() else {
            return;
        };
        tracing::debug!("account rail: list pick {sel:?} (mirror={})", self.mirror);
        let leaving = self.contacts_view || self.panel_shown().is_some();
        if self.selected.rail_scope() == Some(self.rail_scope) {
            self.rail_last.insert(self.rail_scope, self.selected.clone());
        }
        let moved = scope != self.rail_scope;
        self.rail_scope = scope;
        self.rail_pending = Some(scope);
        if leaving {
            self.contacts_view = false;
            self.set_panel_shown(None);
        }
        if moved || leaving {
            self.rebuild(widgets, sender);
        }
        // The row's own handler in the sidebar's lists takes the pick up
        // and tells the app.
        self.quiet.set(false);
        self.select_sel(sel);
    }
}
