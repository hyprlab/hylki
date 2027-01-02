//! Photos the cards of Evolution's address books only link to (#932).
//!
//! Evolution Data Server downloads a linked photo from the address book's
//! own server alone since 3.61.1, and iCloud and Google keep theirs on
//! another. Hylki fetches those itself, by the rule it has for the books it
//! syncs ([`dav::photo_access`]), into a cache of its own: the card stays
//! Evolution's, link and all.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use url::Url;

use super::http::{Failure, Http, SignIn};
use super::{cards, dav, held};
use crate::contacts::read::{open_book_db, CACHED_BOOKS};
use crate::contacts::registry::{book_uid_active, eds_sources, registry_books};
use crate::contacts::vcard::vcard_photo_with;
use crate::desktop::platform::keyfile_value;
use crate::services::goa;

/// A sign-in turned down this often in a row is not tried again for the
/// book: a wrong password sent for every photo could lock the account.
const MAX_REFUSED: usize = 3;
/// How often what has come so far is shown.
const SHOW_EVERY: Duration = Duration::from_secs(10);

/// What came of looking for photos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::contacts) enum Outcome {
    /// Nothing more to get until an address book changes.
    Done,
    /// A server or the registry did not answer: look again later.
    Later,
}

fn folder() -> Option<PathBuf> {
    Some(
        crate::config::cache_base()?
            .join("hylki")
            .join("contact-photos"),
    )
}

fn file_name(address: &str) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(address.as_bytes()))
}

/// The photo fetched from `address`, when it was.
pub(in crate::contacts) fn kept(address: &str) -> Option<Vec<u8>> {
    std::fs::read(folder()?.join(file_name(address))).ok()
}

/// Written whole or not at all, as it may be read meanwhile.
fn keep(dir: &Path, name: &str, photo: &[u8]) -> std::io::Result<()> {
    crate::config::private_dir(dir)?;
    let part = dir.join(format!("{name}.part"));
    crate::config::write_private_bytes(&part, photo)?;
    std::fs::rename(&part, dir.join(name))
}

/// Let go of the photos no card links to any more.
fn sweep(dir: &Path, linked: &HashSet<String>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if !linked.contains(entry.file_name().to_string_lossy().as_ref()) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// A card's link to a photo, and whether the photo is still to be had.
struct Link {
    address: String,
    missing: bool,
}

/// The photos the cards of a book link to. `None` when it cannot be read.
fn links(db: &Path) -> Option<Vec<Link>> {
    let conn = open_book_db(db).ok()?;
    let sql = format!(
        "SELECT {vcard} FROM {cards} WHERE {vcard} LIKE '%PHOTO%' AND {vcard} LIKE '%http%'",
        vcard = CACHED_BOOKS.vcard,
        cards = CACHED_BOOKS.cards,
    );
    let mut stmt = conn.prepare(&sql).ok()?;
    let cards = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .ok()?
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    Some(
        cards
            .iter()
            .filter_map(|card| {
                Some(Link {
                    address: cards::photo_address(card)?,
                    missing: vcard_photo_with(card, true).is_none(),
                })
            })
            .collect(),
    )
}

/// An address book of Evolution's: where it is, and who signs in.
struct EdsBook {
    url: Url,
    user: String,
    /// Its account in GNOME Online Accounts, if that has it.
    goa_id: Option<String>,
    /// It signs in with a token.
    oauth: bool,
    /// The sources its password may be kept for: its own and its account's.
    holders: Vec<String>,
}

impl EdsBook {
    fn read(uid: &str, sources: &HashMap<String, String>) -> Option<EdsBook> {
        let data = sources.get(uid)?;
        let value = |group: &str, key: &str| {
            keyfile_value(data, group, key).filter(|v| !v.trim().is_empty())
        };
        let host = value("Authentication", "Host")?;
        let tls = value("Security", "Method").is_some_and(|m| m != "none");
        let scheme = if tls { "https" } else { "http" };
        let mut url = Url::parse(&format!("{scheme}://{host}/")).ok()?;
        if let Some(port) = value("Authentication", "Port").and_then(|p| p.parse().ok()) {
            if port != 0 {
                url.set_port(Some(port)).ok()?;
            }
        }
        url.set_path(&value("WebDAV Backend", "ResourcePath").unwrap_or_default());

        let mut holders = vec![uid.to_string()];
        let mut goa_id = None;
        let mut at = data;
        // A book's account is its parent; the depth only ends a loop.
        for _ in 0..4 {
            let Some((parent, data)) = keyfile_value(at, "Data Source", "Parent")
                .and_then(|p| sources.get_key_value(p.as_str()))
            else {
                break;
            };
            holders.push(parent.clone());
            goa_id = goa_id.or_else(|| keyfile_value(data, "GNOME Online Accounts", "AccountId"));
            at = data;
        }
        Some(EdsBook {
            url,
            user: value("Authentication", "User").unwrap_or_default(),
            goa_id,
            oauth: value("Authentication", "Method").is_some_and(|m| m != "plain/password"),
            holders,
        })
    }

    /// What it signs in with, where Hylki can have that. Blocking.
    fn sign_in(&self) -> Option<SignIn> {
        let password = match (&self.goa_id, self.oauth) {
            (Some(id), true) => return goa::oauth_token(id).map(SignIn::Token),
            (Some(id), false) => goa::account_password(id)?,
            // What Evolution keeps for these is no password.
            (None, true) => return None,
            (None, false) => self
                .holders
                .iter()
                .find_map(|uid| crate::config::load_eds_password(uid))?,
        };
        (!self.user.is_empty()).then(|| SignIn::Password {
            user: self.user.clone(),
            password,
        })
    }
}

/// The photos a server said it does not have, not asked for again while
/// Hylki runs.
static GONE: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn is_gone(address: &str) -> bool {
    held(&GONE).as_ref().is_some_and(|g| g.contains(address))
}

/// Fetch the photos the cards of Evolution's address books link to and
/// Hylki does not have, and call `show` as they come in. Blocking.
pub(in crate::contacts) fn fetch(show: &dyn Fn()) -> Outcome {
    if !crate::contacts::eds_present() {
        return Outcome::Done;
    }
    let (Some(sources), Some(active), Some(dir)) = (eds_sources(), registry_books(), folder())
    else {
        return Outcome::Later;
    };
    let active = Some(active);
    let mut linked = HashSet::new();
    let mut all_read = true;
    let mut outcome = Outcome::Done;
    for (db, uid) in CACHED_BOOKS.books() {
        if !book_uid_active(&uid, &active) {
            continue;
        }
        let Some(links) = links(&db) else {
            all_read = false;
            continue;
        };
        linked.extend(links.iter().map(|l| file_name(&l.address)));
        let wanted: Vec<String> = links
            .into_iter()
            .filter(|l| l.missing && !is_gone(&l.address))
            .map(|l| l.address)
            .collect();
        if wanted.is_empty() {
            continue;
        }
        let Some(book) = EdsBook::read(&uid, &sources) else {
            continue;
        };
        if let Err(f) = fetch_book(&book, &wanted, &dir, show) {
            tracing::info!("contacts: photos of {uid} wait: {}", f.text());
            outcome = Outcome::Later;
        }
    }
    if all_read {
        sweep(&dir, &linked);
    }
    outcome
}

fn fetch_book(
    book: &EdsBook,
    wanted: &[String],
    dir: &Path,
    show: &dyn Fn(),
) -> Result<(), Failure> {
    // Asked for only when a photo needs it.
    let sign_in = wanted
        .iter()
        .any(|address| access(&book.url, address).is_some_and(|(_, signed)| signed))
        .then(|| book.sign_in())
        .flatten();
    get_all(&book.url, sign_in, wanted, dir, show)
}

/// Where a photo is, and whether it takes signing in, when it may be
/// fetched at all.
fn access(book: &Url, address: &str) -> Option<(Url, bool)> {
    let url = Url::parse(address).ok()?;
    let signed = dav::photo_access(book, &url)?;
    Some((url, signed))
}

fn get_all(
    book: &Url,
    sign_in: Option<SignIn>,
    wanted: &[String],
    dir: &Path,
    show: &dyn Fn(),
) -> Result<(), Failure> {
    let wanted: Vec<(Url, &String, bool)> = wanted
        .iter()
        .filter_map(|address| access(book, address).map(|(url, signed)| (url, address, signed)))
        .collect();
    if wanted.is_empty() {
        return Ok(());
    }
    let mut can_sign_in = sign_in.is_some();
    let http = Http::new(sign_in.unwrap_or(SignIn::None), false)?;
    let (mut refused, mut got, mut shown) = (0, 0, Instant::now());
    let mut unshown = false;
    for (url, address, signed) in &wanted {
        if *signed && !can_sign_in {
            continue;
        }
        match dav::linked_photo(&http, book, url, *signed) {
            Ok(photo) if crate::services::avatar::supported_raster(&photo) => {
                refused = 0;
                match keep(dir, &file_name(address), &photo) {
                    Ok(()) => {
                        got += 1;
                        unshown = true;
                    }
                    Err(e) => {
                        tracing::warn!("contacts: a photo could not be kept: {e}");
                        break;
                    }
                }
            }
            Ok(_) | Err(Failure::Gone | Failure::Refused(_) | Failure::Conflict) => {
                held(&GONE)
                    .get_or_insert_with(HashSet::new)
                    .insert(address.to_string());
            }
            Err(Failure::SignIn(_)) => {
                refused += 1;
                can_sign_in = refused < MAX_REFUSED;
            }
            Err(f @ Failure::Offline(_)) => {
                if unshown {
                    show();
                }
                return Err(f);
            }
        }
        if unshown && shown.elapsed() >= SHOW_EVERY {
            show();
            (unshown, shown) = (false, Instant::now());
        }
    }
    if unshown {
        show();
    }
    tracing::info!("contacts: fetched {got} of {} linked photos", wanted.len());
    if !can_sign_in && wanted.iter().any(|(_, _, signed)| *signed) {
        tracing::info!("contacts: the rest of the photos need a sign-in that works");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sources(account: &str, book: &str) -> HashMap<String, String> {
        HashMap::from([
            (
                "acc".to_string(),
                format!("[Data Source]\nParent=\n\n[Collection]\nBackendName=webdav\n{account}"),
            ),
            (
                "book".to_string(),
                format!(
                    "[Data Source]\nParent=acc\n\n[WebDAV Backend]\n\
                     ResourcePath=/1/carddavhome/card/\n\n[Authentication]\nUser=ann\n{book}"
                ),
            ),
        ])
    }

    #[test]
    fn a_book_says_where_it_is_and_who_signs_in() {
        let tls = "Host=p31-contacts.icloud.com\nPort=443\nMethod=plain/password\n\n\
                   [Security]\nMethod=tls\n";
        let b = EdsBook::read("book", &sources("", tls)).unwrap();
        assert_eq!(
            b.url.as_str(),
            "https://p31-contacts.icloud.com/1/carddavhome/card/"
        );
        assert_eq!((b.user.as_str(), b.oauth, &b.goa_id), ("ann", false, &None));
        assert_eq!(b.holders, ["book", "acc"]);

        let goa = "\n[GNOME Online Accounts]\nAccountId=account_1\n";
        let b = EdsBook::read("book", &sources(goa, tls)).unwrap();
        assert_eq!(b.goa_id.as_deref(), Some("account_1"));

        let plain = "Host=127.0.0.1\nPort=5232\nMethod=OAuth2\n\n[Security]\nMethod=none\n";
        let b = EdsBook::read("book", &sources("", plain)).unwrap();
        assert_eq!(b.url.as_str(), "http://127.0.0.1:5232/1/carddavhome/card/");
        // A token of Evolution's own is not sent as a password.
        assert!(b.oauth && b.sign_in().is_none());
        assert!(EdsBook::read("book", &sources("", "Host=\n")).is_none());
    }

    #[test]
    fn photos_no_card_links_to_are_let_go() {
        let dir = std::env::temp_dir().join(format!("hylki-linked-{}", std::process::id()));
        keep(&dir, &file_name("https://x.org/1"), b"one").unwrap();
        keep(&dir, &file_name("https://x.org/2"), b"two").unwrap();
        sweep(&dir, &HashSet::from([file_name("https://x.org/2")]));
        let left: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left, [file_name("https://x.org/2")]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A server on this computer that gives every request `answer`, and the
    /// signed in requests it got.
    fn server(answer: String) -> (Url, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
        use std::io::{BufRead, BufReader, Write};
        use std::sync::atomic::{AtomicUsize, Ordering};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/book/", listener.local_addr().unwrap());
        let signed = std::sync::Arc::new(AtomicUsize::new(0));
        let count = signed.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                while let Some(Ok(line)) = lines.next() {
                    if line.to_ascii_lowercase().starts_with("authorization:") {
                        count.fetch_add(1, Ordering::SeqCst);
                    }
                    if line.is_empty() {
                        break;
                    }
                }
                let _ = stream.write_all(answer.as_bytes());
            }
        });
        (Url::parse(&url).unwrap(), signed)
    }

    const ASKS: &str = "HTTP/1.1 401 No\r\nWWW-Authenticate: Basic realm=\"x\"\r\n\
                        Content-Length: 0\r\nConnection: close\r\n\r\n";

    fn ann() -> SignIn {
        SignIn::Password {
            user: "ann".into(),
            password: "wrong".into(),
        }
    }

    #[test]
    fn a_password_turned_down_is_not_sent_for_every_photo() {
        use std::sync::atomic::Ordering;
        let (url, signed) = server(ASKS.to_string());
        let wanted: Vec<String> = (0..10).map(|n| format!("{url}{n}.jpg")).collect();
        let dir = std::env::temp_dir().join(format!("hylki-refused-{}", std::process::id()));
        get_all(&url, Some(ann()), &wanted, &dir, &|| {}).unwrap();
        assert_eq!(signed.load(Ordering::SeqCst), MAX_REFUSED);
        // They may be had once the password is right.
        assert!(wanted.iter().all(|a| !is_gone(a)));
        assert!(!dir.exists());
    }

    #[test]
    fn the_sign_in_does_not_follow_a_photo_to_another_server() {
        use std::sync::atomic::Ordering;
        let (elsewhere, signed) = server(ASKS.to_string());
        let (url, _) = server(format!(
            "HTTP/1.1 302 Found\r\nLocation: {elsewhere}x.jpg\r\n\
             Content-Length: 0\r\nConnection: close\r\n\r\n"
        ));
        let http = Http::new(ann(), false).unwrap();
        let photo = url.join("1.jpg").unwrap();
        let got = dav::linked_photo(&http, &url, &photo, true);
        assert!(matches!(got, Err(Failure::Refused(_))), "{got:?}");
        assert_eq!(signed.load(Ordering::SeqCst), 0);
    }

    /// The photos of this computer's own address books, into the cache that
    /// `XDG_CACHE_HOME`'s `hylki` is. The books are only read.
    #[test]
    #[ignore]
    fn live_linked_photos() {
        let count = || {
            std::fs::read_dir(folder().unwrap())
                .map(|d| d.count())
                .unwrap_or(0)
        };
        let before = count();
        let at = Instant::now();
        let outcome = fetch(&|| println!("{} so far, {:?}", count(), at.elapsed()));
        println!(
            "{outcome:?}: {before} photos before, {} now, {} gone, {:?}",
            count(),
            held(&GONE).as_ref().map_or(0, HashSet::len),
            at.elapsed()
        );
    }
}
