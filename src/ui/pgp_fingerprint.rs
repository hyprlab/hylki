//! What the Trust dialogs show to compare (#759): the fingerprint with its
//! ends in bold, and a field to paste the one the key's owner gave, which
//! says whether the two match and holds Trust back when they do not.

use adw::prelude::*;

use crate::i18n::i18n;
use crate::mail::pgp::{same_fingerprint, KeyInfo};

/// The dialog's extra child for `key`; `response` is the Trust response,
/// made unavailable while a pasted fingerprint differs.
#[allow(deprecated)] // adw::MessageDialog: the dialogs it goes in use it
pub(crate) fn compare_box(key: &KeyInfo, dialog: &adw::MessageDialog, response: &str) -> gtk::Box {
    let column = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let details = gtk::Label::new(None);
    details.set_markup(&key.trust_details());
    details.add_css_class("monospace");
    details.set_wrap(true);
    details.set_selectable(true);
    details.set_justify(gtk::Justification::Center);
    column.append(&details);

    let entry = gtk::Entry::new();
    entry.set_placeholder_text(Some(&i18n("Paste the fingerprint they gave you")));
    entry.add_css_class("monospace");
    column.append(&entry);
    let verdict = gtk::Label::new(None);
    verdict.set_wrap(true);
    verdict.set_visible(false);
    column.append(&verdict);

    let fpr = key.fingerprint.clone();
    let dialog = dialog.downgrade();
    let response = response.to_string();
    entry.connect_changed(move |e| {
        let same = same_fingerprint(&e.text(), &fpr);
        verdict.set_visible(same.is_some());
        verdict.remove_css_class("success");
        verdict.remove_css_class("error");
        e.remove_css_class("success");
        e.remove_css_class("error");
        match same {
            Some(true) => {
                verdict.set_text(&i18n("The fingerprints match."));
                verdict.add_css_class("success");
                e.add_css_class("success");
            }
            Some(false) => {
                verdict.set_text(&i18n(
                    "The fingerprints do not match. Do not trust this key.",
                ));
                verdict.add_css_class("error");
                e.add_css_class("error");
            }
            None => {}
        }
        if let Some(d) = dialog.upgrade() {
            d.set_response_enabled(&response, same != Some(false));
        }
    });
    column
}
