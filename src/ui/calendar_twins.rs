//! The question asked when one account's calendars show twice, because it
//! is set up in two places (#845): in GNOME Online Accounts and in
//! Evolution, say. The answer is kept (see `calendar::twins`), and the
//! accounts' switches in Settings → Accounts → Calendars change it.

use std::cell::{Cell, RefCell};

use adw::prelude::*;
use gtk::glib;

use crate::calendar::prefs::CalendarPrefs;
use crate::calendar::store;
use crate::calendar::twins::{Place, Twins};
use crate::i18n::{i18n, i18n_f};

thread_local! {
    /// The question is on screen.
    static OPEN: Cell<bool> = const { Cell::new(false) };
    /// The accounts asked about in this run: closing the question without
    /// an answer puts it off to the next.
    static ASKED: RefCell<Vec<Vec<String>>> = const { RefCell::new(Vec::new()) };
}

/// What a place an account can be set up in is called.
pub(crate) fn place_name(place: Place) -> String {
    match place {
        Place::Online => i18n("GNOME Online Accounts"),
        Place::Contacts => i18n("Contacts"),
        Place::Hylki => i18n("Hylki"),
        Place::Evolution => i18n("Evolution"),
    }
}

/// Look for calendars that show twice, and ask about the first account the
/// user has not been asked about, over the window `on` is in. `answered`
/// runs once the choice is saved. Nothing is asked while `on` is out of
/// sight or another window of the app is in use: that one may be asking.
pub(crate) fn check(on: &impl IsA<gtk::Widget>, answered: impl Fn() + 'static) {
    let on = on.upcast_ref::<gtk::Widget>().downgrade();
    glib::spawn_future_local(async move {
        let found = gtk::gio::spawn_blocking(|| store::shown_twice(store::backend())).await;
        let new = found
            .unwrap_or_default()
            .into_iter()
            .find(|t| !ASKED.with_borrow(|asked| asked.contains(&ids(t))));
        let (Some(twins), Some(on)) = (new, on.upgrade()) else {
            return;
        };
        let Some(window) = on.root().and_downcast::<gtk::Window>() else {
            return;
        };
        let elsewhere = gtk::Window::list_toplevels()
            .into_iter()
            .filter_map(|w| w.downcast::<gtk::Window>().ok())
            .any(|w| w.is_active() && w != window);
        if OPEN.get() || !on.is_mapped() || elsewhere {
            return;
        }
        ask(&window, twins, answered);
    });
}

fn ids(t: &Twins) -> Vec<String> {
    t.accounts.iter().map(|(a, _)| a.clone()).collect()
}

fn body(t: &Twins) -> String {
    match t.accounts.as_slice() {
        [(_, a), (_, b)] if a != b => i18n_f(
            "{account} is set up in {place} and in {other}. Settings → Accounts can change this later.",
            &[
                ("account", &t.name),
                ("place", &place_name(*a)),
                ("other", &place_name(*b)),
            ],
        ),
        _ => i18n_f(
            "{account} is set up more than once. Settings → Accounts can change this later.",
            &[("account", &t.name)],
        ),
    }
}

#[allow(deprecated)] // adw::MessageDialog, see `dialog`
fn ask(window: &gtk::Window, twins: Twins, answered: impl Fn() + 'static) {
    OPEN.set(true);
    ASKED.with_borrow_mut(|asked| asked.push(ids(&twins)));
    let dialog = super::dialog::message_dialog(
        Some(window),
        Some(&i18n("Calendars Show Twice")),
        Some(&body(&twins)),
    );
    dialog.add_response("twice", &i18n("Show Twice"));
    dialog.add_response("once", &i18n("Show Once"));
    dialog.set_response_appearance("once", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("once"));
    dialog.set_close_response("later");
    dialog.connect_response(None, move |_, response| {
        OPEN.set(false);
        match (response, twins.accounts.first()) {
            ("once", Some((best, _))) => CalendarPrefs::update(|p| p.choose_one(&twins, best)),
            ("twice", _) => CalendarPrefs::update(|p| p.choose(&twins, None)),
            _ => return,
        }
        answered();
    });
    dialog.present();
}
