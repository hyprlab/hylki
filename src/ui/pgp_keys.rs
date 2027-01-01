//! The Encryption page of the settings window (#133, key management): the
//! user's own OpenPGP keys and everyone else's, with the actions that
//! otherwise need a terminal — generate, import, export, fetch by address,
//! trust, remove — and, around them, each account's own encryption settings
//! and S/MIME (#759). Every action is the user's own gpg on the user's own keyring
//! (see `crate::mail::pgp`); passphrases for a new key travel down a pipe to
//! gpg and are not kept.

use adw::prelude::*;
use relm4::prelude::*;

use crate::i18n::{i18n, i18n_f, ni18n_f};
use crate::mail::pgp::{self, Gpg, ImportSummary, KeyInfo};

mod details;
pub(crate) mod encryption;
mod generate;
mod rows;

use rows::{accepted_row, key_row, KeyShow};

/// What the page needs at launch: the identities keys can be made for.
pub(super) struct PgpKeysInit {
    /// (name, address) per account and alias.
    pub(super) identities: Vec<(String, String)>,
}

pub(super) struct PgpKeys {
    identities: Vec<(String, String)>,
    own: Vec<KeyInfo>,
    others: Vec<KeyInfo>,
    own_list: gtk::ListBox,
    others_list: gtk::ListBox,
    /// What the list says when nothing is in it, or nothing matches.
    others_empty: gtk::Label,
    others_query: String,
    others_show: KeyShow,
    accepted_list: gtk::ListBox,
    /// Shown only while a Send Anyway can be taken back.
    accepted_group: Option<adw::PreferencesGroup>,
    /// Each account, the way to its encryption settings; hidden with none.
    accounts_list: gtk::ListBox,
    accounts_group: Option<adw::PreferencesGroup>,
    /// gpgsm and the user's S/MIME certificates.
    smime_list: gtk::ListBox,
    toasts: Option<adw::ToastOverlay>,
    /// A background action (generate, fetch) is running.
    busy: bool,
    /// Bumped per reload, so a slower, older listing never lands on top
    /// of a newer one.
    reload_generation: u64,
}

#[derive(Debug)]
pub(super) enum PgpKeysInput {
    /// Re-read the keyring and rebuild both lists.
    Refresh,
    /// The search over other people's keys changed.
    SearchOthers(String),
    /// The show filter's choice, by position in `KeyShow::choices`.
    ShowOthers(u32),
    Generate,
    GenerateConfirmed {
        name: String,
        email: String,
        expire: String,
        passphrase: String,
    },
    /// Pick a key file to import.
    Import,
    ImportBytes(Vec<u8>),
    /// Save a key's public half to a file.
    Export(String),
    Delete {
        fingerprint: String,
        secret: bool,
    },
    DeleteConfirmed {
        fingerprint: String,
        secret: bool,
    },
    Fetch,
    FetchConfirmed(String),
    Trust(String),
    TrustConfirmed(String),
    /// Take back a Send Anyway, so Send asks about the key again.
    AskAgain(crate::config::AcceptedKey),
    /// Take a key's passphrase out of the keyring, by its fingerprint.
    ForgetPassphrase(String),
    /// Show everything in a key, by its fingerprint.
    Details(String),
    /// Open an account's encryption settings, by its address.
    EditAccount(String),
    /// The identities keys can be made for, changed since the page was
    /// built: an account or alias saved, a JMAP server's own (#742).
    SetIdentities(Vec<(String, String)>),
}

#[derive(Debug)]
pub(super) enum PgpKeysCmd {
    Generated(Result<String, String>),
    Fetched(Result<ImportSummary, String>),
    /// What an import, delete or trust has to say, if anything.
    Done(Option<String>),
    /// An import gpg had nowhere to write (#792).
    ImportBlocked(pgp::AgentBlocked),
    Listed {
        generation: u64,
        own: Vec<KeyInfo>,
        others: Vec<KeyInfo>,
        accepted: Vec<crate::config::AcceptedKey>,
        extra: encryption::Extra,
    },
    Details(Option<pgp::KeyDetails>),
}

#[derive(Debug)]
pub(crate) enum PgpKeysOutput {
    /// Open this account's editor at its encryption settings.
    EditAccount(String),
}


#[relm4::component(pub(crate))]
impl Component for PgpKeys {
    type Init = PgpKeysInit;
    type Input = PgpKeysInput;
    type Output = PgpKeysOutput;
    type CommandOutput = PgpKeysCmd;

    view! {
        #[name = "toasts"]
        adw::ToastOverlay {
            // Narrow, the key groups stack their buttons beside the title
            // instead of squeezing it (the breakpoint is set up in init).
            #[wrap(Some)]
            #[name = "page_bin"]
            set_child = &adw::BreakpointBin {
                set_width_request: 280,
                set_height_request: 200,
                #[wrap(Some)]
                set_child = &adw::PreferencesPage {
                    // Each account has its own key and its own say on signing
                    // and encrypting: the way there from here (#759).
                    #[name = "accounts_group"]
                    add = &adw::PreferencesGroup {
                        set_title: &i18n("Accounts"),
                        set_description: Some(
                            i18n("Each account chooses its key and whether it signs and encrypts by default.").as_str()
                        ),
                        set_visible: false,
                        #[local_ref]
                        accounts_list -> gtk::ListBox {
                            add_css_class: "boxed-list",
                            set_selection_mode: gtk::SelectionMode::None,
                        },
                    },

                    #[name = "status_group"]
                    add = &adw::PreferencesGroup {
                        set_title: &i18n("OpenPGP"),
                        #[name = "status_row"]
                        adw::ActionRow {
                            set_title: &i18n("GnuPG"),
                        },
                    },

                    // Automatic key discovery while composing, off until asked
                    // for: each lookup tells a server who the user writes to.
                    add = &adw::PreferencesGroup {
                        set_title: &i18n("Finding keys"),
                        set_description: Some(
                            i18n("Keys found here are kept apart from your keyring.").as_str()
                        ),
                        adw::SwitchRow {
                            set_title: &i18n("Look up recipients’ keys"),
                            set_subtitle: &i18n("Each recipient’s domain (WKD) learns that you write to them."),
                            set_active: crate::config::load_privacy().key_lookup,
                            connect_active_notify => move |row| {
                                let mut prefs = crate::config::load_privacy();
                                prefs.key_lookup = row.is_active();
                                crate::config::save_privacy(prefs);
                            },
                        },
                        adw::SwitchRow {
                            set_title: &i18n("Also ask a keyserver"),
                            set_subtitle: &i18n("keys.openpgp.org learns who you write to."),
                            set_active: crate::config::load_privacy().keyserver_lookup,
                            connect_active_notify => move |row| {
                                let mut prefs = crate::config::load_privacy();
                                prefs.keyserver_lookup = row.is_active();
                                crate::config::save_privacy(prefs);
                            },
                        },
                    },

                    #[name = "own_group"]
                    add = &adw::PreferencesGroup {
                        set_title: &i18n("Your keys"),
                        #[wrap(Some)]
                        #[name = "own_buttons"]
                        set_header_suffix = &gtk::Box {
                            set_spacing: 6,
                            set_valign: gtk::Align::Center,
                            set_halign: gtk::Align::End,
                            set_margin_start: 24,
                            append = &gtk::Button {
                                set_label: &i18n("Import…"),
                                connect_clicked => PgpKeysInput::Import,
                            },
                            append = &gtk::Button {
                                set_label: &i18n("Generate…"),
                                connect_clicked => PgpKeysInput::Generate,
                            },
                        },
                        #[local_ref]
                        own_list -> gtk::ListBox {
                            add_css_class: "boxed-list",
                            set_selection_mode: gtk::SelectionMode::None,
                        },
                    },

                    #[name = "others_group"]
                    add = &adw::PreferencesGroup {
                        set_title: &i18n("Other people’s keys"),
                        #[wrap(Some)]
                        #[name = "others_buttons"]
                        set_header_suffix = &gtk::Box {
                            set_spacing: 6,
                            set_valign: gtk::Align::Center,
                            set_halign: gtk::Align::End,
                            set_margin_start: 24,
                            append = &gtk::Button {
                                set_label: &i18n("Import…"),
                                connect_clicked => PgpKeysInput::Import,
                            },
                            append = &gtk::Button {
                                set_label: &i18n("Fetch by address…"),
                                connect_clicked => PgpKeysInput::Fetch,
                            },
                        },
                        #[name = "search_line"]
                        gtk::Box {
                            set_spacing: 6,
                            set_margin_bottom: 12,
                            gtk::SearchEntry {
                                set_hexpand: true,
                                set_placeholder_text: Some(i18n("Search by name, address or key ID").as_str()),
                                connect_search_changed[sender] => move |e| {
                                    sender.input(PgpKeysInput::SearchOthers(e.text().to_string()));
                                },
                            },
                            #[name = "show_filter"]
                            gtk::DropDown {
                                set_valign: gtk::Align::Center,
                                set_model: Some(&KeyShow::choices()),
                                connect_selected_notify[sender] => move |d| {
                                    sender.input(PgpKeysInput::ShowOthers(d.selected()));
                                },
                            },
                        },
                        #[local_ref]
                        others_list -> gtk::ListBox {
                            add_css_class: "boxed-list",
                            set_selection_mode: gtk::SelectionMode::None,
                        },
                    },

                    #[name = "accepted_group"]
                    add = &adw::PreferencesGroup {
                        set_title: &i18n("Unchecked keys you encrypt to"),
                        set_description: Some(
                            i18n("Send Anyway stopped the warning for these keys.").as_str()
                        ),
                        set_visible: false,
                        // Comes and goes with the user's mail, so it is not a
                        // setting to find.
                        add_css_class: crate::ui::preferences::NOT_SEARCHED,
                        #[local_ref]
                        accepted_list -> gtk::ListBox {
                            add_css_class: "boxed-list",
                            set_selection_mode: gtk::SelectionMode::None,
                        },
                    },

                    // S/MIME signs through gpgsm (#478); its certificates are
                    // listed here, and each account turns it on.
                    add = &adw::PreferencesGroup {
                        set_title: &i18n("S/MIME"),
                        set_description: Some(
                            i18n("Your certificates, kept by gpgsm. Each account turns on S/MIME signing in its settings.").as_str()
                        ),
                        #[local_ref]
                        smime_list -> gtk::ListBox {
                            add_css_class: "boxed-list",
                            set_selection_mode: gtk::SelectionMode::None,
                        },
                    },
                },
            },
        }
    }

    fn init(
        init: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let own_list = gtk::ListBox::new();
        let others_list = gtk::ListBox::new();
        let accepted_list = gtk::ListBox::new();
        let accounts_list = gtk::ListBox::new();
        let smime_list = gtk::ListBox::new();
        let empty_others = gtk::Label::new(Some(&i18n("No keys from other people yet.")));
        let mut model = PgpKeys {
            identities: init.identities,
            own: Vec::new(),
            others: Vec::new(),
            own_list: own_list.clone(),
            others_list: others_list.clone(),
            others_empty: empty_others.clone(),
            others_query: String::new(),
            others_show: KeyShow::All,
            accepted_list: accepted_list.clone(),
            accepted_group: None,
            accounts_list: accounts_list.clone(),
            accounts_group: None,
            smime_list: smime_list.clone(),
            toasts: None,
            busy: false,
            reload_generation: 0,
        };
        let widgets = view_output!();
        model.toasts = Some(widgets.toasts.clone());
        model.accepted_group = Some(widgets.accepted_group.clone());
        model.accounts_group = Some(widgets.accounts_group.clone());
        // Side by side, the two buttons beside a group's title leave it no
        // room in a phone-wide window: there they stack.
        {
            let narrow = adw::Breakpoint::new(
                adw::BreakpointCondition::parse("max-width: 520sp").expect("a valid condition"),
            );
            for buttons in [&widgets.own_buttons, &widgets.others_buttons] {
                narrow.add_setter(
                    buttons,
                    "orientation",
                    Some(&gtk::Orientation::Vertical.to_value()),
                );
            }
            widgets.page_bin.add_breakpoint(narrow);
        }
        crate::ui::tight::stack_line(&widgets.search_line, &widgets.show_filter);

        // The composer and the reader change what this page lists while the
        // Settings window sits hidden, so each visit reads it again.
        {
            let s = sender.clone();
            root.connect_map(move |_| s.input(PgpKeysInput::Refresh));
        }

        // Probing gpg runs it; done a moment after the Settings window is
        // up rather than before it can appear.
        {
            let status_row = widgets.status_row.clone();
            let status_group = widgets.status_group.clone();
            let own_group = widgets.own_group.clone();
            let others_group = widgets.others_group.clone();
            let s = sender.clone();
            gtk::glib::idle_add_local_full(gtk::glib::Priority::LOW, move || {
                let available = pgp::available();
                if available {
                    let version = gpg_version().unwrap_or_default();
                    status_row
                        .set_subtitle(&i18n_f("GnuPG {version} found.", &[("version", &version)]));
                    // Own keys show up as other people's when the sandbox
                    // keeps gpg from its agent (#792); say why, and how.
                    if let Some(b) = pgp::agent_blocked(&pgp::Gpg::system()) {
                        status_row.set_subtitle(&gtk::glib::markup_escape_text(&b.message));
                        status_row.add_css_class("warning");
                        let command = crate::ui::carry_over::command_row(&b.command);
                        command.set_margin_top(12);
                        status_group.add(&command);
                    }
                } else {
                    status_row.set_subtitle(&i18n(
                        "GnuPG was not found. Install the gnupg package to read encrypted mail and check signatures.",
                    ));
                    status_row.add_css_class("error");
                }
                own_group.set_sensitive(available);
                others_group.set_sensitive(available);
                if available {
                    s.input(PgpKeysInput::Refresh);
                }
                gtk::glib::ControlFlow::Break
            });
        }

        let empty_own = gtk::Label::new(Some(&i18n(
            "No key of your own yet. Generate one for your address.",
        )));
        empty_own.add_css_class("dim-label");
        // Wrapped, so a phone's narrow page keeps it inside the list.
        empty_own.set_wrap(true);
        empty_own.set_justify(gtk::Justification::Center);
        empty_own.set_margin_start(12);
        empty_own.set_margin_end(12);
        empty_own.set_margin_top(14);
        empty_own.set_margin_bottom(14);
        own_list.set_placeholder(Some(&empty_own));
        empty_others.add_css_class("dim-label");
        empty_others.set_wrap(true);
        empty_others.set_justify(gtk::Justification::Center);
        empty_others.set_margin_start(12);
        empty_others.set_margin_end(12);
        empty_others.set_margin_top(14);
        empty_others.set_margin_bottom(14);
        others_list.set_placeholder(Some(&empty_others));

        ComponentParts { model, widgets }
    }

    fn update(&mut self, message: Self::Input, sender: ComponentSender<Self>, _root: &Self::Root) {
        match message {
            PgpKeysInput::Refresh => self.reload(&sender),
            PgpKeysInput::SetIdentities(identities) => self.identities = identities,
            PgpKeysInput::SearchOthers(query) => {
                self.others_query = query;
                self.filter_others();
            }
            PgpKeysInput::ShowOthers(i) => {
                self.others_show = KeyShow::from_index(i);
                self.filter_others();
            }

            PgpKeysInput::Generate => self.generate_dialog(&sender),
            PgpKeysInput::GenerateConfirmed {
                name,
                email,
                expire,
                passphrase,
            } => self.on_generate_confirmed(name, email, expire, passphrase, &sender),

            PgpKeysInput::Import => self.on_import(&sender),
            PgpKeysInput::ImportBytes(bytes) => self.on_import_bytes(bytes, &sender),

            PgpKeysInput::Export(fpr) => self.on_export(fpr, &sender),

            PgpKeysInput::Delete {
                fingerprint,
                secret,
            } => self.on_delete(fingerprint, secret, &sender),
            PgpKeysInput::DeleteConfirmed {
                fingerprint,
                secret,
            } => self.on_delete_confirmed(fingerprint, secret, &sender),

            PgpKeysInput::Fetch => self.on_fetch(&sender),
            PgpKeysInput::FetchConfirmed(addr) => self.on_fetch_confirmed(addr, &sender),

            PgpKeysInput::Trust(fpr) => self.on_trust(fpr, &sender),
            PgpKeysInput::TrustConfirmed(fpr) => self.on_trust_confirmed(fpr, &sender),

            PgpKeysInput::AskAgain(key) => {
                crate::config::retain_accepted_keys(|k| *k != key);
                self.reload(&sender);
            }
            PgpKeysInput::ForgetPassphrase(fpr) => {
                let s = sender.clone();
                crate::config::keyring_then(
                    move || crate::config::delete_passphrase(&fpr),
                    move |()| s.input(PgpKeysInput::Refresh),
                );
            }
            PgpKeysInput::Details(fpr) => {
                sender.oneshot_command(async move {
                    let details =
                        tokio::task::spawn_blocking(move || pgp::key_details(&Gpg::system(), &fpr))
                            .await
                            .ok()
                            .flatten();
                    PgpKeysCmd::Details(details)
                });
            }
            PgpKeysInput::EditAccount(email) => {
                let _ = sender.output(PgpKeysOutput::EditAccount(email));
            }
        }
    }

    fn update_cmd(
        &mut self,
        message: Self::CommandOutput,
        sender: ComponentSender<Self>,
        _root: &Self::Root,
    ) {
        match message {
            PgpKeysCmd::Listed {
                generation,
                own,
                others,
                accepted,
                extra,
            } => {
                if generation == self.reload_generation {
                    self.show_keys(own, others, &sender);
                    self.show_accepted(accepted, &sender);
                    self.show_extra(extra, &sender);
                    for list in [
                        &self.own_list,
                        &self.others_list,
                        &self.accepted_list,
                        &self.smime_list,
                    ] {
                        crate::ui::tight::fit(list);
                    }
                }
                return;
            }
            PgpKeysCmd::Details(Some(details)) => {
                if let Some(t) = &self.toasts {
                    details::present(t, &details);
                }
                return;
            }
            PgpKeysCmd::Details(None) => {
                self.toast(&i18n("That key is not in your keyring."));
                return;
            }
            PgpKeysCmd::Generated(Ok(_)) => self.toast(&i18n("Your key is ready.")),
            PgpKeysCmd::Generated(Err(e)) => {
                self.toast(&i18n_f("Could not generate the key: {e}", &[("e", &e)]))
            }
            PgpKeysCmd::Fetched(Ok(s)) => self.toast(&import_message(&s)),
            PgpKeysCmd::Fetched(Err(e)) => self.toast(&i18n_f("No key found: {e}", &[("e", &e)])),
            PgpKeysCmd::ImportBlocked(b) => {
                let parent = relm4::main_application().active_window();
                crate::ui::dialog::alert_with_command(
                    parent.as_ref(),
                    &i18n("Could not import the key"),
                    &b.message,
                    &b.command,
                );
            }
            PgpKeysCmd::Done(text) => {
                if let Some(text) = text {
                    self.toast(&text);
                }
                self.reload(&sender);
                return;
            }
        }
        self.busy = false;
        self.reload(&sender);
    }
}

impl PgpKeys {
    fn toast(&self, text: &str) {
        if let Some(t) = &self.toasts {
            t.add_toast(adw::Toast::new(text));
        }
    }

    /// Re-read the keyring, then rebuild both lists. gpg runs on a worker
    /// thread: the hidden Settings window does this at startup, and a
    /// keyring lock left by a stale gpg held the whole app for twenty
    /// seconds (#316).
    fn reload(&mut self, sender: &ComponentSender<Self>) {
        self.reload_generation += 1;
        let generation = self.reload_generation;
        sender.oneshot_command(async move {
            let (own, others, accepted, extra) = tokio::task::spawn_blocking(|| {
                let gpg = Gpg::system();
                let own = pgp::list_keys(&gpg, true);
                let all = pgp::list_keys(&gpg, false);
                // A gossip key Send Anyway accepted is in the keyring of
                // found keys, not the user's.
                let mut known = all.clone();
                if let Some(found) = gpg.found_keyring_if_any() {
                    known.extend(pgp::list_keys(&found, false));
                }
                let accepted = pgp::still_unchecked(crate::config::load_accepted_keys(), &known);
                let others = all
                    .into_iter()
                    .filter(|k| !own.iter().any(|o| o.fingerprint == k.fingerprint))
                    .collect();
                (own, others, accepted, encryption::Extra::load())
            })
            .await
            .unwrap_or_default();
            PgpKeysCmd::Listed {
                generation,
                own,
                others,
                accepted,
                extra,
            }
        });
    }

    fn show_keys(
        &mut self,
        own: Vec<KeyInfo>,
        others: Vec<KeyInfo>,
        sender: &ComponentSender<Self>,
    ) {
        self.own = own;
        self.others = others;
        // gpg lists keys in the order they were imported; by name, a long
        // list can be scanned.
        self.others
            .sort_by_cached_key(|k| k.primary_uid().to_lowercase());
        for list in [&self.own_list, &self.others_list] {
            while let Some(row) = list.row_at_index(0) {
                list.remove(&row);
            }
        }
        for key in &self.own {
            self.own_list.append(&key_row(key, true, sender));
        }
        for key in &self.others {
            self.others_list.append(&key_row(key, false, sender));
        }
        self.filter_others();
    }

    fn show_accepted(
        &self,
        accepted: Vec<crate::config::AcceptedKey>,
        sender: &ComponentSender<Self>,
    ) {
        while let Some(row) = self.accepted_list.row_at_index(0) {
            self.accepted_list.remove(&row);
        }
        if let Some(group) = &self.accepted_group {
            group.set_visible(!accepted.is_empty());
        }
        for key in accepted {
            self.accepted_list.append(&accepted_row(key, sender));
        }
    }

    /// Hide the rows of other people's keys the search or the show filter
    /// leaves out.
    fn filter_others(&self) {
        let mut i = 0;
        while let Some(row) = self.others_list.row_at_index(i) {
            let shown = self
                .others
                .get(i as usize)
                .is_none_or(|k| self.others_show.shows(k) && k.matches_search(&self.others_query));
            row.set_visible(shown);
            i += 1;
        }
        self.others_empty.set_label(&if self.others.is_empty() {
            i18n("No keys from other people yet.")
        } else {
            i18n("No matches")
        });
    }

    /// Choose a key file to import.
    fn on_import(&mut self, sender: &ComponentSender<Self>) {
        let dialog = gtk::FileDialog::builder().title(i18n("Import Key")).build();
        let filter = gtk::FileFilter::new();
        filter.set_name(Some(&i18n("OpenPGP keys")));
        for pattern in ["*.asc", "*.gpg", "*.pgp", "*.key", "*.pub"] {
            filter.add_pattern(pattern);
        }
        let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);
        let any = gtk::FileFilter::new();
        any.set_name(Some(&i18n("All files")));
        any.add_pattern("*");
        filters.append(&any);
        dialog.set_filters(Some(&filters));
        let parent = relm4::main_application().active_window();
        let s = sender.clone();
        dialog.open(parent.as_ref(), gtk::gio::Cancellable::NONE, move |res| {
            if let Ok(file) = res {
                if let Some(path) = file.path() {
                    match std::fs::read(&path) {
                        Ok(bytes) => s.input(PgpKeysInput::ImportBytes(bytes)),
                        Err(e) => tracing::warn!("could not read key file: {e}"),
                    }
                }
            }
        });
    }

    /// Import the keys in a file's bytes.
    fn on_import_bytes(&mut self, bytes: Vec<u8>, sender: &ComponentSender<Self>) {
        sender.oneshot_command(async move {
            let r = tokio::task::spawn_blocking(move || {
                let gpg = Gpg::system();
                pgp::import_keys(&gpg, &bytes).map_err(|e| (e, pgp::import_blocked(&gpg)))
            })
            .await
            .unwrap_or_else(|_| Err(("task failed".into(), None)));
            match r {
                Ok(s) => PgpKeysCmd::Done(Some(import_message(&s))),
                Err((_, Some(b))) => PgpKeysCmd::ImportBlocked(b),
                Err((e, None)) => {
                    PgpKeysCmd::Done(Some(i18n_f("Could not import: {e}", &[("e", &e)])))
                }
            }
        });
    }

    /// Save a public key to a file.
    fn on_export(&mut self, fpr: String, sender: &ComponentSender<Self>) {
        let key = self
            .own
            .iter()
            .chain(self.others.iter())
            .find(|k| k.fingerprint == fpr)
            .cloned();
        let name = key
            .as_ref()
            .and_then(|k| k.emails().into_iter().next())
            .map(|e| format!("{e}-public.asc"))
            .unwrap_or_else(|| "public-key.asc".to_string());
        let dialog = gtk::FileDialog::builder()
            .title(i18n("Export Public Key"))
            .initial_name(&name)
            .build();
        let parent = relm4::main_application().active_window();
        let s = sender.clone();
        dialog.save(parent.as_ref(), gtk::gio::Cancellable::NONE, move |res| {
            let Some(path) = res.ok().and_then(|file| file.path()) else {
                return;
            };
            let s = s.clone();
            let fpr = fpr.clone();
            gtk::glib::spawn_future_local(async move {
                let r = gtk::gio::spawn_blocking(move || pgp::export_public(&Gpg::system(), &fpr))
                    .await;
                match r {
                    Ok(Ok(bytes)) => {
                        if let Err(e) = std::fs::write(&path, bytes) {
                            tracing::warn!("could not write key file: {e}");
                        }
                    }
                    Ok(Err(e)) => tracing::warn!("could not export key: {e}"),
                    Err(_) => tracing::warn!("could not export key: task failed"),
                }
                // Nothing to say on success beyond the file's existence.
                s.input(PgpKeysInput::Refresh);
            });
        });
    }

    /// Ask before deleting a key.
    #[allow(deprecated)] // adw::MessageDialog: AlertDialog would change how it looks
    fn on_delete(&mut self, fingerprint: String, secret: bool, sender: &ComponentSender<Self>) {
        let Some(key) = self
            .own
            .iter()
            .chain(self.others.iter())
            .find(|k| k.fingerprint == fingerprint)
            .cloned()
        else {
            return;
        };
        let parent = relm4::main_application().active_window();
        let (title, body) = if secret && key.sequoia {
            (
                i18n("Delete Your Key?"),
                i18n_f(
                    "{uid} will be removed from Sequoia’s key store, secret half included, \
                     so sq loses it too. Mail encrypted to it can never be read again, unless \
                     you have a backup of the key.",
                    &[("uid", key.primary_uid())],
                ),
            )
        } else if secret {
            (
                i18n("Delete Your Key?"),
                i18n_f(
                    "{uid} will be removed, secret half included. Mail encrypted to it \
                     can never be read again, unless you have a backup of the key.",
                    &[("uid", key.primary_uid())],
                ),
            )
        } else {
            (
                i18n("Remove This Key?"),
                i18n_f("{uid} will be removed from your keyring. It can be imported or fetched again later.", &[("uid", key.primary_uid())]),
            )
        };
        let dialog = crate::ui::dialog::message_dialog(parent.as_ref(), Some(&title), Some(&body));
        dialog.add_response("cancel", &i18n("Cancel"));
        dialog.add_response(
            "delete",
            &if secret {
                i18n("Delete")
            } else {
                i18n("Remove")
            },
        );
        dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
        dialog.set_default_response(Some("cancel"));
        let s = sender.clone();
        dialog.connect_response(None, move |_, resp| {
            if resp == "delete" {
                s.input(PgpKeysInput::DeleteConfirmed {
                    fingerprint: fingerprint.clone(),
                    secret,
                });
            }
        });
        dialog.present();
    }

    /// Delete a key off the main thread.
    fn on_delete_confirmed(
        &mut self,
        fingerprint: String,
        secret: bool,
        sender: &ComponentSender<Self>,
    ) {
        sender.oneshot_command(async move {
            let r = tokio::task::spawn_blocking(move || {
                let r = pgp::delete_key(&Gpg::system(), &fingerprint, secret);
                // Bringing the key back later is a new decision about it.
                if r.is_ok() {
                    crate::config::retain_accepted_keys(|k| k.fingerprint != fingerprint);
                    if secret {
                        crate::config::delete_passphrase(&fingerprint);
                    }
                }
                r
            })
            .await
            .unwrap_or_else(|_| Err("task failed".into()));
            PgpKeysCmd::Done(
                r.err()
                    .map(|e| i18n_f("Could not delete: {e}", &[("e", &e)])),
            )
        });
    }

    /// Ask which address to look a key up for.
    #[allow(deprecated)] // adw::MessageDialog: AlertDialog would change how it looks
    fn on_fetch(&mut self, sender: &ComponentSender<Self>) {
        let parent = relm4::main_application().active_window();
        let dialog = crate::ui::dialog::message_dialog(
            parent.as_ref(),
            Some(&i18n("Fetch a Key")),
            Some(&i18n("Looks the address up where its provider publishes keys (WKD), then on the keyservers.")),
        );
        dialog.add_response("cancel", &i18n("Cancel"));
        dialog.add_response("fetch", &i18n("Fetch"));
        dialog.set_response_appearance("fetch", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("fetch"));
        let form = gtk::ListBox::new();
        form.add_css_class("boxed-list");
        form.set_selection_mode(gtk::SelectionMode::None);
        let addr_row = adw::EntryRow::new();
        addr_row.set_title(&i18n("Email address"));
        addr_row.set_input_purpose(gtk::InputPurpose::Email);
        form.append(&addr_row);
        dialog.set_extra_child(Some(&form));
        let s = sender.clone();
        dialog.connect_response(None, move |_, resp| {
            if resp == "fetch" {
                s.input(PgpKeysInput::FetchConfirmed(
                    addr_row.text().trim().to_string(),
                ));
            }
        });
        dialog.present();
    }

    /// Look a key up off the main thread.
    fn on_fetch_confirmed(&mut self, addr: String, sender: &ComponentSender<Self>) {
        if addr.is_empty() || self.busy {
            return;
        }
        self.busy = true;
        self.toast(&i18n_f("Looking for a key for {addr}…", &[("addr", &addr)]));
        sender.oneshot_command(async move {
            let r =
                tokio::task::spawn_blocking(move || pgp::fetch_key(&Gpg::system(), &addr, None))
                    .await
                    .unwrap_or_else(|_| Err("task failed".into()));
            PgpKeysCmd::Fetched(r)
        });
    }

    /// Ask before vouching for a key.
    #[allow(deprecated)] // adw::MessageDialog: AlertDialog would change how it looks
    fn on_trust(&mut self, fpr: String, sender: &ComponentSender<Self>) {
        let Some(key) = self.others.iter().find(|k| k.fingerprint == fpr).cloned() else {
            return;
        };
        // A key gpg holds is trusted by signing it with one of the user's
        // gpg keys; one Sequoia keeps (#759) only needs noting.
        if !key.sequoia && self.own.iter().all(|k| k.sequoia || !(k.usable() && k.can_sign)) {
            self.toast(&i18n(
                "Generate a key of your own first: trusting a key means signing it with yours.",
            ));
            return;
        }
        let parent = relm4::main_application().active_window();
        let dialog = crate::ui::dialog::message_dialog(
            parent.as_ref(),
            Some(&i18n("Trust This Key?")),
            Some(&i18n_f(
                "Compare the fingerprint with the one {uid} gives you in person or another way. Trusting an unchecked key lets an impostor’s signature pass.",
                &[("uid", key.primary_uid())],
            )),
        );
        dialog.set_extra_child(Some(&crate::ui::pgp_fingerprint::compare_box(
            &key, &dialog, "trust",
        )));
        dialog.add_response("cancel", &i18n("Cancel"));
        dialog.add_response("trust", &i18n("Trust"));
        dialog.set_response_appearance("trust", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("cancel"));
        let s = sender.clone();
        dialog.connect_response(None, move |_, resp| {
            if resp == "trust" {
                s.input(PgpKeysInput::TrustConfirmed(fpr.clone()));
            }
        });
        dialog.present();
    }

    /// Vouch for a key off the main thread.
    fn on_trust_confirmed(&mut self, fpr: String, sender: &ComponentSender<Self>) {
        let signer = self
            .own
            .iter()
            .find(|k| !k.sequoia && k.usable() && k.can_sign)
            .map(|k| k.fingerprint.clone());
        sender.oneshot_command(async move {
            let r = tokio::task::spawn_blocking(move || {
                pgp::trust_key(&Gpg::system(), &fpr, signer.as_deref())
            })
            .await
            .unwrap_or_else(|_| Err("task failed".into()));
            PgpKeysCmd::Done(Some(match r {
                Ok(()) => i18n("Key trusted."),
                Err(e) => i18n_f("Could not sign the key: {e}", &[("e", &e)]),
            }))
        });
    }
}

fn import_message(s: &ImportSummary) -> String {
    if s.imported > 0 {
        ni18n_f(
            "{n} key imported.",
            "{n} keys imported.",
            s.imported,
            &[("n", &s.imported.to_string())],
        )
    } else {
        i18n("That key was already in your keyring.")
    }
}

/// "2.4.9", from `gpg --version`'s first line.
fn gpg_version() -> Option<String> {
    let out = std::process::Command::new("gpg")
        .arg("--version")
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .next()?
        .split_whitespace()
        .last()
        .map(str::to_string)
}
