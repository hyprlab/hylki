//! The complete contact form, as the Contacts page and Add to Contacts
//! (#894) both show it.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use crate::contacts::{Book, ContactDetails};
use crate::i18n::i18n;

use super::forms::{
    address_editor, editable_values, entry_row, photo_editor, BirthdayForm, EMAIL_LABELS,
    PHONE_LABELS,
};
use super::menus::book_label_factory;
use super::rows::group;
use super::types::ContactForm;

/// Put the form for `c` in `detail`: a contact that is there, or a new one
/// with what is known filled in. `book` is the one of `books` picked at
/// first; with none, the contact's own is only named.
pub(super) fn contact_form(
    detail: &gtk::Box,
    c: &ContactDetails,
    books: &[Book],
    book: Option<usize>,
) -> ContactForm {
    let photo = Rc::new(RefCell::new(crate::contacts::PhotoEdit::Keep));
    photo_editor(detail, c, photo.clone());

    // ---- identity fields ----
    let identity = group(detail, &i18n("Identity"));
    let name = entry_row(&i18n("Name"), &c.name);
    let nickname = entry_row(&i18n("Nickname"), &c.nickname);
    let org = entry_row(&i18n("Organization"), &c.org);
    let title = entry_row(&i18n("Title"), &c.title);
    let (birthday_row, birthday) = BirthdayForm::new(&c.birthday_raw);

    // ---- the address book ----
    let book = book.filter(|_| !books.is_empty()).map(|at| {
        let row = adw::ComboRow::new();
        row.set_title(&i18n("Address book"));
        let labels: Vec<&str> = books.iter().map(|b| b.name.as_str()).collect();
        row.set_model(Some(&gtk::StringList::new(&labels)));
        row.set_factory(Some(&book_label_factory(true)));
        row.set_list_factory(Some(&book_label_factory(false)));
        row.set_selected(at as u32);
        row.set_sensitive(books.len() > 1);
        if !c.eds_uid.is_empty() {
            row.set_subtitle(&i18n("Another book moves the contact there when saved."));
        }
        identity.append(&row);
        row
    });
    if book.is_none() && !c.book_name.is_empty() {
        let row = adw::ActionRow::new();
        row.set_title(&i18n("Address book"));
        row.set_subtitle(&gtk::glib::markup_escape_text(&c.book_name));
        row.add_css_class("property");
        identity.append(&row);
    }
    for row in [&name, &nickname, &org, &title] {
        identity.append(row);
    }
    identity.append(&birthday_row);

    // ---- repeating value groups ----
    let labeled = |values: &[crate::contacts::Labeled]| -> Vec<(String, String)> {
        values
            .iter()
            .map(|l| (l.value.clone(), l.label.clone()))
            .collect()
    };
    let emails = editable_values(
        detail,
        &i18n("Email"),
        &i18n("Add email"),
        &labeled(&c.emails),
        EMAIL_LABELS,
    );
    let phones = editable_values(
        detail,
        &i18n("Phone"),
        &i18n("Add phone"),
        &labeled(&c.phones),
        PHONE_LABELS,
    );
    let addresses = address_editor(detail, &c.postal);
    let urls = editable_values(
        detail,
        &i18n("Website"),
        &i18n("Add website"),
        &c.urls
            .iter()
            .map(|u| (u.clone(), String::new()))
            .collect::<Vec<_>>(),
        &[],
    );

    // ---- note ----
    let note_list = group(detail, &i18n("Note"));
    let note = gtk::TextView::new();
    note.set_wrap_mode(gtk::WrapMode::WordChar);
    note.buffer().set_text(&c.note);
    note.set_top_margin(8);
    note.set_bottom_margin(8);
    note.set_left_margin(10);
    note.set_right_margin(10);
    note.set_height_request(72);
    let note_row = gtk::ListBoxRow::new();
    note_row.set_activatable(false);
    note_row.set_child(Some(&note));
    note_list.append(&note_row);

    ContactForm {
        name,
        nickname,
        org,
        title,
        note,
        note_list,
        emails,
        phones,
        urls,
        addresses,
        birthday,
        photo,
        book,
    }
}
