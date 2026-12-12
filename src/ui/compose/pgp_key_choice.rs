//! The OpenPGP key a message is signed with (#759): when the From address
//! has more than one key of the user's (a gpg key and a v6 key in Sequoia's
//! key store, say), turning on Sign or Encrypt lists them under the button,
//! and a right click on either lists them again. The account's choice in
//! Settings is the one ticked to start with.

use adw::prelude::*;
use relm4::prelude::*;

use super::host::pgp_tooltip;
use super::messages::ComposeInput;
use super::{Compose, ComposeWidgets};
use crate::i18n::i18n;
use crate::ui::context_menu::{hold_for_menu, show_context_menu_with_header, MenuEntry};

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
        self.own_keys.clear();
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
                .collect();
            let _ = out.send(ComposeInput::OwnKeys {
                generation,
                keys,
                account_key,
            });
        });
    }

    /// Handles [`ComposeInput::OwnKeys`]. With a choice to make, the
    /// ticked key is set for the message from the start, so what is sent
    /// is what the list shows.
    pub(super) fn on_own_keys(
        &mut self,
        generation: u64,
        keys: Vec<crate::mail::pgp::KeyInfo>,
        account_key: Option<String>,
    ) {
        if generation != self.pgp_keys_generation {
            return;
        }
        if keys.len() < 2 {
            self.own_keys.clear();
            return;
        }
        let ticked = account_key
            .filter(|a| keys.iter().any(|k| k.fingerprint.eq_ignore_ascii_case(a)))
            .unwrap_or_else(|| keys[0].fingerprint.clone());
        self.pgp_key_choice = Some(ticked);
        self.own_keys = keys;
    }

    /// Handles [`ComposeInput::ChoosePgpKey`].
    pub(super) fn on_choose_pgp_key(&mut self, fingerprint: String) {
        self.pgp_key_choice = Some(fingerprint);
    }

    /// The list of keys, under the Sign or Encrypt button, or under the
    /// actions button that stands in for both in a narrow pane. Nothing
    /// when there is only one key.
    pub(super) fn show_key_menu(
        &self,
        encrypt: bool,
        widgets: &ComposeWidgets,
        sender: &ComponentSender<Self>,
    ) {
        if self.own_keys.len() < 2 {
            return;
        }
        let anchor: gtk::Widget = if self.narrow {
            widgets.overflow_btn.clone().upcast()
        } else if encrypt {
            widgets.encrypt_btn.clone().upcast()
        } else {
            widgets.sign_btn.clone().upcast()
        };
        let entries = self
            .own_keys
            .iter()
            .map(|key| {
                let input = sender.input_sender().clone();
                let fpr = key.fingerprint.clone();
                // Who it is for, its whole fingerprint under that, and on
                // hover what kind of key it is: two keys for one address
                // tell apart by all three (#759).
                MenuEntry::new(key.primary_uid(), move || {
                    input.emit(ComposeInput::ChoosePgpKey(fpr.clone()))
                })
                .subtitle_markup(format!(
                    "<span font_family=\"monospace\">{}</span>",
                    crate::mail::pgp::fingerprint_markup(
                        &key.fingerprint,
                        key.fingerprint.len() > 40
                    )
                ))
                .tooltip(key_tooltip(key))
                .icon("security-high-symbolic")
                .selected(
                    self.pgp_key_choice
                        .as_deref()
                        .is_some_and(|c| c.eq_ignore_ascii_case(&key.fingerprint)),
                )
            })
            .collect();
        show_context_menu_with_header(
            &anchor,
            (anchor.width() / 2) as f64,
            anchor.height() as f64,
            Some(&i18n("OpenPGP Key")),
            vec![entries],
        );
    }

    /// A Sign or Encrypt button's tooltip: what it does, whether it is on,
    /// and, when there is a choice, the key.
    pub(super) fn pgp_button_tooltip(&self, action: &str, on: bool) -> String {
        let base = pgp_tooltip(action, on);
        let label = self.pgp_key_choice.as_deref().and_then(|c| {
            self.own_keys
                .iter()
                .find(|k| k.fingerprint.eq_ignore_ascii_case(c))
                .map(|k| k.choice_label())
        });
        match label {
            Some(label) => format!("{base}\n{label}"),
            None => base,
        }
    }
}

/// What a key in the list is, on hover: its version and algorithms, and
/// where it is kept.
fn key_tooltip(key: &crate::mail::pgp::KeyInfo) -> String {
    let mut lines = vec![key.kind_label()];
    if key.sequoia {
        lines.push(i18n("In Sequoia’s key store"));
    }
    if key.uids.len() > 1 {
        lines.extend(key.uids.iter().skip(1).cloned());
    }
    lines.join("\n")
}

/// A right click, or a held touch, on Sign or Encrypt lists the keys, to
/// change the key while the button stays on.
pub(super) fn key_menu_on_right_click(widgets: &ComposeWidgets, sender: &ComponentSender<Compose>) {
    for (button, encrypt) in [
        (widgets.sign_btn.clone(), false),
        (widgets.encrypt_btn.clone(), true),
    ] {
        let click = gtk::GestureClick::builder().button(3).build();
        let input = sender.input_sender().clone();
        click.connect_pressed(move |g, _, _, _| {
            g.set_state(gtk::EventSequenceState::Claimed);
            input.emit(ComposeInput::PgpKeyMenu { encrypt });
        });
        hold_for_menu(&button, &click);
        button.add_controller(click);
    }
}
