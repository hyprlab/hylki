//! Add to Contacts from a message (#894): the complete contact form in a
//! window over it, with the name and address filled in and the message's
//! text a click away.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::contacts::{add_contact, patched_vcard, save_contact, AddOutcome, AddStart};
use crate::i18n::{i18n, i18n_f};

use super::contact_form::contact_form;
use super::forms::add_row;
use super::member_editor::collect_edit;

/// The note's height with a message in it: the rest scrolls, so the fields
/// to copy it to stay near.
const NOTE_HEIGHT: i32 = 200;

/// The open window's place for the message's text, which may still be on
/// its way from the server.
#[derive(Clone)]
pub(crate) struct MessageText {
    row: glib::WeakRef<gtk::ListBoxRow>,
    text: Rc<RefCell<String>>,
}

impl MessageText {
    /// Offer `text` for the note.
    pub(crate) fn set(&self, text: &str) {
        if let Some(row) = self.row.upgrade().filter(|_| !text.trim().is_empty()) {
            *self.text.borrow_mut() = text.trim().to_string();
            row.set_visible(true);
        }
    }
}

/// Show the form over `parent`. `done` gets what became of it, or the error
/// if the window was closed before it came; otherwise the window shows the
/// error itself and keeps what was typed. A `demo` saves nothing.
pub(crate) fn show(
    parent: &gtk::Window,
    start: AddStart,
    demo: bool,
    done: impl Fn(Result<AddOutcome, String>) + 'static,
) -> MessageText {
    let AddStart { contact, books } = start;
    let is_new = contact.eds_uid.is_empty();
    let window = adw::Window::builder()
        .modal(true)
        .transient_for(parent)
        .default_width(560)
        .default_height(720)
        .title(if is_new {
            i18n("New Contact")
        } else {
            i18n("Edit Contact")
        })
        .build();
    let cancel = gtk::Button::with_label(&i18n("Cancel"));
    let save = gtk::Button::with_label(&i18n("Save"));
    save.add_css_class("suggested-action");
    let header = adw::HeaderBar::builder()
        .show_start_title_buttons(false)
        .show_end_title_buttons(false)
        .build();
    header.pack_start(&cancel);
    header.pack_end(&save);

    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.set_margin_top(12);
    page.set_margin_bottom(24);
    page.set_margin_start(24);
    page.set_margin_end(24);
    let form = contact_form(&page, &contact, &books, is_new.then_some(0));
    for row in [&form.name, &form.nickname, &form.org, &form.title] {
        row.set_activates_default(true);
    }
    let text = message_text_row(&form.note, &form.note_list);

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
    let clamp = adw::Clamp::builder().maximum_size(560).child(&page).build();
    scroller.set_child(Some(&clamp));
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&scroller));
    window.set_content(Some(&toolbar));
    window.set_default_widget(Some(&save));

    let w = window.downgrade();
    cancel.connect_clicked(move |_| {
        if let Some(w) = w.upgrade() {
            w.close();
        }
    });
    let escape = gtk::ShortcutController::new();
    escape.add_shortcut(gtk::Shortcut::new(
        gtk::ShortcutTrigger::parse_string("Escape"),
        Some(gtk::CallbackAction::new(|widget, _| {
            if let Some(w) = widget.downcast_ref::<gtk::Window>() {
                w.close();
            }
            glib::Propagation::Stop
        })),
    ));
    window.add_controller(escape);

    let name = form.name.clone();
    let (w, done) = (window.downgrade(), Rc::new(done));
    save.connect_clicked(move |save| {
        let edit = collect_edit(&form);
        if edit.is_empty() {
            return;
        }
        let picked = form
            .book
            .as_ref()
            .and_then(|row| books.get(row.selected() as usize))
            .map(|b| b.uid.clone());
        let (book, from) = (contact.book_uid.clone(), contact.raw_vcard.clone());
        let write = move || {
            if demo {
                return Ok(AddOutcome::Created);
            }
            if is_new {
                let book = picked.ok_or_else(|| i18n("No address book available"))?;
                return add_contact(&book, &edit);
            }
            save_contact(&book, &from, &patched_vcard(&from, &edit)).map(|_| AddOutcome::Changed)
        };
        save.set_sensitive(false);
        page.set_sensitive(false);
        let (w, done, save, page) = (w.clone(), done.clone(), save.clone(), page.clone());
        glib::spawn_future_local(async move {
            let result = gio::spawn_blocking(write)
                .await
                .unwrap_or_else(|_| Err(String::new()));
            let window = w.upgrade().filter(|w| w.is_visible());
            match (result, window) {
                (Err(e), Some(window)) => {
                    save.set_sensitive(true);
                    page.set_sensitive(true);
                    crate::ui::dialog::alert(Some(window.upcast_ref()), &failed(is_new, &e), "");
                }
                (result, window) => {
                    done(result);
                    if let Some(window) = window {
                        window.close();
                    }
                }
            }
        });
    });
    window.present();
    // Not on Cancel, which Enter would then press.
    name.grab_focus();
    text
}

fn failed(is_new: bool, e: &str) -> String {
    if is_new {
        i18n_f("Could not add contact: {e}", &[("e", e)])
    } else {
        i18n_f("Could not update contact: {e}", &[("e", e)])
    }
}

/// The row under the note that puts the message's text in it, hidden until
/// there is one. Not done unasked: a note syncs with the contact.
fn message_text_row(note: &gtk::TextView, list: &gtk::ListBox) -> MessageText {
    let row = add_row(&i18n("Add message text"));
    row.set_visible(false);
    list.append(&row);
    let text: Rc<RefCell<String>> = Rc::default();
    let (note, message) = (note.downgrade(), text.clone());
    list.connect_row_activated(move |list, row| {
        let Some(note) = note.upgrade() else { return };
        let buffer = note.buffer();
        let mut end = buffer.end_iter();
        if end.offset() > 0 {
            buffer.insert(&mut end, "\n\n");
        }
        buffer.insert(&mut end, &message.borrow());
        buffer.place_cursor(&buffer.start_iter());
        list.remove(row);
        if let Some(holder) = note.parent().and_downcast::<gtk::ListBoxRow>() {
            holder.set_child(gtk::Widget::NONE);
            let scroller = gtk::ScrolledWindow::new();
            scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
            scroller.set_min_content_height(NOTE_HEIGHT);
            scroller.set_child(Some(&note));
            holder.set_child(Some(&scroller));
        }
        // The note is the end of the form: scroll there once it has grown.
        let page = list.ancestor(gtk::ScrolledWindow::static_type());
        if let Some(page) = page.and_downcast::<gtk::ScrolledWindow>() {
            glib::timeout_add_local_once(std::time::Duration::from_millis(50), move || {
                let at = page.vadjustment();
                at.set_value(at.upper() - at.page_size());
            });
        }
        note.grab_focus();
    });
    MessageText {
        row: row.downgrade(),
        text,
    }
}
