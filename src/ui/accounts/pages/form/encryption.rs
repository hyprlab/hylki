//! The account editor's OpenPGP and S/MIME groups, which the form places
//! after the folders.

use adw::prelude::*;

use crate::i18n::{i18n, i18n_f};

pub(super) struct Encryption {
    pub(super) openpgp_group: adw::PreferencesGroup,
    pub(super) pgp_key_row: adw::ComboRow,
    pub(super) sign_default_row: adw::SwitchRow,
    pub(super) encrypt_with_keys_row: adw::SwitchRow,
    pub(super) hide_subject_row: adw::SwitchRow,
    pub(super) autocrypt_row: adw::SwitchRow,
    pub(super) autocrypt_mutual_row: adw::SwitchRow,
    pub(super) smime_group: adw::PreferencesGroup,
    pub(super) smime_sign_row: adw::SwitchRow,
    pub(super) smime_encrypt_row: adw::SwitchRow,
    pub(super) smime_directory_group: adw::PreferencesGroup,
    pub(super) smime_directory_row: adw::EntryRow,
}

impl Encryption {
    pub(super) fn build() -> Self {
        relm4::view! {
            // OpenPGP (#133): which of the user's keys this account signs
            // and decrypts with.
            openpgp_group = adw::PreferencesGroup {
                set_title: &i18n("OpenPGP"),
                set_description: Some(
                    i18n("Keys are managed under Encryption in the sidebar.").as_str()
                ),
                #[name = "pgp_key_row"]
                adw::ComboRow {
                    set_title: &i18n("Key"),
                    set_subtitle: &i18n("Automatic uses the key whose address matches."),
                },
                // For an account whose mail is always signed (#267): the
                // composer's toggle starts on, and still turns it off for
                // one message.
                #[name = "sign_default_row"]
                adw::SwitchRow {
                    set_title: &i18n("Sign messages by default"),
                },
                // #759: Encrypt starts on, and goes off again, as the
                // recipients' keys allow; the toggle still overrides it.
                #[name = "encrypt_with_keys_row"]
                adw::SwitchRow {
                    set_title: &i18n("Encrypt when every recipient has a key"),
                },
                // Protected headers (#493): on, an encrypted message says
                // "..." where its subject would be.
                #[name = "hide_subject_row"]
                adw::SwitchRow {
                    set_title: &i18n("Hide the subject of encrypted mail"),
                    set_subtitle: &i18n("Only the recipients see the subject. Others see “…”."),
                },
                // Autocrypt Level 1: the key goes out with the mail, and
                // keys that come in that way are kept apart from the
                // user's keyring.
                #[name = "autocrypt_row"]
                adw::SwitchRow {
                    set_title: &i18n("Send your key with your mail"),
                    set_subtitle: &i18n("Autocrypt. Keys others send this way are kept too."),
                },
                #[name = "autocrypt_mutual_row"]
                adw::SwitchRow {
                    set_title: &i18n("Encrypt by default"),
                    set_subtitle: &i18n("Mail to people who ask for the same is encrypted."),
                },
            },

            // S/MIME (#478): whether to sign, through gpgsm. On, the Send
            // menu's Sign with S/MIME starts ticked, as OpenPGP's Sign
            // does for an account that signs by default.
            smime_group = adw::PreferencesGroup {
                set_title: &i18n("S/MIME"),
                set_description: Some(
                    i18n("Certificates are listed under Encryption in the sidebar.").as_str()
                ),
                #[name = "smime_sign_row"]
                adw::SwitchRow {
                    set_title: &i18n("Sign messages by default"),
                    set_subtitle: &i18n("The Send menu turns it off for one message."),
                },
                // #847: Encrypt comes on, and goes off again, as the
                // recipients' certificates allow; the Send menu overrides it.
                #[name = "smime_encrypt_row"]
                adw::SwitchRow {
                    set_title: &i18n("Encrypt when possible"),
                    set_subtitle: &i18n("When every recipient has a certificate."),
                },
            },

            // Where recipients' certificates are looked for (#847), beside
            // those that came with signed mail.
            smime_directory_group = adw::PreferencesGroup {
                set_description: Some(&i18n_f(
                    "Certificates come with signed mail. An organization’s LDAP directory can have more, for example at {address}. It is told the addresses you write to.",
                    &[("address", "ldaps://ldap.example.edu/dc=example,dc=edu")],
                )),
                #[name = "smime_directory_row"]
                adw::EntryRow {
                    set_title: &i18n("Certificate directory"),
                    set_input_purpose: gtk::InputPurpose::Url,
                },
            },
        }
        // A preference for encryption means nothing without the key going
        // out with the mail.
        autocrypt_row
            .bind_property("active", &autocrypt_mutual_row, "sensitive")
            .sync_create()
            .build();
        smime_directory_row.connect_changed(|row| row.remove_css_class("error"));
        Self {
            openpgp_group,
            pgp_key_row,
            sign_default_row,
            encrypt_with_keys_row,
            hide_subject_row,
            autocrypt_row,
            autocrypt_mutual_row,
            smime_group,
            smime_sign_row,
            smime_encrypt_row,
            smime_directory_group,
            smime_directory_row,
        }
    }
}
