//! What Holo Mode (`ui::holo`) shows of the page: the contacts on the list
//! as sheets, slips and tiles, and the card at the right, forms included, on
//! the sheet in front.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use adw::prelude::*;

use super::rows::line_photo_key;
use super::types::{ContactSort, ContactsPage, ContactsPageInput};
use crate::contacts::ContactDetails;
use crate::i18n::{i18n, ni18n_f};
use crate::ui::context_menu::MenuEntry;
use crate::ui::holo::{key_of, mark_of, ActionGroup, Key, Leaf, Lives, Marks, Page, Shelved};
use crate::ui::reader_swap::ReaderSwap;

/// How wide a contact's sheet gets: the card in it is no wider than 560.
const WIDE: f32 = 680.0;

pub(super) struct Staged {
    pub(super) swap: ReaderSwap,
    /// Where in the page the card is otherwise, and the list beside it.
    pub(super) home: gtk::Box,
    pub(super) list: gtk::Widget,
    pub(super) input: relm4::Sender<ContactsPageInput>,
    /// The contacts on the list, in its order.
    pub(super) people: Vec<usize>,
    pub(super) keys: Rc<RefCell<HashMap<usize, Key>>>,
}

impl Staged {
    /// The card is on a sheet of the stage's.
    pub(super) fn on(&self) -> bool {
        self.swap.host().parent().as_ref() != Some(self.home.upcast_ref())
    }

    /// The card is about to change: on its sheet it does so as one.
    pub(super) fn hold(&self) {
        if self.on() {
            self.swap.freeze();
        }
    }
}

fn key(c: &ContactDetails) -> Key {
    // Someone a directory found may have no UID.
    let other = c.eds_uid.is_empty().then(|| (&c.name, c.primary_email()));
    key_of(("contact", &c.book_uid, &c.eds_uid, other))
}

/// The lines of a card there is room for on a tile.
fn lines(c: &ContactDetails) -> Vec<String> {
    let people = c.members.iter().map(|m| if m.name.trim().is_empty() { &m.email } else { &m.name });
    let ways = c.emails.iter().chain(&c.phones).map(|l| &l.value);
    let said = byline(c);
    people.chain(ways).filter(|l| **l != said).take(6).cloned().collect()
}

/// Who they are, in a few words: where they work, or how to write to them.
fn byline(c: &ContactDetails) -> String {
    if c.is_group() {
        return super::detail::group_byline(c);
    }
    match (c.title.trim(), c.org.trim()) {
        ("", "") => c.primary_email().map(str::to_string).or_else(|| c.phones.first().map(|p| p.value.clone())).unwrap_or_default(),
        ("", one) | (one, "") => one.to_string(),
        (title, org) => format!("{title}, {org}"),
    }
}

/// The word that says where on the list they are.
fn listed_by(c: &ContactDetails, sort: ContactSort) -> &str {
    match sort {
        ContactSort::FirstName => &c.name,
        ContactSort::LastName => c.name.rsplit(' ').next().unwrap_or(&c.name),
        ContactSort::Email => c.primary_email().unwrap_or(&c.name),
    }
}

impl ContactsPage {
    fn person(&self, index: usize) -> Option<&ContactDetails> {
        self.entry(*self.staged.people.get(index)?)
    }

    fn photo(c: &ContactDetails) -> Option<gtk::gdk::Texture> {
        crate::services::avatar::photo_thumbnail(line_photo_key(c)).flatten()
    }

    fn page_of(c: &ContactDetails) -> Page {
        Page {
            subject: c.name.clone(),
            sender: byline(c),
            address: c.primary_email().unwrap_or_default().to_string(),
            begins: lines(c).join("  ·  "),
            account: c.book_name.clone(),
            face: Self::photo(c),
            leaf: Leaf::Person { group: c.is_group(), lines: lines(c) },
            ..Page::default()
        }
    }

    /// The contacts listed are others by now.
    pub(super) fn list_people(&mut self) {
        self.staged.people = self.row_map.iter().flatten().copied().collect();
        let keys = self.staged.people.iter().filter_map(|i| Some((*i, key(self.entry(*i)?)))).collect();
        self.staged.keys.replace(keys);
    }

    /// The stage is to be told, if the card is on it.
    pub(super) fn tell_stage(&self, sender: &relm4::ComponentSender<Self>) {
        if self.staged.on() {
            let _ = sender.output(super::types::ContactsPageOutput::Restaged);
        }
    }
}

impl Shelved for ContactsPage {
    fn lives(&self) -> Lives {
        let Staged { swap, home, list, .. } = &self.staged;
        let (rows, within_list) = (Rc::downgrade(&self.rows), list.downgrade());
        let keys = self.staged.keys.clone();
        Lives {
            swap: swap.clone(),
            home: home.clone(),
            most: WIDE,
            words: [i18n("Next contact"), i18n("Previous contact")],
            actions: i18n("Show contact actions"),
            wall: false,
            cards: false,
            beside: None,
            rows: Rc::new(move |within| {
                let (Some(rows), Some(list)) = (rows.upgrade(), within_list.upgrade()) else { return Vec::new() };
                let Some(view) = list.compute_bounds(within).filter(|_| list.is_mapped()) else { return Vec::new() };
                let rows = rows.borrow();
                rows.values()
                    .filter_map(|row| {
                        let (idx, at) = (row.idx()?, row.place(within)?.intersection(&view)?);
                        Some((*keys.borrow().get(&idx)?, at))
                    })
                    .collect()
            }),
            cuts: vec![list.downgrade(), swap.host().clone().upcast::<gtk::Widget>().downgrade()],
        }
    }

    fn count(&self) -> usize {
        self.staged.people.len()
    }

    fn front(&self) -> Option<usize> {
        let open = if self.editor.is_some() { self.editing_target.or(self.selected) } else { self.selected }?;
        self.staged.people.iter().position(|i| *i == open)
    }

    fn key_at(&self, index: usize) -> Option<Key> {
        self.person(index).map(key)
    }

    fn mark_at(&self, index: usize) -> u64 {
        self.person(index).map_or(0, |c| mark_of((&c.name, byline(c), lines(c), &c.book_name, Self::photo(c).is_some())))
    }

    fn page_at(&self, index: usize) -> Option<Page> {
        let mut page = self.person(index).map(Self::page_of)?;
        page.marks = Marks { words: self.mark_at(index), ..Marks::default() };
        Some(page)
    }

    fn caption(&self) -> String {
        match self.front() {
            _ if self.loose().is_some() => String::new(),
            Some(open) => {
                let letter = |c: &ContactDetails| listed_by(c, self.sort).chars().next().map(|l| l.to_uppercase().to_string());
                self.person(open).filter(|c| !c.is_group()).and_then(letter).unwrap_or_default()
            }
            None if self.loading => i18n("Loading Contacts…"),
            None => i18n("No Contacts"),
        }
    }

    fn loose(&self) -> Option<(Key, Page)> {
        let page = |subject: String, group: bool| Page {
            subject,
            leaf: Leaf::Person { group, lines: Vec::new() },
            ..Page::default()
        };
        if self.editor.is_some() && self.editing_target.is_none() {
            let group = matches!(self.editor, Some(super::types::Editor::Group(_)));
            let name = if group { i18n("New Group") } else { i18n("New Contact") };
            return Some((key_of(("contact", "new", group)), page(name, group)));
        }
        let many = self.multi.len();
        (many > 1).then(|| {
            let name = ni18n_f(
                "{n} Contact Selected",
                "{n} Contacts Selected",
                many as u32,
                &[("n", &many.to_string())],
            );
            (key_of(("contact", "many")), page(name, true))
        })
    }

    fn is_up_front(&self) -> bool {
        self.editor.is_some() || self.loose().is_some()
    }

    fn awaited(&self) -> bool {
        self.loading && self.contacts.is_empty()
    }

    fn actions(&self) -> Vec<ActionGroup> {
        let entry = |name: String, icon: &str, message: fn() -> ContactsPageInput| {
            let input = self.staged.input.clone();
            MenuEntry::new(name, move || {
                let _ = input.send(message());
            })
            .icon(icon)
        };
        let new = vec![
            entry(i18n("New Contact"), "contact-new-symbolic", || ContactsPageInput::NewContact),
            entry(i18n("New Group"), "system-users-symbolic", || ContactsPageInput::NewGroup),
            entry(i18n("Import Contacts"), "document-open-symbolic", || ContactsPageInput::ImportContacts),
        ];
        // What a right click on its row offers.
        let open = self.selected.filter(|_| self.editor.is_none());
        let person = open.and_then(|i| Some((i, self.entry(i)?)));
        let mut groups = vec![ActionGroup { closes: true, entries: new }];
        if let Some((_, c)) = person.filter(|(i, c)| *i < super::types::DIRECTORY && !c.is_group()) {
            if let Some(email) = c.primary_email().map(str::to_string) {
                let input = self.staged.input.clone();
                let write = MenuEntry::new(i18n("New message"), move || {
                    let _ = input.send(ContactsPageInput::Compose(email.clone()));
                })
                .icon("mail-message-new-symbolic");
                groups.insert(0, ActionGroup { closes: true, entries: vec![write] });
            }
        }
        if let Some((i, _)) = person {
            let menu = self.row_menu(i, &self.staged.input).into_iter();
            groups.extend(menu.filter(|e| !e.is_empty()).map(|entries| ActionGroup { closes: true, entries }));
        }
        groups
    }

    fn menu(&self, index: usize) -> Vec<Vec<MenuEntry>> {
        self.staged.people.get(index).map(|i| self.row_menu(*i, &self.staged.input)).unwrap_or_default()
    }

    fn pick(&self, index: usize) {
        if let Some(i) = self.staged.people.get(index) {
            let _ = self.staged.input.send(ContactsPageInput::Pick(*i));
        }
    }
}
