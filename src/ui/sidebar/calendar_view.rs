//! The calendar's and the attachments gallery's own sidebars beside the
//! account rail: while one is open the sidebar shows its search and its
//! panel, with its buttons or status at the foot, in place of the mail.
//! The calendar's is its list of calendars (see `calendar_page::side`),
//! the gallery's its footer's controls (see `attachments_gallery::side`),
//! each handed over once. Without the rail, the calendar keeps its
//! Calendars popover and the gallery its footer.
//!
//! The calendar gives each instance a list of its own; the gallery's
//! controls and the modules' searches are single widgets lent to both, and
//! only the instance on screen (`holds_modules`) puts them in its boxes:
//! the docked sidebar, or the peek panel while it is open over the rail.

use super::*;

impl Sidebar {
    /// The calendar page's list for this sidebar, and its foot.
    pub(crate) fn set_calendar_panel(&mut self, list: gtk::Widget, foot: gtk::Widget) {
        self.calendar_list = Some(list);
        self.calendar_foot = Some(foot);
    }

    /// A module's search, for the top of its sidebar.
    pub(crate) fn set_module_search(&mut self, sel: Sel, search: gtk::Widget) {
        self.module_search.retain(|(s, _)| *s != sel);
        self.module_search.push((sel, search));
    }

    /// Put a module's search at the top of `container`, in place of a
    /// heading.
    pub(super) fn place_module_search(&self, sel: &Sel, container: &gtk::Box) {
        if !self.holds_modules {
            return;
        }
        let Some((_, search)) = self.module_search.iter().find(|(s, _)| s == sel) else {
            return;
        };
        if let Some(parent) = search.parent().and_downcast::<gtk::Box>() {
            parent.remove(search);
        }
        container.prepend(search);
    }

    /// The gallery's controls for this sidebar, and its foot.
    pub(crate) fn set_attachments_panel(&mut self, list: gtk::Widget, foot: gtk::Widget) {
        self.attachments_panel = Some(list);
        self.attachments_foot = Some(foot);
    }

    /// The app says whether this instance is the one on screen. Taking the
    /// lent widgets over means drawing the module again; the peek panel
    /// also only shows the gallery's panel while it holds its controls.
    pub(super) fn on_hold_modules(
        &mut self,
        on: bool,
        widgets: &SidebarWidgets,
        sender: &ComponentSender<Self>,
    ) {
        if self.holds_modules == on {
            return;
        }
        self.holds_modules = on;
        let shown = self.panel_shown();
        let want = if self.account_rail {
            self.wanted_panel()
        } else {
            shown.clone()
        };
        if want != shown {
            self.set_panel_shown(want);
            self.rebuild(widgets, sender);
        } else if on && (shown.is_some() || self.contacts_view) {
            self.rebuild(widgets, sender);
        }
    }

    /// The panel the view asks for, when this instance can show it.
    fn wanted_panel(&self) -> Option<Sel> {
        [Sel::Calendar, Sel::Attachments]
            .into_iter()
            .find(|sel| self.selected == *sel && self.panel_of(sel).is_some())
    }

    /// After every message: swap the sidebar to the calendar's or the
    /// gallery's panel when the view moved into one, and back to the mail
    /// when it moved out.
    pub(super) fn follow_panel_views(
        &mut self,
        was: &Sel,
        widgets: &SidebarWidgets,
        sender: &ComponentSender<Self>,
    ) {
        let shown = self.panel_shown();
        let want = self.wanted_panel();
        if shown == want {
            return;
        }
        // Into a panel from the mail, or straight from the other panel (the
        // rail's Calendars button with the gallery open). A panel left for
        // the mail by a rail pick keeps the view's selection until the
        // mail's row takes it: no new move, so it is not entered again.
        let moved = *was != self.selected || shown.is_some();
        if self.account_rail && want.is_some() && moved {
            if was.rail_scope() == Some(self.rail_scope) {
                self.rail_last.insert(self.rail_scope, was.clone());
            }
            self.set_panel_shown(want);
            self.rebuild(widgets, sender);
        } else if shown.is_some() {
            self.set_panel_shown(None);
            self.rebuild(widgets, sender);
        }
    }

    /// Which panel the sidebar shows, if any.
    pub(super) fn panel_shown(&self) -> Option<Sel> {
        if self.calendar_view {
            Some(Sel::Calendar)
        } else if self.attachments_view {
            Some(Sel::Attachments)
        } else {
            None
        }
    }

    pub(super) fn set_panel_shown(&mut self, sel: Option<Sel>) {
        self.calendar_view = sel == Some(Sel::Calendar);
        self.attachments_view = sel == Some(Sel::Attachments);
    }

    /// A view's panel and its foot, when it has been handed one. The
    /// peek panel has the gallery's only while it holds them: closed, or
    /// on a phone, where the gallery keeps its own footer, it lists the
    /// mail. The docked sidebar keeps its view under the open peek.
    pub(super) fn panel_of(&self, sel: &Sel) -> Option<(&gtk::Widget, Option<&gtk::Widget>)> {
        match sel {
            Sel::Calendar => Some((self.calendar_list.as_ref()?, self.calendar_foot.as_ref())),
            Sel::Attachments if self.mirror && !self.holds_modules => None,
            Sel::Attachments => Some((
                self.attachments_panel.as_ref()?,
                self.attachments_foot.as_ref(),
            )),
            _ => None,
        }
    }

    /// The sidebar while the calendar or the gallery is open: its search,
    /// its panel, and the panel's foot.
    pub(super) fn build_panel_view(&mut self, container: &gtk::Box, footer: &gtk::Box) {
        let Some(sel) = self.panel_shown() else {
            return;
        };
        self.place_module_search(&sel, container);
        let Some((panel, foot)) = self.panel_of(&sel) else {
            return;
        };
        // The gallery's controls stay where they are while the other
        // instance is the one on screen.
        if sel == Sel::Attachments && !self.holds_modules {
            return;
        }
        for (w, into) in [(Some(panel), container), (foot, footer)] {
            let Some(w) = w else { continue };
            if let Some(parent) = w.parent().and_downcast::<gtk::Box>() {
                parent.remove(w);
            }
            into.append(w);
        }
    }
}
