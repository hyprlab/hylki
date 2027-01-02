//! CardDAV (RFC 6352): finding an account's address books, and an address
//! book as the sync sees one.

use std::collections::{HashMap, HashSet};

use url::Url;

use super::cards;
use super::http::{http_error, Answer, Failure, Http, Request};
use super::store::{Fetched, Kept, Store};
use super::sync::{Changes, Left, Photo, Remote};
use super::xml::{escape, multistatus, Multistatus, Resource, CALSERVER, CARDDAV, DAV};
use crate::encoding::percent;
use crate::i18n::i18n;

const XML: &str = "application/xml; charset=utf-8";
/// The largest photo fetched, as large as the readers take.
const MAX_PHOTO: u64 = 2_000_000;

/// The mark a sync-collection report goes on from.
const TOKEN: &str = "sync-token";
/// The mark that says nothing changed, for a server without that report.
const CTAG: &str = "ctag";

const FIND: &str =
    "<d:propfind xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:carddav\"><d:prop>\
    <d:resourcetype/><d:displayname/><d:current-user-principal/><d:principal-URL/>\
    <d:current-user-privilege-set/><c:addressbook-home-set/></d:prop></d:propfind>";

/// An address book found on a server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Found {
    pub(super) url: String,
    /// The name it has there, which may be none.
    pub(super) name: String,
    pub(super) read_only: bool,
}

fn propfind(http: &Http, url: &Url, depth: &str, body: &str) -> Result<Answer, Failure> {
    http.send(
        url,
        &Request {
            method: "PROPFIND",
            headers: &[("Depth", depth), ("Content-Type", XML)],
            body: body.as_bytes(),
        },
    )
}

/// The resources of a multistatus answer, or `None` for any other: a web
/// page, a server that does not know the method.
fn listed(answer: &Answer) -> Option<Multistatus> {
    (answer.status == 207)
        .then(|| multistatus(&answer.text()).ok())
        .flatten()
}

fn is_book(r: &Resource) -> bool {
    r.props
        .child(DAV, "resourcetype")
        .is_some_and(|t| t.child(CARDDAV, "addressbook").is_some())
}

/// Whether the server says the user may not write. One that says nothing
/// about it is taken to allow it.
fn is_read_only(r: &Resource) -> bool {
    let Some(set) = r.props.child(DAV, "current-user-privilege-set") else {
        return false;
    };
    let may: Vec<_> = set
        .all(DAV, "privilege")
        .flat_map(|p| p.children.iter())
        .collect();
    !may.is_empty()
        && !may.iter().any(|p| {
            ["all", "write", "write-content", "bind"]
                .iter()
                .any(|n| p.is(DAV, n))
        })
}

fn found(base: &Url, r: &Resource) -> Option<Found> {
    let mut url = base.join(&r.href).ok()?;
    if !url.path().ends_with('/') {
        let path = format!("{}/", url.path());
        url.set_path(&path);
    }
    // A user name in the address is for signing in, not for finding it.
    let _ = url.set_username("");
    let _ = url.set_password(None);
    Some(Found {
        url: url.to_string(),
        name: r.props.text_of(DAV, "displayname"),
        read_only: is_read_only(r),
    })
}

/// The addresses in one of a resource's properties.
fn addresses(base: &Url, r: &Resource, ns: &str, name: &str) -> Vec<Url> {
    r.props
        .child(ns, name)
        .map(|p| p.hrefs())
        .unwrap_or_default()
        .iter()
        .filter_map(|h| base.join(h).ok())
        .collect()
}

/// Every address book of the account at `start`, found as RFC 6764 says:
/// from the address given, else the server's well-known one, by way of the
/// user to where their address books are.
pub(super) fn find_books(http: &Http, start: &Url) -> Result<Vec<Found>, Failure> {
    let mut tries = vec![start.clone()];
    for path in ["/.well-known/carddav", "/"] {
        if let Ok(u) = start.join(path) {
            if !tries.contains(&u) {
                tries.push(u);
            }
        }
    }
    let mut lone = None;
    let mut last = None;
    for url in &tries {
        let answer = match propfind(http, url, "0", FIND) {
            Ok(a) => a,
            Err(Failure::Refused(e)) => {
                last = Some(Failure::Refused(e));
                continue;
            }
            Err(f) => return Err(f),
        };
        let Some(here) = listed(&answer).and_then(|m| m.resources.into_iter().next()) else {
            continue;
        };
        if lone.is_none() && is_book(&here) {
            lone = found(&answer.url, &here);
        }
        let books = books_of(http, &answer.url, &here)?;
        if !books.is_empty() {
            return Ok(books);
        }
    }
    if let Some(book) = lone {
        return Ok(vec![book]);
    }
    // A server that names no user, given the folder the books are in.
    let books = books_in(http, start)?;
    if !books.is_empty() {
        return Ok(books);
    }
    Err(last
        .unwrap_or_else(|| Failure::Refused(i18n("No address books were found at this address."))))
}

/// The address books of the user a resource belongs to.
fn books_of(http: &Http, base: &Url, here: &Resource) -> Result<Vec<Found>, Failure> {
    let mut homes = addresses(base, here, CARDDAV, "addressbook-home-set");
    if homes.is_empty() {
        let mut who = addresses(base, here, DAV, "current-user-principal");
        who.extend(addresses(base, here, DAV, "principal-URL"));
        for principal in who {
            let answer = match propfind(http, &principal, "0", FIND) {
                Ok(a) => a,
                Err(Failure::Refused(_)) => continue,
                Err(f) => return Err(f),
            };
            for r in listed(&answer).unwrap_or_default().resources {
                homes.extend(addresses(&answer.url, &r, CARDDAV, "addressbook-home-set"));
            }
            if !homes.is_empty() {
                break;
            }
        }
    }
    let mut out: Vec<Found> = Vec::new();
    for home in homes {
        for book in books_in(http, &home)? {
            if !out.iter().any(|b| b.url == book.url) {
                out.push(book);
            }
        }
    }
    Ok(out)
}

fn books_in(http: &Http, home: &Url) -> Result<Vec<Found>, Failure> {
    let answer = propfind(http, home, "1", FIND)?;
    Ok(listed(&answer)
        .unwrap_or_default()
        .resources
        .iter()
        .filter(|r| is_book(r))
        .filter_map(|r| found(&answer.url, r))
        .collect())
}

/// One address book on a CardDAV server.
pub(super) struct DavBook<'a> {
    pub(super) http: &'a Http,
    pub(super) url: Url,
}

/// An address compared by what it says: servers escape the same path one
/// way in one answer and another way in the next.
fn plain(path: &str) -> String {
    percent::decode(path, false)
}

impl DavBook<'_> {
    /// Google makes a card by POST, picks its address and UID itself, and
    /// wants its changes asked for by token.
    fn is_google(&self) -> bool {
        self.url
            .host_str()
            .is_some_and(|h| h == "googleapis.com" || h.ends_with(".googleapis.com"))
    }

    fn at(&self, href: &str) -> Result<Url, Failure> {
        self.url
            .join(href)
            .map_err(|e| Failure::Refused(e.to_string()))
    }

    /// The path of an address in an answer, as the cards are kept by.
    fn path_of(&self, href: &str) -> Option<String> {
        Some(self.url.join(href).ok()?.path().to_string())
    }

    /// Whether an answer is about the address book, not about a card in it.
    fn is_self(&self, path: &str) -> bool {
        plain(path).trim_end_matches('/') == plain(self.url.path()).trim_end_matches('/')
    }

    /// Ask for what changed since `token`; `None` when the server will not
    /// say, and everything has to be looked through.
    fn since(&self, token: &str) -> Result<Option<Changes>, Failure> {
        let mut token = token.to_string();
        let mut fetch: Vec<String> = Vec::new();
        let mut left: Vec<String> = Vec::new();
        // A server may give a long list in parts, each with a new token.
        for _ in 0..1000 {
            let body = format!(
                "<d:sync-collection xmlns:d=\"DAV:\"><d:sync-token>{}</d:sync-token>\
                 <d:sync-level>1</d:sync-level><d:prop><d:getetag/></d:prop></d:sync-collection>",
                escape(&token)
            );
            let answer = self.http.send(
                &self.url,
                &Request {
                    method: "REPORT",
                    headers: &[("Depth", "0"), ("Content-Type", XML)],
                    body: body.as_bytes(),
                },
            )?;
            let Some(m) = listed(&answer) else {
                tracing::debug!(target: "hylki::contacts", "no changes by token: {}", answer.status);
                return Ok(None);
            };
            let mut more = false;
            for r in &m.resources {
                let Some(path) = self.path_of(&r.href) else {
                    continue;
                };
                if self.is_self(&path) {
                    more |= r.status == Some(507);
                    continue;
                }
                fetch.retain(|h| *h != path);
                left.retain(|h| *h != path);
                if r.status == Some(404) || r.status == Some(410) {
                    left.push(path);
                } else if !path.ends_with('/') {
                    fetch.push(path);
                }
            }
            if m.sync_token.is_empty() {
                return Ok(None);
            }
            let same = m.sync_token == token;
            token = m.sync_token;
            if !more || same {
                return Ok(Some(Changes {
                    have: Vec::new(),
                    fetch,
                    left: Left::Named(left),
                    marks: vec![(TOKEN, token)],
                }));
            }
        }
        Ok(None)
    }

    /// Look through the whole book for what is not here as it is there.
    fn whole(&self, store: &Store) -> Result<Changes, Failure> {
        // The token and tag are read first: a change made while the list is
        // read is then found next time rather than missed.
        let ask = "<d:propfind xmlns:d=\"DAV:\" xmlns:s=\"http://calendarserver.org/ns/\"><d:prop>\
                   <d:sync-token/><s:getctag/></d:prop></d:propfind>";
        let answer = propfind(self.http, &self.url, "0", ask)?;
        let props = listed(&answer)
            .and_then(|m| m.resources.into_iter().next())
            .map(|r| r.props)
            .ok_or_else(|| refused(&answer))?;
        let token = props.text_of(DAV, "sync-token");
        let ctag = props.text_of(CALSERVER, "getctag");
        let known = store.mark(CTAG).map_err(Failure::Refused)?;
        if !ctag.is_empty() && known.as_ref() == Some(&ctag) {
            return Ok(Changes {
                marks: vec![(TOKEN, token)],
                ..Changes::none()
            });
        }
        let ask = "<d:propfind xmlns:d=\"DAV:\"><d:prop><d:getetag/><d:resourcetype/></d:prop></d:propfind>";
        let answer = propfind(self.http, &self.url, "1", ask)?;
        let m = listed(&answer).ok_or_else(|| refused(&answer))?;
        let have = store.etags().map_err(Failure::Refused)?;
        let mut there = HashSet::new();
        let mut fetch = Vec::new();
        for r in &m.resources {
            let Some(path) = self.path_of(&r.href) else {
                continue;
            };
            let folder = r
                .props
                .child(DAV, "resourcetype")
                .is_some_and(|t| t.child(DAV, "collection").is_some());
            let etag = r.props.text_of(DAV, "getetag");
            if folder || self.is_self(&path) || r.status.is_some_and(|s| s / 100 != 2) {
                continue;
            }
            if etag.is_empty() || have.get(&path) != Some(&etag) {
                fetch.push(path.clone());
            }
            there.insert(path);
        }
        Ok(Changes {
            have: Vec::new(),
            fetch,
            left: Left::AllBut(there),
            marks: vec![(TOKEN, token), (CTAG, ctag)],
        })
    }

    fn photo(&self, card: &Kept) -> Result<Option<Photo>, Failure> {
        let Some(address) = cards::photo_address(&card.server) else {
            return Ok(None);
        };
        let Some((url, signed)) = Url::parse(&address)
            .ok()
            .and_then(|u| photo_access(&self.url, &u).map(|signed| (u, signed)))
        else {
            return Ok(None);
        };
        let bytes = match linked_photo(self.http, &self.url, &url, signed) {
            // About the picture alone: the account is signed in.
            Err(Failure::SignIn(_)) => linked_photo(self.http, &self.url, &url, false)?,
            r => r?,
        };
        Ok(Some((bytes, address)))
    }

    /// Whether the card at `href` is still the one with `etag`, or for a
    /// server that gives no ETag, still says what `before` does. An ETag a
    /// server calls weak is no good for `If-Match`, so it is compared here.
    fn unchanged(&self, href: &str, etag: &str, before: Option<&str>) -> Result<(), Failure> {
        let there = self.get(href)?.ok_or(Failure::Gone)?;
        let same = if etag.is_empty() {
            before.is_none_or(|b| cards::same(&there.text, b))
        } else {
            there.etag == etag
        };
        if same {
            Ok(())
        } else {
            Err(Failure::Conflict)
        }
    }

    fn get(&self, href: &str) -> Result<Option<Fetched>, Failure> {
        let answer = self.http.send(&self.at(href)?, &Request::new("GET"))?;
        match answer.status {
            200 => Ok(Some(Fetched {
                href: href.to_string(),
                etag: answer.etag.clone(),
                text: answer.text(),
            })),
            404 | 410 => Ok(None),
            _ => Err(refused(&answer)),
        }
    }

    /// What the server keeps once it has taken `card` at `href`: the card
    /// itself when the answer vouches for it, else what it says it is now.
    fn after(&self, href: String, answer: &Answer, card: &str) -> Result<Fetched, Failure> {
        let sent = Fetched {
            href: href.clone(),
            etag: answer.etag.clone(),
            text: card.to_string(),
        };
        // RFC 6352, 6.3.2.3: a strong ETag says the card is kept as sent.
        if !self.is_google() && strong(&answer.etag) {
            return Ok(sent);
        }
        match self.get(&href) {
            Ok(Some(there)) => Ok(there),
            // It is saved all the same; the next look reads it.
            Ok(None) | Err(_) => Ok(sent),
        }
    }
}

/// Whether an ETag stands for one card to the byte, and `If-Match` takes it.
fn strong(etag: &str) -> bool {
    !etag.is_empty() && !etag.starts_with("W/")
}

fn refused(answer: &Answer) -> Failure {
    match answer.status {
        404 | 410 => Failure::Gone,
        412 => Failure::Conflict,
        s => Failure::Refused(http_error(s, &answer.text())),
    }
}

impl Remote for DavBook<'_> {
    fn changes(&self, store: &Store) -> Result<Changes, Failure> {
        if let Some(token) = store.mark(TOKEN).map_err(Failure::Refused)? {
            if let Some(changes) = self.since(&token)? {
                return Ok(changes);
            }
            // The token has run out, or the server keeps none.
            store.set_mark(TOKEN, "").map_err(Failure::Refused)?;
        }
        self.whole(store)
    }

    fn fetch(&self, hrefs: &[String]) -> Result<Vec<Fetched>, Failure> {
        let mut out = Vec::new();
        if hrefs.len() > 1 {
            let mut body = String::from(
                "<c:addressbook-multiget xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:carddav\">\
                 <d:prop><d:getetag/><c:address-data/></d:prop>",
            );
            for h in hrefs {
                body.push_str(&format!("<d:href>{}</d:href>", escape(h)));
            }
            body.push_str("</c:addressbook-multiget>");
            let answer = self.http.send(
                &self.url,
                &Request {
                    method: "REPORT",
                    headers: &[("Depth", "1"), ("Content-Type", XML)],
                    body: body.as_bytes(),
                },
            )?;
            if let Some(m) = listed(&answer) {
                let asked: HashMap<String, &String> = hrefs.iter().map(|h| (plain(h), h)).collect();
                for r in m.resources {
                    let Some(path) = self.path_of(&r.href) else {
                        continue;
                    };
                    let text = r
                        .props
                        .child(CARDDAV, "address-data")
                        .map(|a| a.text.trim_start().to_string())
                        .unwrap_or_default();
                    if let (Some(href), false) = (asked.get(&plain(&path)), text.is_empty()) {
                        out.push(Fetched {
                            href: href.to_string(),
                            etag: r.props.text_of(DAV, "getetag"),
                            text,
                        });
                    }
                }
                return Ok(out);
            }
            tracing::debug!(target: "hylki::contacts", "no multiget: {}", answer.status);
        }
        for h in hrefs {
            out.extend(self.get(h)?);
        }
        Ok(out)
    }

    fn create(&self, uid: &str, card: &str) -> Result<Fetched, Failure> {
        const VCARD: &str = "text/vcard; charset=utf-8";
        if self.is_google() {
            let answer = self.http.send(
                &self.url,
                &Request {
                    method: "POST",
                    headers: &[("Content-Type", VCARD)],
                    body: card.as_bytes(),
                },
            )?;
            if answer.status / 100 != 2 {
                return Err(refused(&answer));
            }
            let href = self
                .path_of(&answer.location)
                .filter(|p| !self.is_self(p))
                .ok_or_else(|| Failure::Refused(http_error(answer.status, "")))?;
            return self.after(href, &answer, card);
        }
        // A file name every server takes, from a UID that may hold anything.
        let safe = !uid.is_empty()
            && uid.len() <= 100
            && !uid.starts_with('.')
            && uid
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
        let mut name = if safe {
            uid.to_string()
        } else {
            super::new_uid()
        };
        for _ in 0..2 {
            let url = self.at(&format!("{name}.vcf"))?;
            let answer = self.http.send(
                &url,
                &Request {
                    method: "PUT",
                    headers: &[("Content-Type", VCARD), ("If-None-Match", "*")],
                    body: card.as_bytes(),
                },
            )?;
            match answer.status {
                s if s / 100 == 2 => {
                    let href = Some(answer.location.as_str())
                        .filter(|l| !l.is_empty())
                        .and_then(|l| self.path_of(l))
                        .filter(|p| !self.is_self(p))
                        .unwrap_or_else(|| url.path().to_string());
                    return self.after(href, &answer, card);
                }
                // The name is taken, by a card sent before whose answer was
                // lost, or by another.
                412 => {
                    let path = url.path().to_string();
                    if let Some(there) = self.get(&path)? {
                        if cards::same(&there.text, card) {
                            return Ok(there);
                        }
                    }
                    name = super::new_uid();
                }
                _ => return Err(refused(&answer)),
            }
        }
        Err(Failure::Refused(i18n("The server did not take it.")))
    }

    fn update(&self, href: &str, etag: &str, card: &str, before: &str) -> Result<Fetched, Failure> {
        let mut headers = vec![("Content-Type", "text/vcard; charset=utf-8")];
        if strong(etag) {
            headers.push(("If-Match", etag));
        } else {
            self.unchanged(href, etag, Some(before))?;
        }
        let answer = self.http.send(
            &self.at(href)?,
            &Request {
                method: "PUT",
                headers: &headers,
                body: card.as_bytes(),
            },
        )?;
        if answer.status / 100 != 2 {
            return Err(refused(&answer));
        }
        self.after(href.to_string(), &answer, card)
    }

    fn delete(&self, href: &str, etag: &str) -> Result<(), Failure> {
        let match_etag = [("If-Match", etag)];
        if !strong(etag) {
            self.unchanged(href, etag, None)?;
        }
        let answer = self.http.send(
            &self.at(href)?,
            &Request {
                method: "DELETE",
                headers: if strong(etag) { &match_etag } else { &[] },
                body: b"",
            },
        )?;
        if answer.status / 100 == 2 {
            Ok(())
        } else {
            Err(refused(&answer))
        }
    }

    fn photos(&self, cards: &[Kept]) -> Result<Vec<Option<Photo>>, Failure> {
        cards.iter().map(|c| self.photo(c)).collect()
    }

    fn may_have_photo(&self, card: &str) -> bool {
        cards::photo_address(card)
            .and_then(|a| Url::parse(&a).ok())
            .is_some_and(|u| photo_access(&self.url, &u).is_some())
    }
}

/// The photo at `photo`, named by a card of `book`, signed in to as
/// [`photo_access`] says.
pub(super) fn linked_photo(
    http: &Http,
    book: &Url,
    photo: &Url,
    signed: bool,
) -> Result<Vec<u8>, Failure> {
    http.picture(photo, signed, MAX_PHOTO, &|next| {
        photo_access(book, next) == Some(true)
    })
}

/// Whether a photo a card names is fetched, and signed in or not. Only one
/// the address book's own service keeps is: any other address may be a
/// stranger's, there to learn who opens the card.
pub(super) fn photo_access(book: &Url, photo: &Url) -> Option<bool> {
    if photo.scheme() != "https" && photo.origin() != book.origin() {
        return None;
    }
    let (book_host, host) = (book.host_str()?, photo.host_str()?);
    if photo.origin() == book.origin() {
        return Some(true);
    }
    let within = |host: &str, domain: &str| {
        host == domain
            || host
                .strip_suffix(domain)
                .is_some_and(|rest| rest.ends_with('.'))
    };
    if within(book_host, "icloud.com") && within(host, "icloud.com") {
        return Some(true);
    }
    let google = ["googleusercontent.com", "google.com", "googleapis.com"];
    if within(book_host, "googleapis.com") && google.iter().any(|d| within(host, d)) {
        return Some(!within(host, "googleusercontent.com"));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resource(props: &str) -> Resource {
        let text = format!(
            "<d:multistatus xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:carddav\"><d:response>\
             <d:href>/b/fam</d:href><d:propstat><d:prop>{props}</d:prop>\
             <d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"
        );
        multistatus(&text).unwrap().resources.remove(0)
    }

    #[test]
    fn a_book_is_read_only_only_when_the_server_says_so() {
        let kind = "<d:resourcetype><d:collection/><c:addressbook/></d:resourcetype>";
        let r = resource(kind);
        assert!(is_book(&r) && !is_read_only(&r));
        let may = |p: &str| {
            resource(&format!(
                "{kind}<d:current-user-privilege-set><d:privilege><d:read/></d:privilege>\
                 <d:privilege>{p}</d:privilege></d:current-user-privilege-set>"
            ))
        };
        assert!(is_read_only(&may("<d:read-acl/>")));
        assert!(!is_read_only(&may("<d:write/>")));
        assert!(!is_read_only(&may("<d:bind/>")));
        let base = Url::parse("https://ann@dav.example.org/x/").unwrap();
        assert_eq!(
            found(&base, &r).unwrap().url,
            "https://dav.example.org/b/fam/"
        );
    }

    #[test]
    fn photos_come_from_the_service_alone() {
        let u = |s: &str| Url::parse(s).unwrap();
        let icloud = u("https://p42-contacts.icloud.com/1/carddavhome/card/");
        assert_eq!(
            photo_access(&icloud, &u("https://gateway.icloud.com/contacts/x")),
            Some(true)
        );
        assert_eq!(photo_access(&icloud, &u("https://tracker.example/x")), None);
        assert_eq!(photo_access(&icloud, &u("https://noticloud.com/x")), None);
        let google = u("https://www.googleapis.com/carddav/v1/principals/a/lists/default/");
        assert_eq!(
            photo_access(&google, &u("https://lh3.googleusercontent.com/x")),
            Some(false)
        );
        assert_eq!(
            photo_access(&google, &u("http://lh3.googleusercontent.com/x")),
            None
        );
        let own = u("http://127.0.0.1:5232/ann/book/");
        assert_eq!(
            photo_access(&own, &u("http://127.0.0.1:5232/p")),
            Some(true)
        );
        assert_eq!(photo_access(&own, &u("http://127.0.0.1:80/p")), None);
    }
}
