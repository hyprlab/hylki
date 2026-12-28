//! The category sidebar (#141): its pages, showing one, and asking before
//! an open editor is left.

use super::*;

/// One sidebar entry (#141): the stack child it shows, and whether that
/// child lives in the accounts component (whose own stack then switches).
pub(super) struct SidePage {
    pub(super) id: &'static str,
    pub(super) title: &'static str,
    pub(super) icon: &'static str,
    pub(super) accounts: bool,
}

/// The sidebar, section by section.
pub(super) const SIDE_PAGES: &[(&str, &[SidePage])] = &[
    (
        i18n_noop("Accounts"),
        &[
            SidePage {
                id: "accounts",
                title: i18n_noop("Accounts"),
                icon: "avatar-default-symbolic",
                accounts: true,
            },
            SidePage {
                id: "tags",
                title: i18n_noop("Tags"),
                icon: "tag-outline-symbolic",
                accounts: true,
            },
            SidePage {
                id: "filters",
                title: i18n_noop("Filters"),
                icon: "filter-symbolic",
                accounts: true,
            },
            SidePage {
                id: "smart",
                title: i18n_noop("Smart Folders"),
                icon: "folder-saved-search-symbolic",
                accounts: true,
            },
            SidePage {
                id: "senders",
                title: i18n_noop("Senders"),
                icon: "contact-new-symbolic",
                accounts: true,
            },
            SidePage {
                id: "openpgp",
                title: i18n_noop("Encryption"),
                icon: "channel-secure-symbolic",
                accounts: false,
            },
            SidePage {
                id: "cloud",
                title: i18n_noop("Cloud Storage"),
                icon: "cloud-symbolic",
                accounts: false,
            },
            SidePage {
                id: "translation",
                title: i18n_noop("Translation"),
                icon: "translate-symbolic",
                accounts: false,
            },
            SidePage {
                id: "contacts",
                title: i18n_noop("Contacts"),
                icon: "x-office-address-book-symbolic",
                accounts: false,
            },
            SidePage {
                id: "calendar",
                title: i18n_noop("Calendars"),
                icon: "x-office-calendar-symbolic",
                accounts: false,
            },
        ],
    ),
    (
        i18n_noop("Settings"),
        &[
            SidePage {
                id: "general",
                title: i18n_noop("General"),
                icon: "puzzle-piece-symbolic",
                accounts: false,
            },
            SidePage {
                id: "appearance",
                title: i18n_noop("Appearance"),
                icon: "preferences-desktop-appearance-symbolic",
                accounts: false,
            },
            SidePage {
                id: "focus",
                title: i18n_noop("Focus Mode"),
                icon: "eye-open-negative-filled-symbolic",
                accounts: false,
            },
            SidePage {
                id: "holo",
                title: i18n_noop("Holo Mode"),
                icon: "hylki-holo-symbolic",
                accounts: false,
            },
            SidePage {
                id: "sidebar",
                title: i18n_noop("Sidebar"),
                icon: "sidebar-show-symbolic",
                accounts: false,
            },
            SidePage {
                id: "list",
                title: i18n_noop("Message List"),
                icon: "view-list-bullet-symbolic",
                accounts: false,
            },
            SidePage {
                id: "conversations",
                title: i18n_noop("Conversations"),
                icon: "chat-bubbles-text-symbolic",
                accounts: false,
            },
            SidePage {
                id: "reading",
                title: i18n_noop("Reading"),
                icon: "hylki-mail-read-symbolic",
                accounts: false,
            },
            SidePage {
                id: "composing",
                title: i18n_noop("Composing"),
                icon: "document-edit-symbolic",
                accounts: false,
            },
            SidePage {
                id: "privacy",
                title: i18n_noop("Privacy"),
                icon: "security-high-symbolic",
                accounts: false,
            },
            SidePage {
                id: "assistants",
                title: i18n_noop("MCP"),
                icon: "network-workgroup-symbolic",
                accounts: false,
            },
            SidePage {
                id: "datetime",
                title: i18n_noop("Date and Time"),
                icon: "x-office-calendar-symbolic",
                accounts: false,
            },
            SidePage {
                id: "system",
                title: i18n_noop("System"),
                icon: "applications-system-symbolic",
                accounts: false,
            },
            SidePage {
                id: "backup",
                title: i18n_noop("Backup"),
                icon: "document-save-symbolic",
                accounts: false,
            },
        ],
    ),
];

pub(super) fn side_page(id: &str) -> Option<&'static SidePage> {
    SIDE_PAGES
        .iter()
        .flat_map(|(_, pages)| pages.iter())
        .find(|p| p.id == id)
}

impl Preferences {
    /// Select a sidebar row by page id; the selection handler shows it.
    pub(super) fn select_row(&self, id: &str) {
        let Some(list) = &self.side_list else { return };
        let name = format!("page:{id}");
        let mut i = 0;
        while let Some(row) = list.row_at_index(i) {
            if row.widget_name() == name {
                list.select_row(Some(&row));
                return;
            }
            i += 1;
        }
    }

    /// The sidebar moved away from an open account editor: save, discard,
    /// or stay. Staying puts the selection back on Accounts.
    #[allow(deprecated)] // adw::MessageDialog: AlertDialog would change how it looks
    pub(super) fn ask_to_leave_editor(&self, id: &str, sender: &ComponentSender<Self>) {
        let parent = relm4::main_application().active_window();
        let (heading, body) = match self.editor_page {
            "filters" => (
                i18n("Save the Filter?"),
                i18n("Your changes are lost if you discard them."),
            ),
            "smart" => (
                i18n("Save the Smart Folder?"),
                i18n("Your changes are lost if you discard them."),
            ),
            "tags" => (
                i18n("Save the tag?"),
                i18n("Your changes are lost if you discard them."),
            ),
            "contacts" => (
                i18n("Save the Address Book?"),
                i18n("Your changes are lost if you discard them."),
            ),
            "calendar" => (
                i18n("Save the CalDAV Account?"),
                i18n("Your changes are lost if you discard them."),
            ),
            _ => (
                i18n("Save the Account?"),
                i18n("Your changes are lost if you discard them."),
            ),
        };
        let dialog =
            crate::ui::dialog::message_dialog(parent.as_ref(), Some(&heading), Some(&body));
        dialog.add_response("cancel", &i18n("Cancel"));
        dialog.add_response("discard", &i18n("Discard"));
        dialog.add_response("save", &i18n("Save"));
        dialog.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
        dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("save"));
        dialog.set_close_response("cancel");
        let s = sender.clone();
        let accounts = self.accounts_sender.clone();
        let cloud = self.cloud.as_ref().map(|c| c.sender().clone());
        let contacts = self.contacts.as_ref().map(|c| c.sender().clone());
        let calendar = self.calendar_accounts.clone();
        let editor_page = self.editor_page;
        let id = id.to_string();
        dialog.connect_response(None, move |_, resp| {
            let cloud_editor = editor_page == "cloud";
            let contacts_editor = editor_page == "contacts";
            match resp {
                "save" => {
                    if editor_page == "calendar" {
                        if let Some(c) = &calendar {
                            c.save_clicked();
                        }
                    } else if contacts_editor {
                        if let Some(c) = &contacts {
                            let _ = c
                                .send(crate::ui::contact_sources::ContactSourcesInput::SaveClicked);
                        }
                    } else if cloud_editor {
                        if let Some(c) = &cloud {
                            let _ =
                                c.send(crate::ui::cloud_accounts::CloudAccountsInput::SaveClicked);
                        }
                    } else if let Some(a) = &accounts {
                        let _ = a.send(crate::ui::accounts::AccountsInput::SaveOpenPage);
                    }
                    s.input(PrefInput::LeaveEditorTo(id.clone()));
                }
                "discard" => {
                    if editor_page == "calendar" {
                        if let Some(c) = &calendar {
                            c.close_editor();
                        }
                    } else if contacts_editor {
                        if let Some(c) = &contacts {
                            let _ = c
                                .send(crate::ui::contact_sources::ContactSourcesInput::CloseEditor);
                        }
                    } else if cloud_editor {
                        if let Some(c) = &cloud {
                            let _ =
                                c.send(crate::ui::cloud_accounts::CloudAccountsInput::CloseEditor);
                        }
                    } else if let Some(a) = &accounts {
                        let _ = a.send(crate::ui::accounts::AccountsInput::CloseEditor);
                    }
                    s.input(PrefInput::LeaveEditorTo(id.clone()));
                }
                // Staying: put the selection back on the editor's own page.
                _ => s.input(PrefInput::ShowPageById(editor_home(editor_page).into())),
            }
        });
        dialog.present();
    }

    /// Show a category: the accounts component's page, or one of ours,
    /// built first if this is its first showing.
    pub(super) fn show_page(&mut self, id: &str, sender: &ComponentSender<Self>) {
        let Some(page) = side_page(id) else { return };
        if page.accounts {
            self.ensure_accounts(id, sender);
        } else {
            self.ensure_page(id);
        }
        if let Some(stack) = &self.panels_stack {
            super::lazy::show_only(stack, if page.accounts { "accounts" } else { id });
        }
        if let Some(cp) = &self.content_page {
            cp.set_title(&i18n(page.title));
        }
        if let Some(split) = &self.split {
            if split.is_collapsed() {
                split.set_show_content(true);
            }
        }
    }
}

impl Preferences {
    pub(super) fn on_set_accounts_panel(
        &mut self,
        panel: gtk::Widget,
        accounts: relm4::Sender<crate::ui::accounts::AccountsInput>,
    ) {
        self.ensure_contacts();
        self.ensure_calendar();
        if let Some(page) = self.pending_accounts_page.take() {
            let _ = accounts.send(crate::ui::accounts::AccountsInput::ShowPage(page));
        }
        if let Some(email) = self.pending_account_encryption.take() {
            let _ = accounts.send(crate::ui::accounts::AccountsInput::EditAccountEncryption(
                email,
            ));
        }
        self.accounts_sender = Some(accounts);
        self.host_account_groups(&panel);
    }

    /// Put the accounts panel in its slot, and under its mail accounts the
    /// Contacts and Calendars accounts: their groups on its page, their
    /// pages over its navigation, and an overlay around it for their notes.
    pub(super) fn host_account_groups(&mut self, panel: &gtk::Widget) {
        let Some(slot) = &self.accounts_slot else {
            return;
        };
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(panel));
        slot.set_child(Some(&toasts));
        let Some(nav) = panel
            .downcast_ref::<adw::Bin>()
            .and_then(|bin| bin.child())
            .and_downcast::<adw::NavigationView>()
        else {
            return;
        };
        let Some(page) = mail_accounts_page(&nav) else {
            return;
        };
        let mut groups = Vec::new();
        if let Some(c) = &self.contacts {
            let input = c.sender().clone();
            let group = c
                .state()
                .get_mut()
                .model
                .rehome(nav.clone(), toasts.clone(), input);
            groups.push(group);
        }
        if let Some(a) = &self.calendar_accounts {
            groups.extend(a.rehome(&nav, &toasts));
        }
        for group in &groups {
            page.add(group);
        }
    }

    /// Show category `id`. `again` is a click on the category already
    /// shown, which leaves any page opened over it as a click on another
    /// category would.
    pub(super) fn on_select_page(
        &mut self,
        id: String,
        again: bool,
        sender: ComponentSender<Self>,
    ) {
        // The Contacts and Calendars accounts' pages open over Settings →
        // Accounts.
        if self.contacts_open && !self.editor_open && (again || id != "accounts") {
            // A Contacts page with nothing to save closes on its
            // own, so the window's header comes back for the next.
            if let Some(c) = &self.contacts {
                c.emit(crate::ui::contact_sources::ContactSourcesInput::CloseEditor);
            }
        }
        if self.calendar_open && !self.editor_open && (again || id != "accounts") {
            if let Some(c) = &self.calendar_accounts {
                c.close_editor();
            }
        }
        if self.editor_open && (again || id != editor_home(self.editor_page)) {
            // The accounts panel's editors can tell whether anything
            // was actually changed, and answer with either
            // LeaveEditorTo or LeaveEditorPrompt. The cloud and
            // contacts editors keep no such record, so they are
            // always asked about.
            if matches!(self.editor_page, "cloud" | "contacts" | "calendar") {
                self.ask_to_leave_editor(&id, &sender);
            } else if let Some(accounts) = &self.accounts_sender {
                let _ = accounts.send(crate::ui::accounts::AccountsInput::LeaveRequest(id));
            }
        } else {
            self.show_page(&id, &sender);
            if id == "system" {
                sender.input(PrefInput::NautilusRefresh);
                sender.input(PrefInput::MeasureStorage);
            }
            let _ = sender.output(PrefOutput::PageShown(id));
        }
    }

    pub(super) fn on_reveal_columns(&mut self) {
        self.ensure_page("list");
        self.select_row("list");
        // Once the page is shown and laid out, which the selection
        // sets going, can the group be scrolled to.
        if let Some(group) = self.columns_group.clone() {
            gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(200), move || {
                scroll_to(&group)
            });
        }
    }

    /// System, with Customize Shortcuts opened over it once the page is
    /// shown (#803).
    pub(super) fn on_open_keys_editor(&mut self) {
        self.ensure_page("system");
        self.select_row("system");
        if let Some(row) = self.keys_editor_row.clone() {
            gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(200), move || {
                row.emit_by_name::<()>("activated", &[]);
            });
        }
    }

    pub(super) fn on_leave_editor_to(&mut self, id: String, sender: ComponentSender<Self>) {
        // The row the user clicked is already the selected one — the
        // click selected it before any of this — so re-selecting it
        // emits nothing and the page has to be shown outright.
        self.select_row(&id);
        self.show_page(&id, &sender);
        if id == "system" {
            sender.input(PrefInput::NautilusRefresh);
        }
        let _ = sender.output(PrefOutput::PageShown(id));
    }

    pub(super) fn on_editor_open(&mut self, page: Option<&'static str>) {
        // The accounts panel's word that none of its own pages is up can
        // come after a Contacts or Calendars account's page opened.
        if page.is_none() && (self.contacts_open || self.calendar_open) {
            return;
        }
        self.editor_open = page.is_some();
        self.editor_page = page.unwrap_or("accounts");
        if let Some(header) = &self.host_header {
            header.set_visible(page.is_none());
        }
    }

    pub(super) fn on_calendar_page_open(&mut self, open: bool, form: bool) {
        self.calendar_open = open;
        self.editor_open = form;
        self.editor_page = "calendar";
        if let Some(header) = &self.host_header {
            header.set_visible(!open);
        }
    }

    pub(super) fn on_close_hosted_pages(&mut self) {
        // At once, not by a message: another page may open right after.
        if let Some(c) = &self.contacts {
            c.state().get_mut().model.close_editor();
        }
        if let Some(c) = &self.calendar_accounts {
            c.close_editor();
        }
    }

    pub(super) fn on_cloud_editor_open(&mut self, open: bool) {
        self.editor_open = open;
        self.editor_page = "cloud";
        if let Some(header) = &self.host_header {
            header.set_visible(!open);
        }
    }
}

/// The category an open editor belongs to: the Contacts and Calendars
/// accounts' pages open over Settings → Accounts.
fn editor_home(editor: &'static str) -> &'static str {
    match editor {
        "contacts" | "calendar" => "accounts",
        other => other,
    }
}

/// The mail accounts' page in the accounts panel: its list page holds a
/// stack of the panel's pages (see `ui::accounts`).
fn mail_accounts_page(nav: &adw::NavigationView) -> Option<adw::PreferencesPage> {
    let list = nav.find_page("list")?;
    let view = list.child().and_downcast::<adw::ToolbarView>()?;
    let stack = view.content().and_downcast::<gtk::Stack>()?;
    stack
        .child_by_name("accounts")
        .and_downcast::<adw::PreferencesPage>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn side_pages_have_unique_ids_and_are_found_by_id() {
        let mut ids: Vec<&str> = SIDE_PAGES
            .iter()
            .flat_map(|(_, pages)| pages.iter().map(|p| p.id))
            .collect();
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n, "side page ids must be unique");
        for id in ids {
            assert_eq!(side_page(id).map(|p| p.id), Some(id));
        }
        assert!(side_page("nope").is_none());
    }

    #[test]
    fn the_sidebar_s_icons_lead_to_pages_there_are() {
        use crate::ui::sidebar::OwnPage;
        for page in [OwnPage::Holo, OwnPage::Calendar, OwnPage::Contacts] {
            assert!(side_page(page.id()).is_some(), "{page:?}");
        }
    }
}
