//! The pages pushed over Settings → Calendars: an account's (its calendars,
//! and its sign-in or where that is changed), and the add page with its
//! CalDAV form.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use super::{
    hidden, left_out, mark, with, Accounts, AddWhat, Row, SaveAction, ADD_KINDS, LOOK_LIMIT,
};
use crate::calendar::accounts::Origin;
use crate::contacts::carddav::{self, Account, Status};
use crate::i18n::{i18n, i18n_f, ni18n_f};

impl Accounts {
    /// Row `i`'s page.
    pub(super) fn open(&self, i: usize) {
        let Some(row) = self.0.rows.borrow().get(i).cloned() else {
            return;
        };
        self.0.editor.set_title(&row.title());
        *self.0.editing.borrow_mut() = row.uid().to_string();
        let page = gtk::Box::new(gtk::Orientation::Vertical, 24);
        let head = gtk::Box::new(gtk::Orientation::Vertical, 6);
        head.set_halign(gtk::Align::Center);
        head.append(&mark(row.mark(), 56));
        let line = gtk::Label::new(Some(&self.line(&row, &self.dropped()).0));
        line.add_css_class("dim-label");
        line.set_wrap(true);
        line.set_justify(gtk::Justification::Center);
        head.append(&line);
        page.append(&head);
        let save = match &row {
            Row::CalDav { account, .. } => {
                let (form, save) = self.form(account.clone(), ADD_KINDS[0].what, false);
                page.append(&form);
                Some(save)
            }
            Row::Other(a) => {
                page.append(&match a.origin {
                    Origin::Online => info_group(
                        &i18n("Set up in GNOME Online Accounts"),
                        &i18n("Its sign-in and its Calendar switch are in GNOME Settings."),
                        Some((
                            i18n("Open Online Accounts"),
                            Rc::new(crate::ui::accounts::open_online_accounts),
                        )),
                    ),
                    Origin::Contacts => {
                        let w = self.weak();
                        info_group(
                            &i18n("Set up under Contacts"),
                            &i18n("Its sign-in and its Calendars switch are on its page there."),
                            Some((
                                i18n("Back to Accounts"),
                                Rc::new(move || with(&w, |a| a.close_editor())),
                            )),
                        )
                    }
                    Origin::Evolution => info_group(
                        &i18n("Set up in Evolution"),
                        &i18n(
                            "Evolution Data Server keeps it; its sign-in is changed in Evolution.",
                        ),
                        None,
                    ),
                });
                None
            }
            Row::Local { .. } => {
                page.append(&info_group(
                    &i18n("Kept on this computer"),
                    &i18n("Switched off, a calendar is gone from the calendar's list too."),
                    None,
                ));
                None
            }
        };
        page.append(&self.calendars_group(&row));
        page.append(&self.task_lists_group(&row));
        self.0
            .remove_btn
            .set_visible(matches!(row, Row::CalDav { .. }));
        self.0.save_btn.set_visible(save.is_some());
        *self.0.save.borrow_mut() = save;
        self.0.slot.set_child(Some(&page));
        self.push_editor();
    }

    /// An account's calendars, each with a switch that shows it in the
    /// calendar or not; their names alone for one not read yet.
    fn calendars_group(&self, row: &Row) -> adw::PreferencesGroup {
        let group = adw::PreferencesGroup::new();
        group.set_title(&i18n("Calendars"));
        let (hidden, _) = hidden();
        let off = matches!(row, Row::CalDav { account, .. } if !account.enabled);
        if row.calendars().is_empty() {
            if let Row::CalDav { account, .. } = row {
                for name in &account.books {
                    let r = adw::ActionRow::new();
                    r.set_title(&glib::markup_escape_text(name));
                    group.add(&r);
                }
            }
            group.set_visible(group.first_child().is_some() && !off);
            return group;
        }
        let local = matches!(row, Row::Local { .. });
        let mut off = if local { left_out() } else { hidden };
        let dropped = self.dropped();
        for (uid, name) in row.calendars() {
            let copy = dropped.contains(&(uid.clone(), false));
            if copy {
                off.insert(uid.clone());
            }
            let r = self.switch_row(row.uid(), uid, name, &off, local, false);
            if copy {
                self.shown_elsewhere(&r, row);
            }
            group.add(&r);
        }
        group
    }

    /// A calendar's or a task list's switch: one on this computer kept or
    /// left out (#800), any other shown or hidden.
    fn switch_row(
        &self,
        account: &str,
        uid: &str,
        name: &str,
        off: &std::collections::HashSet<String>,
        local: bool,
        tasks: bool,
    ) -> adw::SwitchRow {
        let r = adw::SwitchRow::new();
        r.set_title(&glib::markup_escape_text(name));
        r.set_active(!off.contains(uid));
        let (w, account, uid) = (self.weak(), account.to_string(), uid.to_string());
        r.connect_active_notify(move |r| {
            let on = r.is_active();
            with(&w, |a| {
                let one = std::slice::from_ref(&uid);
                match (local, tasks) {
                    (true, _) => a.keep(one, on),
                    _ if on && a.bring_back(&account, &uid, tasks) => {}
                    (false, false) => a.show(one, &[], on),
                    (false, true) => a.show(&[], one, on),
                }
                a.rebuild();
            });
        });
        r
    }

    /// `r`, of the account `row`, is left out for a copy (#845): it says
    /// where that shows from.
    fn shown_elsewhere(&self, r: &adw::SwitchRow, row: &Row) {
        if let Some(place) = self.shown_from(row.uid()) {
            r.set_subtitle(&glib::markup_escape_text(&i18n_f(
                "Shown from {place}",
                &[("place", &place)],
            )));
        }
    }

    /// Its task lists, each shown in the task panel or not (#783).
    fn task_lists_group(&self, row: &Row) -> adw::PreferencesGroup {
        let group = adw::PreferencesGroup::new();
        group.set_title(&i18n("Task Lists"));
        let (_, hidden) = hidden();
        let off = matches!(row, Row::CalDav { account, .. } if !account.enabled);
        group.set_visible(!row.task_lists().is_empty() && !off);
        let local = matches!(row, Row::Local { .. });
        let mut off = if local { left_out() } else { hidden };
        let dropped = self.dropped();
        for (uid, name) in row.task_lists() {
            let copy = dropped.contains(&(uid.clone(), true));
            if copy {
                off.insert(uid.clone());
            }
            let r = self.switch_row(row.uid(), uid, name, &off, local, true);
            if copy {
                self.shown_elsewhere(&r, row);
            }
            group.add(&r);
        }
        group
    }

    /// The add page, on the kind at `kind` in its dropdown, `user` filled in
    /// (from a mail account) or empty.
    pub(super) fn open_add(&self, kind: u32, user: String) {
        self.0.editor.set_title(&i18n("Add Account"));
        self.0.editing.borrow_mut().clear();
        self.0.remove_btn.set_visible(false);
        let what = ADD_KINDS.get(kind as usize).unwrap_or(&ADD_KINDS[0]);
        let page = gtk::Box::new(gtk::Orientation::Vertical, 24);
        let m = mark(what.mark, 56);
        m.set_halign(gtk::Align::Center);
        page.append(&m);
        let picker = adw::PreferencesGroup::new();
        let row = adw::ComboRow::new();
        row.set_title(&i18n("Account"));
        let labels: Vec<String> = ADD_KINDS.iter().map(|k| i18n(k.label)).collect();
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        row.set_model(Some(&gtk::StringList::new(&refs)));
        row.set_selected(kind);
        let w = self.weak();
        row.connect_selected_notify(move |r| {
            // After the signal: the page it is on is replaced.
            let (w, k) = (w.clone(), r.selected());
            glib::idle_add_local_once(move || with(&w, |a| a.open_add(k, String::new())));
        });
        picker.add(&row);
        page.append(&picker);
        match what.what {
            AddWhat::CalDav { server, .. } => {
                let mut account = Account::calendars_only();
                account.url = server.unwrap_or_default().to_string();
                account.user = user;
                let (form, save) = self.form(account, what.what, true);
                page.append(&form);
                *self.0.save.borrow_mut() = Some(save);
            }
            AddWhat::Online => {
                page.append(&info_group(
                    &i18n("Added in GNOME Online Accounts"),
                    &i18n("Google and Microsoft 365 sign in through GNOME Online Accounts. Add the account there with Calendar on, and its calendars show here."),
                    Some((
                        i18n("Open Online Accounts"),
                        Rc::new(crate::ui::accounts::open_online_accounts),
                    )),
                ));
                *self.0.save.borrow_mut() = None;
            }
        }
        self.0.save_btn.set_visible(self.0.save.borrow().is_some());
        self.0.slot.set_child(Some(&page));
        self.push_editor();
    }

    /// The form for an account: a new one for the add page's kind, or the
    /// account itself; and what Save does with it.
    fn form(&self, account: Account, what: AddWhat, adding: bool) -> (gtk::Widget, SaveAction) {
        let (preset, hint) = match what {
            AddWhat::CalDav { server, hint } => (server.filter(|_| adding), hint),
            AddWhat::Online => (None, ""),
        };
        let new = account.uid.is_empty();
        let server = adw::PreferencesGroup::new();
        server.set_title(&i18n("Server"));
        if new && !hint.is_empty() {
            server.set_description(Some(&i18n(hint)));
        }
        let name = adw::EntryRow::new();
        name.set_title(&i18n("Name (optional)"));
        name.set_text(&account.name);
        let url = adw::EntryRow::new();
        url.set_title(&i18n("Server"));
        url.set_text(&account.url);
        url.set_input_purpose(gtk::InputPurpose::Url);
        // A known service's server is not the user's to type.
        url.set_visible(preset.is_none());
        server.add(&name);
        server.add(&url);

        let signin = adw::PreferencesGroup::new();
        signin.set_title(&i18n("Sign-in"));
        let user = adw::EntryRow::new();
        user.set_title(&i18n("Username"));
        user.set_text(&account.user);
        let pass = adw::PasswordEntryRow::new();
        pass.set_title(&i18n("Password"));
        // Asked off the main thread: the keyring may wait on its user (#466).
        if !new {
            let (a, pass) = (account.clone(), pass.clone());
            crate::config::keyring_then(
                move || carddav::has_password(&a),
                move |saved| {
                    if saved {
                        pass.set_title(&i18n("Password (leave empty to keep)"));
                    }
                },
            );
        }
        signin.add(&user);
        signin.add(&pass);
        let w = self.weak();
        pass.connect_entry_activated(move |_| with(&w, |a| a.save_clicked()));
        if new {
            let (url, user, pass) = (url.clone(), user.clone(), pass.clone());
            glib::idle_add_local_once(move || {
                if url.is_visible() && url.text().is_empty() {
                    url.grab_focus();
                } else if user.text().is_empty() {
                    user.grab_focus();
                } else {
                    pass.grab_focus();
                }
            });
        }

        let error = gtk::Label::new(None);
        error.add_css_class("error");
        error.set_wrap(true);
        error.set_xalign(0.0);
        error.set_visible(false);
        let form = gtk::Box::new(gtk::Orientation::Vertical, 24);
        form.append(&server);
        form.append(&signin);
        form.append(&error);

        let w = self.weak();
        let save: SaveAction = Rc::new(move || {
            let fail = |text: &str, row: &gtk::Widget| {
                error.set_label(text);
                error.set_visible(true);
                row.grab_focus();
                false
            };
            let address = preset
                .map(str::to_string)
                .unwrap_or_else(|| url.text().trim().to_string());
            if let Err(e) = carddav::parse_url(&address) {
                return fail(&e, url.upcast_ref());
            }
            if user.text().trim().is_empty() {
                return fail(&i18n("Enter the user name."), user.upcast_ref());
            }
            if new && pass.text().is_empty() {
                return fail(&i18n("Enter the password."), pass.upcast_ref());
            }
            let mut a = account.clone();
            a.name = name.text().trim().to_string();
            a.url = address;
            a.user = user.text().trim().to_string();
            let password = pass.text().to_string();
            with(&w, |this| this.save_account(a, password));
            true
        });
        (form.upcast(), save)
    }

    /// Save an account, show it at once, wait for EDS to look at the
    /// server, and say what it found.
    fn save_account(&self, account: Account, password: String) {
        self.toast(&i18n_f(
            "Looking for calendars on {name}…",
            &[("name", &account.title())],
        ));
        let w = self.weak();
        glib::spawn_future_local(async move {
            let signing_in = !password.is_empty();
            let saved = gtk::gio::spawn_blocking(move || {
                let password = (!password.is_empty()).then_some(password);
                carddav::save(&account, password.as_deref())
            })
            .await
            .unwrap_or_else(|_| Err(String::new()));
            let uid = match saved {
                Ok(uid) => uid,
                Err(e) => {
                    with(&w, |a| a.toast(&e));
                    return;
                }
            };
            with(&w, |a| a.load());
            let found = gtk::gio::spawn_blocking(move || {
                carddav::await_books(&uid, LOOK_LIMIT, signing_in).map(|a| {
                    let s = carddav::status(&a);
                    (a, s)
                })
            })
            .await
            .ok()
            .flatten();
            with(&w, |a| {
                if let Some((account, status)) = found {
                    a.report(&account, &status);
                }
                a.load();
                (a.0.calls.changed)();
            });
        });
    }

    fn report(&self, account: &Account, status: &Status) {
        let name = account.title();
        let n = account.books.len() as u32;
        let text = match status.problem() {
            Some(problem) => i18n_f(
                "{name}: {problem}",
                &[("name", &name), ("problem", &problem)],
            ),
            None if n == 0 => i18n_f("No calendars were found on {name} yet.", &[("name", &name)]),
            None => ni18n_f(
                "Found {n} calendar on {name}",
                "Found {n} calendars on {name}",
                n,
                &[("n", &n.to_string()), ("name", &name)],
            ),
        };
        self.toast(&text);
    }

    /// Ask before removing the open page's account.
    pub(super) fn confirm_remove(&self) {
        let uid = self.0.editing.borrow().clone();
        let account = self.0.rows.borrow().iter().find_map(|r| match r {
            Row::CalDav { account, .. } if !uid.is_empty() && account.uid == uid => {
                Some(account.clone())
            }
            _ => None,
        });
        let Some(account) = account else {
            return;
        };
        let parent = relm4::main_application().active_window();
        let w = self.weak();
        crate::ui::dialog::confirm_destructive(
            parent.as_ref(),
            &i18n_f("Remove {name}?", &[("name", &account.title())]),
            &i18n("Evolution and other apps stop seeing them too. Nothing on the server changes."),
            "remove",
            &i18n("Remove"),
            move || {
                with(&w, |a| {
                    a.close_editor();
                    a.run(move || carddav::remove(&account).err());
                });
            },
        );
    }
}

/// A note, with a button to where the thing is changed when there is one.
fn info_group(
    title: &str,
    text: &str,
    button: Option<(String, Rc<dyn Fn()>)>,
) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::new();
    let row = adw::ActionRow::new();
    row.set_title(&glib::markup_escape_text(title));
    row.set_subtitle(&glib::markup_escape_text(text));
    row.set_subtitle_lines(4);
    if let Some((label, open)) = button {
        let b = gtk::Button::with_label(&label);
        b.set_valign(gtk::Align::Center);
        b.connect_clicked(move |_| open());
        row.add_suffix(&b);
    }
    group.add(&row);
    group
}
