//! The user picking a row: each list's selection handler, keeping one
//! selection across the sidebar and telling the app.

use std::cell::Cell;

use super::*;

/// How long GTK may take to hand the focus of a closed menu back.
const HAND_BACK: std::time::Duration = std::time::Duration::from_millis(80);

thread_local! {
    /// A click, a touch or a key press is under way in a sidebar.
    static USER_INPUT: Cell<bool> = const { Cell::new(false) };
    /// The latest of those was a click or a touch, not a key.
    static POINTER: Cell<bool> = const { Cell::new(false) };
    /// A row has its own menu open (see `hold_picks`).
    static ROW_MENU: Cell<bool> = const { Cell::new(false) };
}

/// Note the sidebar's clicks and key presses as they happen, so that a
/// row's selection can tell a pick from GTK moving the focus onto it.
/// A raw controller in the capture phase: a gesture could be cancelled by
/// the list's own before the release that selects the row.
pub(super) fn watch_user_input(root: &impl IsA<gtk::Widget>) {
    let input = gtk::EventControllerLegacy::new();
    input.set_propagation_phase(gtk::PropagationPhase::Capture);
    input.connect_event(|_, event| {
        use gtk::gdk::EventType::*;
        match event.event_type() {
            ButtonPress | TouchBegin => {
                USER_INPUT.set(true);
                POINTER.set(true);
            }
            // The row is selected while this event is handled; the flag
            // drops once it has been.
            ButtonRelease | TouchEnd | TouchCancel | KeyPress => {
                USER_INPUT.set(true);
                POINTER.set(event.event_type() != KeyPress);
                gtk::glib::idle_add_local_once(|| USER_INPUT.set(false));
            }
            _ => {}
        }
        gtk::glib::Propagation::Proceed
    });
    root.add_controller(input);
}

/// Whether the pick being handled came from a click or a touch. A key
/// moving through the sidebar picks rows too, and has to keep the focus.
/// Asked from the sidebar's update, which the input's channel runs before
/// the idle that ends the input.
pub(super) fn pointer_pick() -> bool {
    USER_INPUT.get() && POINTER.get()
}

/// While the menu of `row` that `open` opens closes, the focus it hands back is no
/// pick, though a click or a key closed it. The row that was selected and the
/// widget that had the keyboard have them again after.
pub(super) fn hold_picks(row: &gtk::Widget, open: impl FnOnce() -> crate::ui::context_menu::MenuShown) {
    let list = row.ancestor(gtk::ListBox::static_type()).and_downcast::<gtk::ListBox>();
    let picked = list.as_ref().and_then(|l| l.selected_row());
    let Some(root) = row.root() else { return };
    let focus = gtk::prelude::RootExt::focus(&root);
    let root = root.downgrade();
    ROW_MENU.set(true);
    open().connect_closed(move || {
        let (list, picked, focus, root) = (list.clone(), picked.clone(), focus.clone(), root.clone());
        // GTK moves the focus with a frame of the window's, not at once.
        gtk::glib::timeout_add_local_once(HAND_BACK, move || {
            match focus.filter(|w| w.root().is_some() && w.is_mapped()) {
                Some(w) => {
                    w.grab_focus();
                }
                None => {
                    if let Some(root) = root.upgrade() {
                        root.set_focus(None::<&gtk::Widget>);
                    }
                }
            }
            if let Some((list, row)) = list.zip(picked).filter(|(_, r)| r.root().is_some()) {
                list.select_row(Some(&row));
            }
            ROW_MENU.set(false);
        });
    });
}

/// Whether a row was selected only because GTK moved the focus onto it,
/// with no click or key behind it: a list box selects the row that takes
/// the focus, and GTK moves the focus on by itself when the widget holding
/// it is hidden, as the narrow window's rail hides the sidebar's header
/// (snapping the window opened Attachments). Such a selection is undone.
pub(super) fn stray_focus(list: &gtk::ListBox, row: Option<&gtk::ListBoxRow>) -> bool {
    let Some(row) = row else {
        return false;
    };
    let picked = USER_INPUT.get() && !ROW_MENU.get();
    if picked || !row.state_flags().contains(gtk::StateFlags::FOCUS_WITHIN) {
        return false;
    }
    list.unselect_row(row);
    true
}

impl Sidebar {
    pub(super) fn on_unified_row_selected(&mut self, sender: ComponentSender<Self>) {
        if self.selected == Sel::Unified {
            return;
        }
        self.selected = Sel::Unified;
        self.clear_other_selections(Sel::Unified);
        let _ = sender.output(SidebarOutput::UnifiedSelected);
    }

    pub(super) fn on_attachments_row_selected(&mut self, sender: ComponentSender<Self>) {
        if self.selected == Sel::Attachments {
            return;
        }
        self.selected = Sel::Attachments;
        self.clear_other_selections(Sel::Attachments);
        let _ = sender.output(SidebarOutput::AttachmentsSelected);
    }

    pub(super) fn on_calendar_row_selected(&mut self, sender: ComponentSender<Self>) {
        if self.selected == Sel::Calendar {
            return;
        }
        self.selected = Sel::Calendar;
        self.clear_other_selections(Sel::Calendar);
        let _ = sender.output(SidebarOutput::CalendarSelected);
    }

    pub(super) fn on_contacts_row_clicked(&mut self, sender: ComponentSender<Self>) {
        if self.selected == Sel::Contacts {
            return;
        }
        self.selected = Sel::Contacts;
        self.clear_other_selections(Sel::Contacts);
        let _ = sender.output(SidebarOutput::ContactsClicked);
        // The row over the books is every contact.
        let _ = sender.output(SidebarOutput::ContactScope(
            crate::ui::contacts_page::ContactScope::All,
        ));
    }

    pub(super) fn on_contact_tree_selected(
        &mut self,
        scope: crate::ui::contacts_page::ContactScope,
        sender: ComponentSender<Self>,
    ) {
        let key = Sel::ContactScope(scope.clone());
        if self.selected == key {
            return;
        }
        self.selected = key.clone();
        self.clear_other_selections(key);
        let _ = sender.output(SidebarOutput::ContactScope(scope));
    }

    pub(super) fn on_outbox_row_selected(&mut self, sender: ComponentSender<Self>) {
        if self.selected == Sel::Outbox {
            return;
        }
        self.selected = Sel::Outbox;
        self.clear_other_selections(Sel::Outbox);
        let _ = sender.output(SidebarOutput::OutboxSelected);
    }

    pub(super) fn on_unified_inbox_row_selected(
        &mut self,
        index: i32,
        sender: ComponentSender<Self>,
    ) {
        if let Some(r) = self.unified_inboxes.get(index as usize).cloned() {
            let key = Sel::UnifiedInbox(r.account_id);
            if self.selected == key {
                return;
            }
            self.selected = key.clone();
            self.clear_other_selections(key);
            let _ = sender.output(SidebarOutput::FolderSelected {
                account_id: r.account_id,
                folder_id: r.folder_id,
                name: r.name,
                path: r.path,
            });
        }
    }

    pub(super) fn on_filtered_row_selected(
        &mut self,
        slot: Slot,
        index: i32,
        sender: ComponentSender<Self>,
    ) {
        let Some(r) = self
            .filtered_rows
            .get(&slot)
            .and_then(|rows| rows.get(index as usize))
            .cloned()
        else {
            return;
        };
        let key = match slot {
            Slot::Unified => Sel::UnifiedFolder(r.account_id, r.folder.path.clone()),
            Slot::Account(_) => Sel::AccountFiltered(r.account_id, r.folder.path.clone()),
        };
        if self.selected == key {
            return;
        }
        self.selected = key.clone();
        self.clear_other_selections(key);
        let _ = sender.output(SidebarOutput::FolderSelected {
            account_id: r.account_id,
            folder_id: r.folder.id,
            name: r.folder.name,
            path: r.folder.path,
        });
    }

    pub(super) fn on_tag_row_selected(
        &mut self,
        slot: Slot,
        index: i32,
        sender: ComponentSender<Self>,
    ) {
        if let Some(t) = self.tags.get(index as usize).cloned() {
            let account = slot.account();
            let key = Sel::Tag(account, t.keyword.clone());
            if self.selected == key {
                return;
            }
            self.selected = key.clone();
            self.clear_other_selections(key);
            let _ = sender.output(SidebarOutput::TagSelected {
                keyword: t.keyword,
                account,
            });
        }
    }

    pub(super) fn on_smart_row_selected(&mut self, index: i32, sender: ComponentSender<Self>) {
        let Some(id) = self.smart_folders.get(index as usize).map(|f| f.id.clone()) else {
            return;
        };
        let key = Sel::Smart(id.clone());
        if self.selected == key {
            return;
        }
        self.selected = key.clone();
        self.clear_other_selections(key);
        let _ = sender.output(SidebarOutput::SmartSelected(id));
    }

    pub(super) fn on_favorite_row_selected(&mut self, index: i32, sender: ComponentSender<Self>) {
        let Some(r) = self.favorite_folders.get(index as usize).cloned() else {
            return;
        };
        let key = Sel::Favorite(r.account_id, r.folder.path.clone());
        if self.selected == key {
            return;
        }
        self.selected = key.clone();
        self.clear_other_selections(key);
        let _ = sender.output(SidebarOutput::FolderSelected {
            account_id: r.account_id,
            folder_id: r.folder.id,
            name: r.folder.name,
            path: r.folder.path,
        });
    }

    pub(super) fn on_unified_kind_row_selected(
        &mut self,
        kind: FolderKind,
        sender: ComponentSender<Self>,
    ) {
        let key = Sel::UnifiedKind(kind);
        if self.selected == key {
            return;
        }
        self.selected = key.clone();
        self.clear_other_selections(key);
        let _ = sender.output(SidebarOutput::UnifiedKindSelected(kind));
    }

    pub(super) fn on_unified_favorites_selected(&mut self, sender: ComponentSender<Self>) {
        if self.selected == Sel::UnifiedFavorites {
            return;
        }
        self.selected = Sel::UnifiedFavorites;
        self.clear_other_selections(Sel::UnifiedFavorites);
        let _ = sender.output(SidebarOutput::UnifiedFavoritesSelected);
    }

    pub(super) fn on_unified_filtered_selected(&mut self, sender: ComponentSender<Self>) {
        if self.selected == Sel::UnifiedFiltered {
            return;
        }
        self.selected = Sel::UnifiedFiltered;
        self.clear_other_selections(Sel::UnifiedFiltered);
        let _ = sender.output(SidebarOutput::UnifiedFilteredSelected);
    }

    pub(super) fn on_unified_tags_selected(&mut self, sender: ComponentSender<Self>) {
        if self.selected == Sel::UnifiedTags {
            return;
        }
        self.selected = Sel::UnifiedTags;
        self.clear_other_selections(Sel::UnifiedTags);
        let _ = sender.output(SidebarOutput::UnifiedTagsSelected);
    }

    pub(super) fn on_kind_sub_row_selected(
        &mut self,
        kind: FolderKind,
        index: i32,
        sender: ComponentSender<Self>,
    ) {
        let Some(r) = self
            .kind_widgets
            .get(&UnifiedRow::Kind(kind))
            .and_then(|w| w.rows.get(index as usize))
            .cloned()
        else {
            return;
        };
        let key = Sel::UnifiedKindRow(kind, r.account_id);
        if self.selected == key {
            return;
        }
        self.selected = key.clone();
        self.clear_other_selections(key);
        if r.path.is_empty() {
            let _ = sender.output(SidebarOutput::AccountStarredSelected {
                account_id: r.account_id,
                own_row: false,
            });
            return;
        }
        let _ = sender.output(SidebarOutput::FolderSelected {
            account_id: r.account_id,
            folder_id: r.folder_id,
            name: r.name,
            path: r.path,
        });
    }

    pub(super) fn on_folder_row_selected(
        &mut self,
        account_id: u32,
        index: i32,
        sender: ComponentSender<Self>,
    ) {
        let folder = self
            .sections
            .iter()
            .find(|s| s.account.id == account_id)
            .and_then(|s| s.folders.get(index as usize))
            .cloned();
        if let Some(folder) = folder {
            let key = Sel::Folder(account_id, folder.path.clone());
            if self.selected == key {
                return;
            }
            self.selected = key.clone();
            self.clear_other_selections(key);
            if folder.path.is_empty() {
                // The flagged-mail Starred row (`add_flag_starred`).
                let _ = sender.output(SidebarOutput::AccountStarredSelected {
                    account_id,
                    own_row: true,
                });
                return;
            }
            let _ = sender.output(SidebarOutput::FolderSelected {
                account_id,
                folder_id: folder.id,
                name: folder.name.clone(),
                path: folder.path.clone(),
            });
        }
    }
}
