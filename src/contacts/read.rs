//! Reading the address books: the SQLite files of EDS and of the accounts
//! Hylki syncs itself, opened read-only, which books are wanted, and the
//! Hylki book beside them.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::details::{
    parse_vcard_fields, person_address, resolve_book_members, resolve_members, ContactDetails,
    GroupFormat,
};
use super::eds_write::{factory_dest, open_book, wait_writable};
use super::photos::find_dbs;
use super::presence::eds_present;
use super::registry::{book_uid_active, book_uid_name, registry_books, registry_books_and_formats};
use super::vcard::{is_group_vcard, vcard_display_name, vcard_photo_with};
use super::Contact;
use crate::i18n::i18n;

/// A writable address book the user can add contacts to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Book {
    /// EDS source UID (what `OpenAddressBook` expects).
    pub(crate) uid: String,
    pub(crate) name: String,
    /// How a new group is written to this book; `None` where the server
    /// keeps no groups (Google stores them as odd people, Microsoft 365
    /// refuses them).
    pub(crate) groups: Option<GroupFormat>,
}

// Inside a Flatpak sandbox `dirs::{data,cache,config}_dir()` are redirected into
// ~/.var/app/<app-id>/, but EDS's books live in the *host's* real XDG dirs (made
// visible by the `--filesystem=xdg-{data,cache,config}/evolution:ro` grants). So
// under Flatpak resolve them from the real home instead of the redirected XDG env.
fn host_xdg(sandbox: fn() -> Option<PathBuf>, subdir: &str) -> Option<PathBuf> {
    if crate::desktop::platform::is_flatpak() {
        dirs::home_dir().map(|h| h.join(subdir))
    } else {
        sandbox()
    }
}

pub(super) fn data_dir() -> Option<PathBuf> {
    host_xdg(dirs::data_dir, ".local/share").map(|d| d.join("evolution/addressbook"))
}

pub(super) fn cache_dir() -> Option<PathBuf> {
    host_xdg(dirs::cache_dir, ".cache").map(|d| d.join("evolution/addressbook"))
}

/// How one kind of address book is laid out on disk. In EDS a book kept on
/// this computer is a `contacts.db` under the data directory, a book mirrored
/// from a server (CardDAV, Google…) a `cache.db` under the cache directory,
/// each with its own table and column names.
pub(super) struct EdsLayout {
    /// Where the books' directories are.
    root: fn() -> Option<PathBuf>,
    /// The database file in each book's directory.
    file: &'static str,
    /// The table of cards, with its vCard and UID columns.
    pub(super) cards: &'static str,
    pub(super) vcard: &'static str,
    pub(super) uid: &'static str,
    /// The table of the cards' addresses: `value`, by `uid`.
    pub(super) emails: &'static str,
    /// A book mirrored from a server.
    pub(super) cached: bool,
    /// What a book is called when the registry names none.
    pub(super) unnamed: &'static str,
}

pub(super) const LOCAL_BOOKS: EdsLayout = EdsLayout {
    root: data_dir,
    file: "contacts.db",
    cards: "folder_id",
    vcard: "vcard",
    uid: "uid",
    emails: "folder_id_email_list",
    cached: false,
    unnamed: "On This Computer",
};

pub(super) const CACHED_BOOKS: EdsLayout = EdsLayout {
    root: cache_dir,
    file: "cache.db",
    cards: "ECacheObjects",
    vcard: "ECacheOBJ",
    uid: "ECacheUID",
    emails: "attrlist_email_list",
    cached: true,
    unnamed: "CardDAV Address Book",
};

/// The books Hylki keeps in step itself ([`crate::contacts::online`]).
pub(super) const OWN_BOOKS: EdsLayout = EdsLayout {
    root: crate::contacts::online::root,
    file: crate::contacts::online::FILE,
    cards: "card",
    vcard: "vcard",
    uid: "uid",
    emails: "card_email",
    cached: true,
    unnamed: "CardDAV Address Book",
};

/// Every layout, in the order the books are read.
pub(super) const LAYOUTS: [&EdsLayout; 3] = [&LOCAL_BOOKS, &CACHED_BOOKS, &OWN_BOOKS];

impl EdsLayout {
    /// Every book database of this layout.
    pub(super) fn dbs(&self) -> Vec<PathBuf> {
        let mut dbs = (self.root)()
            .map(|dir| find_dbs(&dir, self.file))
            .unwrap_or_default();
        if self.is_own() {
            // Those of an account handed back to EDS may still be there.
            let kept = crate::contacts::online::books();
            dbs.retain(|db| {
                db.parent()
                    .and_then(|p| p.file_name())
                    .is_some_and(|f| kept.contains_key(f.to_string_lossy().as_ref()))
            });
        }
        dbs
    }

    /// The books Hylki writes itself.
    pub(super) fn is_own(&self) -> bool {
        self.file == OWN_BOOKS.file
    }

    /// Whether a photo may be a file a card names: only in EDS's own cache,
    /// never on the word of a server.
    pub(super) fn photo_files(&self) -> bool {
        !self.is_own()
    }

    /// The book databases [`db_book_wanted`] keeps.
    pub(super) fn wanted_dbs<'a>(
        &self,
        active: &'a Option<HashMap<String, String>>,
        saved_only: bool,
    ) -> impl Iterator<Item = PathBuf> + 'a {
        self.dbs()
            .into_iter()
            .filter(move |db| db_book_wanted(db, active, saved_only))
    }

    /// Every book of this layout as (database, source UID). The built-in
    /// local book's folder is `system`, its source UID
    /// `system-address-book`.
    pub(super) fn books(&self) -> Vec<(PathBuf, String)> {
        self.dbs()
            .into_iter()
            .filter_map(|db| {
                let folder = db.parent()?.file_name()?.to_string_lossy().to_string();
                let uid = if !self.cached && folder == "system" {
                    "system-address-book".to_string()
                } else {
                    folder
                };
                Some((db, uid))
            })
            .collect()
    }

    /// Each card with one of its addresses, as (vCard, address).
    fn cards_and_addresses(&self) -> String {
        format!(
            "SELECT c.{vcard}, e.value FROM {cards} c JOIN {emails} e ON c.{uid} = e.uid",
            vcard = self.vcard,
            cards = self.cards,
            emails = self.emails,
            uid = self.uid,
        )
    }
}

pub(super) fn config_dir() -> Option<PathBuf> {
    host_xdg(dirs::config_dir, ".config").map(|d| d.join("evolution"))
}

/// Read every address email from the local + cached (CardDAV) EDS books.
pub(crate) fn read_contacts() -> Vec<Contact> {
    read_contacts_from(false).0
}

/// Like [`read_contacts`], but only the contacts someone saved: the books
/// that fill themselves from mail ("Collected Addresses", "Recently
/// contacted", "Other contacts") are left out, so a filter on "sender is in
/// Contacts" does not trust an address just because you once mailed it.
/// `None` when any book could not be read: a filter then cannot tell a
/// stranger from a contact whose book failed, and must match neither way.
fn read_saved_contacts() -> Option<Vec<Contact>> {
    let (contacts, complete) = read_contacts_from(true);
    complete.then_some(contacts)
}

/// The saved contacts' addresses, lower-cased, for the filter rules that ask
/// whether a sender is in Contacts (PR #384). The filter pass runs on the main
/// thread and a read goes to D-Bus and every book, so after the first read
/// the set is refreshed in the background once it is a minute old, and the
/// pass uses the last one. `None` inside means unknown: unreadable or empty.
#[derive(Clone, Default)]
pub(crate) struct SavedAddresses(std::sync::Arc<std::sync::Mutex<SavedAddressesState>>);

#[derive(Default)]
struct SavedAddressesState {
    read_at: Option<std::time::Instant>,
    set: Option<std::sync::Arc<HashSet<String>>>,
    refreshing: bool,
}

impl SavedAddresses {
    const FRESH_FOR: std::time::Duration = std::time::Duration::from_secs(60);

    /// The addresses for this filter pass. Only the very first call reads
    /// on the caller's thread: mail filtered before any read would never be
    /// looked at again.
    pub(crate) fn get(&self) -> Option<std::sync::Arc<HashSet<String>>> {
        let (never, stale) = {
            let st = self.0.lock().unwrap_or_else(|e| e.into_inner());
            (
                st.read_at.is_none(),
                st.read_at.is_some_and(|t| t.elapsed() > Self::FRESH_FOR),
            )
        };
        if never {
            let set = read_saved_addresses();
            let mut st = self.0.lock().unwrap_or_else(|e| e.into_inner());
            st.read_at = Some(std::time::Instant::now());
            st.set = set;
        } else if stale {
            self.refresh();
        }
        self.0.lock().unwrap_or_else(|e| e.into_inner()).set.clone()
    }

    /// Read the addresses again in the background (after a contact changed,
    /// or a rule that needs them was added).
    pub(crate) fn refresh(&self) {
        {
            let mut st = self.0.lock().unwrap_or_else(|e| e.into_inner());
            if st.refreshing {
                return;
            }
            st.refreshing = true;
        }
        let shared = self.0.clone();
        std::thread::spawn(move || {
            let set = read_saved_addresses();
            let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
            st.read_at = Some(std::time::Instant::now());
            st.set = set;
            st.refreshing = false;
        });
    }
}

/// The saved contacts, read now, whatever books could be read (#677).
pub(crate) fn saved_contacts_now() -> Vec<Contact> {
    read_contacts_from(true).0
}

fn read_saved_addresses() -> Option<std::sync::Arc<HashSet<String>>> {
    let set: HashSet<String> = read_saved_contacts()?
        .into_iter()
        .map(|c| c.email.trim().to_lowercase())
        .collect();
    (!set.is_empty()).then(|| std::sync::Arc::new(set))
}

/// Whether a book fills itself from mail rather than being kept by hand.
/// Judged by the source UID and display name, the only trace EDS leaves.
pub(super) fn is_auto_collected(uid: &str, name: &str) -> bool {
    const MARKERS: [&str; 3] = ["collected", "recently contacted", "other contacts"];
    let (uid, name) = (uid.to_lowercase(), name.to_lowercase());
    MARKERS.iter().any(|m| uid.contains(m) || name.contains(m))
}

/// Shared body of [`read_contacts`] and [`read_saved_contacts`], and
/// whether every book it wanted could be read.
fn read_contacts_from(saved_only: bool) -> (Vec<Contact>, bool) {
    read_contacts_in(&registry_books(), saved_only)
}

/// [`read_contacts_from`] in the books `active` names.
pub(super) fn read_contacts_in(
    active: &Option<HashMap<String, String>>,
    saved_only: bool,
) -> (Vec<Contact>, bool) {
    let mut complete = true;
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    // Local books, then cached ones (CardDAV etc.). Read the vCard (not
    // `full_name`, which EDS stores case-folded for search) so the display
    // name keeps its original capitalisation.
    for layout in LAYOUTS {
        let sql = layout.cards_and_addresses();
        for db in layout.wanted_dbs(active, saved_only) {
            complete &= read_book_db(&db, &sql, &mut out, &mut seen);
        }
    }
    // The local Hylki book, last: an address EDS already has keeps EDS's name.
    complete &= add_local_contacts(&mut out, &mut seen);
    (out, complete)
}

/// Every contact group in the address books the suggestions read, with its
/// members' addresses: Evolution's lists, vCard 4 and Apple groups,
/// Nextcloud's categories in the books `formats` says keep them, and the
/// groups of the Hylki book, in the EDS books `active` names. Only the
/// groups' cards are read, and the cards with categories, not the books.
pub(super) fn read_groups_in(
    active: &Option<HashMap<String, String>>,
    formats: &HashMap<String, Option<GroupFormat>>,
) -> Vec<ContactDetails> {
    const WHERE: &str = "LIKE '%X-EVOLUTION-LIST%' OR {col} LIKE '%KIND:group%'";
    let mut out = Vec::new();
    let mut read = |db: &std::path::Path, table: &str, col: &str, uid_col: &str| {
        let Ok(conn) = open_book_db(db) else { return };
        let query = format!(
            "SELECT {col} FROM {table} WHERE {col} {}",
            WHERE.replace("{col}", col)
        );
        let Ok(mut stmt) = conn.prepare(&query) else {
            return;
        };
        let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) else {
            return;
        };
        let lookup_sql = format!("SELECT {col} FROM {table} WHERE {uid_col} = ?1");
        let lookup = |uid: &str| -> Option<(String, String)> {
            let vcard: String = conn.query_row(&lookup_sql, [uid], |r| r.get(0)).ok()?;
            person_address(&vcard)
        };
        for vcard in rows.flatten() {
            let Some(mut c) = parse_vcard_fields(&vcard).filter(ContactDetails::is_group) else {
                continue;
            };
            resolve_members(&mut c, lookup);
            c.raw_vcard = vcard;
            out.push(c);
        }
    };
    for layout in LAYOUTS {
        for db in layout.wanted_dbs(active, false) {
            read(&db, layout.cards, layout.vcard, layout.uid);
        }
    }
    out.extend(read_category_groups(active, formats));
    if crate::contacts::local::exists() && crate::contacts::contact_sources::hylki_used() {
        match crate::contacts::local::group_vcards() {
            Ok(vcards) => {
                for vcard in vcards {
                    let Some(mut c) = parse_vcard_fields(&vcard).filter(ContactDetails::is_group)
                    else {
                        continue;
                    };
                    resolve_members(&mut c, |uid| {
                        crate::contacts::local::vcard_by_uid(uid)
                            .ok()
                            .flatten()
                            .as_deref()
                            .and_then(person_address)
                    });
                    c.book_uid = crate::contacts::local::LOCAL_BOOK_UID.to_string();
                    c.raw_vcard = vcard;
                    out.push(c);
                }
            }
            Err(e) => tracing::warn!("contacts: cannot read the local address book's groups: {e}"),
        }
    }
    out
}

/// The category groups of the cached books that keep them, from the cards
/// that have categories.
fn read_category_groups(
    active: &Option<HashMap<String, String>>,
    formats: &HashMap<String, Option<GroupFormat>>,
) -> Vec<ContactDetails> {
    let mut cards = Vec::new();
    let books = [&CACHED_BOOKS, &OWN_BOOKS]
        .into_iter()
        .flat_map(|layout| layout.books().into_iter().map(move |b| (layout, b)));
    for (layout, (db, uid)) in books {
        if formats.get(&uid) != Some(&Some(GroupFormat::Categories))
            || !book_uid_active(&uid, active)
        {
            continue;
        }
        let Ok(conn) = open_book_db(&db) else {
            continue;
        };
        let query = format!(
            "SELECT {col} FROM {table} WHERE {col} LIKE '%CATEGORIES%'",
            col = layout.vcard,
            table = layout.cards
        );
        let Ok(mut stmt) = conn.prepare(&query) else {
            continue;
        };
        let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) else {
            continue;
        };
        for vcard in rows.flatten() {
            let Some(mut c) = parse_vcard_fields(&vcard).filter(|c| !c.is_group()) else {
                continue;
            };
            c.book_uid = uid.clone();
            c.raw_vcard = vcard;
            cards.push(c);
        }
    }
    super::categories::add_category_groups(&mut cards, formats);
    cards.retain(ContactDetails::is_group);
    cards
}

/// Append the local book's addresses, skipping the ones already in `seen`.
/// False when the book is there but could not be read.
fn add_local_contacts(out: &mut Vec<Contact>, seen: &mut HashSet<String>) -> bool {
    if !crate::contacts::local::exists() || !crate::contacts::contact_sources::hylki_used() {
        return true;
    }
    let rows = match crate::contacts::local::emails() {
        Ok(rows) => rows,
        Err(e) => {
            tracing::warn!("contacts: cannot read the local address book: {e}");
            return false;
        }
    };
    for (name, email) in rows {
        let email = email.trim().to_string();
        if email.is_empty() || !email.contains('@') || !seen.insert(email.to_lowercase()) {
            continue;
        }
        let name = if name.trim().is_empty() {
            email.clone()
        } else {
            name
        };
        out.push(Contact { name, email });
    }
    true
}

/// Whether `book_uid` is the local Hylki book rather than an EDS one.
pub(crate) fn is_local_book(book_uid: &str) -> bool {
    book_uid == crate::contacts::local::LOCAL_BOOK_UID
}

/// The local Hylki book as a [`Book`].
pub(crate) fn local_book() -> Book {
    Book {
        uid: crate::contacts::local::LOCAL_BOOK_UID.to_string(),
        name: crate::contacts::contact_sources::names()
            .remove(crate::contacts::local::LOCAL_BOOK_UID)
            .unwrap_or_else(|| i18n("Hylki Address Book")),
        groups: Some(GroupFormat::Evolution),
    }
}

/// Parse stored local vCards into the Contacts view's entries. A local
/// vCard may come from any `.vcf` file, so its PHOTO is read only when
/// embedded, never from a `file://` path.
pub(super) fn details_from_local_vcards(
    vcards: Vec<String>,
    book_name: &str,
) -> Vec<ContactDetails> {
    vcards
        .into_iter()
        .filter_map(|vcard| {
            let mut c = parse_vcard_fields(&vcard)?;
            c.book_uid = crate::contacts::local::LOCAL_BOOK_UID.to_string();
            c.book_name = book_name.to_string();
            c.photo = vcard_photo_with(&vcard, false);
            c.raw_vcard = vcard;
            Some(c)
        })
        .collect()
}

/// The local book's contacts, parsed (empty when it was never written).
pub(super) fn local_details() -> Vec<ContactDetails> {
    if !crate::contacts::local::exists() || !crate::contacts::contact_sources::hylki_used() {
        return Vec::new();
    }
    match crate::contacts::local::list_vcards() {
        Ok(vcards) => {
            let mut book = details_from_local_vcards(vcards, &local_book().name);
            resolve_book_members(&mut book);
            book
        }
        Err(e) => {
            tracing::warn!("contacts: cannot read the local address book: {e}");
            Vec::new()
        }
    }
}

/// `book_uid_active` keyed off a book database's directory name, minus the
/// auto-collected books when `saved_only` is set.
fn db_book_wanted(
    db: &std::path::Path,
    active: &Option<HashMap<String, String>>,
    saved_only: bool,
) -> bool {
    let Some(folder) = db.parent().and_then(|p| p.file_name()) else {
        return true;
    };
    let folder = folder.to_string_lossy();
    let uid = if folder == "system" {
        "system-address-book"
    } else {
        folder.as_ref()
    };
    if !book_uid_active(uid, active) {
        return false;
    }
    let name = active
        .as_ref()
        .and_then(|m| m.get(uid))
        .map_or("", String::as_str);
    !(saved_only && is_auto_collected(uid, name))
}

pub(super) fn open_book_db(path: &std::path::Path) -> rusqlite::Result<rusqlite::Connection> {
    use rusqlite::OpenFlags;
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI;
    // Under Flatpak the book DB lives on a read-only host mount; a WAL database
    // can't be opened read-only there (it needs to touch the -shm/-wal files), so
    // open it `immutable=1` to read the committed snapshot without any locking.
    let own = path.file_name().is_some_and(|f| f == OWN_BOOKS.file);
    if own {
        // Hylki may be writing it.
        let conn = rusqlite::Connection::open_with_flags(path, flags)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        Ok(conn)
    } else if crate::desktop::platform::is_flatpak() {
        rusqlite::Connection::open_with_flags(
            format!("file:{}?immutable=1", path.to_string_lossy()),
            flags,
        )
    } else {
        rusqlite::Connection::open_with_flags(path, flags)
    }
}

fn read_book_db(
    path: &std::path::Path,
    query: &str,
    out: &mut Vec<Contact>,
    seen: &mut HashSet<String>,
) -> bool {
    let conn = match open_book_db(path) {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("contacts: cannot open {}: {e}", path.display());
            return false;
        }
    };
    let mut stmt = match conn.prepare(query) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("contacts: query failed on {}: {e}", path.display());
            return false;
        }
    };
    let rows = stmt.query_map([], |row| {
        let vcard: Option<String> = row.get(0).ok();
        let email: String = row.get(1)?;
        // EDS indexes a list's members as its addresses, lower-cased and
        // whole ("ann lee <ann@x.org>"): the list is offered as itself.
        let group = vcard.as_deref().is_some_and(is_group_vcard);
        let name = vcard
            .as_deref()
            .and_then(vcard_display_name)
            .unwrap_or_default();
        Ok((name, email, group))
    });
    let Ok(rows) = rows else { return false };
    for (name, email, _) in rows.flatten().filter(|(_, _, group)| !group) {
        let email = email.trim().to_string();
        if email.is_empty() || !email.contains('@') {
            continue;
        }
        let key = email.to_lowercase();
        if seen.insert(key) {
            let name = if name.trim().is_empty() {
                email.clone()
            } else {
                name
            };
            out.push(Contact { name, email });
        }
    }
    true
}

/// Address books the user can add contacts to (local + cached/CardDAV).
pub(crate) fn writable_books() -> Vec<Book> {
    books_to_write(true)
}

/// [`writable_books`] without the wait on a book EDS keeps no record of
/// yet, up to [`READ_ONLY_WAIT`]. One not asked either is among them, and a
/// save to it reports the failure.
pub(crate) fn writable_books_now() -> Vec<Book> {
    books_to_write(false)
}

fn books_to_write(ask: bool) -> Vec<Book> {
    let mut books = Vec::new();
    let mut unknown = HashSet::new();
    let (active, formats) = registry_books_and_formats();
    let own = crate::contacts::online::books();
    // With EDS gone, nothing writes the books it left.
    let factory = factory_dest();
    for layout in LAYOUTS {
        if !layout.is_own() && factory.is_none() && !eds_present() {
            continue;
        }
        // A book whose groups the registry does not describe keeps them as
        // its kind of book usually does.
        let usual = if layout.cached {
            GroupFormat::Apple
        } else {
            GroupFormat::Evolution
        };
        for (db, uid) in layout.books() {
            if !book_uid_active(&uid, &active) {
                continue;
            }
            let read_only = known_read_only(layout, &db, &uid, &own);
            if read_only == Some(true) {
                continue;
            }
            if read_only.is_none() {
                unknown.insert(uid.clone());
            }
            let name = book_uid_name(&uid, &active, layout.unnamed);
            let groups = formats.get(&uid).copied().unwrap_or(Some(usual));
            books.push(Book { uid, name, groups });
        }
    }
    if !ask {
        books.retain(|b| !unknown.contains(&b.uid) || last_read_only(&b.uid, None) != Some(true));
    } else if let (Some(dest), Ok(conn)) = (factory, zbus::blocking::Connection::session()) {
        // Side by side: a read-only book takes the whole wait to tell.
        let read_only: Vec<bool> = std::thread::scope(|s| {
            let checks: Vec<_> = books
                .iter()
                .map(|b| {
                    s.spawn(|| unknown.contains(&b.uid) && book_read_only(&conn, &dest, &b.uid))
                })
                .collect();
            checks
                .into_iter()
                .map(|c| c.join().unwrap_or(false))
                .collect()
        });
        let mut read_only = read_only.into_iter();
        books.retain(|_| !read_only.next().unwrap_or(false));
    }
    // Last: unless chosen in Settings, EDS books keep priority as the
    // default destination.
    if crate::contacts::contact_sources::hylki_used() {
        books.push(local_book());
    }
    prefer_book(&mut books, &crate::config::load_contact_book());
    books
}

/// Move the book chosen for new contacts to the front, where every caller
/// takes its default from. An empty or vanished choice changes nothing.
pub(super) fn prefer_book(books: &mut [Book], uid: &str) {
    if let Some(i) = books.iter().position(|b| !uid.is_empty() && b.uid == uid) {
        books[..=i].rotate_right(1);
    }
}

/// Whether a book is read-only, as far as this computer knows: the server's
/// word for a book Hylki syncs, and for EDS's what it noted in the book's
/// cache when it last connected, which holds offline too. `None` for a book
/// of this computer, or one EDS never reached.
fn known_read_only(
    layout: &EdsLayout,
    db: &std::path::Path,
    uid: &str,
    own: &HashMap<String, bool>,
) -> Option<bool> {
    if let Some(writable) = own.get(uid) {
        return Some(!writable);
    }
    if !layout.cached {
        return None;
    }
    let conn = open_book_db(db).ok()?;
    let noted = |key: &str| -> Option<bool> {
        conn.query_row(
            "SELECT value FROM ECacheKeys WHERE key = ?1",
            [format!("user::ebmb::{key}")],
            |r| r.get::<_, String>(0),
        )
        .ok()
        .map(|v| v == "1")
    };
    noted("ever-connected")
        .filter(|connected| *connected)
        .and_then(|_| noted("connected-writable"))
        .map(|writable| !writable)
}

/// The books of a server known to be read-only, such as Nextcloud's
/// "Recently contacted" and Microsoft 365's "Recent Contacts".
pub(super) fn read_only_books() -> HashSet<String> {
    let own = crate::contacts::online::books();
    LAYOUTS
        .into_iter()
        .flat_map(|layout| layout.books().into_iter().map(move |book| (layout, book)))
        .filter(|(layout, (db, uid))| {
            known_read_only(layout, db, uid, &own).or_else(|| last_read_only(uid, None))
                == Some(true)
        })
        .map(|(_, (_, uid))| uid)
        .collect()
}

/// How long a book gets to turn writable before it counts as read-only.
const READ_ONLY_WAIT: Duration = Duration::from_secs(5);
/// How long a book's answer is kept before it is asked again.
const READ_ONLY_KEPT: Duration = Duration::from_secs(10 * 60);

/// What each book last said, and when.
static READ_ONLY: Mutex<Option<HashMap<String, (bool, Instant)>>> = Mutex::new(None);

/// Whether the book last said it is read-only; `None` when it was not asked,
/// or longer than `within` ago.
fn last_read_only(uid: &str, within: Option<Duration>) -> Option<bool> {
    let guard = READ_ONLY.lock().ok()?;
    let (read_only, at) = guard.as_ref()?.get(uid)?;
    within
        .is_none_or(|limit| at.elapsed() < limit)
        .then_some(*read_only)
}

/// Whether EDS says the book is read-only (Nextcloud's "Recently contacted"
/// and system address books are). A server's book says so for a moment
/// after it opens, until EDS has connected (#652), so it gets
/// [`READ_ONLY_WAIT`] to turn writable; the answer is kept a while, as every
/// list of books would otherwise wait that long on each read-only one. Only
/// for a book [`known_read_only`] cannot tell of. Any error counts as writable, so a save still reports EDS's real failure.
fn book_read_only(conn: &zbus::blocking::Connection, dest: &str, uid: &str) -> bool {
    if let Some(read_only) = last_read_only(uid, Some(READ_ONLY_KEPT)) {
        return read_only;
    }
    let Ok((bus, path)) = open_book(conn, dest, uid) else {
        return false;
    };
    let read_only = !wait_writable(conn, &bus, &path, READ_ONLY_WAIT);
    if let Ok(mut guard) = READ_ONLY.lock() {
        guard
            .get_or_insert_with(HashMap::new)
            .insert(uid.to_string(), (read_only, Instant::now()));
    }
    read_only
}

/// Best-effort display name from the EDS source file for a book UID.
pub(super) fn source_display_name(uid: &str) -> Option<String> {
    let path = config_dir()?.join(format!("sources/{uid}.source"));
    crate::desktop::platform::keyfile_value(
        &std::fs::read_to_string(path).ok()?,
        "Data Source",
        "DisplayName",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_book_is_read_only_by_what_was_noted_when_it_last_connected() {
        let dir = std::env::temp_dir().join(format!("hylki-read-only-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("cache.db");
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.execute_batch("CREATE TABLE ECacheKeys (key TEXT PRIMARY KEY, value TEXT)")
            .unwrap();
        let note = |key: &str, value: &str| {
            conn.execute(
                "INSERT OR REPLACE INTO ECacheKeys VALUES (?1, ?2)",
                [&format!("user::ebmb::{key}"), value],
            )
            .unwrap();
        };
        let none = HashMap::new();
        let said = |layout| known_read_only(layout, &db, "b", &none);
        assert_eq!(said(&CACHED_BOOKS), None);
        note("connected-writable", "0");
        assert_eq!(said(&CACHED_BOOKS), None, "never connected");
        note("ever-connected", "1");
        assert_eq!(said(&CACHED_BOOKS), Some(true));
        note("connected-writable", "1");
        assert_eq!(said(&CACHED_BOOKS), Some(false));
        // A book of this computer has no such note; one Hylki syncs has the
        // server's word.
        assert_eq!(said(&LOCAL_BOOKS), None);
        let own = HashMap::from([("b".to_string(), false)]);
        assert_eq!(known_read_only(&OWN_BOOKS, &db, "b", &own), Some(true));
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The books of this computer and what is known of each. Reads only.
    #[test]
    #[ignore]
    fn live_read_only_books() {
        let at = Instant::now();
        let marked = read_only_books();
        println!("{} marked in {:?}: {marked:?}", marked.len(), at.elapsed());
        let at = Instant::now();
        let books = writable_books();
        println!("{} writable in {:?}", books.len(), at.elapsed());
        assert!(books.iter().all(|b| !marked.contains(&b.uid)));
    }
}
