//! Each category page is built the first time it is shown, not when the
//! window is: building all of them was most of the wait for Settings to
//! open, and most visits look at one or two.

use super::*;

/// The category pages the window builds itself, in sidebar order.
const OWN_PAGES: [&str; 13] = [
    "general",
    "appearance",
    "focus",
    "sidebar",
    "list",
    "conversations",
    "reading",
    "composing",
    "privacy",
    "assistants",
    "datetime",
    "system",
    "backup",
];

impl Preferences {
    /// Build the page `id` if it has not been yet: one of the window's own
    /// pages, or one of the hosted components. The accounts pages are
    /// `ensure_accounts`'s.
    pub(super) fn ensure_page(&mut self, id: &str) {
        match id {
            "openpgp" => return self.ensure_pgp(),
            "cloud" => return self.ensure_cloud(),
            "translation" => return self.ensure_translation(),
            "calendar" => return self.ensure_calendar(),
            "contacts" => return self.ensure_contacts(),
            _ => {}
        }
        if self.page_built(id) {
            return;
        }
        let (Some(view), Some(init), Some(stack)) = (
            self.view_sender.clone(),
            self.init.take(),
            self.panels_stack.clone(),
        ) else {
            return;
        };
        let t = std::time::Instant::now();
        let sender = view.inner.clone();
        // Setting the saved values fires the rows' handlers as a change by
        // hand would: not reported (see `ViewSender`).
        let ready = view.ready.replace(false);
        let page: adw::PreferencesPage = match id {
            "general" => {
                let p = GeneralPage::build(self, &view);
                self.init_general_page(&p, &init);
                let page = p.page.clone();
                self.general = Some(p);
                page
            }
            "appearance" => {
                let p = AppearancePage::build(&view);
                self.init_appearance_page(&p, &init, &sender);
                let page = p.page.clone();
                self.appearance = Some(p);
                page
            }
            "focus" => {
                let p = FocusPage::build(self, &view);
                let page = p.page.clone();
                self.focus_mode = Some(p);
                page
            }
            "holo" => {
                let p = HoloPage::build(self, &view);
                let page = p.page.clone();
                self.holo_page = Some(p);
                page
            }
            "sidebar" => {
                let p = SidebarPage::build(self, &view);
                self.init_sidebar_page(&p, &init);
                let page = p.page.clone();
                self.sidebar = Some(p);
                page
            }
            "list" => {
                let p = ListPage::build(self, &view);
                self.init_list_page(&p, &init, &sender);
                let page = p.page.clone();
                self.list = Some(p);
                page
            }
            "conversations" => {
                let p = ConversationsPage::build(self, &view);
                self.init_conversations_page(&p, &init);
                let page = p.page.clone();
                self.conversations = Some(p);
                page
            }
            "reading" => {
                let p = ReadingPage::build(&view);
                self.init_reading_page(&p, &init);
                let page = p.page.clone();
                self.reading = Some(p);
                page
            }
            "composing" => {
                let p = ComposingPage::build(&view);
                self.init_composing_page(&p, &init, &sender);
                let page = p.page.clone();
                self.composing = Some(p);
                page
            }
            "privacy" => {
                let p = PrivacyPage::build(&view);
                self.init_privacy_page(&p, &init);
                let page = p.page.clone();
                self.privacy = Some(p);
                page
            }
            "assistants" => {
                let p = AssistantsPage::build(self, &view);
                let page = p.page.clone();
                self.assistants = Some(p);
                page
            }
            "datetime" => {
                let p = DateTimePage::build(&view);
                self.init_datetime_page(&p, &init);
                let page = p.page.clone();
                self.datetime = Some(p);
                page
            }
            "system" => {
                let p = SystemPage::build(self, &view);
                self.init_system_page(&p, &init, &sender);
                let page = p.page.clone();
                self.system = Some(p);
                page
            }
            "backup" => {
                let p = BackupPage::build(&view);
                let page = p.page.clone();
                self.backup = Some(p);
                page
            }
            _ => {
                view.ready.set(ready);
                self.init = Some(init);
                return;
            }
        };
        view.ready.set(ready);
        self.init = Some(init);
        // In the stack hidden, until `show_only` shows it.
        page.set_visible(false);
        stack.add_named(&page, Some(id));
        if id == "sidebar" {
            // Its Footer group has the Calendars and Contacts pages' first
            // switches, which only those pages' own report.
            self.ensure_calendar();
            self.ensure_contacts();
            self.bind_footer_switches();
        }
        tracing::debug!("settings window: {id} page built in {:?}", t.elapsed());
    }

    fn page_built(&self, id: &str) -> bool {
        match id {
            "general" => self.general.is_some(),
            "appearance" => self.appearance.is_some(),
            "focus" => self.focus_mode.is_some(),
            "sidebar" => self.sidebar.is_some(),
            "list" => self.list.is_some(),
            "conversations" => self.conversations.is_some(),
            "reading" => self.reading.is_some(),
            "composing" => self.composing.is_some(),
            "privacy" => self.privacy.is_some(),
            "assistants" => self.assistants.is_some(),
            "datetime" => self.datetime.is_some(),
            "system" => self.system.is_some(),
            "backup" => self.backup.is_some(),
            _ => false,
        }
    }

    /// Every page but the accounts ones, for the settings search, which
    /// looks through them all.
    pub(super) fn ensure_all_pages(&mut self) {
        for id in OWN_PAGES {
            self.ensure_page(id);
        }
        for id in ["openpgp", "cloud", "translation", "calendar", "contacts"] {
            self.ensure_page(id);
        }
    }
}

/// Show the page `name` and hide every other. A page the stack merely
/// does not show is still styled: each time the window was shown, GTK
/// worked out the style of every row of every page, which was most of
/// the wait for Settings to appear. A hidden one it skips.
pub(super) fn show_only(stack: &gtk::Stack, name: &str) {
    let Some(shown) = stack.child_by_name(name) else {
        return;
    };
    shown.set_visible(true);
    stack.set_visible_child(&shown);
    let mut child = stack.first_child();
    while let Some(c) = child {
        child = c.next_sibling();
        if c != shown {
            c.set_visible(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_own_page_is_a_sidebar_page() {
        for id in OWN_PAGES {
            assert!(
                side_page(id).is_some_and(|p| !p.accounts),
                "{id} is not one of the window's own sidebar pages"
            );
        }
    }
}
