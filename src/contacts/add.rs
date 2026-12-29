//! Add to Contacts from a message (#894): what its form starts from, and
//! saving what comes back.

use super::book::OpenBook;
use super::details::{parse_vcard_fields, read_contact_details, ContactDetails, Labeled};
use super::edit::{create_contact, merged_vcard, new_vcard, save_contact, ContactEdit};
use super::online::Find;
use super::read::{is_local_book, writable_books_now};
use super::Book;

/// What the form opens with.
#[derive(Debug, Clone)]
pub(crate) struct AddStart {
    /// The contact that has the address already, to be changed; else a new
    /// one with the name and address filled in.
    pub(crate) contact: ContactDetails,
    /// The books a new contact can go to, the default first.
    pub(crate) books: Vec<Book>,
}

/// What became of a saved form.
#[derive(Debug, Clone)]
pub(crate) enum AddOutcome {
    /// A new contact was created.
    Created,
    /// It went into the contact of the same name (carries it).
    Merged(String),
    /// A contact that was there already was changed.
    Changed,
}

/// Read the books and look the address up, from what is on this computer:
/// the form is waiting for it.
pub(crate) fn add_start(name: &str, email: &str, demo: bool) -> AddStart {
    let (books, contacts) = if demo {
        (super::demo_books(), super::demo_contacts())
    } else {
        (writable_books_now(), read_contact_details())
    };
    let contact = saved_with(contacts, &books, email).unwrap_or_else(|| ContactDetails {
        name: name.trim().to_string(),
        emails: vec![Labeled {
            label: String::new(),
            value: email.trim().to_string(),
        }],
        ..ContactDetails::default()
    });
    AddStart { contact, books }
}

/// The person with `email` in a book that can be written. One that is only
/// in a read-only book, such as Google's collected addresses, can be added.
fn saved_with(
    contacts: Vec<ContactDetails>,
    books: &[Book],
    email: &str,
) -> Option<ContactDetails> {
    let email = email.trim().to_lowercase();
    contacts.into_iter().find(|c| {
        !c.is_group()
            && books.iter().any(|b| b.uid == c.book_uid)
            && c.emails
                .iter()
                .any(|e| e.value.trim().to_lowercase() == email)
    })
}

/// Make a contact in the book, or add to the one there of the same name.
pub(crate) fn add_contact(book_uid: &str, edit: &ContactEdit) -> Result<AddOutcome, String> {
    match person_named(book_uid, &edit.name)? {
        Some(saved) => {
            save_contact(book_uid, &saved.raw_vcard, &merged_vcard(&saved, edit))?;
            Ok(AddOutcome::Merged(saved.name))
        }
        None => {
            create_contact(book_uid, &new_vcard(edit))?;
            Ok(AddOutcome::Created)
        }
    }
}

/// The book's person of that name, in any case. A group is not a person.
fn person_named(book_uid: &str, name: &str) -> Result<Option<ContactDetails>, String> {
    let name = name.trim();
    if name.is_empty() {
        return Ok(None);
    }
    if is_local_book(book_uid) {
        if !super::local::exists() {
            return Ok(None);
        }
        return Ok(named(super::local::list_vcards()?, name));
    }
    let book = OpenBook::open(book_uid)?;
    let mut cards = Vec::new();
    for uid in book.find(Find::Name(name))? {
        cards.push(book.get(&uid)?);
    }
    Ok(named(cards, name))
}

fn named(cards: Vec<String>, name: &str) -> Option<ContactDetails> {
    cards.into_iter().find_map(|card| {
        let mut c = parse_vcard_fields(&card)?;
        let fits = !c.is_group() && c.name.trim().to_lowercase() == name.to_lowercase();
        // The parse leaves the text out.
        c.raw_vcard = card;
        fits.then_some(c)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANN: &str = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:a1\r\nFN:Ann van Lee\r\n\
        N:van Lee;Ann;;;\r\nORG:Acme;Sales\r\nNOTE:Met in May\r\nX-KEPT:yes\r\n\
        EMAIL;TYPE=WORK:ann@work.example\r\nTEL;TYPE=CELL:+1 555 0100\r\nEND:VCARD\r\n";

    fn value(v: &str) -> Labeled {
        Labeled {
            label: String::new(),
            value: v.into(),
        }
    }

    #[test]
    fn a_contact_of_the_same_name_is_found_in_any_case() {
        let group =
            "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Team\r\nX-EVOLUTION-LIST:TRUE\r\nEND:VCARD\r\n";
        let cards = || vec![group.to_string(), ANN.to_string()];
        let found = named(cards(), "ann VAN lee").unwrap();
        assert_eq!(found.raw_vcard, ANN);
        assert!(named(cards(), "Carl").is_none());
        assert!(named(cards(), "Team").is_none());
    }

    #[test]
    fn a_merge_adds_what_is_new_and_keeps_the_rest() {
        let saved = named(vec![ANN.to_string()], "Ann van Lee").unwrap();
        let edit = ContactEdit {
            name: "ann van lee".into(),
            org: "Acme".into(),
            title: "Buyer".into(),
            note: "Call after 5".into(),
            emails: vec![value("Ann@Work.example"), value("ann@home.example")],
            phones: vec![value("+15550100"), value("+1 555 0199")],
            ..ContactEdit::default()
        };
        let card = merged_vcard(&saved, &edit);
        for kept in [
            "UID:a1",
            "N:van Lee;Ann;;;",
            "ORG:Acme;Sales",
            "X-KEPT:yes",
            "EMAIL;TYPE=WORK:ann@work.example",
            "TITLE:Buyer",
            "NOTE:Met in May\\n\\nCall after 5",
            "EMAIL:ann@home.example",
            "TEL:+1 555 0199",
        ] {
            assert_eq!(card.matches(kept).count(), 1, "{kept} in\n{card}");
        }
        assert_eq!(card.matches("EMAIL").count(), 2, "{card}");
        assert_eq!(card.matches("TEL").count(), 2, "{card}");
        assert_eq!(card.matches("NOTE").count(), 1, "{card}");
        assert_eq!(card.matches("END:VCARD").count(), 1, "{card}");
    }

    /// How long the form waits, with the books of this computer. Reads only.
    #[test]
    #[ignore]
    fn live_the_form_opens_at_once() {
        for _ in 0..3 {
            let at = std::time::Instant::now();
            let books = add_start("", "nobody@x.invalid", false).books.len();
            let took = at.elapsed();
            println!("{books} books in {took:?}");
            assert!(took < std::time::Duration::from_millis(500));
        }
        let at = std::time::Instant::now();
        let books = super::super::writable_books().len();
        println!("asking them: {books} books in {:?}", at.elapsed());
    }

    #[test]
    fn a_saved_address_is_found_only_where_it_can_be_changed() {
        let person = |book: &str| ContactDetails {
            name: "Ann".into(),
            emails: vec![value("ann@work.example")],
            book_uid: book.into(),
            ..ContactDetails::default()
        };
        let books = [Book {
            uid: "mine".into(),
            name: "Mine".into(),
            groups: None,
        }];
        let find = |c| saved_with(vec![c], &books, " ANN@work.example").is_some();
        assert!(find(person("mine")));
        assert!(!find(person("collected")));
    }
}
