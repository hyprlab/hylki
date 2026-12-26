//! The contact folders of a Microsoft 365 or Outlook.com account, through
//! Microsoft Graph: Exchange speaks no CardDAV.

use std::cell::RefCell;

use base64::Engine as _;
use serde_json::{json, Value};
use url::Url;

use super::cards;
use super::dav::Found;
use super::graph_card::{self, FIELDS};
use super::http::{http_error, Answer, Failure, Http, Request};
use super::store::{Fetched, Kept, Store};
use super::sync::{Changes, Left, Photo, Remote};
use crate::i18n::i18n;
use crate::services::graph_api::GRAPH_BASE;

/// The mark a delta request goes on from.
const DELTA: &str = "delta";
/// Graph's own name for the main contact folder.
const MAIN: &str = "contacts";
/// The most requests Graph takes in one batch.
const BATCH: usize = 20;
/// The largest photo Hylki reads.
const MAX_PHOTO: usize = 2_000_000;

fn json_of(answer: &Answer) -> Result<Value, Failure> {
    match answer.status {
        s if s / 100 == 2 => serde_json::from_slice(&answer.body)
            .map_err(|_| Failure::Refused(http_error(answer.status, ""))),
        404 | 410 => Err(Failure::Gone),
        409 | 412 => Err(Failure::Conflict),
        403 => Err(Failure::Refused(i18n(
            "This account does not let Hylki use its contacts.",
        ))),
        s => Err(Failure::Refused(http_error(s, &answer.text()))),
    }
}

fn address(text: &str) -> Result<Url, Failure> {
    Url::parse(text).map_err(|e| Failure::Refused(e.to_string()))
}

/// An item's address under `/me/<kind>`: IDs may hold any character of
/// Base64.
fn item(base: &str, kind: &str, id: &str, rest: &str) -> Result<Url, Failure> {
    address(&format!(
        "{base}/me/{kind}/{}{rest}",
        crate::encoding::percent::encode(id)
    ))
}

/// The account's contact folders, the main one first.
pub(super) fn find_books(http: &Http) -> Result<Vec<Found>, Failure> {
    find_books_at(http, GRAPH_BASE)
}

pub(super) fn find_books_at(http: &Http, base: &str) -> Result<Vec<Found>, Failure> {
    let main = json_of(&http.send(
        &item(base, "contactFolders", MAIN, "")?,
        &Request::new("GET"),
    )?)?;
    let name = |v: &Value| v["displayName"].as_str().unwrap_or_default().to_string();
    let mut out = vec![Found {
        url: MAIN.to_string(),
        name: name(&main),
        read_only: false,
    }];
    let mut next = Some(format!("{base}/me/contactFolders?$top=100"));
    while let Some(url) = next {
        let page = json_of(&http.send(&address(&url)?, &Request::new("GET"))?)?;
        for f in page["value"].as_array().into_iter().flatten() {
            let id = f["id"].as_str().unwrap_or_default();
            if !id.is_empty() && f["id"] != main["id"] {
                out.push(Found {
                    url: id.to_string(),
                    name: name(f),
                    read_only: false,
                });
            }
        }
        next = page["@odata.nextLink"].as_str().map(str::to_string);
    }
    Ok(out)
}

/// One contact folder.
pub(super) struct GraphBook<'a> {
    http: &'a Http,
    folder: String,
    base: String,
    notes: RefCell<Vec<String>>,
}

fn fetched(v: &Value) -> Option<Fetched> {
    let id = v["id"].as_str().filter(|i| !i.is_empty())?;
    Some(Fetched {
        href: id.to_string(),
        etag: v["@odata.etag"].as_str().unwrap_or_default().to_string(),
        text: graph_card::card(v),
    })
}

impl<'a> GraphBook<'a> {
    pub(super) fn new(http: &'a Http, folder: &str) -> Self {
        Self::at(http, folder, GRAPH_BASE)
    }

    pub(super) fn at(http: &'a Http, folder: &str, base: &str) -> Self {
        GraphBook {
            http,
            folder: folder.to_string(),
            base: base.to_string(),
            notes: RefCell::new(Vec::new()),
        }
    }

    fn json(
        &self,
        method: &str,
        url: &Url,
        etag: &str,
        body: Option<&Value>,
    ) -> Result<Value, Failure> {
        let body = body.map(Value::to_string).unwrap_or_default();
        let mut headers = Vec::new();
        if !body.is_empty() {
            headers.push(("Content-Type", "application/json"));
        }
        if !etag.is_empty() {
            headers.push(("If-Match", etag));
        }
        json_of(&self.http.send(
            url,
            &Request {
                method,
                headers: &headers,
                body: body.as_bytes(),
            },
        )?)
    }

    fn contact(&self, id: &str, rest: &str) -> Result<Url, Failure> {
        item(&self.base, "contacts", id, rest)
    }

    fn read(&self, id: &str) -> Result<Option<Fetched>, Failure> {
        let url = self.contact(id, &format!("?$select={FIELDS}"))?;
        match self.json("GET", &url, "", None) {
            Ok(v) => Ok(fetched(&v)),
            Err(Failure::Gone) => Ok(None),
            Err(f) => Err(f),
        }
    }

    /// Set the photo the user chose, once the contact is saved. One Graph
    /// does not take leaves the rest saved, with a word to the user.
    fn send_photo(&self, saved: Fetched, card: &str) -> Result<Fetched, Failure> {
        let Some(photo) = cards::own_photo(card) else {
            return Ok(saved);
        };
        let kind = match crate::models::image_ext(&photo) {
            "png" => "image/png",
            "gif" => "image/gif",
            _ => "image/jpeg",
        };
        let sent = self.http.send(
            &self.contact(&saved.href, "/photo/$value")?,
            &Request {
                method: "PUT",
                headers: &[("Content-Type", kind)],
                body: &photo,
            },
        );
        match sent {
            Ok(a) if a.status / 100 == 2 => {
                // The photo gave the contact a new stamp.
                Ok(self.read(&saved.href).ok().flatten().unwrap_or(saved))
            }
            other => {
                let status = other.map(|a| a.status).ok();
                tracing::warn!(?status, "Microsoft 365 did not take a contact's photo");
                self.notes.borrow_mut().push(i18n(
                    "The contact was saved, but Microsoft 365 did not take its photo.",
                ));
                Ok(saved)
            }
        }
    }

    /// Everything that changed since the mark, or everything there is.
    fn delta(&self, start: Option<String>) -> Result<Changes, Failure> {
        let whole = start.is_none();
        let mut next = match start {
            Some(link) => address(&link)?,
            None => item(
                &self.base,
                "contactFolders",
                &self.folder,
                &format!("/contacts/delta?$select={FIELDS}"),
            )?,
        };
        let mut have: Vec<Fetched> = Vec::new();
        let mut left: Vec<String> = Vec::new();
        loop {
            let page = json_of(&self.http.send(
                &next,
                &Request {
                    method: "GET",
                    headers: &[("Prefer", "odata.maxpagesize=200")],
                    body: b"",
                },
            )?)?;
            for v in page["value"].as_array().into_iter().flatten() {
                let id = v["id"].as_str().unwrap_or_default();
                have.retain(|f| f.href != id);
                left.retain(|l| l != id);
                if !v["@removed"].is_null() {
                    left.push(id.to_string());
                } else {
                    have.extend(fetched(v));
                }
            }
            if let Some(link) = page["@odata.nextLink"].as_str() {
                next = address(link)?;
                continue;
            }
            let mark = page["@odata.deltaLink"].as_str().unwrap_or_default();
            let left = if whole {
                Left::AllBut(have.iter().map(|f| f.href.clone()).collect())
            } else {
                Left::Named(left)
            };
            return Ok(Changes {
                have,
                fetch: Vec::new(),
                left,
                marks: vec![(DELTA, mark.to_string())],
            });
        }
    }
}

impl Remote for GraphBook<'_> {
    fn changes(&self, store: &Store) -> Result<Changes, Failure> {
        if let Some(link) = store.mark(DELTA).map_err(Failure::Refused)? {
            match self.delta(Some(link)) {
                // The mark is too old, or Graph knows it no more.
                Err(Failure::Gone | Failure::Refused(_)) => {
                    store.set_mark(DELTA, "").map_err(Failure::Refused)?
                }
                other => return other,
            }
        }
        self.delta(None)
    }

    fn fetch(&self, hrefs: &[String]) -> Result<Vec<Fetched>, Failure> {
        let mut out = Vec::new();
        for id in hrefs {
            out.extend(self.read(id)?);
        }
        Ok(out)
    }

    fn create(&self, _uid: &str, card: &str) -> Result<Fetched, Failure> {
        let url = item(&self.base, "contactFolders", &self.folder, "/contacts")?;
        let made = self.json("POST", &url, "", Some(&graph_card::fields(card, None)))?;
        let saved =
            fetched(&made).ok_or_else(|| Failure::Refused(i18n("The server did not take it.")))?;
        self.send_photo(saved, card)
    }

    fn update(&self, href: &str, etag: &str, card: &str, before: &str) -> Result<Fetched, Failure> {
        let fields = graph_card::fields(card, Some(before));
        let saved = if fields.as_object().is_some_and(|f| f.is_empty()) {
            Fetched {
                href: href.to_string(),
                etag: etag.to_string(),
                text: before.to_string(),
            }
        } else {
            let v = self.json("PATCH", &self.contact(href, "")?, etag, Some(&fields))?;
            // The answer holds the whole contact.
            fetched(&v).ok_or(Failure::Gone)?
        };
        self.send_photo(saved, card)
    }

    fn delete(&self, href: &str, etag: &str) -> Result<(), Failure> {
        let headers = [("If-Match", etag)];
        let answer = self.http.send(
            &self.contact(href, "")?,
            &Request {
                method: "DELETE",
                headers: if etag.is_empty() { &[] } else { &headers },
                body: b"",
            },
        )?;
        if answer.status / 100 == 2 {
            return Ok(());
        }
        json_of(&answer).map(|_| ())
    }

    fn photos(&self, cards: &[Kept]) -> Result<Vec<Option<Photo>>, Failure> {
        let path = |c: &Kept| -> Result<String, Failure> {
            let url = self.contact(c.href.as_deref().unwrap_or_default(), "/photo/$value")?;
            let base = address(&self.base)?;
            Ok(url.path().trim_start_matches(base.path()).to_string())
        };
        let mut requests = Vec::new();
        for (i, c) in cards.iter().enumerate() {
            requests.push(json!({"id": i.to_string(), "method": "GET", "url": path(c)?}));
        }
        let url = address(&format!("{}/$batch", self.base))?;
        let answer = self.json("POST", &url, "", Some(&json!({"requests": requests})))?;
        let mut out: Vec<Option<Photo>> = vec![None; cards.len()];
        for r in answer["responses"].as_array().into_iter().flatten() {
            let at = r["id"].as_str().and_then(|i| i.parse::<usize>().ok());
            let Some((slot, card)) = at.and_then(|i| Some((out.get_mut(i)?, cards.get(i)?))) else {
                continue;
            };
            match r["status"].as_u64().unwrap_or_default() {
                200 => {
                    let bytes = r["body"].as_str().and_then(|b| {
                        base64::engine::general_purpose::STANDARD
                            .decode(b.trim_end_matches(['\r', '\n']))
                            .ok()
                    });
                    *slot = bytes
                        .filter(|b| !b.is_empty() && b.len() <= MAX_PHOTO)
                        .map(|b| (b, format!("graph:{}", card.href.as_deref().unwrap_or("?"))));
                }
                429 | 502 | 503 | 504 => {
                    return Err(Failure::Offline(i18n(
                        "The server is not available right now.",
                    )))
                }
                _ => {}
            }
        }
        Ok(out)
    }

    /// The contacts do not say whether they have a photo.
    fn may_have_photo(&self, _card: &str) -> bool {
        true
    }

    fn photos_apart(&self) -> bool {
        true
    }

    fn photo_batch(&self) -> usize {
        BATCH
    }

    fn notes(&self) -> Vec<String> {
        self.notes.take()
    }
}
