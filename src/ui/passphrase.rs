//! The window that asks for a key's passphrase where gpg-agent's own prompt
//! does not work (#847; see `crate::mail::passphrase`), and the passphrases
//! the user had remembered.

use std::cell::RefCell;
use std::sync::mpsc::{sync_channel, SyncSender};

use adw::prelude::*;

use crate::i18n::{i18n, i18n_f};
use crate::mail::passphrase::{Answer, Desk, Purpose, Request, SecretKey};
use crate::mail::pgp::key_display;

/// The app's window and keyring. Decrypting and signing run off the main
/// thread and wait here for the user.
pub(crate) struct Prompt;

impl Desk for Prompt {
    fn can_ask(&self) -> bool {
        !gtk::glib::MainContext::default().is_owner()
    }

    fn ask(&self, request: &Request) -> Option<Answer> {
        let context = gtk::glib::MainContext::default();
        let (tx, rx) = sync_channel(1);
        let request = request.clone();
        context.invoke(move || show(&request, tx));
        // An error is the window gone unanswered, with the app.
        rx.recv().ok().flatten()
    }

    fn remembered(&self, fingerprint: &str) -> Option<String> {
        crate::config::load_passphrase(fingerprint)
    }

    fn remember(&self, fingerprint: &str, passphrase: &str) {
        if let Err(e) = crate::config::store_passphrase(fingerprint, passphrase) {
            tracing::warn!("could not keep the passphrase in the keyring: {e}");
        }
    }

    fn forget(&self, fingerprint: &str) {
        crate::config::delete_passphrase(fingerprint);
    }
}

thread_local! {
    /// The window that asks for the key to sign a message with.
    static SIGNING: RefCell<Option<gtk::glib::WeakRef<gtk::Window>>> = const { RefCell::new(None) };
}

/// Whether a message waits for its key's passphrase, whose window comes to
/// the front. It is not in the Outbox yet, so quitting now would lose it.
pub(crate) fn holds_a_message() -> bool {
    let open = SIGNING.with_borrow(|w| w.as_ref().and_then(|w| w.upgrade()));
    let open = open.filter(|w| w.is_visible());
    if let Some(window) = &open {
        window.present();
    }
    open.is_some()
}

#[allow(deprecated)] // adw::MessageDialog: as every dialog here, see `dialog`
fn show(request: &Request, answer: SyncSender<Option<Answer>>) {
    // The app may run in the background, its window hidden.
    let parent = relm4::main_application()
        .active_window()
        .filter(|w| w.is_visible());
    let body = match (request.wrong, request.purpose) {
        (true, _) => i18n("Wrong passphrase. Try again."),
        (false, Purpose::Decrypt) => {
            i18n("Enter the passphrase of your key to decrypt this message.")
        }
        (false, Purpose::Sign) => i18n("Enter the passphrase of your key to sign this message."),
    };
    let dialog = crate::ui::dialog::message_dialog(
        parent.as_ref(),
        Some(&i18n("Passphrase Needed")),
        Some(&body),
    );
    dialog.add_response("cancel", &i18n("Cancel"));
    dialog.add_response("unlock", &i18n("Unlock"));
    dialog.set_response_appearance("unlock", adw::ResponseAppearance::Suggested);
    dialog.set_response_enabled("unlock", false);
    dialog.set_default_response(Some("unlock"));
    dialog.set_close_response("cancel");

    let form = gtk::ListBox::new();
    form.add_css_class("boxed-list");
    form.set_selection_mode(gtk::SelectionMode::None);
    if let Some(key) = &request.key {
        form.append(&key_row(key));
    }
    let entry = adw::PasswordEntryRow::new();
    entry.set_title(&i18n("Passphrase"));
    entry.set_activates_default(true);
    form.append(&entry);
    let remember = adw::SwitchRow::new();
    remember.set_title(&i18n("Remember passphrase"));
    remember.set_subtitle(&i18n(
        "In the keyring. Whoever can unlock that can use the key.",
    ));
    if request.keep_as().is_some() {
        form.append(&remember);
    }
    dialog.set_extra_child(Some(&form));

    {
        let dialog = dialog.downgrade();
        entry.connect_changed(move |entry| {
            if let Some(dialog) = dialog.upgrade() {
                dialog.set_response_enabled("unlock", !entry.text().is_empty());
            }
        });
    }
    let field = entry.clone();
    dialog.connect_map(move |_| {
        field.grab_focus();
    });
    let answer = RefCell::new(Some(answer));
    dialog.connect_response(None, move |_, response| {
        if let Some(answer) = answer.take() {
            let _ = answer.send((response == "unlock").then(|| Answer {
                passphrase: entry.text().to_string(),
                remember: remember.is_active(),
            }));
        }
    });
    if request.purpose == Purpose::Sign {
        let window = dialog.upcast_ref::<gtk::Window>().downgrade();
        SIGNING.set(Some(window));
    }
    dialog.present();
}

/// Which key it is: whose, who issued it and the end of its fingerprint.
fn key_row(key: &SecretKey) -> adw::ActionRow {
    let row = adw::ActionRow::new();
    row.set_title(&gtk::glib::markup_escape_text(&key.name));
    let mut facts = Vec::new();
    if let Some(issuer) = &key.issuer {
        facts.push(i18n_f("issued by {issuer}", &[("issuer", issuer)]));
    }
    facts.push(key_display(&key.fingerprint));
    row.set_subtitle(&gtk::glib::markup_escape_text(&facts.join("\n")));
    row
}
