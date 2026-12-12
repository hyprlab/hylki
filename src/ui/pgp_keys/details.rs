//! A key's details (#759): what `sq inspect --cert` prints, for one of the
//! user's keys or somebody else's. Its fingerprint and version, who it is
//! for and how far each user id is trusted, and every key in it with its
//! algorithm, what it does and how long it lasts.

use adw::prelude::*;

use crate::i18n::{i18n, i18n_f};
use crate::mail::pgp::{self, KeyDetails, KeyPart, PartState};

/// A date as the key rows show one.
fn date(t: i64) -> String {
    chrono::DateTime::from_timestamp(t, 0)
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

/// A fingerprint in monospace, split in two when it is a long one.
fn fingerprint(fpr: &str) -> String {
    format!(
        "<span font_family=\"monospace\">{}</span>",
        pgp::fingerprint_markup(fpr, fpr.len() > 40)
    )
}

/// One row whose subtitle is the value: selectable, so it can be copied.
fn value_row(title: &str, markup: &str) -> adw::ActionRow {
    let row = adw::ActionRow::new();
    row.add_css_class("property");
    row.set_title(title);
    row.set_subtitle(markup);
    row.set_subtitle_selectable(true);
    row
}

/// The primary key or a subkey: its algorithm and what it does, then its
/// dates and standing, then its fingerprint.
fn part_row(part: &KeyPart, primary: bool) -> adw::ActionRow {
    let row = adw::ActionRow::new();
    let kind = if primary {
        i18n("Primary key")
    } else {
        i18n("Subkey")
    };
    row.set_title(&gtk::glib::markup_escape_text(&format!(
        "{kind} · {}",
        part.algorithm
    )));
    let mut facts = vec![
        part.usage.label(),
        i18n_f("created {date}", &[("date", &date(part.created))]),
    ];
    match part.expires {
        Some(e) if e > crate::datefmt::now() => {
            facts.push(i18n_f("expires {date}", &[("date", &date(e))]))
        }
        Some(e) => facts.push(i18n_f("expired {date}", &[("date", &date(e))])),
        None => {}
    }
    match part.state {
        PartState::Revoked => facts.push(i18n("Revoked")),
        PartState::Invalid => facts.push(i18n("Not valid")),
        PartState::Expired if part.expires.is_none() => facts.push(i18n("Expired")),
        _ => {}
    }
    if part.secret {
        facts.push(i18n("secret key available"));
    }
    row.set_subtitle(&format!(
        "{}\n{}",
        gtk::glib::markup_escape_text(&facts.join(" · ")),
        fingerprint(&part.fingerprint)
    ));
    row.set_subtitle_selectable(true);
    if part.state != PartState::Valid {
        row.add_css_class("dim-label");
    }
    row
}

/// The details as a dialog over `parent`.
pub(super) fn present(parent: &impl IsA<gtk::Widget>, details: &KeyDetails) {
    let page = adw::PreferencesPage::new();

    let key = adw::PreferencesGroup::new();
    let fpr = details
        .primary()
        .map(|p| p.fingerprint.clone())
        .unwrap_or_default();
    let fpr_row = value_row(&i18n("Fingerprint"), &fingerprint(&fpr));
    let copy = gtk::Button::from_icon_name("edit-copy-symbolic");
    copy.set_tooltip_text(Some(&i18n("Copy Fingerprint")));
    copy.set_valign(gtk::Align::Center);
    copy.add_css_class("flat");
    {
        let fpr = fpr.clone();
        copy.connect_clicked(move |b| b.clipboard().set_text(&fpr));
    }
    fpr_row.add_suffix(&copy);
    key.add(&fpr_row);
    key.add(&value_row(
        &i18n("Version"),
        &i18n_f(
            "OpenPGP v{version}",
            &[("version", &details.version.to_string())],
        ),
    ));
    key.add(&value_row(
        &i18n("Trust"),
        &gtk::glib::markup_escape_text(&details.validity.label()),
    ));
    let kept = match (details.sequoia, details.own) {
        (true, true) => i18n("Sequoia’s key store"),
        (true, false) => i18n("Sequoia’s certificate store"),
        (false, _) => i18n("GnuPG"),
    };
    key.add(&value_row(
        &i18n("Kept by"),
        &gtk::glib::markup_escape_text(&kept),
    ));
    page.add(&key);

    if !details.user_ids.is_empty() {
        let uids = adw::PreferencesGroup::new();
        uids.set_title(&i18n("User IDs"));
        for uid in &details.user_ids {
            let row = adw::ActionRow::new();
            row.set_title(&gtk::glib::markup_escape_text(&uid.text));
            row.set_title_selectable(true);
            row.set_subtitle(&gtk::glib::markup_escape_text(&uid.validity.label()));
            if matches!(
                uid.validity,
                pgp::KeyValidity::Revoked | pgp::KeyValidity::Expired
            ) {
                row.add_css_class("dim-label");
            }
            uids.add(&row);
        }
        page.add(&uids);
    }

    let parts = adw::PreferencesGroup::new();
    parts.set_title(&i18n("Keys"));
    for (i, part) in details.parts.iter().enumerate() {
        parts.add(&part_row(part, i == 0));
    }
    page.add(&parts);

    let header = adw::HeaderBar::new();
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&page));

    let title = details
        .user_ids
        .first()
        .map(|u| u.text.clone())
        .unwrap_or_else(|| i18n("Key Details"));
    let dialog = adw::Dialog::builder()
        .title(title)
        .content_width(560)
        .content_height(640)
        .child(&toolbar)
        .build();
    dialog.present(Some(parent));
}
