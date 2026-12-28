//! The account rail: a fixed strip beside the sidebar holding the unified
//! views' button and a circle per account at the top, the Outbox while
//! anything waits, and Attachments, Calendars, Contacts and Settings at the
//! foot. The sidebar then lists only what the rail has picked: one
//! account's folders, tags and filters, or the views across every account.

use super::account_section::{account_circle, account_display_name};
use super::widgets::{pin_icon_size, with_unread_overlay};
use super::*;

/// The strip's width beside the expanded sidebar. Collapsed, the strip is
/// the whole sidebar, at the icon rail's width.
pub(crate) const ACCOUNT_RAIL_WIDTH: i32 = 64;

/// The account circles' size in the strip.
const RAIL_CIRCLE: i32 = 34;

/// What the sidebar lists beside the account rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum RailScope {
    /// The views across accounts: All Inboxes, the unified rows,
    /// Favorites, Filters, Tags and Smart Folders.
    Unified,
    /// One account's own folders, tags and filters.
    Account(u32),
}

impl Sel {
    /// The rail item a view belongs to. Attachments, Calendars, Contacts
    /// and the Outbox are buttons of the rail itself, and leave the sidebar
    /// listing what it was.
    pub(super) fn rail_scope(&self) -> Option<RailScope> {
        match self {
            Sel::Folder(acc, _) | Sel::AccountFiltered(acc, _) | Sel::Tag(Some(acc), _) => {
                Some(RailScope::Account(*acc))
            }
            Sel::None
            | Sel::Attachments
            | Sel::Calendar
            | Sel::Contacts
            | Sel::ContactScope(_)
            | Sel::Outbox => None,
            _ => Some(RailScope::Unified),
        }
    }
}

impl Sidebar {
    /// Whether the rail offers the unified views: there is something to
    /// list under them, and a unified section (Favorites, Filters and
    /// Tags across accounts go with it; each account keeps its own).
    pub(super) fn rail_has_unified(&self) -> bool {
        self.unified_on
            && (self.show_unified
                || self.sections.len() > 1
                || !self.favorite_folders.is_empty()
                || !self.smart_folders.is_empty())
    }

    fn rail_scope_valid(&self, scope: RailScope) -> bool {
        match scope {
            RailScope::Unified => self.rail_has_unified(),
            // Show Accounts off: the rail lists the unified views alone.
            RailScope::Account(id) => {
                self.show_accounts && self.sections.iter().any(|s| s.account.id == id)
            }
        }
    }

    /// Where the view still to be picked belongs: the account the launch view
    /// names, or after a reconnect the place of the view to pick again. Its
    /// row is only there to pick with the rail on it.
    fn start_scope(&self) -> Option<RailScope> {
        if self.selected != Sel::None {
            return None;
        }
        if let Some(sel) = self.reannounced() {
            return sel.rail_scope();
        }
        let (StartTarget::Inbox(email) | StartTarget::Folder(email, _)) = self.start.as_ref()?;
        self.sections
            .iter()
            .find(|s| s.account.email.eq_ignore_ascii_case(email))
            .map(|s| RailScope::Account(s.account.id))
    }

    /// Settle what the sidebar lists before it is drawn: the rail item the
    /// view on screen belongs to, unless one was just picked in the rail
    /// and its view has not come through yet; at launch, the account the
    /// launch view names. Whatever it lands on must still be there.
    pub(super) fn settle_rail_scope(&mut self) {
        if !self.account_rail {
            return;
        }
        let own = self.selected.rail_scope();
        if self.rail_pending.is_some() && own == self.rail_pending {
            self.rail_pending = None;
        }
        if self.rail_pending.is_none() {
            if let Some(scope) = own
                .or_else(|| self.start_scope())
                .filter(|s| self.rail_scope_valid(*s))
            {
                self.rail_scope = scope;
            }
        }
        // Nothing picked yet, the accounts still being listed one by one:
        // the opening view is chosen afresh on each pass, or the first
        // account listed alone would keep the rail when All Inboxes comes.
        let opening = self.selected == Sel::None
            && self.rail_pending.is_none()
            && self.start_scope().is_none();
        if opening || !self.rail_scope_valid(self.rail_scope) {
            self.rail_scope = match self.sections.first() {
                Some(s) if !self.rail_has_unified() => RailScope::Account(s.account.id),
                _ => RailScope::Unified,
            };
        }
    }

    /// The app moved the view itself (a notification, Go to Message, the
    /// other sidebar): the rail follows it to its account.
    pub(super) fn follow_rail_scope(
        &mut self,
        widgets: &SidebarWidgets,
        sender: &ComponentSender<Self>,
    ) {
        if !self.account_rail {
            return;
        }
        self.rail_pending = None;
        let before = self.rail_scope;
        self.settle_rail_scope();
        if self.rail_scope != before {
            tracing::debug!(
                "account rail: follows the view to {:?} (mirror={})",
                self.rail_scope,
                self.mirror
            );
            self.rebuild(widgets, sender);
        }
    }

    /// Where a rail item opens when picked afresh: All Inboxes (or the first
    /// unified view there is), or the account's inbox.
    pub(super) fn rail_default(&self, scope: RailScope) -> Option<Sel> {
        match scope {
            RailScope::Unified => {
                if self.show_unified {
                    Some(Sel::Unified)
                } else if let Some(kind) = self.unified_kinds.listed().first() {
                    Some(Sel::UnifiedKind(*kind))
                } else if self.favorites_shown() {
                    Some(Sel::UnifiedFavorites)
                } else {
                    None
                }
            }
            RailScope::Account(id) => {
                let folders = &self.sections.iter().find(|s| s.account.id == id)?.folders;
                folders
                    .iter()
                    .find(|f| f.kind == FolderKind::Inbox)
                    .or(folders.first())
                    .map(|f| Sel::Folder(id, f.path.clone()))
            }
        }
    }

    /// Whether a remembered view can still be opened.
    pub(super) fn rail_sel_listed(&self, sel: &Sel) -> bool {
        match sel {
            Sel::Folder(acc, path) => self
                .sections
                .iter()
                .any(|s| s.account.id == *acc && s.folders.iter().any(|f| &f.path == path)),
            Sel::Smart(id) => self.smart_folders.iter().any(|f| &f.id == id),
            Sel::Favorite(acc, path) => self
                .favorite_folders
                .iter()
                .any(|r| r.account_id == *acc && &r.folder.path == path),
            _ => true,
        }
    }

    /// A rail item was clicked: list what it holds, and open the view last
    /// open there (its default the first time, or when it is already the
    /// one listed). The floating sidebar only lists it: it is for looking
    /// around, and opening a view would fold it away. Holo Mode's
    /// stays, and always opens the default.
    pub(super) fn on_rail_pick(
        &mut self,
        scope: RailScope,
        widgets: &SidebarWidgets,
        sender: ComponentSender<Self>,
    ) {
        if !self.rail_scope_valid(scope) {
            return;
        }
        if self.contacts_view || self.panel_shown().is_some() {
            self.leave_module(scope, widgets, &sender);
            return;
        }
        tracing::debug!("account rail: picked {scope:?} (mirror={})", self.mirror);
        let current = self.rail_scope;
        if self.selected.rail_scope() == Some(current) {
            self.rail_last.insert(current, self.selected.clone());
        }
        let target = self
            .rail_last
            .get(&scope)
            .filter(|_| scope != current && !self.glass)
            .filter(|sel| self.rail_sel_listed(sel))
            .cloned()
            .or_else(|| self.rail_default(scope));
        self.rail_scope = scope;
        self.rail_pending = Some(scope);
        if scope != current {
            self.rebuild(widgets, &sender);
        }
        if self.mirror && !self.glass {
            return;
        }
        // The row's own handler takes the pick up and tells the app.
        if let Some(sel) = target.filter(|sel| *sel != self.selected) {
            self.quiet.set(false);
            self.select_sel(sel);
        }
    }

    /// Fill the strip, or empty and hide it while the rail is off. The
    /// collapsed sidebar is the strip alone, Refresh at its head unless
    /// Settings puts it at the foot.
    pub(super) fn build_account_rail(
        &mut self,
        widgets: &SidebarWidgets,
        sender: &ComponentSender<Self>,
    ) {
        let rail = &widgets.rail_box;
        while let Some(child) = rail.first_child() {
            rail.remove(&child);
        }
        self.rail_list = None;
        self.rail_rows.clear();
        self.rail_badges.clear();
        self.rail_unified_badge = None;
        self.rail_outbox_badge = None;
        self.rail_list_rows.clear();
        self.rail_list_badges.clear();
        self.rail_list_heading_badges.clear();
        self.place_strip(widgets, sender);
        let on = self.account_rail && !self.sections.is_empty();
        rail.set_visible(on);
        widgets.rail_sep.set_visible(on && !self.collapsed);
        widgets.body_box.set_visible(!(on && self.collapsed));
        if !on {
            return;
        }
        if self.collapsed {
            rail.set_size_request(-1, -1);
            rail.set_hexpand(true);
        } else {
            rail.set_size_request(ACCOUNT_RAIL_WIDTH, -1);
            rail.set_hexpand(false);
        }
        for (class, on) in [
            ("rail-dots", self.rail_dots),
            ("rail-collapsed", self.collapsed),
        ] {
            if on {
                rail.add_css_class(class);
            } else {
                rail.remove_css_class(class);
            }
        }

        if self.collapsed && !self.refresh_bottom {
            let head = gtk::Box::new(gtk::Orientation::Vertical, 0);
            self.build_compose_bar(&head, sender);
            rail.append(&head);
        }

        let list = gtk::ListBox::new();
        // Picks come by activation alone: GTK's own selection follows the
        // focus too, and a menu closing hands the focus back to its row,
        // which would move the marker with no pick (`rail-picked` below).
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("navigation-sidebar");
        list.add_css_class("account-rail-list");
        if self.rail_has_unified() {
            // Ringed in the colors of the accounts its views gather, or of
            // every account when none is in them.
            let mut colors: Vec<&str> = self
                .sections
                .iter()
                .filter(|s| s.in_unified)
                .map(|s| s.color.as_str())
                .collect();
            if colors.is_empty() {
                colors = self.sections.iter().map(|s| s.color.as_str()).collect();
            }
            let circle = super::unified_ring::ringed(&unified_circle(), &colors);
            let (overlay, badge) = with_unread_overlay(&circle, self.unified_unread);
            badge.set_visible(self.unified_unread > 0);
            self.rail_unified_badge = Some(badge);
            let row = rail_row(&overlay, &i18n("Unified"));
            self.hold_for_rail_list(&row, RailScope::Unified, sender);
            list.append(&row);
            self.rail_rows.push((RailScope::Unified, row));
            self.build_rail_list(&list, RailScope::Unified, sender);
        }
        // A copy: the lists under the circles are built from `self`.
        let shown: Vec<SectionData> = if self.show_accounts {
            self.sections.clone()
        } else {
            Vec::new()
        };
        for section in &shown {
            let id = section.account.id;
            let name = account_display_name(section);
            let circle = account_circle(section, &name, RAIL_CIRCLE);
            let unread = inbox_unread(section);
            let (overlay, badge) = with_unread_overlay(&circle, unread);
            self.rail_badges.insert(id, badge);
            let tip = if section.account.is_local() || name == section.account.email {
                name.clone()
            } else {
                format!("{name}\n{}", section.account.email)
            };
            let row = rail_row(&overlay, &tip);
            // The account's menu, as its header has in the classic layout;
            // a touch held opens the account's list instead when it has one.
            let hold_menu = !self.rail_hold_opens_list();
            super::account_section::attach_account_menu(&row, section, hold_menu, true, sender);
            self.hold_for_rail_list(&row, RailScope::Account(id), sender);
            list.append(&row);
            self.rail_rows.push((RailScope::Account(id), row));
            self.build_rail_list(&list, RailScope::Account(id), sender);
        }
        // A rule between the unified views and the accounts, drawn like the
        // one over the foot.
        if self.rail_rows.len() > 1 && self.rail_rows[0].0 == RailScope::Unified {
            let first_account = self.rail_rows[1].1.clone();
            list.set_header_func(move |row, _| {
                if *row == first_account {
                    let rule = gtk::Separator::new(gtk::Orientation::Horizontal);
                    rule.add_css_class("footer-separator");
                    rule.add_css_class("rail-divider");
                    row.set_header(Some(&rule));
                } else {
                    row.set_header(None::<&gtk::Widget>);
                }
            });
        }
        let rows = self.rail_rows.clone();
        let items: Vec<_> = self
            .rail_list_rows
            .iter()
            .map(|(item, row)| (item.clone(), row.downgrade()))
            .collect();
        let s = sender.input_sender().clone();
        list.connect_row_activated(move |_, row| {
            if let Some((scope, _)) = rows.iter().find(|(_, r)| r == row) {
                let _ = s.send(SidebarInput::RailPick(*scope));
            } else if let Some((item, _)) = items
                .iter()
                .find(|(_, r)| r.upgrade().as_ref() == Some(row))
            {
                let _ = s.send(item.input());
            }
        });
        self.mark_rail_lists();
        // Contacts, the calendar or the gallery open, the sidebar lists
        // none of them.
        if let Some((_, row)) = self.rail_rows.iter().find(|(s, _)| {
            *s == self.rail_scope && !self.contacts_view && self.panel_shown().is_none()
        }) {
            row.add_css_class("rail-picked");
            row.update_state(&[gtk::accessible::State::Selected(Some(true))]);
        }

        let scroller = gtk::ScrolledWindow::new();
        scroller.set_vexpand(true);
        scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
        scroller.set_child(Some(&list));
        rail.append(&scroller);
        self.rail_list = Some(list);

        self.build_rail_outbox(rail, sender);
        self.build_footer(rail, true, sender);
        self.build_rail_settings(rail, sender);
    }

    /// Settings, last in the strip under a rule of its own: the strip has
    /// no Main Menu beside it, and the menu is a click further. A pending
    /// update's indicator stands above it (see `update`), and so does
    /// Refresh when it is placed there (see `refresh`), next to the gear.
    fn build_rail_settings(&mut self, rail: &gtk::Box, sender: &ComponentSender<Self>) {
        let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
        sep.add_css_class("footer-separator");
        sep.add_css_class("rail-settings-rule");
        rail.append(&sep);
        let list = gtk::ListBox::new();
        // Settings opens a window: there is nothing on screen to mark.
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("navigation-sidebar");
        list.add_css_class("sidebar-footer");
        list.add_css_class("account-rail-list");
        let update = self.update_rail_row();
        if let Some(row) = &update {
            edge_marked(row);
            list.append(row);
        }
        let refresh = self.refresh_rail_row(sender);
        if let Some(row) = &refresh {
            edge_marked(row);
            list.append(row);
        }
        // On its own glass the mode has a button to end it.
        let holo = (self.holo_shown && !self.glass).then(holo_row);
        if let Some(row) = &holo {
            edge_marked(row);
            super::settings_menu::hang_settings_menu(row, super::settings_menu::OwnPage::Holo, sender);
            list.append(row);
        }
        let row = self.footer_row("emblem-system-symbolic", &i18n("Settings"), true);
        edge_marked(&row);
        list.append(&row);
        let holo = holo.map(|row| row.downgrade());
        let update = update.map(|row| row.downgrade());
        let refresh = refresh.map(|row| row.downgrade());
        let shift = crate::ui::shift_presses(&list);
        let s = sender.clone();
        list.connect_row_activated(move |list, row| {
            if refresh.as_ref().and_then(|r| r.upgrade()).as_ref() == Some(row) {
                let _ = s.output(SidebarOutput::RefreshRequested);
                return;
            }
            let is_holo = holo.as_ref().and_then(|r| r.upgrade()).as_ref() == Some(row);
            if is_holo && shift.take() {
                let _ = s.output(SidebarOutput::HoloSlowly);
                return;
            }
            let action = if update.as_ref().and_then(|r| r.upgrade()).as_ref() == Some(row) {
                "win.updates"
            } else if is_holo {
                "app.holo-mode"
            } else {
                "win.accounts"
            };
            let _ = list.activate_action(action, None);
        });
        rail.append(&list);
    }

    /// The Outbox, while anything waits in it: an icon with its count.
    fn build_rail_outbox(&mut self, rail: &gtk::Box, sender: &ComponentSender<Self>) {
        if self.outbox_count == 0 {
            return;
        }
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::Single);
        list.add_css_class("navigation-sidebar");
        list.add_css_class("account-rail-list");
        let img = gtk::Image::from_icon_name("mail-send-symbolic");
        img.add_css_class("folder-icon");
        pin_icon_size(&img);
        let (overlay, badge) = with_unread_overlay(&img, self.outbox_count);
        badge.add_css_class("outbox-count");
        self.rail_outbox_badge = Some(badge);
        let row = rail_row(&overlay, &i18n("Outbox"));
        list.append(&row);
        let s = sender.clone();
        let quiet = self.quiet.clone();
        list.connect_row_selected(move |list, row| {
            if !quiet.get() && !super::picks::stray_focus(list, row) && row.is_some() {
                s.input(SidebarInput::OutboxRowSelected);
            }
        });
        rail.append(&list);
        self.outbox_list = Some(list);
    }

    /// Keep the strip's counts current between rebuilds.
    pub(super) fn update_rail_badges(&self, folders: &HashMap<(u32, u32), u32>, unified: u32) {
        self.update_rail_list_badges(folders);
        if let Some(badge) = &self.rail_unified_badge {
            badge.set_text(&unified.to_string());
            badge.set_visible(unified > 0);
        }
        for section in &self.sections {
            let Some(badge) = self.rail_badges.get(&section.account.id) else {
                continue;
            };
            let n = section
                .folders
                .iter()
                .find(|f| f.kind == FolderKind::Inbox)
                .and_then(|f| folders.get(&(section.account.id, f.id)))
                .copied()
                .unwrap_or(0);
            badge.set_text(&n.to_string());
            badge.set_visible(n > 0);
        }
    }

    /// Whether only one account's section is drawn, and which: the rail
    /// lists the account it has picked, and no other.
    pub(super) fn rail_account(&self) -> Option<u32> {
        match self.rail_scope {
            RailScope::Account(id) if self.account_rail => Some(id),
            _ => None,
        }
    }

    /// Whether the unified views are drawn: always without the rail, and
    /// with it while it has them picked.
    pub(super) fn unified_listed(&self) -> bool {
        !self.account_rail || self.rail_scope == RailScope::Unified
    }
}

/// Holo Mode's item: an icon as gray as the others, until the pointer
/// is on it.
fn holo_row() -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    let hbox = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    hbox.add_css_class("folder-row");
    hbox.set_halign(gtk::Align::Center);
    hbox.append(&super::holo_icon::holo_icon(&row));
    row.set_child(Some(&hbox));
    super::holo_label::hang_holo_label(&row);
    row
}

/// The unified views' button: the Inboxes icon on a disc the size of the
/// accounts', in the accent color (see `.rail-unified-circle`).
fn unified_circle() -> gtk::Box {
    let circle = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    circle.add_css_class("account-circle");
    circle.add_css_class("rail-unified-circle");
    circle.set_size_request(RAIL_CIRCLE, RAIL_CIRCLE);
    circle.set_hexpand(false);
    circle.set_vexpand(false);
    let img = gtk::Image::from_icon_name(FolderKind::Inbox.icon());
    pin_icon_size(&img);
    img.set_hexpand(true);
    img.set_halign(gtk::Align::Center);
    img.set_valign(gtk::Align::Center);
    circle.append(&img);
    circle
}

/// An account's inbox unread count, for its circle.
fn inbox_unread(section: &SectionData) -> u32 {
    section
        .folders
        .iter()
        .find(|f| f.kind == FolderKind::Inbox)
        .map_or(0, |f| f.unread)
}

/// One item of the strip: its icon or circle centred, its name as the
/// tooltip.
fn rail_row(child: &impl IsA<gtk::Widget>, tip: &str) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.add_css_class("account-rail-row");
    child.set_halign(gtk::Align::Center);
    child.set_valign(gtk::Align::Center);
    row.set_child(Some(child));
    row.set_tooltip_text(Some(tip));
    edge_marked(&row);
    row
}

/// Give a strip item the marker at the window's edge that shows the item
/// on screen, in place of a highlight behind it: a bar that grows out of
/// the edge, short under the pointer and long while the item is picked
/// (see `.rail-edge-marker`).
pub(super) fn edge_marked(row: &gtk::ListBoxRow) {
    let Some(child) = row.child() else { return };
    row.set_child(None::<&gtk::Widget>);
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&child));
    let marker = gtk::Box::new(gtk::Orientation::Vertical, 0);
    marker.add_css_class("rail-edge-marker");
    marker.set_halign(gtk::Align::Start);
    marker.set_valign(gtk::Align::Center);
    marker.set_can_target(false);
    overlay.add_overlay(&marker);
    row.set_child(Some(&overlay));
    if let Some(tip) = row.tooltip_text() {
        hover_label(row, &tip);
    }
}

/// Name a strip item beside it the moment the pointer is on it, in place
/// of a tooltip's wait: the strip is icons alone, read by pointing along
/// it. The first line is the name, any after it (an address) dimmer.
fn hover_label(row: &gtk::ListBoxRow, tip: &str) {
    row.set_has_tooltip(false);
    row.update_property(&[gtk::accessible::Property::Label(tip)]);
    let mut lines = tip.lines();
    let body = label_body();
    if let Some(name) = lines.next() {
        let label = gtk::Label::new(Some(name));
        // Bold, at the size of the address under it.
        label.add_css_class("caption-heading");
        label.set_halign(gtk::Align::Start);
        body.append(&label);
    }
    for line in lines {
        let label = gtk::Label::new(Some(line));
        label.add_css_class("dim-label");
        label.add_css_class("caption");
        label.set_halign(gtk::Align::Start);
        // Refresh's says in a sentence or two why it is orange; an address
        // stays on its line.
        if line.contains(' ') {
            label.set_xalign(0.0);
            label.set_wrap(true);
            label.set_max_width_chars(40);
        }
        body.append(&label);
    }
    hang_label(row, &body, draw_hover_shape, false, |pop| pop.popdown());
}

/// What the text of a hover label goes in, with the room its shape needs.
pub(super) fn label_body() -> gtk::Box {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.set_valign(gtk::Align::Center);
    let pad = LABEL_SHADOW as i32;
    body.set_margin_start(pad + LABEL_ARROW_DEPTH as i32 + 10);
    body.set_margin_end(pad + 10);
    body.set_margin_top(pad + 6);
    body.set_margin_bottom(pad + 6);
    body
}

/// Show `body` beside `row` while the pointer is on it, over the bubble that
/// `draw` draws. `leave` is to take it away once the pointer has left.
/// `stays` leaves it there on a click, which otherwise puts it away.
pub(super) fn hang_label(
    row: &gtk::ListBoxRow,
    body: &gtk::Box,
    draw: impl Fn(&gtk::DrawingArea, &gtk::cairo::Context, i32, i32) + 'static,
    stays: bool,
    leave: impl Fn(&gtk::Popover) + 'static,
) -> (gtk::Popover, gtk::DrawingArea) {
    // GTK's own arrow has a fixed size, larger than this wants: the bubble
    // and a smaller arrow are drawn as one shape behind the text.
    let shape = gtk::DrawingArea::new();
    shape.add_css_class("rail-hover-shape");
    shape.set_draw_func(draw);
    let content = gtk::Overlay::new();
    content.set_child(Some(&shape));
    content.add_overlay(body);
    content.set_measure_overlay(body, true);
    let pop = gtk::Popover::new();
    pop.add_css_class("rail-hover-label");
    pop.set_has_arrow(false);
    pop.set_child(Some(&content));
    pop.set_position(gtk::PositionType::Right);
    // Shown and hidden by the pointer alone: it takes no grab, no focus
    // and no clicks, so the strip under it works as ever.
    pop.set_autohide(false);
    pop.set_can_focus(false);
    pop.set_can_target(false);
    pop.set_parent(row);
    // can_target alone leaves the popover's surface taking the pointer,
    // and it reaches back over the row (the arrow's air, the shadow's
    // room): the row would see the pointer leave, hide the label, see it
    // come back and show it, over and over. An empty input region lets
    // the pointer through to the strip. GTK sets the region itself at
    // each layout, so it is cleared again after GTK's own handler.
    pop.connect_realize(|p| {
        if let Some(surface) = p.surface() {
            surface.connect_layout(|surface, _, _| {
                surface.set_input_region(&gtk::cairo::Region::create());
            });
        }
    });
    // Shown on a move over the item, not on GTK's enter: GTK also makes up
    // an enter of its own, with no move behind it, when a dialog lets go of
    // the pointer or the window comes back to the front, and that one can
    // name an item the pointer is nowhere near, with no leave to follow.
    // A press puts the label away until the pointer has left the item.
    let put_away = std::rc::Rc::new(std::cell::Cell::new(false));
    let motion = gtk::EventControllerMotion::new();
    let p = pop.clone();
    let r = row.downgrade();
    let away = put_away.clone();
    motion.connect_motion(move |_, _, _| {
        if p.is_visible() || away.get() {
            return;
        }
        let Some(row) = r.upgrade() else {
            return;
        };
        // Not over the item's own menu.
        if menu_open(&row, &p) {
            return;
        }
        // At the circle or icon itself, not the row's far edge: the arrow
        // all but touches it.
        p.set_pointing_to(item_bounds(&row).as_ref());
        p.popup();
    });
    let p = pop.clone();
    let away = put_away.clone();
    motion.connect_leave(move |_| {
        away.set(false);
        leave(&p);
    });
    row.add_controller(motion);
    // Any press on the item puts the label away: a pick moves on, and a
    // right click or a hold opens the item's menu, which the label would
    // sit on top of.
    let press = gtk::GestureClick::new();
    press.set_button(0);
    press.set_propagation_phase(gtk::PropagationPhase::Capture);
    let p = pop.clone();
    press.connect_pressed(move |press, _, _, _| {
        if stays && press.current_button() == gtk::gdk::BUTTON_PRIMARY {
            return;
        }
        put_away.set(true);
        p.popdown();
    });
    row.add_controller(press);
    // The strip is rebuilt under the pointer (a pick, a count): the label
    // goes with the row it named.
    let p = pop.clone();
    row.connect_unmap(move |_| p.popdown());
    let p = pop.clone();
    row.connect_destroy(move |_| p.unparent());
    (pop, shape)
}

/// Where a menu on a strip item (`row`, a strip row) points: its arrow's
/// tip where the hover label's is, [`LABEL_TIP_GAP`] from the circle or
/// icon and level with its middle. GTK puts the tip on the edge of this.
pub(super) fn item_rect(row: &gtk::Widget) -> Option<gtk::gdk::Rectangle> {
    let overlay = row.first_child().filter(|c| c.is::<gtk::Overlay>()).or_else(|| {
        row.downcast_ref::<gtk::ListBoxRow>()
            .and_then(|r| r.child())
            .filter(|c| c.is::<gtk::Overlay>())
    })?;
    let item = overlay.downcast_ref::<gtk::Overlay>()?.child()?;
    let b = item.compute_bounds(row)?;
    // GTK draws its arrow's tip a pixel inside the edge it points from,
    // where the label's own drawing reaches the gap in full.
    let gap = LABEL_TIP_GAP + 1.0;
    Some(gtk::gdk::Rectangle::new(
        (b.x() - gap) as i32,
        b.y() as i32,
        (b.width() + 2.0 * gap).ceil() as i32,
        b.height().ceil() as i32,
    ))
}

/// Whether a menu of the row's, any popover besides its hover `label`, is
/// open.
fn menu_open(row: &gtk::ListBoxRow, label: &gtk::Popover) -> bool {
    let mut child = row.first_child();
    while let Some(c) = child {
        if c.is::<gtk::Popover>() && c != *label.upcast_ref::<gtk::Widget>() && c.is_visible() {
            return true;
        }
        child = c.next_sibling();
    }
    false
}

/// How far the hover label's arrow reaches out of it, and how tall it is
/// where it meets it.
const LABEL_ARROW_DEPTH: f64 = 7.0;
const LABEL_ARROW_HEIGHT: f64 = 14.0;
/// How far the hover label's arrow tip, and a strip item's menu's, stands
/// from the circle or icon.
const LABEL_TIP_GAP: f32 = 5.0;
/// Room left round the hover label for its shadow.
const LABEL_SHADOW: f64 = 4.0;

/// The hover label's bubble and arrow, one outline: filled in the popover
/// ground (the shape's own CSS color) and edged in the popover's text color,
/// faint, as a popover's border is, over a soft shadow a pixel lower.
/// The shadow is drawn here rather than by a CSS drop-shadow filter, which
/// GTK only has from 4.20.
pub(super) fn draw_hover_shape(area: &gtk::DrawingArea, cr: &gtk::cairo::Context, w: i32, h: i32) {
    use std::f64::consts::{FRAC_PI_2, PI};
    let (w, h) = (f64::from(w), f64::from(h));
    // Half a pixel in, so the 1px edge falls on whole pixels.
    let pad = LABEL_SHADOW + 0.5;
    let (tip, top, right, bottom) = (pad, pad, w - pad, h - pad);
    let left = tip + LABEL_ARROW_DEPTH;
    let r = 6.0_f64.min((bottom - top) / 2.0);
    let mid = h / 2.0;
    let half = LABEL_ARROW_HEIGHT / 2.0;
    let trace = |dy: f64| {
        cr.new_path();
        cr.move_to(left, mid - half + dy);
        cr.line_to(tip, mid + dy);
        cr.line_to(left, mid + half + dy);
        cr.arc_negative(left + r, bottom - r + dy, r, PI, FRAC_PI_2);
        cr.arc_negative(right - r, bottom - r + dy, r, FRAC_PI_2, 0.0);
        cr.arc_negative(right - r, top + r + dy, r, 0.0, -FRAC_PI_2);
        cr.arc_negative(left + r, top + r + dy, r, -FRAC_PI_2, -PI);
        cr.close_path();
    };
    // Widening strokes of a faint black, stacked: darkest at the edge and
    // fading out over LABEL_SHADOW pixels. Half as strong on a light
    // ground, where the same black reads heavier.
    trace(1.0);
    let shade = if adw::StyleManager::default().is_dark() {
        0.04
    } else {
        0.02
    };
    cr.set_source_rgba(0.0, 0.0, 0.0, shade);
    for i in (1..=LABEL_SHADOW as i32).rev() {
        cr.set_line_width(2.0 * f64::from(i));
        let _ = cr.stroke_preserve();
    }
    trace(0.0);
    let fill = area.color();
    cr.set_source_rgba(
        f64::from(fill.red()),
        f64::from(fill.green()),
        f64::from(fill.blue()),
        f64::from(fill.alpha()),
    );
    let _ = cr.fill_preserve();
    let edge = area
        .ancestor(gtk::Popover::static_type())
        .map_or_else(|| area.color(), |p| p.color());
    cr.set_source_rgba(
        f64::from(edge.red()),
        f64::from(edge.green()),
        f64::from(edge.blue()),
        f64::from(edge.alpha()) * 0.15,
    );
    cr.set_line_width(1.0);
    let _ = cr.stroke();
}

/// Where a strip item's circle or icon lies in its row, with a little air
/// either side for the hover label's arrow: the child the edge marker's
/// overlay holds.
fn item_bounds(row: &gtk::ListBoxRow) -> Option<gtk::gdk::Rectangle> {
    let overlay = row.child().and_downcast::<gtk::Overlay>()?;
    let item = overlay.child()?;
    let b = item.compute_bounds(row)?;
    // LABEL_TIP_GAP from the circle, less the shadow's room the arrow
    // stands in.
    let gap = LABEL_TIP_GAP - LABEL_SHADOW as f32;
    Some(gtk::gdk::Rectangle::new(
        (b.x() - gap) as i32,
        b.y() as i32,
        (b.width() + 2.0 * gap).ceil() as i32,
        b.height().ceil() as i32,
    ))
}
