//! Contacts' own sidebar beside the account rail: while Contacts is open
//! the sidebar lists its address books and groups in place of the mail, and
//! a circle of the rail goes back. Without the rail, Contacts is a row of
//! the mail's sidebar instead (see `placed_rows`).

use super::types::UnifiedRow;
use super::*;

impl Sel {
    /// Whether this is Contacts: every contact, or a book or group.
    pub(super) fn is_contacts(&self) -> bool {
        matches!(self, Sel::Contacts | Sel::ContactScope(_))
    }
}

impl Sidebar {
    /// What Contacts opens on: the book or group its page last showed.
    pub(super) fn contacts_sel(&self) -> Sel {
        match self.contact_tree.as_ref().map(|t| &t.scope) {
            Some(crate::ui::contacts_page::ContactScope::All) | None => Sel::Contacts,
            Some(scope) => Sel::ContactScope(scope.clone()),
        }
    }

    /// After every message: swap the sidebar to the address books when the
    /// view moved into Contacts, and back to the mail when it moved out.
    /// `was` is the selection before the message.
    pub(super) fn follow_contacts_view(
        &mut self,
        was: &Sel,
        widgets: &SidebarWidgets,
        sender: &ComponentSender<Self>,
    ) {
        let entering = self.account_rail
            && !self.contacts_view
            && self.selected.is_contacts()
            && !was.is_contacts()
            && self.contacts_in_footer();
        if entering {
            // The rail goes back to the view that was open under it.
            if self.account_rail && was.rail_scope() == Some(self.rail_scope) {
                self.rail_last.insert(self.rail_scope, was.clone());
            }
            self.contacts_view = true;
            self.rebuild(widgets, sender);
        } else if self.contacts_view && !self.selected.is_contacts() {
            self.contacts_view = false;
            self.rebuild(widgets, sender);
        }
    }

    /// Back to the mail from Contacts, the calendar or the gallery, the rail's
    /// item `scope` picked. The mail is listed first, so the row's own
    /// handler can take the pick up and tell the app.
    pub(super) fn leave_module(
        &mut self,
        scope: RailScope,
        widgets: &SidebarWidgets,
        sender: &ComponentSender<Self>,
    ) {
        self.rail_scope = scope;
        self.rail_pending = Some(scope);
        let target = self
            .rail_last
            .get(&scope)
            .filter(|sel| self.rail_sel_listed(sel))
            .cloned()
            .or_else(|| self.rail_default(scope));
        tracing::debug!("sidebar: back to the mail, {target:?} (mirror={})", self.mirror);
        self.contacts_view = false;
        self.set_panel_shown(None);
        self.rebuild(widgets, sender);
        if self.mirror {
            return;
        }
        if let Some(sel) = target {
            self.quiet.set(false);
            self.select_sel(sel);
        }
    }

    /// The sidebar while Contacts is open: Contacts and its books.
    pub(super) fn build_contacts_view(
        &mut self,
        container: &gtk::Box,
        sections: &[SectionData],
        sender: &ComponentSender<Self>,
    ) {
        self.build_unified_run(container, &[UnifiedRow::Contacts], sections, sender);
        let Some(kw) = self.kind_widgets.get(&UnifiedRow::Contacts) else {
            return;
        };
        let header = kw.header.clone();
        // The search's button takes the unseen chevron's spot.
        if let Some(room) = kw.chevron.as_ref().and_then(|c| c.parent()) {
            self.lay_search_button(&Sel::Contacts, &header, &room);
        }
        // The search slides down between the heading and the books.
        let heading = header.parent().unwrap_or_else(|| header.upcast());
        self.place_module_search(&Sel::Contacts, container, Some(&heading));
    }

    /// The footer's (or the rail's) Contacts button: Contacts, on the book
    /// it last showed.
    pub(super) fn on_contacts_footer_clicked(&mut self, sender: ComponentSender<Self>) {
        if self.selected.is_contacts() {
            return;
        }
        let sel = self.contacts_sel();
        self.selected = sel.clone();
        self.clear_other_selections(sel);
        let _ = sender.output(SidebarOutput::ContactsClicked);
    }
}
