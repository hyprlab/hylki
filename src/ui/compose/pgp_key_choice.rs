//! The OpenPGP key a message is signed with (#759): when the From address
//! has more than one key of the user's (a gpg key and a v6 key in Sequoia's
//! key store, say), the Send menu lists them. The account's choice in
//! Settings is the one ticked to start with.

use adw::prelude::*;
use relm4::prelude::*;

use super::messages::ComposeInput;
use super::{Compose, ComposeWidgets};
use crate::i18n::i18n;

impl Compose {
    /// List the From identity's keys off the main thread (gpg can keep a
    /// stale lock for seconds, #316). A new From starts from its account's
    /// choice again.
    pub(super) fn load_own_keys(
        &mut self,
        widgets: &ComposeWidgets,
        sender: &ComponentSender<Self>,
    ) {
        self.pgp_keys_generation += 1;
        self.pgp_key_choice = None;
        self.pgp_key_menu.set_visible(false);
        let idx = widgets.from_row.selected() as usize;
        let Some(account) = self.accounts.get(idx) else {
            return;
        };
        if !crate::mail::pgp::available() {
            return;
        }
        let generation = self.pgp_keys_generation;
        let email = account.email.trim().to_ascii_lowercase();
        let account_key = account.pgp_key.clone();
        let out = sender.input_sender().clone();
        std::thread::spawn(move || {
            let keys = crate::mail::pgp::list_keys(&crate::mail::pgp::Gpg::system(), true)
                .into_iter()
                .filter(|k| {
                    k.usable()
                        && k.can_sign
                        && (k.emails().contains(&email)
                            || account_key
                                .as_deref()
                                .is_some_and(|c| k.fingerprint.eq_ignore_ascii_case(c)))
                })
                .map(|k| (k.fingerprint.clone(), k.choice_label()))
                .collect();
            let _ = out.send(ComposeInput::OwnKeys {
                generation,
                keys,
                account_key,
            });
        });
    }

    /// Handles [`ComposeInput::OwnKeys`]: the Send menu's list, shown only
    /// when there is a choice to make.
    pub(super) fn on_own_keys(
        &mut self,
        generation: u64,
        keys: Vec<(String, String)>,
        account_key: Option<String>,
        sender: &ComponentSender<Self>,
    ) {
        if generation != self.pgp_keys_generation {
            return;
        }
        let menu = &self.pgp_key_menu;
        while let Some(child) = menu.first_child() {
            menu.remove(&child);
        }
        menu.set_visible(keys.len() > 1);
        if keys.len() < 2 {
            return;
        }
        let ticked = account_key
            .filter(|a| keys.iter().any(|(f, _)| f.eq_ignore_ascii_case(a)))
            .unwrap_or_else(|| keys[0].0.clone());
        menu.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let heading = gtk::Label::new(Some(&i18n("OpenPGP Key")));
        heading.set_xalign(0.0);
        heading.add_css_class("dim-label");
        heading.add_css_class("caption-heading");
        heading.add_css_class("context-menu-item");
        menu.append(&heading);
        let mut first: Option<gtk::CheckButton> = None;
        for (fingerprint, label) in keys {
            let radio = gtk::CheckButton::with_label(&label);
            radio.add_css_class("context-menu-item");
            radio.set_group(first.as_ref());
            radio.set_active(fingerprint.eq_ignore_ascii_case(&ticked));
            let input = sender.input_sender().clone();
            radio.connect_toggled(move |b| {
                if b.is_active() {
                    input.emit(ComposeInput::ChoosePgpKey(fingerprint.clone()));
                }
            });
            menu.append(&radio);
            first.get_or_insert(radio);
        }
    }

    /// Handles [`ComposeInput::ChoosePgpKey`].
    pub(super) fn on_choose_pgp_key(&mut self, fingerprint: String) {
        self.pgp_key_choice = Some(fingerprint);
    }
}

/// The Send menu's place for the list, empty and hidden until there is one.
pub(super) fn key_menu() -> gtk::Box {
    let menu = gtk::Box::new(gtk::Orientation::Vertical, 2);
    menu.set_visible(false);
    menu
}
