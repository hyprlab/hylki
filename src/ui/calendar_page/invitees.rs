//! The editor's Invitees: the people on the event, each with a button that
//! takes them off, and a row to add an address in, which suggests the
//! contacts as the composer does.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use crate::i18n::i18n;
use crate::models::InvitePerson;

#[derive(Clone)]
pub(super) struct Invitees {
    pub(super) list: gtk::ListBox,
    entry: adw::EntryRow,
    people: Rc<RefCell<Vec<InvitePerson>>>,
    organizer: Option<String>,
}

impl Invitees {
    /// `list` filled with `people`. `own` are the user's (name, address)
    /// pairs, suggested last.
    pub(super) fn new(
        list: gtk::ListBox,
        people: &[InvitePerson],
        organizer: Option<&InvitePerson>,
        own: Vec<(String, String)>,
    ) -> Invitees {
        let entry = adw::EntryRow::new();
        entry.set_title(&i18n("Add an address"));
        entry.set_show_apply_button(true);
        entry.set_input_purpose(gtk::InputPurpose::Email);
        list.append(&entry);
        let this = Invitees {
            list,
            entry,
            people: Rc::default(),
            organizer: organizer.map(|o| o.email.clone()),
        };
        for p in people {
            this.add(p.clone());
        }
        let t = this.clone();
        this.entry.connect_apply(move |_| {
            t.add_typed();
        });
        this.entry.connect_changed(|e| e.remove_css_class("error"));
        let t = this.clone();
        crate::ui::address_suggest::attach_with(&this.entry, own, move |row, sug| {
            // What was typed before it, commas between, stays to be added.
            let text = row.text();
            row.set_text(text.rfind(',').map_or("", |i| &text[..i]));
            t.add_typed();
            t.add(invited(&sug.name, &sug.email));
        });
        this
    }

    /// Everyone on the list, whoever is still typed in the row included.
    /// None, with the row marked, when that is not an address.
    pub(super) fn done(&self) -> Option<Vec<InvitePerson>> {
        if !self.add_typed() {
            self.entry.grab_focus();
            return None;
        }
        Some(self.people.borrow().clone())
    }

    /// Put the cursor in the row that adds someone.
    pub(super) fn focus(&self) {
        self.entry.grab_focus();
    }

    /// Add the addresses typed. False when something typed is not one: it
    /// stays in the row.
    fn add_typed(&self) -> bool {
        let (found, rest) = read_typed(&self.entry.text());
        for (name, email) in found {
            self.add(invited(&name, &email));
        }
        self.entry.set_text(&rest);
        self.entry.set_position(-1);
        if !rest.is_empty() {
            self.entry.add_css_class("error");
        }
        rest.is_empty()
    }

    fn add(&self, p: InvitePerson) {
        if self.people.borrow().iter().any(|x| x.email.eq_ignore_ascii_case(&p.email)) {
            return;
        }
        let row = adw::ActionRow::new();
        row.set_use_markup(false);
        row.set_title(p.label());
        if !p.name.trim().is_empty() {
            row.set_subtitle(&p.email);
        }
        if self.organizer.as_ref().is_some_and(|o| o.eq_ignore_ascii_case(&p.email)) {
            let o = gtk::Label::new(Some(&i18n("Organizer")));
            o.add_css_class("dim-label");
            row.add_suffix(&o);
        }
        let remove = gtk::Button::from_icon_name("list-remove-symbolic");
        remove.add_css_class("flat");
        remove.set_valign(gtk::Align::Center);
        remove.set_tooltip_text(Some(&i18n("Remove")));
        row.add_suffix(&remove);
        let (people, list, gone, email) = (self.people.clone(), self.list.clone(), row.downgrade(), p.email.clone());
        remove.connect_clicked(move |_| {
            people.borrow_mut().retain(|x| x.email != email);
            if let Some(row) = gone.upgrade() {
                list.remove(&row);
            }
        });
        // Above the row that adds, which stays last.
        self.list.insert(&row, self.people.borrow().len() as i32);
        self.people.borrow_mut().push(p);
    }
}

fn invited(name: &str, email: &str) -> InvitePerson {
    InvitePerson {
        name: if name.eq_ignore_ascii_case(email) { String::new() } else { name.to_string() },
        email: email.to_string(),
        status: "NEEDS-ACTION".into(),
        rsvp: true,
        resource: false,
    }
}

/// The (name, address) pairs in `text`, and what in it is not an address.
fn read_typed(text: &str) -> (Vec<(String, String)>, String) {
    let is_address = |a: &str| {
        !a.contains(char::is_whitespace)
            && a.split_once('@').is_some_and(|(user, host)| !user.is_empty() && !host.is_empty() && !host.contains('@'))
    };
    let (found, rest): (Vec<_>, Vec<_>) = crate::worker::parse_recipients(text)
        .into_iter()
        .partition(|(_, email)| is_address(email));
    let rest: Vec<String> = rest
        .into_iter()
        .map(|(name, email)| if name.is_empty() { email } else { format!("{name} <{email}>") })
        .collect();
    (found, rest.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_no_address_stays_in_the_row() {
        let (found, rest) = read_typed("Sam Okafor <sam@x.org>, grace, ada@x.org, ");
        assert_eq!(found, [("Sam Okafor".into(), "sam@x.org".into()), (String::new(), "ada@x.org".into())]);
        assert_eq!(rest, "grace");
        assert_eq!(read_typed("  "), (Vec::new(), String::new()));
        assert_eq!(read_typed("@x.org").1, "@x.org");
        assert_eq!(read_typed("sam@").1, "sam@");
    }
}
