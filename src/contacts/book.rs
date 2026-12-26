//! One address book opened to change it, whichever way it is kept: by
//! Evolution Data Server over D-Bus, or by Hylki itself
//! ([`super::online`]). The Hylki book has functions of its own
//! ([`super::local`]).

use super::eds_write::{
    book_call, book_get_contact, book_get_uids, factory_dest, open_book, sexpr_escape,
};
pub(super) use super::online::Find;
use super::{details::parse_vcard_fields, online};

pub(super) enum OpenBook {
    Eds {
        conn: zbus::blocking::Connection,
        bus: String,
        path: String,
    },
    Own(String),
}

impl OpenBook {
    pub(super) fn open(uid: &str) -> Result<Self, String> {
        if online::is_own(uid) {
            return Ok(Self::Own(uid.to_string()));
        }
        let dest = factory_dest().ok_or("Evolution Data Server is not available")?;
        let conn = zbus::blocking::Connection::session().map_err(|e| e.to_string())?;
        let (bus, path) = open_book(&conn, &dest, uid)?;
        Ok(Self::Eds { conn, bus, path })
    }

    /// Add cards. Answers their UIDs, which the book may have chosen.
    pub(super) fn create(&self, cards: Vec<String>) -> Result<Vec<String>, String> {
        match self {
            Self::Own(uid) => online::create(uid, cards),
            Self::Eds { conn, bus, path } => {
                let reply = book_call(conn, bus, path, "CreateContacts", &(cards, 0u32))?;
                let (uids,): (Vec<String>,) =
                    reply.body().deserialize().map_err(|e| e.to_string())?;
                Ok(uids)
            }
        }
    }

    /// Replace cards, each found by its UID.
    pub(super) fn modify(&self, cards: Vec<String>) -> Result<(), String> {
        match self {
            Self::Own(uid) => online::modify(uid, cards.into_iter().map(|c| (c, None)).collect()),
            Self::Eds { conn, bus, path } => {
                book_call(conn, bus, path, "ModifyContacts", &(cards, 0u32)).map(|_| ())
            }
        }
    }

    pub(super) fn remove(&self, uids: Vec<String>) -> Result<(), String> {
        match self {
            Self::Own(uid) => online::remove(uid, &uids),
            Self::Eds { conn, bus, path } => {
                book_call(conn, bus, path, "RemoveContacts", &(uids, 0u32)).map(|_| ())
            }
        }
    }

    pub(super) fn get(&self, uid: &str) -> Result<String, String> {
        match self {
            Self::Own(book) => online::get(book, uid),
            Self::Eds { conn, bus, path } => book_get_contact(conn, bus, path, uid),
        }
    }

    /// The UIDs of the cards that fit.
    pub(super) fn find(&self, by: Find) -> Result<Vec<String>, String> {
        match self {
            Self::Own(book) => online::find_cards(book, by),
            Self::Eds { conn, bus, path } => {
                let (field, value) = match by {
                    Find::Name(v) => ("full_name", v),
                    Find::Email(v) => ("email", v),
                    Find::Category(v) => ("category_list", v),
                };
                let query = format!("(is \"{field}\" \"{}\")", sexpr_escape(value));
                book_get_uids(conn, bus, path, &query)
            }
        }
    }

    /// The UID of the person with `email`, or, with none, of that name and
    /// with no address either.
    pub(super) fn person(&self, name: &str, email: &str) -> Result<Option<String>, String> {
        let by_name = email.trim().is_empty();
        let by = if by_name {
            Find::Name(name.trim())
        } else {
            Find::Email(email.trim())
        };
        for uid in self.find(by)? {
            let fits = parse_vcard_fields(&self.get(&uid)?)
                .is_some_and(|c| !c.is_group() && (!by_name || c.emails.is_empty()));
            if fits {
                return Ok(Some(uid));
            }
        }
        Ok(None)
    }
}
