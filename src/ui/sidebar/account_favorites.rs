//! An account's own Favorites (#367) while there is no unified section to
//! hold them (Settings → Sidebar → Unified → Show unified section off, or a
//! single account): its favorite folders under a heading in its section,
//! as its Tags are.

use super::dnd::folder_drop_target;
use super::menus::{folder_menu_items, show_sidebar_menu};
use super::types::{chevron_icon, SectionWidgets};
use super::widgets::{build_unified_sub_row, heading_chevron, section_heading, tree_indent};
use super::*;

impl Sidebar {
    /// The account's favorites, with their heading, into `parent`; nothing
    /// while the account has none.
    pub(super) fn build_account_favorites(
        &mut self,
        parent: &gtk::Box,
        section: &SectionData,
        sender: &ComponentSender<Self>,
    ) {
        let id = section.account.id;
        let picks: Vec<(usize, UnifiedFolderRef)> = self
            .favorite_folders
            .iter()
            .cloned()
            .enumerate()
            .filter(|(_, r)| r.account_id == id)
            .collect();
        if picks.is_empty() {
            return;
        }
        let open = !self.favorites_folded.contains(&id);
        let chevron = gtk::Image::from_icon_name(chevron_icon(open));
        let hb = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        hb.add_css_class("folder-row");
        let mut chevron_btn: Option<gtk::Button> = None;
        let title = i18n("Favorites");
        if self.collapsed {
            let icon = gtk::Image::from_icon_name("user-bookmarks-symbolic");
            pin_icon_size(&icon);
            hb.set_halign(gtk::Align::Center);
            hb.append(&icon);
        } else {
            if self.chevrons_left {
                chevron.set_margin_start(2);
            }
            let btn = heading_chevron(&chevron);
            btn.set_tooltip_text(Some(i18n("Show or hide favorites").as_str()));
            hb.append(&btn);
            chevron_btn = Some(btn);
            let lbl = gtk::Label::new(Some(title.as_str()));
            lbl.set_halign(gtk::Align::Start);
            lbl.set_hexpand(true);
            lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            hb.append(&lbl);
        }
        let toggle = section_heading(
            &hb,
            chevron_btn.as_ref(),
            &[],
            SidebarInput::ToggleAccountFavorites(id),
            sender,
        );
        if self.collapsed {
            toggle.set_tooltip_text(Some(title.as_str()));
        }
        parent.append(&toggle);

        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::Single);
        list.add_css_class("navigation-sidebar");
        list.add_css_class("section-child-list");
        for (_, r) in &picks {
            let icon = gtk::Image::from_icon_name(r.folder.kind.icon());
            pin_icon_size(&icon);
            let counted = self.counts_unread(r.folder.kind);
            let (row, badge) = build_unified_sub_row(
                &tree_indent(&icon, self.collapsed),
                &r.folder.name,
                &r.folder.name,
                if counted { r.folder.unread } else { 0 },
                self.collapsed,
                self.chevrons_left,
                false,
            );
            row.add_controller(folder_drop_target(id, r.folder.path.clone(), sender));
            list.append(&row);
            self.add_row_total(&row, id, &r.folder);
            if counted {
                self.favorite_badges.insert((id, r.folder.id), badge);
            } else {
                badge.set_visible(false);
            }
        }
        // A pick is the Favorites list's own, by its place there.
        let places: Vec<usize> = picks.iter().map(|(i, _)| *i).collect();
        let ss = sender.input_sender().clone();
        let quiet = self.quiet.clone();
        list.connect_row_selected(move |list, row| {
            if quiet.get() || super::picks::stray_focus(list, row) {
                return;
            }
            if let Some(i) = row.and_then(|row| places.get(row.index() as usize)) {
                let _ = ss.send(SidebarInput::FavoriteRowSelected(*i as i32));
            }
        });
        // Right-click a favorite: the folder's own menu, which takes it
        // out of Favorites too.
        let click = gtk::GestureClick::new();
        click.set_button(gtk::gdk::BUTTON_SECONDARY);
        let cs = sender.clone();
        let list_w = list.clone();
        let refs: Vec<UnifiedFolderRef> = picks.into_iter().map(|(_, r)| r).collect();
        let filtered: Vec<String> = section.filtered.iter().map(|f| f.path.clone()).collect();
        let (has_filters, nests) = (section.has_filters, section.hierarchy.nests());
        click.connect_pressed(move |_, _, x, y| {
            if let Some(r) = list_w
                .row_at_y(y as i32)
                .and_then(|row| refs.get(row.index() as usize))
            {
                let items = folder_menu_items(
                    r.account_id,
                    &r.folder,
                    filtered.contains(&r.folder.path),
                    has_filters,
                    true,
                    nests,
                );
                show_sidebar_menu(&list_w, x, y, items, &cs);
            }
        });
        crate::ui::context_menu::hold_for_menu(&list, &click);
        list.add_controller(click);

        let revealer = gtk::Revealer::new();
        revealer.set_transition_type(gtk::RevealerTransitionType::SlideDown);
        revealer.set_transition_duration(0);
        revealer.set_reveal_child(open);
        revealer.set_child(Some(&list));
        parent.append(&revealer);
        self.favorite_sections.insert(
            id,
            SectionWidgets {
                revealer,
                chevron,
                list,
            },
        );
    }

    /// Open or fold an account's Favorites. Kept for the session: open
    /// again at the next launch.
    pub(super) fn on_toggle_account_favorites(&mut self, id: u32) {
        let open = self.favorites_folded.contains(&id);
        if open {
            self.favorites_folded.remove(&id);
        } else {
            self.favorites_folded.insert(id);
        }
        if let Some(w) = self.favorite_sections.get(&id) {
            w.revealer.set_reveal_child(open);
            w.chevron.set_icon_name(Some(chevron_icon(open)));
        }
    }

    /// Light the account's own Favorites row for the folder at `path`.
    pub(super) fn select_account_favorite(&self, acc: u32, path: &str) {
        let Some(w) = self.favorite_sections.get(&acc) else {
            return;
        };
        if let Some(i) = self
            .favorite_folders
            .iter()
            .filter(|r| r.account_id == acc)
            .position(|r| r.folder.path == path)
        {
            w.list.select_row(w.list.row_at_index(i as i32).as_ref());
        }
    }
}
