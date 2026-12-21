//! S/MIME in the composer: the Send menu's Sign (#478) and Encrypt with
//! S/MIME (#847). They show for a From with a certificate of its own; Sign
//! starts as the account says, until the user changes it for this message.
//!
//! A message goes out with OpenPGP or with S/MIME, never both. While Sign or
//! Encrypt is on for OpenPGP, S/MIME's Sign is greyed and unticked, so the
//! menu says what will go out. While S/MIME encrypts, its lock is in the
//! header in place of OpenPGP's toggles.

use std::collections::HashMap;

use adw::prelude::*;
use relm4::prelude::*;

use super::messages::ComposeInput;
use super::{Compose, ComposeWidgets};
use crate::i18n::i18n;
use crate::mail::smime::{bcc_problem, own_uses, Encryptor, OwnUses, RecipientCertificate};
use crate::ui::recipient_row::KeyBadge;

/// What the composer's S/MIME part is sent.
#[derive(Debug)]
pub(crate) enum SmimeInput {
    /// The Send menu's checks.
    Sign(bool),
    Encrypt(bool),
    /// What the From's own certificates can do, for the From of this
    /// generation.
    Own {
        generation: u64,
        own: OwnUses,
    },
    /// The recipients' certificates, for the recipients of this generation.
    Found {
        generation: u64,
        found: Vec<RecipientCertificate>,
    },
    /// The check before a send answered, for these inputs.
    Checked {
        checked: Vec<String>,
        problems: Vec<String>,
    },
}

/// The S/MIME side of one message.
pub(super) struct SmimeState {
    pub(super) sign: bool,
    /// Sign was set by hand, so it no longer follows the account.
    sign_touched: bool,
    /// Sign came on with Encrypt, and goes off with it.
    sign_with_encrypt: bool,
    pub(super) encrypt: bool,
    pub(super) sign_check: gtk::CheckButton,
    pub(super) encrypt_check: gtk::CheckButton,
    own: OwnUses,
    own_generation: u64,
    /// By lowercased address, as last looked up; what the badges show.
    found: HashMap<String, RecipientCertificate>,
    /// The check before a send is running: Send waits for it.
    pub(super) checking: bool,
    /// What the last passing check covered; a Send with the same goes on.
    cleared: Option<Vec<String>>,
    /// Over a message that quotes S/MIME mail: it goes out readable.
    banner: Option<adw::Banner>,
}

impl SmimeState {
    pub(super) fn new(encrypt: bool, sender: &ComponentSender<Compose>) -> SmimeState {
        let check = |label: String, input: fn(bool) -> SmimeInput| {
            let check = gtk::CheckButton::with_label(&label);
            check.add_css_class("context-menu-item");
            check.set_visible(false);
            let out = sender.input_sender().clone();
            check.connect_toggled(move |b| out.emit(ComposeInput::Smime(input(b.is_active()))));
            check
        };
        SmimeState {
            sign: false,
            sign_touched: false,
            sign_with_encrypt: false,
            encrypt,
            sign_check: check(i18n("Sign with S/MIME"), SmimeInput::Sign),
            encrypt_check: check(i18n("Encrypt with S/MIME"), SmimeInput::Encrypt),
            own: OwnUses::default(),
            own_generation: 0,
            found: HashMap::new(),
            checking: false,
            cleared: None,
            banner: None,
        }
    }

    /// What the header's lock says.
    pub(super) fn tooltip(&self) -> String {
        if self.sign {
            i18n("Encrypted and signed with S/MIME. The subject is not encrypted.")
        } else {
            i18n("Encrypted with S/MIME. The subject is not encrypted.")
        }
    }

    /// The badge for a recipient while the message is to be encrypted.
    fn badge(&self, addr: &str, hidden: bool) -> Option<KeyBadge> {
        let missing = |tooltip| KeyBadge {
            icon: "channel-insecure-symbolic",
            class: "key-missing",
            tooltip,
        };
        if hidden {
            return bcc_problem(&[addr.to_string()]).map(missing);
        }
        Some(match &self.found.get(addr)?.found {
            Ok(certificate) => KeyBadge {
                icon: "channel-secure-symbolic",
                class: "key-found",
                tooltip: certificate.summary(),
            },
            Err(problem) => missing(problem.text(addr, false)),
        })
    }
}

impl Compose {
    /// OpenPGP's toggles: with a gpg, room, and no S/MIME in their place.
    pub(super) fn pgp_buttons_shown(&self) -> bool {
        crate::mail::pgp::available() && !self.narrow && !self.smime.encrypt
    }

    /// It goes out encrypted, with either.
    pub(super) fn encrypts(&self) -> bool {
        self.encrypt || self.smime.encrypt
    }

    /// The From identity's account signs with S/MIME.
    fn account_signs_smime(&self, widgets: &ComposeWidgets) -> bool {
        let idx = widgets.from_row.selected() as usize;
        self.accounts.get(idx).is_some_and(|a| a.smime_sign)
    }

    /// Set up as the composer opens. `quotes_smime`: what it answers or
    /// forwards came encrypted.
    pub(super) fn start_smime(
        &mut self,
        quotes_smime: bool,
        widgets: &ComposeWidgets,
        sender: &ComponentSender<Self>,
    ) {
        if quotes_smime {
            let banner = adw::Banner::new(&i18n(
                "The original was encrypted. This message will be sent unencrypted.",
            ));
            widgets.toolbar_root.add_top_bar(&banner);
            self.smime.banner = Some(banner);
        }
        self.follow_account_smime(widgets, sender);
        if self.smime.encrypt {
            self.editor.pause_grammar(true);
        }
    }

    /// Follow the From: its account's setting, unless the user has chosen
    /// for this message, and what its certificates can do, asked off the
    /// main thread.
    pub(super) fn follow_account_smime(
        &mut self,
        widgets: &ComposeWidgets,
        sender: &ComponentSender<Self>,
    ) {
        if !self.smime.sign_touched {
            self.smime.sign = self.account_signs_smime(widgets);
            self.smime.sign_with_encrypt = false;
        }
        self.smime.own = OwnUses::default();
        self.smime.own_generation += 1;
        self.show_smime(widgets);
        let idx = widgets.from_row.selected() as usize;
        let Some(account) = self.accounts.get(idx) else {
            return;
        };
        let (generation, email) = (self.smime.own_generation, account.email.clone());
        let out = sender.input_sender().clone();
        std::thread::spawn(move || {
            let own = own_uses(&email);
            let _ = out.send(ComposeInput::Smime(SmimeInput::Own { generation, own }));
        });
    }

    /// Put the checks and the banner where the message
    /// is. Setting a check echoes back as an input that says what is so
    /// already, or that [`Self::on_smime`] ignores.
    pub(super) fn show_smime(&self, widgets: &ComposeWidgets) {
        let smime = &self.smime;
        let pgp = self.sign || self.encrypt;
        let sign = &smime.sign_check;
        sign.set_visible(self.account_signs_smime(widgets) || smime.own.signs);
        sign.set_sensitive(!pgp);
        sign.set_tooltip_text(
            pgp.then(|| i18n("Mail sent with OpenPGP is not signed with S/MIME."))
                .as_deref(),
        );
        let encrypt = &smime.encrypt_check;
        encrypt.set_visible(smime.own.encrypts || smime.encrypt);
        encrypt.set_sensitive(!self.encrypt);
        encrypt.set_tooltip_text(Some(&if self.encrypt {
            i18n("This message is encrypted with OpenPGP.")
        } else {
            i18n("The subject is not encrypted.")
        }));
        for (check, on) in [(sign, smime.sign && !pgp), (encrypt, smime.encrypt)] {
            if check.is_active() != on {
                check.set_active(on);
            }
        }
        if let Some(banner) = &smime.banner {
            banner.set_revealed(!self.encrypts());
        }
    }

    /// Handles [`ComposeInput::Smime`].
    pub(super) fn on_smime(
        &mut self,
        input: SmimeInput,
        widgets: &ComposeWidgets,
        sender: &ComponentSender<Self>,
    ) {
        match input {
            SmimeInput::Sign(on) => {
                if self.sign || self.encrypt || on == self.smime.sign {
                    return;
                }
                self.smime.sign = on;
                self.smime.sign_touched = true;
                self.smime.sign_with_encrypt = false;
            }
            SmimeInput::Encrypt(on) => {
                if self.encrypt || on == self.smime.encrypt {
                    return;
                }
                self.set_smime_encrypt(on, widgets, sender);
            }
            SmimeInput::Own { generation, own } => {
                if generation != self.smime.own_generation {
                    return;
                }
                self.smime.own = own;
                self.sign_what_is_encrypted();
                self.show_smime(widgets);
            }
            SmimeInput::Found { generation, found } => {
                for r in found {
                    self.smime.found.insert(r.addr.clone(), r);
                }
                if generation == self.key_generation {
                    self.show_key_badges(widgets);
                }
            }
            SmimeInput::Checked { checked, problems } => {
                self.smime.checking = false;
                if problems.is_empty() {
                    self.smime.cleared = Some(checked);
                    sender.input_sender().emit(ComposeInput::Send);
                } else {
                    ask_unencrypted(&problems, widgets, sender);
                }
            }
        }
    }

    /// Encrypted mail is signed too when it can be: encryption alone does
    /// not say who wrote it.
    fn sign_what_is_encrypted(&mut self) {
        let smime = &mut self.smime;
        if smime.encrypt && smime.own.signs && !smime.sign && !smime.sign_touched {
            smime.sign = true;
            smime.sign_with_encrypt = true;
        }
    }

    fn set_smime_encrypt(
        &mut self,
        on: bool,
        widgets: &ComposeWidgets,
        sender: &ComponentSender<Self>,
    ) {
        self.smime.encrypt = on;
        if on {
            if self.sign {
                self.sign = false;
                self.sign_expected = Some(false);
                widgets.sign_btn.set_active(false);
            }
            self.sign_what_is_encrypted();
        } else {
            if std::mem::take(&mut self.smime.sign_with_encrypt) {
                self.smime.sign = false;
            }
            self.follow_account_signing(widgets);
            // At once, as a Send may be next in line, before the toggle
            // answers.
            self.sign = widgets.sign_btn.is_active();
        }
        self.editor.pause_grammar(on);
        self.show_smime(widgets);
        // The badges are of the other kind now, and may need looking up.
        sender.input(ComposeInput::RecipientsChanged);
    }

    /// Look up the certificates of `addrs` off the main thread.
    pub(super) fn look_up_certificates(
        &self,
        generation: u64,
        addrs: Vec<String>,
        sender: &ComponentSender<Self>,
    ) {
        let out = sender.input_sender().clone();
        std::thread::spawn(move || {
            let found = Encryptor::system().recipients(&addrs);
            let _ = out.send(ComposeInput::Smime(SmimeInput::Found { generation, found }));
        });
    }

    /// The certificate badges, while the message is to be encrypted.
    pub(super) fn show_certificate_badges(&self, widgets: &ComposeWidgets) {
        let mut open = widgets.to_row.addresses();
        open.extend(widgets.cc_row.addresses());
        let idx = widgets.from_row.selected() as usize;
        open.extend(self.accounts.get(idx).map(|a| a.email.to_lowercase()));
        for row in [&widgets.to_row, &widgets.cc_row] {
            row.set_key_badges(&|addr: &str| self.smime.badge(addr, false));
        }
        widgets
            .bcc_row
            .set_key_badges(&|addr: &str| self.smime.badge(addr, !open.iter().any(|a| a == addr)));
    }

    /// Before an encrypted message leaves: whether it can be encrypted to
    /// everyone. gpgsm and the certificate authorities answer on a worker
    /// thread, and the answer sends again, as with OpenPGP's check. True
    /// while the send waits for it.
    pub(super) fn smime_check_pending(
        &mut self,
        from: String,
        [to, cc, bcc]: [&str; 3],
        sender: &ComponentSender<Self>,
    ) -> bool {
        if !self.smime.encrypt {
            return false;
        }
        let checked: Vec<String> = [&from, to, cc, bcc].map(str::to_string).to_vec();
        if self.smime.cleared.take().as_ref() == Some(&checked) {
            return false;
        }
        if self.smime.checking {
            return true;
        }
        self.smime.checking = true;
        let (visible, hidden) = crate::worker::split_addresses(to, cc, bcc, &from);
        let out = sender.input_sender().clone();
        std::thread::spawn(move || {
            let mut problems = Encryptor::system().problems(&from, &visible);
            problems.extend(bcc_problem(&hidden));
            let _ = out.send(ComposeInput::Smime(SmimeInput::Checked {
                checked,
                problems,
            }));
        });
        true
    }
}

/// Say why the message cannot be encrypted. It is never sent readable
/// without the user saying so.
#[allow(deprecated)] // adw::MessageDialog, as in crate::ui::dialog
fn ask_unencrypted(
    problems: &[String],
    widgets: &ComposeWidgets,
    sender: &ComponentSender<Compose>,
) {
    let parent = widgets.to_row.root().and_downcast::<gtk::Window>();
    let dialog = crate::ui::dialog::message_dialog(
        parent.as_ref(),
        Some(&i18n("Cannot Encrypt With S/MIME")),
        Some(&problems.join("\n\n")),
    );
    dialog.add_response("cancel", &i18n("Cancel"));
    dialog.add_response("send", &i18n("Send Unencrypted"));
    dialog.set_response_appearance("send", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    let out = sender.input_sender().clone();
    dialog.connect_response(None, move |_, resp| {
        if resp == "send" {
            out.emit(ComposeInput::Smime(SmimeInput::Encrypt(false)));
            out.emit(ComposeInput::Send);
        }
    });
    dialog.present();
}
