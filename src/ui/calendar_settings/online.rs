//! Settings → Calendars → Online Meetings (#898): the accounts the event
//! editor makes meetings with.

use std::rc::Rc;

use adw::prelude::*;

use crate::config::{load_online_meetings, update_online_meetings, MeetingAccount};
use crate::i18n::{i18n, i18n_f};
use crate::services::online_meetings::{Service, SERVICES};

pub(super) fn group() -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::new();
    group.set_title(&i18n("Online Meetings"));
    for service in SERVICES {
        add(&group, service);
    }
    group
}

/// A service's rows: who is signed in with the button that changes it, and
/// before that the app to sign in as, where this build has none.
fn add(group: &adw::PreferencesGroup, service: &'static dyn Service) {
    let row = adw::ActionRow::new();
    row.set_title(service.name());
    let button = gtk::Button::new();
    button.set_valign(gtk::Align::Center);
    row.add_suffix(&button);
    group.add(&row);
    let app = adw::EntryRow::new();
    app.set_title(&i18n_f("{service} public client ID", &[("service", service.name())]));
    app.set_text(&load_online_meetings().account(service.id()).client_id);
    group.add(&app);
    let source = i18n_f("The ID is from an app you create at {site}.", &[("site", service.app_site())]);

    let show: Rc<dyn Fn()> = {
        let (row, button, app, group) = (row.clone(), button.clone(), app.clone(), group.clone());
        Rc::new(move || {
            let user = load_online_meetings().account(service.id()).user;
            let on = !user.is_empty();
            row.set_subtitle(&if on {
                i18n_f("Connected as {who}.", &[("who", &gtk::glib::markup_escape_text(&user))])
            } else {
                String::new()
            });
            button.set_label(&if on { i18n("Disconnect") } else { i18n("Connect…") });
            let own_app = service.client_id().is_empty();
            app.set_visible(!on && own_app);
            group.set_description((!on && own_app).then_some(source.as_str()));
            button.set_sensitive(on || !own_app || !app.text().trim().is_empty());
        })
    };
    show();
    {
        let button = button.clone();
        app.connect_changed(move |a| button.set_sensitive(!a.text().trim().is_empty()));
    }
    button.connect_clicked(move |b| {
        b.set_sensitive(false);
        let account = load_online_meetings().account(service.id());
        let (row, app, show) = (row.clone(), app.clone(), show.clone());
        if !account.user.is_empty() {
            gtk::glib::spawn_future_local(async move {
                let _ = gtk::gio::spawn_blocking(move || {
                    service.sign_out(&account);
                    update_online_meetings(|f| {
                        f.set_account(MeetingAccount {
                            user: String::new(),
                            ..account
                        });
                    });
                })
                .await;
                show();
            });
            return;
        }
        // The build's own app wins over an ID entered before it had one: the
        // entry is hidden by then, so nobody could clear it.
        let own = if service.client_id().is_empty() { app.text().trim().to_string() } else { String::new() };
        app.set_sensitive(false);
        row.set_subtitle(&i18n("Waiting for the sign-in in your browser…"));
        gtk::glib::spawn_future_local(async move {
            let r = gtk::gio::spawn_blocking(move || {
                let client = if own.is_empty() { service.client_id() } else { own.clone() };
                let user = service.sign_in(&client)?;
                update_online_meetings(|f| {
                    f.set_account(MeetingAccount {
                        service: service.id().to_string(),
                        client_id: own,
                        user,
                    });
                });
                Ok::<(), String>(())
            })
            .await
            .unwrap_or_else(|_| Err(String::new()));
            app.set_sensitive(true);
            show();
            if let Err(e) = r {
                let e = gtk::glib::markup_escape_text(&e);
                row.set_subtitle(&i18n_f("Could not sign in: {e}", &[("e", &e)]));
            }
        });
    });
}
