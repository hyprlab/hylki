//! The window's structure at build time: the category sidebar and the
//! search, and the first page shown. The pages that are components of
//! their own (OpenPGP, Cloud Storage, Translation, Calendars, Contacts and
//! the accounts panel) are built when first shown, here too.

use super::*;

impl Preferences {
    /// Settings → Encryption (#133, #759).
    pub(super) fn ensure_pgp(&mut self) {
        if self.pgp_keys.is_some() {
            return;
        }
        let Some(input) = self
            .view_sender
            .as_ref()
            .map(|s| s.inner.input_sender().clone())
        else {
            return;
        };
        let pgp = crate::ui::pgp_keys::PgpKeys::builder()
            .launch(crate::ui::pgp_keys::PgpKeysInit {
                identities: self.identities.clone(),
            })
            .forward(&input, |o| match o {
                crate::ui::pgp_keys::PgpKeysOutput::EditAccount(email) => {
                    PrefInput::EditAccountEncryption(email)
                }
            });
        crate::ui::tight::fit(pgp.widget());
        self.slot("openpgp").set_child(Some(pgp.widget()));
        self.pgp_keys = Some(pgp);
    }

    /// Settings → Cloud Storage (#144).
    pub(super) fn ensure_cloud(&mut self) {
        if self.cloud.is_some() {
            return;
        }
        let Some(input) = self
            .view_sender
            .as_ref()
            .map(|s| s.inner.input_sender().clone())
        else {
            return;
        };
        let cloud = crate::ui::cloud_accounts::CloudAccounts::builder()
            .launch(())
            .forward(&input, |o| match o {
                crate::ui::cloud_accounts::CloudAccountsOutput::EditorOpen(open) => {
                    PrefInput::CloudEditorOpen(open)
                }
            });
        crate::ui::tight::fit(cloud.widget());
        self.slot("cloud").set_child(Some(cloud.widget()));
        self.cloud = Some(cloud);
    }

    /// Settings → Translation (#327).
    pub(super) fn ensure_translation(&mut self) {
        if self.translation_built {
            return;
        }
        self.translation_built = true;
        let page = crate::ui::translation_page::build();
        crate::ui::tight::fit(&page);
        self.slot("translation").set_child(Some(&page));
    }

    /// Settings → Calendars (#715). Its first switch is Settings → Sidebar
    /// → Footer's Calendars one too.
    pub(super) fn ensure_calendar(&mut self) {
        if self.calendar_accounts.is_some() {
            return;
        }
        let (Some(view), Some(init)) = (self.view_sender.as_ref(), self.init.as_ref()) else {
            return;
        };
        let out = view.inner.output_sender().clone();
        let (out2, out3, out4) = (out.clone(), out.clone(), out.clone());
        let input = view.inner.input_sender().clone();
        let (calendar, accounts, calendar_switch) = crate::ui::calendar_settings::build(
            init.show_calendar,
            crate::ui::calendar_settings::Hooks {
                switched: Box::new(move |on| {
                    let _ = out2.send(super::PrefOutput::SetCalendarRow(on));
                }),
                changed: Box::new(move |p| {
                    let _ = out.send(super::PrefOutput::SetCalendarPrefs(p));
                }),
                page_open: Box::new(move |open, form| {
                    let _ = input.send(PrefInput::CalendarPageOpen { open, form });
                }),
                accounts_changed: Box::new(move || {
                    let _ = out3.send(super::PrefOutput::CalendarAccountsChanged);
                }),
                hidden: Box::new(move |list| {
                    let _ = out4.send(super::PrefOutput::SetCalendarsHidden(list));
                }),
            },
        );
        crate::ui::tight::fit(&calendar);
        self.slot("calendar").set_child(Some(&calendar));
        self.calendar_accounts = Some(accounts);
        self.calendar_switch = Some(calendar_switch);
        self.bind_footer_switches();
    }

    /// Settings → Contacts (#408). Its first switch is Settings → Sidebar
    /// → Footer's Contacts one too.
    pub(super) fn ensure_contacts(&mut self) {
        if self.contacts.is_some() {
            return;
        }
        let (Some(view), Some(init)) = (self.view_sender.as_ref(), self.init.as_ref()) else {
            return;
        };
        let contacts = crate::ui::contact_sources::ContactSources::builder()
            .launch(crate::ui::contact_sources::ContactSourcesInit {
                search_open: init.contacts_search_open,
                contact_names: init.contact_names,
                reply_to_sender: init.reply_to_sender,
                duck_addresses: init.duck_addresses,
                enabled: init.contacts_enabled,
            })
            .forward(view.inner.input_sender(), PrefInput::Contacts);
        crate::ui::tight::fit(contacts.widget());
        self.slot("contacts").set_child(Some(contacts.widget()));
        self.contacts = Some(contacts);
        self.bind_footer_switches();
    }

    /// Settings → Sidebar → Footer has the Calendars and Contacts pages'
    /// switches too: the two of each are one, and the pages' own tell the
    /// app. Bound once both ends are built.
    pub(super) fn bind_footer_switches(&mut self) {
        let Some(sidebar) = &self.sidebar else { return };
        if let Some(switch) = self.calendar_switch.take() {
            switch
                .bind_property("active", &sidebar.show_calendar_row, "active")
                .bidirectional()
                .sync_create()
                .build();
        }
        if !self.contacts_bound {
            if let Some(c) = &self.contacts {
                self.contacts_bound = true;
                c.state()
                    .get()
                    .model
                    .enabled_row()
                    .bind_property("active", &sidebar.show_contacts_row, "active")
                    .bidirectional()
                    .sync_create()
                    .build();
            }
        }
    }

    /// The accounts panel: asked of the app the first time an account page
    /// is shown, and put in its slot when it comes (`host_account_groups`).
    pub(super) fn ensure_accounts(&mut self, page: &str, sender: &ComponentSender<Self>) {
        // Settings → Accounts lists the Contacts and Calendars accounts
        // under the mail ones.
        self.ensure_contacts();
        self.ensure_calendar();
        match &self.accounts_sender {
            Some(accounts) => {
                let _ = accounts.send(crate::ui::accounts::AccountsInput::ShowPage(
                    page.to_string(),
                ));
                if let Some(email) = self.pending_account_encryption.take() {
                    let _ = accounts.send(
                        crate::ui::accounts::AccountsInput::EditAccountEncryption(email),
                    );
                }
            }
            None => {
                let first = self.pending_accounts_page.is_none();
                self.pending_accounts_page = Some(page.to_string());
                if first {
                    let _ = sender.output(PrefOutput::WantAccountsPanel);
                }
            }
        }
    }

    /// The stack's empty slot for a hosted page.
    fn slot(&self, name: &str) -> adw::Bin {
        self.panels_stack
            .as_ref()
            .and_then(|s| s.child_by_name(name))
            .and_downcast::<adw::Bin>()
            .unwrap_or_default()
    }

    /// The category sidebar (#141): a heading per section, a row per
    /// category; then the narrow-window breakpoint.
    pub(super) fn init_side_list(
        &mut self,
        widgets: &PreferencesWidgets,
        root: &adw::Window,
        sender: &ComponentSender<Self>,
    ) {
        for (section, pages) in SIDE_PAGES {
            let heading = gtk::ListBoxRow::new();
            heading.set_selectable(false);
            heading.set_activatable(false);
            heading.add_css_class("settings-side-heading");
            let label = gtk::Label::new(Some(&i18n(section)));
            label.set_xalign(0.0);
            label.add_css_class("caption-heading");
            label.add_css_class("dim-label");
            heading.set_child(Some(&label));
            widgets.side_list.append(&heading);
            for page in pages.iter() {
                let row = gtk::ListBoxRow::new();
                row.set_widget_name(&format!("page:{}", page.id));
                let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
                line.append(&gtk::Image::from_icon_name(page.icon));
                let label = gtk::Label::new(Some(&i18n(page.title)));
                label.set_xalign(0.0);
                line.append(&label);
                row.set_child(Some(&line));
                widgets.side_list.append(&row);
            }
        }
        // A click selects its row and then activates it. Only an
        // activation with no selection before it is a click on the row
        // already chosen, which selection alone never reports (#801).
        let just_selected = Rc::new(std::cell::Cell::new(false));
        {
            let flag = just_selected.clone();
            widgets.side_list.connect_row_selected(move |_, _| {
                flag.set(true);
                // A selection made from code is followed by no activation.
                let flag = flag.clone();
                gtk::glib::idle_add_local_once(move || flag.set(false));
            });
        }
        {
            let sender = sender.clone();
            widgets.side_list.connect_row_activated(move |_, row| {
                if just_selected.replace(false) {
                    return;
                }
                if let Some(id) = row.widget_name().strip_prefix("page:") {
                    sender.input(PrefInput::ReselectPage(id.to_string()));
                }
            });
        }
        // One pane under 640sp: the sidebar first, a category on top of it.
        // Its switches are GNOME's size then (see styles.css). Under 480sp,
        // a phone's width, the rows and headings make do with less too (see
        // `ui::tight`). The last of the two that applies is in effect.
        for (width, classes) in [
            (640.0, &["one-pane"][..]),
            (480.0, &["one-pane", crate::ui::tight::CLASS][..]),
        ] {
            let narrow = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
                adw::BreakpointConditionLengthType::MaxWidth,
                width,
                adw::LengthUnit::Sp,
            ));
            narrow.add_setter(&widgets.split, "collapsed", Some(&true.to_value()));
            // One pane, the categories' header is the window's own: it
            // carries the close button the content's header has beside it
            // (#728).
            narrow.add_setter(
                &widgets.side_header,
                "show-end-title-buttons",
                Some(&true.to_value()),
            );
            let window = root.downgrade();
            narrow.connect_apply(move |_| {
                if let Some(w) = window.upgrade() {
                    classes.iter().for_each(|c| w.add_css_class(c));
                }
            });
            let window = root.downgrade();
            narrow.connect_unapply(move |_| {
                if let Some(w) = window.upgrade() {
                    classes.iter().for_each(|c| w.remove_css_class(c));
                }
            });
            root.add_breakpoint(narrow);
        }
    }

    /// The search, the close key, and the first page shown: the only one
    /// built until another is asked for.
    pub(super) fn init_search_and_first_page(
        &mut self,
        widgets: &PreferencesWidgets,
        init: PrefInit,
        sender: &ComponentSender<Self>,
        root: &adw::Window,
    ) {
        self.side_list = Some(widgets.side_list.clone());
        self.search = Some(SettingsSearch::build(
            &widgets.side_toolbar,
            &widgets.side_header,
            &widgets.side_scroller,
            root.upcast_ref(),
            sender,
        ));
        root.add_controller(crate::ui::close_key());
        // HYLKI_SHOWCASE_SETTINGS_SEARCH=<text>[:<n>] types <text> into the
        // search 2 s after the window is built and, given <n>, picks the
        // n-th result at 4 s (#260).
        if let Ok(v) = std::env::var("HYLKI_SHOWCASE_SETTINGS_SEARCH") {
            let (text, pick) = match v.rsplit_once(':') {
                Some((t, n)) if n.parse::<usize>().is_ok() => {
                    (t.to_string(), n.parse::<usize>().ok())
                }
                _ => (v.clone(), None),
            };
            let bar = self
                .search
                .as_ref()
                .map(|s| (s.bar.clone(), s.entry.clone()));
            if let Some((bar, entry)) = bar {
                gtk::glib::timeout_add_seconds_local_once(2, move || {
                    bar.set_search_mode(true);
                    entry.set_text(&text);
                });
            }
            if let Some(n) = pick {
                let s = sender.clone();
                gtk::glib::timeout_add_seconds_local_once(4, move || {
                    s.input(PrefInput::SearchPick(n))
                });
            }
        }
        self.content_page = Some(widgets.content_page.clone());
        self.split = Some(widgets.split.clone());
        self.host_header = Some(widgets.host_header.clone());
        let first = init
            .start_page
            .clone()
            .filter(|id| side_page(id).is_some())
            .unwrap_or_else(|| {
                if init.start_on_accounts {
                    "accounts"
                } else {
                    "general"
                }
                .to_string()
            });
        let panel = init.accounts_panel.clone();
        self.init = Some(Box::new(init));
        if let Some(panel) = panel {
            self.ensure_contacts();
            self.ensure_calendar();
            self.host_account_groups(&panel);
        }
        self.select_row(&first);
        self.show_page(&first, sender);
    }
}
