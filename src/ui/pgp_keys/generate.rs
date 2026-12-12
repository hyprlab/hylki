//! Generating a key from the Encryption page (#133): the form, and gpg
//! making the key off the main thread.

use adw::prelude::*;
use relm4::prelude::*;

use super::{PgpKeys, PgpKeysCmd, PgpKeysInput};
use crate::i18n::i18n;
use crate::mail::pgp::{self, Gpg};

/// The expiry choices offered when generating a key, in combo order.
const EXPIRIES: &[(&str, &str)] = &[
    (crate::i18n::i18n_noop("2 years"), "2y"),
    (crate::i18n::i18n_noop("1 year"), "1y"),
    (crate::i18n::i18n_noop("5 years"), "5y"),
    (crate::i18n::i18n_noop("Never"), "never"),
];

impl PgpKeys {
    /// The form for a new key: which identity, how long it lasts, and the
    /// passphrase that protects it.
    #[allow(deprecated)] // adw::MessageDialog: AlertDialog would change how it looks
    pub(super) fn generate_dialog(&self, sender: &ComponentSender<Self>) {
        let parent = relm4::main_application().active_window();
        let dialog = crate::ui::dialog::message_dialog(
            parent.as_ref(),
            Some(&i18n("Generate a Key")),
            Some(&i18n("This will be kept in the GnuPG keyring. The passphrase is asked for when the key is used.")),
        );
        dialog.add_response("cancel", &i18n("Cancel"));
        dialog.add_response("generate", &i18n("Generate"));
        dialog.set_response_appearance("generate", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("generate"));

        let form = gtk::ListBox::new();
        form.add_css_class("boxed-list");
        form.set_selection_mode(gtk::SelectionMode::None);

        let name_row = adw::EntryRow::new();
        name_row.set_title(&i18n("Name"));
        let email_row = adw::ComboRow::new();
        email_row.set_title(&i18n("Address"));
        let emails: Vec<String> = self.identities.iter().map(|(_, e)| e.clone()).collect();
        let email_refs: Vec<&str> = emails.iter().map(String::as_str).collect();
        email_row.set_model(Some(&gtk::StringList::new(&email_refs)));
        if let Some((name, _)) = self.identities.first() {
            name_row.set_text(name);
        }
        {
            let identities = self.identities.clone();
            let name_row = name_row.clone();
            email_row.connect_selected_notify(move |row| {
                if let Some((name, _)) = identities.get(row.selected() as usize) {
                    name_row.set_text(name);
                }
            });
        }
        let expiry_row = adw::ComboRow::new();
        expiry_row.set_title(&i18n("Expires"));
        let labels: Vec<String> = EXPIRIES.iter().map(|(l, _)| i18n(l)).collect();
        let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        expiry_row.set_model(Some(&gtk::StringList::new(&label_refs)));
        let pass_row = adw::PasswordEntryRow::new();
        pass_row.set_title(&i18n("Passphrase"));
        let confirm_row = adw::PasswordEntryRow::new();
        confirm_row.set_title(&i18n("Confirm passphrase"));
        for row in [
            name_row.clone().upcast::<gtk::Widget>(),
            email_row.clone().upcast(),
            expiry_row.clone().upcast(),
            pass_row.clone().upcast(),
            confirm_row.clone().upcast(),
        ] {
            form.append(&row);
        }
        dialog.set_extra_child(Some(&form));

        let s = sender.clone();
        let identities = self.identities.clone();
        dialog.connect_response(None, move |dialog, resp| {
            if resp != "generate" {
                return;
            }
            let email = identities
                .get(email_row.selected() as usize)
                .map(|(_, e)| e.clone())
                .unwrap_or_default();
            let pass = pass_row.text().to_string();
            if pass != confirm_row.text() {
                let parent = dialog.transient_for();
                crate::ui::dialog::alert(
                    parent.as_ref(),
                    &i18n("The Passphrases Differ"),
                    &i18n("Type the same passphrase twice."),
                );
                return;
            }
            let expire = EXPIRIES
                .get(expiry_row.selected() as usize)
                .map(|(_, v)| v.to_string())
                .unwrap_or_else(|| "2y".into());
            s.input(PgpKeysInput::GenerateConfirmed {
                name: name_row.text().to_string(),
                email,
                expire,
                passphrase: pass,
            });
        });
        dialog.present();
    }

    /// Make a key pair off the main thread.
    pub(super) fn on_generate_confirmed(
        &mut self,
        name: String,
        email: String,
        expire: String,
        passphrase: String,
        sender: &ComponentSender<Self>,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.toast(&i18n("Generating the key…"));
        sender.oneshot_command(async move {
            let r = tokio::task::spawn_blocking(move || {
                pgp::generate_key(&Gpg::system(), &name, &email, &expire, &passphrase)
            })
            .await
            .unwrap_or_else(|_| Err("task failed".into()));
            PgpKeysCmd::Generated(r)
        });
    }
}
