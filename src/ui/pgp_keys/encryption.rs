//! What Settings → Encryption shows besides the OpenPGP keys (#759): each
//! account, with the way to its own encryption settings, and S/MIME, whose
//! certificates gpgsm keeps.

use adw::prelude::*;
use relm4::prelude::*;

use super::{PgpKeys, PgpKeysInput};
use crate::i18n::{i18n, i18n_f, ni18n_f};
use crate::mail::smime::{self, Certificate, Gpgsm, Known};

/// Read off the main thread with the keys.
#[derive(Debug, Default)]
pub(crate) struct Extra {
    /// (label, address) per account that sends mail.
    accounts: Vec<(String, String)>,
    /// gpgsm's version, `None` without one.
    gpgsm: Option<String>,
    certificates: Vec<Certificate>,
    correspondents: Vec<Known>,
}

impl Extra {
    pub(super) fn load() -> Extra {
        let accounts = crate::config::load()
            .unwrap_or_default()
            .into_iter()
            .filter(|a| !a.is_local())
            .map(|a| (a.display_label(), a.email.clone()))
            .collect();
        let gpgsm = Gpgsm::system();
        let version = smime::version(&gpgsm);
        let (certificates, correspondents) = if version.is_some() {
            (smime::own_certificates(&gpgsm), smime::correspondents())
        } else {
            Default::default()
        };
        Extra {
            accounts,
            gpgsm: version,
            certificates,
            correspondents,
        }
    }
}

/// An account, opening its editor at its OpenPGP and S/MIME groups.
fn account_row(label: &str, email: &str, sender: &ComponentSender<PgpKeys>) -> adw::ActionRow {
    let row = adw::ActionRow::new();
    row.add_css_class(crate::ui::preferences::NOT_SEARCHED);
    row.set_title(&gtk::glib::markup_escape_text(label));
    if label != email {
        row.set_subtitle(&gtk::glib::markup_escape_text(email));
    }
    row.set_activatable(true);
    row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    let s = sender.clone();
    let email = email.to_string();
    row.connect_activated(move |_| s.input(PgpKeysInput::EditAccount(email.clone())));
    row
}

/// Takes a key's passphrase out of the keyring.
pub(super) fn forget_button(fingerprint: &str, sender: &ComponentSender<PgpKeys>) -> gtk::Button {
    let forget = gtk::Button::with_label(&i18n("Forget Passphrase"));
    forget.set_valign(gtk::Align::Center);
    forget.add_css_class("flat");
    let s = sender.clone();
    let fingerprint = fingerprint.to_string();
    forget.connect_clicked(move |_| s.input(PgpKeysInput::ForgetPassphrase(fingerprint.clone())));
    forget
}

/// A correspondent's certificate, saying so when it cannot be used.
pub(crate) fn known_row(known: &Known) -> adw::ActionRow {
    certificate_row(&known.certificate, known.doubt())
}

/// An S/MIME certificate: who it is for, who issued it, until when, and
/// the `doubt` there is about it.
fn certificate_row(cert: &Certificate, doubt: Option<String>) -> adw::ActionRow {
    let row = adw::ActionRow::new();
    row.add_css_class(crate::ui::preferences::NOT_SEARCHED);
    row.set_title(&gtk::glib::markup_escape_text(&cert.who()));
    let mut facts = vec![i18n_f("issued by {issuer}", &[("issuer", &cert.issuer)])];
    if let Some(exp) = cert.expires {
        let date = chrono::DateTime::from_timestamp(exp, 0)
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_default();
        facts.push(if exp > crate::datefmt::now() {
            i18n_f("expires {date}", &[("date", &date)])
        } else {
            i18n_f("expired {date}", &[("date", &date)])
        });
    }
    let doubtful = doubt.is_some();
    facts.extend(doubt);
    row.set_subtitle(&format!(
        "<span font_family=\"monospace\">{}</span>\n{}",
        crate::mail::pgp::fingerprint_markup(&cert.fingerprint, false),
        gtk::glib::markup_escape_text(&facts.join(" · "))
    ));
    row.set_subtitle_selectable(true);
    if cert.unusable || doubtful {
        row.add_css_class("dim-label");
    }
    row
}

impl PgpKeys {
    /// The accounts and the S/MIME group, from what [`Extra::load`] read.
    pub(super) fn show_extra(&self, extra: Extra, sender: &ComponentSender<Self>) {
        for list in [&self.accounts_list, &self.smime_list] {
            while let Some(row) = list.row_at_index(0) {
                list.remove(&row);
            }
        }
        if let Some(group) = &self.accounts_group {
            group.set_visible(!extra.accounts.is_empty());
        }
        for (label, email) in &extra.accounts {
            self.accounts_list
                .append(&account_row(label, email, sender));
        }
        let status = adw::ActionRow::new();
        status.set_title("gpgsm");
        match &extra.gpgsm {
            Some(version) => {
                status.set_subtitle(&i18n_f("gpgsm {version} found.", &[("version", version)]))
            }
            None => {
                status.set_subtitle(&i18n(
                    "gpgsm was not found. Install it to sign and encrypt mail with S/MIME.",
                ));
                status.add_css_class("error");
            }
        }
        self.smime_list.append(&status);
        if extra.gpgsm.is_some() && extra.certificates.is_empty() {
            let none = adw::ActionRow::new();
            none.add_css_class(crate::ui::preferences::NOT_SEARCHED);
            none.set_title(&i18n("No certificate of your own"));
            none.set_subtitle(&i18n("Import one with gpgsm --import."));
            self.smime_list.append(&none);
        }
        for cert in &extra.certificates {
            let row = certificate_row(cert, None);
            if crate::config::keeps_passphrase(&cert.fingerprint) {
                row.add_suffix(&forget_button(&cert.fingerprint, sender));
            }
            self.smime_list.append(&row);
        }
        if !extra.correspondents.is_empty() {
            let others = adw::ExpanderRow::new();
            others.add_css_class(crate::ui::preferences::NOT_SEARCHED);
            others.set_title(&i18n("Other People’s Certificates"));
            let n = extra.correspondents.len();
            others.set_subtitle(&ni18n_f(
                "{n} certificate, from signed mail or a directory",
                "{n} certificates, from signed mail or a directory",
                n as u32,
                &[("n", &n.to_string())],
            ));
            for known in &extra.correspondents {
                others.add_row(&known_row(known));
            }
            self.smime_list.append(&others);
        }
    }
}
