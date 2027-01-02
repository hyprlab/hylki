//! Address books on a server that Hylki keeps in step itself, with no
//! Evolution Data Server (#882): Google, Nextcloud, iCloud and any other
//! CardDAV server, and Microsoft 365.
//!
//! Each book is an SQLite file of Hylki's own, read the way the other books
//! are. A change is written there first and sent at once; one that cannot
//! be sent waits there and goes with the next sync, so nothing depends on
//! being online. What is known of the accounts is told to the rest of
//! Hylki as the sources Evolution would keep for them ([`sources`]), so
//! naming, grouping, the switches and Settings treat all books alike.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use url::Url;

use crate::contacts::carddav::Status;
use crate::i18n::{i18n, i18n_f};

mod accounts;
mod cards;
mod dav;
mod graph;
mod graph_card;
mod http;
pub(super) mod linked;
mod store;
mod sync;
mod xml;

use accounts::{Account, Service};
use http::{Failure, Http};
use store::{Kept, Store};
use sync::{Remote, Sent};

pub(super) use store::FILE;

/// An account synced this recently is not synced again unless forced.
const SYNC_AFTER: Duration = Duration::from_secs(5 * 60);
/// How often a server is asked which address books there are.
const FIND_AFTER: Duration = Duration::from_secs(6 * 60 * 60);
/// How long a change waits for a sync under way before it is left to it.
const SEND_WAIT: Duration = Duration::from_secs(10);

const BOOK_PREFIX: &str = "hylki-book-";

/// An address book found for an account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Book {
    uid: String,
    /// Its address, or the ID of a Microsoft 365 folder.
    url: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    read_only: bool,
}

/// What was last known of the accounts, kept so that their books show
/// before anything is asked: `accounts.json`, beside the books.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Known {
    /// The accounts of GNOME Online Accounts.
    #[serde(default)]
    online: Vec<Account>,
    /// The address books by account.
    #[serde(default)]
    books: BTreeMap<String, Vec<Book>>,
}

/// Where the books are, each in a folder of its UID.
pub(super) fn root() -> Option<PathBuf> {
    Some(
        crate::config::data_base()?
            .join("hylki")
            .join("addressbooks"),
    )
}

fn known() -> Known {
    root()
        .and_then(|d| std::fs::read_to_string(d.join("accounts.json")).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Change what is known, one at a time.
fn learn<T>(change: impl FnOnce(&mut Known) -> T) -> T {
    static WRITING: Mutex<()> = Mutex::new(());
    let _one = held(&WRITING);
    let mut now = known();
    let out = change(&mut now);
    let write = || -> Result<(), String> {
        use std::os::unix::fs::DirBuilderExt;
        let dir = root().ok_or("no data folder")?;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)
            .map_err(|e| e.to_string())?;
        let text = serde_json::to_string_pretty(&now).map_err(|e| e.to_string())?;
        crate::config::write_private_file(&dir.join("accounts.json"), &text)
            .map_err(|e| e.to_string())
    };
    if let Err(e) = write() {
        tracing::warn!("contacts: cannot keep the list of address books: {e}");
    }
    out
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The lock of an account's sync, or of a book's traffic with its server.
fn lock_of(id: &str) -> Arc<Mutex<()>> {
    static LOCKS: Mutex<BTreeMap<String, Arc<Mutex<()>>>> = Mutex::new(BTreeMap::new());
    held(&LOCKS).entry(id.to_string()).or_default().clone()
}

/// A UID for a new card or account.
fn new_uid() -> String {
    gtk::glib::uuid_string_random().to_string()
}

/// Whether Hylki keeps the address books of GNOME Online Accounts and of
/// new CardDAV accounts in step itself: Evolution Data Server is not here
/// to do it.
pub(crate) fn in_use() -> bool {
    !super::presence::eds_present()
}

/// The accounts Hylki looks after: those set up in it, and while there is
/// no Evolution Data Server those of GNOME Online Accounts too.
fn accounts_kept(known: &Known) -> Vec<Account> {
    let mut out = accounts::own();
    if in_use() {
        out.extend(known.online.iter().cloned());
    }
    out
}

/// The accounts and books as the key files Evolution would keep for them,
/// by UID. Asks nobody: it is what was last known.
pub(super) fn sources() -> HashMap<String, String> {
    let known = known();
    let mut out = HashMap::new();
    for a in accounts_kept(&known) {
        out.insert(a.uid.clone(), collection_key_file(&a));
        for b in known.books.get(&a.uid).into_iter().flatten() {
            out.insert(b.uid.clone(), book_key_file(&a, b));
        }
    }
    out
}

fn collection_key_file(a: &Account) -> String {
    let kf = gtk::glib::KeyFile::new();
    kf.set_string("Data Source", "DisplayName", &a.name);
    kf.set_boolean("Data Source", "Enabled", a.enabled);
    kf.set_string("Data Source", "Parent", "");
    kf.set_string("Collection", "BackendName", a.service.backend());
    kf.set_string(
        "Collection",
        "Identity",
        if a.goa_id.is_empty() {
            &a.user
        } else {
            &a.name
        },
    );
    if a.goa_id.is_empty() {
        // As an account Hylki makes in Evolution says it.
        kf.set_boolean("Collection", "MailEnabled", false);
        kf.set_boolean("Collection", "CalendarEnabled", false);
        kf.set_string("Collection", "ContactsUrl", &a.url);
    } else {
        kf.set_string("GNOME Online Accounts", "AccountId", &a.goa_id);
    }
    kf.to_data().to_string()
}

fn book_key_file(a: &Account, b: &Book) -> String {
    let kf = gtk::glib::KeyFile::new();
    kf.set_string("Data Source", "DisplayName", &b.name);
    kf.set_boolean("Data Source", "Enabled", a.enabled);
    kf.set_string("Data Source", "Parent", &a.uid);
    let microsoft = a.service == Service::Microsoft365;
    kf.set_string(
        "Address Book",
        "BackendName",
        if microsoft { "microsoft365" } else { "carddav" },
    );
    if let Some(url) = Url::parse(&b.url).ok().filter(|_| !microsoft) {
        kf.set_string("WebDAV Backend", "ResourcePath", url.path());
        kf.set_string("Authentication", "Host", url.host_str().unwrap_or_default());
    }
    kf.to_data().to_string()
}

/// The UIDs of the books Hylki keeps, and whether each can be written.
pub(super) fn books() -> HashMap<String, bool> {
    let known = known();
    accounts_kept(&known)
        .iter()
        .flat_map(|a| known.books.get(&a.uid).into_iter().flatten())
        .map(|b| (b.uid.clone(), !b.read_only))
        .collect()
}

fn located(book_uid: &str) -> Option<(Account, Book)> {
    let known = known();
    accounts_kept(&known).into_iter().find_map(|a| {
        let book = known
            .books
            .get(&a.uid)?
            .iter()
            .find(|b| b.uid == book_uid)?;
        Some((a, book.clone()))
    })
}

/// Whether a UID is of a book Hylki keeps in step itself, which no other
/// app knows. Told by its shape: it reads nothing.
pub(crate) fn is_own_uid(book_uid: &str) -> bool {
    book_uid.starts_with(BOOK_PREFIX)
}

/// Whether a book is one Hylki keeps in step itself.
pub(super) fn is_own(book_uid: &str) -> bool {
    located(book_uid).is_some()
}

fn open_store(book_uid: &str) -> Result<Store, String> {
    Store::open(&root().ok_or("no data folder")?.join(book_uid))
}

// ---------------------------------------------------------------------------
// What the user has to know
// ---------------------------------------------------------------------------

static NOTICES: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn notice(text: String) {
    tracing::info!("contacts: {text}");
    let mut all = held(&NOTICES);
    if !all.contains(&text) {
        all.push(text);
    }
}

/// What came of changes after they were made, to tell the user, each once.
pub(crate) fn take_notices() -> Vec<String> {
    std::mem::take(&mut *held(&NOTICES))
}

/// How each account's last sync went, and when it was.
#[derive(Default)]
struct Last {
    synced: Option<Instant>,
    found: Option<Instant>,
    failure: Option<Failure>,
}

static LAST: Mutex<BTreeMap<String, Last>> = Mutex::new(BTreeMap::new());

fn note<T>(account: &str, change: impl FnOnce(&mut Last) -> T) -> T {
    change(held(&LAST).entry(account.to_string()).or_default())
}

/// How an account is doing, for its row in Settings.
pub(super) fn status(account_uid: &str) -> Status {
    let looked = note(account_uid, |l| (l.failure.clone(), l.synced.is_some()));
    match looked {
        (Some(f), _) if f == Failure::no_password() => Status::NeedsPassword,
        (Some(f), _) if f == Failure::rejected() => Status::Rejected,
        (Some(f), _) => Status::Failed(f.text()),
        (None, true) => Status::Connected,
        (None, false) if known().books.contains_key(account_uid) => Status::Connected,
        (None, false) => Status::Connecting,
    }
}

// ---------------------------------------------------------------------------
// Syncing
// ---------------------------------------------------------------------------

/// Bring the accounts' books up to date, those not synced in the last few
/// minutes or, with `force`, all of them. Blocking. Answers whether any
/// contact or book changed here.
pub(super) fn sync(force: bool) -> bool {
    let mut changed = false;
    // Asked first: a registry that does not start leaves the accounts to
    // Hylki.
    let eds = super::registry::eds_sources();
    if in_use() {
        static IMPORT: std::sync::Once = std::sync::Once::new();
        IMPORT.call_once(accounts::import_from_eds);
        changed |= look_up_online();
    } else if eds.is_some() {
        changed |= hand_over();
    }
    let kept = accounts_kept(&known());
    if kept.is_empty() {
        return changed;
    }
    let eds = eds.unwrap_or_default();
    let off = super::contact_sources::off();
    let due: Vec<Account> = kept
        .into_iter()
        .filter(|a| a.enabled && !off.contains(&a.uid) && !eds.contains_key(&a.uid))
        .filter(|a| force || is_due(&a.uid))
        .collect();
    std::thread::scope(|s| {
        let runs: Vec<_> = due
            .iter()
            .map(|a| s.spawn(|| sync_account(a, force)))
            .collect();
        for run in runs {
            changed |= run.join().unwrap_or(false);
        }
    });
    changed
}

/// Whether an account is to be synced again: a while has passed, or the
/// last time did not go well, or changes are waiting.
fn is_due(account_uid: &str) -> bool {
    let rested = note(account_uid, |l| {
        l.failure.is_none() && l.synced.is_some_and(|t| t.elapsed() < SYNC_AFTER)
    });
    !rested || waiting(account_uid)
}

fn waiting(account_uid: &str) -> bool {
    known()
        .books
        .get(account_uid)
        .into_iter()
        .flatten()
        .filter_map(|b| open_store(&b.uid).ok())
        .any(|s| has_unsent(&s))
}

fn has_unsent(store: &Store) -> bool {
    store.unsent().is_ok_and(|u| !u.is_empty()) || store.deleted().is_ok_and(|d| !d.is_empty())
}

/// Look up the accounts of GNOME Online Accounts again. The books of one
/// that is gone go too.
fn look_up_online() -> bool {
    let now = match accounts::online() {
        Ok(now) => now,
        Err(e) => {
            tracing::debug!("contacts: GNOME Online Accounts are not known: {e}");
            return false;
        }
    };
    let before = known();
    if before.online == now {
        return false;
    }
    let gone: Vec<String> = before
        .online
        .iter()
        .filter(|a| !now.iter().any(|n| n.uid == a.uid))
        .map(|a| a.uid.clone())
        .collect();
    learn(|k| k.online = now);
    for uid in gone {
        drop_books(&uid);
    }
    true
}

/// Evolution Data Server is back, and keeps the books of GNOME Online
/// Accounts again: send it what is waiting by way of the server, and let
/// the copies here go.
fn hand_over() -> bool {
    let before = known();
    let mut any = false;
    for a in &before.online {
        let sent = !waiting(&a.uid) || {
            let _one = lock_of(&a.uid);
            let _one = held(&_one);
            connect(a).is_ok_and(|http| {
                before.books.get(&a.uid).into_iter().flatten().all(|b| {
                    let Ok(store) = open_store(&b.uid) else {
                        return true;
                    };
                    let _ = with_remote(a, b, &http, |r| send(&store, r, b, &[]));
                    !has_unsent(&store)
                })
            })
        };
        if sent {
            drop_books(&a.uid);
            learn(|k| k.online.retain(|o| o.uid != a.uid));
            any = true;
        }
    }
    any
}

fn connect(a: &Account) -> Result<Http, Failure> {
    Http::new(accounts::sign_in(a)?, a.any_certificate)
}

/// Do something with a book on its server.
fn with_remote<T>(
    a: &Account,
    b: &Book,
    http: &Http,
    f: impl FnOnce(&dyn Remote) -> Result<T, Failure>,
) -> Result<T, Failure> {
    if a.service == Service::Microsoft365 {
        return f(&graph::GraphBook::new(http, &b.url));
    }
    let url = Url::parse(&b.url).map_err(|e| Failure::Refused(e.to_string()))?;
    f(&dav::DavBook { http, url })
}

/// Sync one account. Answers whether anything changed here.
fn sync_account(a: &Account, force: bool) -> bool {
    let lock = lock_of(&a.uid);
    let _one = if force {
        held(&lock)
    } else {
        match lock.try_lock() {
            Ok(one) => one,
            // It is being synced as it is.
            Err(std::sync::TryLockError::WouldBlock) => return false,
            Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
        }
    };
    let mut changed = false;
    let result = sync_books(a, force, &mut changed);
    if let Err(f) = &result {
        tracing::warn!("contacts: {} did not sync: {}", a.uid, f.text());
    }
    note(&a.uid, |l| {
        l.synced = Some(Instant::now());
        // Books that moved are looked for again.
        if matches!(result, Err(Failure::Gone)) {
            l.found = None;
        }
        l.failure = result.err();
    });
    changed
}

fn sync_books(a: &Account, force: bool, changed: &mut bool) -> Result<(), Failure> {
    let http = connect(a)?;
    let mut books = known().books.get(&a.uid).cloned().unwrap_or_default();
    let look = force
        || books.is_empty()
        || note(&a.uid, |l| {
            l.found.is_none_or(|t| t.elapsed() >= FIND_AFTER)
        });
    let mut trouble = None;
    if look {
        match find(a, &http) {
            Ok(now) => {
                note(&a.uid, |l| l.found = Some(Instant::now()));
                *changed |= now != books;
                books = keep_books(&a.uid, now);
            }
            // The ones known may well be there still.
            Err(f @ (Failure::Refused(_) | Failure::Gone)) if !books.is_empty() => {
                trouble = Some(f)
            }
            Err(f) => return Err(f),
        }
    }
    let off = super::contact_sources::off();
    for b in books.iter().filter(|b| !off.contains(&b.uid)) {
        match sync_book(a, b, &http, changed) {
            Ok(()) => {}
            Err(f @ (Failure::Offline(_) | Failure::SignIn(_))) => return Err(f),
            Err(f) => trouble = Some(f),
        }
    }
    trouble.map_or(Ok(()), Err)
}

/// The account's address books on the server, under the UIDs they have
/// here.
fn find(a: &Account, http: &Http) -> Result<Vec<Book>, Failure> {
    let found = if a.service == Service::Microsoft365 {
        graph::find_books(http)?
    } else {
        let start = if a.url.contains("://") {
            a.url.clone()
        } else {
            format!("https://{}", a.url.trim())
        };
        let start = Url::parse(&start).map_err(|e| Failure::Refused(e.to_string()))?;
        dav::find_books(http, &start)?
    };
    Ok(found
        .into_iter()
        .map(|f| Book {
            uid: book_uid(&a.uid, &f.url),
            name: if f.name.is_empty() {
                last_part(&f.url)
            } else {
                f.name
            },
            url: f.url,
            read_only: f.read_only,
        })
        .collect())
}

/// The UID of a book: the same each time it is found, though iCloud keeps
/// moving accounts from one server to another.
fn book_uid(account_uid: &str, url: &str) -> String {
    use sha2::{Digest, Sha256};
    let path = Url::parse(url).map_or_else(
        |_| url.to_string(),
        |u| crate::encoding::percent::decode(u.path(), false),
    );
    let hash = Sha256::digest(format!("{account_uid}\n{path}").as_bytes());
    let hex: String = hash.iter().take(16).map(|b| format!("{b:02x}")).collect();
    format!("{BOOK_PREFIX}{hex}")
}

/// What a book with no name is called: the end of its address.
fn last_part(url: &str) -> String {
    let path = Url::parse(url).map_or_else(|_| url.to_string(), |u| u.path().to_string());
    let last = path.trim_end_matches('/').rsplit('/').next();
    crate::encoding::percent::decode(last.unwrap_or_default(), false)
}

/// Keep the list of an account's books, and let go of those not on it.
fn keep_books(account_uid: &str, now: Vec<Book>) -> Vec<Book> {
    let before = learn(|k| k.books.insert(account_uid.to_string(), now.clone()));
    for b in before.unwrap_or_default() {
        if !now.iter().any(|n| n.uid == b.uid) {
            drop_book(&b.uid);
        }
    }
    now
}

/// Let go of all the books of an account that is no longer kept.
fn drop_books(account_uid: &str) {
    let books = learn(|k| k.books.remove(account_uid));
    for b in books.unwrap_or_default() {
        drop_book(&b.uid);
    }
    held(&LAST).remove(account_uid);
}

/// Take a book off this computer. Changes its server never got go to the
/// Hylki book.
fn drop_book(uid: &str) {
    let lock = lock_of(uid);
    let _one = held(&lock);
    let Some(dir) = root().map(|d| d.join(uid)).filter(|d| d.is_dir()) else {
        return;
    };
    let kept = Store::open(&dir).and_then(|store| {
        for card in store.unsent()? {
            rescue(&card.vcard)?;
            notice(i18n_f(
                "{name} was never sent to its server and is now in the Hylki Address Book.",
                &[("name", &sync::name_of(&card.vcard))],
            ));
        }
        Ok(())
    });
    match kept {
        Ok(()) => {
            let _ = std::fs::remove_dir_all(&dir);
        }
        Err(e) => tracing::warn!("contacts: address book {uid} was left in place: {e}"),
    }
}

/// Put a card the server would not take in the Hylki book.
fn rescue(vcard: &str) -> Result<(), String> {
    crate::contacts::local::create(&cards::renamed(&cards::outgoing(vcard, None), &new_uid()))?;
    crate::contacts::photos::local_changed();
    Ok(())
}

fn sync_book(a: &Account, b: &Book, http: &Http, changed: &mut bool) -> Result<(), Failure> {
    let store = open_store(&b.uid).map_err(Failure::Refused)?;
    let traffic = lock_of(&b.uid);
    with_remote(a, b, http, |remote| {
        {
            let _one = held(&traffic);
            *changed |= send(&store, remote, b, &[])?.0;
            *changed |= sync::pull(&store, remote)?;
        }
        // Many small requests, which nobody saving a contact waits for.
        *changed |= sync::photos(&store, remote)?;
        if has_unsent(&store) {
            let _one = held(&traffic);
            *changed |= send(&store, remote, b, &[])?.0;
        }
        Ok(())
    })
}

/// Send a book's waiting changes. A problem with one of `mine`, the cards
/// being saved right now, is given back; any other is told as a notice.
/// Answers whether the cards here changed, too.
fn send(
    store: &Store,
    remote: &dyn Remote,
    book: &Book,
    mine: &[String],
) -> Result<(bool, Sent), Failure> {
    if book.read_only {
        return Ok((false, Sent::default()));
    }
    let mut sent = sync::push(store, remote).map_err(Failure::Refused)?;
    for text in remote.notes() {
        notice(text);
    }
    let changed = !sent.problems.is_empty() || !sent.uids.is_empty();
    let (own, late): (Vec<_>, Vec<_>) = std::mem::take(&mut sent.problems)
        .into_iter()
        .partition(|p| p.failed && mine.contains(&p.uid));
    for p in late {
        if let Some(card) = &p.lost {
            if let Err(e) = rescue(card) {
                tracing::warn!("contacts: a card could not be kept: {e}");
            }
        }
        notice(sync::late(&p));
    }
    sent.problems = own;
    match sent.stopped.take() {
        Some(f) if mine.is_empty() => Err(f),
        f => {
            sent.stopped = f;
            Ok((changed, sent))
        }
    }
}

/// Sync one account now, and answer whether it could be. For an account
/// just set up.
pub(super) fn sync_now(account_uid: &str) {
    if let Some(a) = accounts_kept(&known())
        .into_iter()
        .find(|a| a.uid == account_uid)
    {
        sync_account(&a, true);
    }
}

// ---------------------------------------------------------------------------
// Reading one card and writing
// ---------------------------------------------------------------------------

/// What a card is looked for by.
#[derive(Debug, Clone, Copy)]
pub(super) enum Find<'a> {
    Name(&'a str),
    Email(&'a str),
    Category(&'a str),
}

impl Find<'_> {
    fn fits(&self, card: &Kept) -> bool {
        let details = || crate::contacts::parse_vcard_fields(&card.vcard);
        match self {
            Find::Name(name) => details()
                .is_some_and(|c| c.name.trim().to_lowercase() == name.trim().to_lowercase()),
            Find::Email(email) => details().is_some_and(|c| {
                c.emails
                    .iter()
                    .any(|e| e.value.trim().eq_ignore_ascii_case(email.trim()))
            }),
            Find::Category(name) => super::categories::card_categories(&card.vcard)
                .iter()
                .any(|c| c == name),
        }
    }
}

/// The UIDs of the cards of a book that fit.
pub(super) fn find_cards(book_uid: &str, by: Find) -> Result<Vec<String>, String> {
    Ok(open_store(book_uid)?
        .all()?
        .into_iter()
        .filter(|c| by.fits(c))
        .map(|c| c.uid)
        .collect())
}

pub(super) fn get(book_uid: &str, uid: &str) -> Result<String, String> {
    open_store(book_uid)?
        .by_uid(uid)?
        .map(|c| c.vcard)
        .ok_or_else(gone)
}

fn gone() -> String {
    i18n("This contact is no longer in the address book.")
}

/// Add cards to a book. Answers their UIDs, which the server may have
/// chosen.
pub(super) fn create(book_uid: &str, new: Vec<String>) -> Result<Vec<String>, String> {
    write(book_uid, |store| {
        let mut uids = Vec::new();
        for card in &new {
            let card = cards::outgoing(card, None);
            let taken = match cards::uid_of(&card) {
                Some(uid) => store.by_uid(&uid)?.is_some(),
                None => true,
            };
            let card = if taken {
                cards::renamed(&card, &new_uid())
            } else {
                card
            };
            let uid = cards::uid_of(&card).unwrap_or_default();
            store.add_new(&uid, &card)?;
            uids.push(uid);
        }
        Ok(uids)
    })
}

/// Change cards, each by the UID in it. The card an edit started from, when
/// it is given, tells what the user changed from what a sync did since.
pub(super) fn modify(book_uid: &str, changed: Vec<(String, Option<String>)>) -> Result<(), String> {
    let microsoft = located(book_uid).is_some_and(|(a, _)| a.service == Service::Microsoft365);
    write(book_uid, |store| {
        let mut uids = Vec::new();
        for (card, from) in &changed {
            let uid = cards::uid_of(card).unwrap_or_default();
            let now = store.by_uid(&uid)?.ok_or_else(gone)?;
            if microsoft && has_photo(&now.vcard) && !has_photo(card) {
                notice(i18n(
                    "Microsoft 365 does not let a contact’s photo be removed, so it was kept.",
                ));
            }
            let from = from.as_deref().filter(|f| !cards::same(f, &now.vcard));
            let card = match from {
                None => card.clone(),
                Some(from) => match cards::merged(from, card, &now.vcard) {
                    Some(both) => both,
                    None => {
                        let copy = new_uid();
                        store.add_new(&copy, &cards::renamed(card, &copy))?;
                        notice(i18n_f(
                            "{name}: It was changed somewhere else too, so both versions were kept.",
                            &[("name", &sync::name_of(card))],
                        ));
                        uids.push(copy);
                        continue;
                    }
                },
            };
            if !cards::same(&card, &now.vcard) {
                store.change(&now, &card)?;
            }
            uids.push(uid);
        }
        Ok(uids)
    })
    .map(|_| ())
}

fn has_photo(card: &str) -> bool {
    crate::contacts::vcard::vcard_photo_with(card, false).is_some()
}

pub(super) fn remove(book_uid: &str, uids: &[String]) -> Result<(), String> {
    write(book_uid, |store| {
        for uid in uids {
            if let Some(card) = store.by_uid(uid)? {
                store.delete(&card)?;
            }
        }
        Ok(uids.to_vec())
    })
    .map(|_| ())
}

/// Make a change to a book and send it. It is an error only when the server
/// refuses it: with no server to be had, the change waits here.
fn write(
    book_uid: &str,
    change: impl FnOnce(&Store) -> Result<Vec<String>, String>,
) -> Result<Vec<String>, String> {
    let (a, b) = located(book_uid).ok_or_else(|| i18n("This address book is no longer there."))?;
    if b.read_only {
        return Err(i18n("This address book cannot be changed."));
    }
    let store = open_store(book_uid)?;
    let uids = store.together(|| change(&store))?;
    let out = send_now(&a, &b, &store, &uids);
    crate::contacts::photos::local_changed();
    let sent = match out {
        Ok(sent) => sent,
        Err(f) => {
            if let Failure::SignIn(why) = &f {
                notice(i18n_f(
                    "The change is kept here until {account} can sign in. {reason}",
                    &[("account", &a.name), ("reason", why)],
                ));
            }
            tracing::info!("contacts: a change waits: {}", f.text());
            note(&a.uid, |l| l.failure = Some(f));
            return Ok(uids);
        }
    };
    if let Some(p) = sent.problems.first() {
        return Err(p.text.clone());
    }
    Ok(uids
        .into_iter()
        .map(|u| sent.uids.get(&u).cloned().unwrap_or(u))
        .collect())
}

fn send_now(a: &Account, b: &Book, store: &Store, uids: &[String]) -> Result<Sent, Failure> {
    if !has_unsent(store) {
        return Ok(Sent::default());
    }
    let traffic = lock_of(&b.uid);
    let started = Instant::now();
    let _one = loop {
        match traffic.try_lock() {
            Ok(one) => break one,
            Err(std::sync::TryLockError::Poisoned(e)) => break e.into_inner(),
            // The sync under way sends it when it is through.
            Err(_) if started.elapsed() >= SEND_WAIT => return Ok(Sent::default()),
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    };
    let http = connect(a)?;
    let mut sent = with_remote(a, b, &http, |remote| Ok(send(store, remote, b, uids)?.1))?;
    match sent.stopped.take() {
        // What went through before it stopped is known all the same.
        Some(f) if sent.problems.is_empty() => Err(f),
        _ => Ok(sent),
    }
}

// ---------------------------------------------------------------------------
// The CardDAV accounts set up in Hylki
// ---------------------------------------------------------------------------

/// An account set up in Hylki, as Settings shows it.
pub(super) struct OwnAccount {
    pub(super) uid: String,
    pub(super) name: String,
    pub(super) url: String,
    pub(super) user: String,
    pub(super) enabled: bool,
    pub(super) books: Vec<String>,
}

pub(super) fn own_accounts() -> Vec<OwnAccount> {
    let known = known();
    accounts::own()
        .into_iter()
        .map(|a| OwnAccount {
            books: known
                .books
                .get(&a.uid)
                .into_iter()
                .flatten()
                .map(|b| b.name.clone())
                .collect(),
            uid: a.uid,
            name: a.name,
            url: a.url,
            user: a.user,
            enabled: a.enabled,
        })
        .collect()
}

/// Make or change an account, with a new password when there is one.
/// Answers its UID.
pub(super) fn save_account(a: &OwnAccount, password: Option<&str>) -> Result<String, String> {
    let before = accounts::own().into_iter().find(|b| b.uid == a.uid);
    let uid = if a.uid.is_empty() {
        format!("hylki-dav-{}", new_uid())
    } else {
        a.uid.clone()
    };
    if let Some(p) = password {
        accounts::store_password(&uid, p)?;
    }
    accounts::save_own(accounts::OwnAccount {
        uid: uid.clone(),
        name: a.name.clone(),
        url: a.url.clone(),
        user: a.user.clone(),
        enabled: a.enabled,
    })?;
    // Another server or user has other books.
    if before.is_some_and(|b| b.url != a.url || b.user != a.user) {
        drop_books(&uid);
    }
    note(&uid, |l| *l = Last::default());
    Ok(uid)
}

pub(super) fn remove_account(uid: &str) -> Result<(), String> {
    accounts::remove_own(uid)?;
    drop_books(uid);
    accounts::delete_password(uid);
    Ok(())
}

pub(super) fn has_password(uid: &str) -> bool {
    accounts::password(uid).is_ok_and(|p| p.is_some())
}

/// The accounts of GNOME Online Accounts Hylki syncs, by UID, for Settings
/// to list those whose books are not found yet.
pub(super) fn online_uids() -> HashSet<String> {
    if in_use() {
        known().online.into_iter().map(|a| a.uid).collect()
    } else {
        HashSet::new()
    }
}

#[cfg(test)]
mod live_tests;
#[cfg(test)]
#[path = "online/online_tests.rs"]
mod tests;
