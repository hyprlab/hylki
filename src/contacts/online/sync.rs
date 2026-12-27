//! Keeping the copy of an address book and its server in step: the changes
//! made here are sent first, then what changed there is fetched. No change
//! made here is dropped: one the server cannot take now waits, one made in
//! both places is put together or kept twice, and one refused later on goes
//! to the Hylki address book.

use std::collections::{HashMap, HashSet};

use super::cards;
use super::http::Failure;
use super::store::{Fetched, Kept, State, Store};
use crate::i18n::{i18n, i18n_f};

/// The cards that left the server.
#[derive(Debug)]
pub(super) enum Left {
    /// These.
    Named(Vec<String>),
    /// All but these.
    AllBut(HashSet<String>),
}

/// What changed on a server since the last look.
#[derive(Debug)]
pub(super) struct Changes {
    /// Cards that came with the answer.
    pub(super) have: Vec<Fetched>,
    /// Cards still to be fetched, by address.
    pub(super) fetch: Vec<String>,
    pub(super) left: Left,
    /// Where to look on from next time, kept once all of it is here.
    pub(super) marks: Vec<(&'static str, String)>,
}

impl Changes {
    pub(super) fn none() -> Changes {
        Changes {
            have: Vec::new(),
            fetch: Vec::new(),
            left: Left::Named(Vec::new()),
            marks: Vec::new(),
        }
    }
}

/// An address book on a server.
pub(super) trait Remote {
    fn changes(&self, store: &Store) -> Result<Changes, Failure>;
    /// Cards by address; one that is gone is left out.
    fn fetch(&self, hrefs: &[String]) -> Result<Vec<Fetched>, Failure>;
    /// Make a card; `uid` is the one it carries.
    fn create(&self, uid: &str, card: &str) -> Result<Fetched, Failure>;
    /// Change the card at `href`, only while it is still at `etag`.
    /// `before` is the card the server had.
    fn update(&self, href: &str, etag: &str, card: &str, before: &str) -> Result<Fetched, Failure>;
    fn delete(&self, href: &str, etag: &str) -> Result<(), Failure>;
    /// The photo of each card that names one or may have one, with what it
    /// was fetched from; `None` when there is none to be had.
    fn photos(&self, cards: &[Kept]) -> Result<Vec<Option<Photo>>, Failure>;
    /// Whether a card just read may have a photo to fetch.
    fn may_have_photo(&self, card: &str) -> bool;
    /// Whether the cards say nothing about their photos: the one here is
    /// shown until it was looked for again.
    fn photos_apart(&self) -> bool {
        false
    }
    /// How many cards are fetched in one request.
    fn batch(&self) -> usize {
        50
    }
    /// How many photos are asked for at once.
    fn photo_batch(&self) -> usize {
        1
    }
    /// What the server did not take over of the changes sent, in words.
    fn notes(&self) -> Vec<String> {
        Vec::new()
    }
}

/// A photo, and what it was fetched from.
pub(super) type Photo = (Vec<u8>, String);

/// Something about one change the user has to know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Problem {
    /// The card's UID here, when the change was sent.
    pub(super) uid: String,
    /// The card's name.
    pub(super) name: String,
    pub(super) text: String,
    /// The card as it was made here, when it is not kept any other way.
    pub(super) lost: Option<String>,
    /// The change was not made, rather than made in another way.
    pub(super) failed: bool,
}

#[derive(Debug, Default)]
pub(super) struct Sent {
    pub(super) problems: Vec<Problem>,
    /// The UIDs the server gave cards in place of the ones they had.
    pub(super) uids: HashMap<String, String>,
    /// What stopped it, with changes still waiting.
    pub(super) stopped: Option<Failure>,
}

fn local(e: String) -> Failure {
    Failure::Refused(e)
}

pub(super) fn name_of(card: &str) -> String {
    crate::contacts::parse_vcard_fields(card)
        .map(|c| c.name)
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| i18n("Contact"))
}

/// Send the server everything it does not have yet. A change the server
/// refuses is undone here and reported; one that finds no server, or no
/// sign-in, stops the round and waits with the rest.
pub(super) fn push(store: &Store, remote: &dyn Remote) -> Result<Sent, String> {
    let mut sent = Sent::default();
    let stop = |f: &Failure| matches!(f, Failure::Offline(_) | Failure::SignIn(_));
    for d in store.deleted()? {
        match delete(store, remote, &d) {
            Ok(None) => {}
            Ok(Some(text)) => sent.problems.push(Problem {
                uid: d.uid.clone(),
                name: name_of(&d.vcard),
                text,
                lost: None,
                failed: true,
            }),
            Err(f) if stop(&f) => {
                sent.stopped = Some(f);
                return Ok(sent);
            }
            Err(f) => return Err(f.text()),
        }
    }
    for card in store.unsent()? {
        match send_card(store, remote, &card, &mut sent) {
            Ok(()) => {}
            Err(f) if stop(&f) => {
                sent.stopped = Some(f);
                return Ok(sent);
            }
            Err(f) => return Err(f.text()),
        }
    }
    Ok(sent)
}

/// Delete a card on the server. One that was changed there meanwhile comes
/// back instead, and so does one the server will not delete: the answer
/// says so.
fn delete(
    store: &Store,
    remote: &dyn Remote,
    d: &super::store::Deleted,
) -> Result<Option<String>, Failure> {
    let mut etag = d.etag.clone();
    let mut now = None;
    for _ in 0..3 {
        match remote.delete(&d.href, &etag) {
            Ok(()) | Err(Failure::Gone) => {
                store.settle_deleted(&d.href).map_err(local)?;
                return Ok(None);
            }
            Err(Failure::Conflict) => {
                let Some(there) = remote
                    .fetch(std::slice::from_ref(&d.href))?
                    .into_iter()
                    .next()
                else {
                    store.settle_deleted(&d.href).map_err(local)?;
                    return Ok(None);
                };
                // Only its stamp moved: it is still the card deleted here.
                if cards::same(&there.text, &d.vcard) && there.etag != etag {
                    etag = there.etag;
                    continue;
                }
                now = Some(there);
                break;
            }
            Err(Failure::Refused(why)) => {
                let back = Fetched {
                    href: d.href.clone(),
                    etag: d.etag.clone(),
                    text: d.vcard.clone(),
                };
                restore(store, remote, back)?;
                return Ok(Some(why));
            }
            Err(f) => return Err(f),
        }
    }
    if let Some(there) = now {
        restore(store, remote, there)?;
    }
    Ok(Some(i18n("It was changed somewhere else, so it was kept.")))
}

fn restore(store: &Store, remote: &dyn Remote, card: Fetched) -> Result<(), Failure> {
    store.settle_deleted(&card.href).map_err(local)?;
    let id = store.keep(None, &card, None).map_err(local)?;
    store
        .set_photo_wanted(id, remote.may_have_photo(&card.text))
        .map_err(local)
}

fn send_card(
    store: &Store,
    remote: &dyn Remote,
    card: &Kept,
    sent: &mut Sent,
) -> Result<(), Failure> {
    let problem = |text: String, lost: Option<String>| Problem {
        uid: card.uid.clone(),
        name: name_of(&card.vcard),
        text,
        lost,
        failed: true,
    };
    let touched = || store.untouched(card).map(|same| !same).map_err(local);
    let Some(href) = card.href.as_ref().filter(|_| card.state == State::Changed) else {
        return match remote.create(&card.uid, &cards::outgoing(&card.vcard, None)) {
            Ok(there) => {
                took(store, remote, card, &there, sent)?;
                Ok(())
            }
            // Changed again meanwhile: that is what the next round sends.
            Err(Failure::Refused(_) | Failure::Conflict | Failure::Gone) if touched()? => Ok(()),
            Err(Failure::Refused(why)) => {
                store.forget(card).map_err(local)?;
                sent.problems.push(problem(why, Some(card.vcard.clone())));
                Ok(())
            }
            // Neither can be about a card that is not there yet.
            Err(Failure::Conflict | Failure::Gone) => {
                store.forget(card).map_err(local)?;
                sent.problems.push(problem(
                    i18n("The server did not take it."),
                    Some(card.vcard.clone()),
                ));
                Ok(())
            }
            Err(f) => Err(f),
        };
    };
    let mut out = cards::outgoing(&card.vcard, Some(&card.server));
    let mut etag = card.etag.clone();
    let mut before = card.server.clone();
    for _ in 0..3 {
        match remote.update(href, &etag, &out, &before) {
            Ok(there) => return took(store, remote, card, &there, sent),
            Err(Failure::Gone | Failure::Conflict | Failure::Refused(_)) if touched()? => {
                return Ok(())
            }
            Err(Failure::Gone) => {
                store.orphan(card.id).map_err(local)?;
                let Some(card) = store.by_id(card.id).map_err(local)? else {
                    return Ok(());
                };
                return send_card(store, remote, &card, sent);
            }
            Err(Failure::Conflict) => {
                let Some(there) = remote.fetch(std::slice::from_ref(href))?.into_iter().next()
                else {
                    // Deleted there: the next try finds it gone.
                    continue;
                };
                match cards::merged(&before, &out, &there.text) {
                    Some(both) => {
                        out = both;
                        etag = there.etag;
                        before = there.text;
                    }
                    None => return keep_both(store, remote, card, &out, there, sent),
                }
            }
            Err(Failure::Refused(why)) => {
                // Back to what the server has.
                let back = Fetched {
                    href: href.clone(),
                    etag: card.etag.clone(),
                    text: card.server.clone(),
                };
                let id = store.keep(Some(card.id), &back, None).map_err(local)?;
                store
                    .set_photo_wanted(id, remote.may_have_photo(&back.text))
                    .map_err(local)?;
                sent.problems.push(problem(why, Some(card.vcard.clone())));
                return Ok(());
            }
            Err(f) => return Err(f),
        }
    }
    // Changing all the while on the server: the next round tries again.
    Err(Failure::Offline(i18n("It was changed somewhere else.")))
}

/// A card changed here and there in the same place: the server's stays as
/// it is, and the one made here becomes a contact of its own.
fn keep_both(
    store: &Store,
    remote: &dyn Remote,
    card: &Kept,
    mine: &str,
    theirs: Fetched,
    sent: &mut Sent,
) -> Result<(), Failure> {
    let uid = super::new_uid();
    let copy = cards::renamed(mine, &uid);
    store
        .together(|| {
            let id = store.keep(Some(card.id), &theirs, None)?;
            store.set_photo_wanted(id, remote.may_have_photo(&theirs.text))?;
            store.add_new(&uid, &copy)
        })
        .map_err(local)?;
    sent.problems.push(Problem {
        uid: card.uid.clone(),
        name: name_of(&card.vcard),
        text: i18n("It was changed somewhere else too, so both versions were kept."),
        lost: None,
        failed: false,
    });
    match store.by_uid(&uid).map_err(local)? {
        Some(copy) => send_card(store, remote, &copy, sent),
        None => Ok(()),
    }
}

/// The server has a card as it was made here: keep it as the server does.
fn took(
    store: &Store,
    remote: &dyn Remote,
    card: &Kept,
    there: &Fetched,
    sent: &mut Sent,
) -> Result<(), Failure> {
    let now = store
        .together(|| {
            if !store.untouched(card)? {
                store.overtaken(card, there)?;
                return Ok(None);
            }
            let id = keep_shown(store, remote, Some(card), there)?;
            store.by_id(id)
        })
        .map_err(local)?;
    if let Some(now) = now.filter(|now| now.uid != card.uid) {
        sent.uids.insert(card.uid.clone(), now.uid);
    }
    Ok(())
}

/// Keep a card from the server, with the photo it had here while that is
/// still its photo, or a note to fetch it.
fn keep_shown(
    store: &Store,
    remote: &dyn Remote,
    old: Option<&Kept>,
    card: &Fetched,
) -> Result<i64, String> {
    // The same card may be here under an address the server has changed.
    let at_href = match old {
        Some(o) => Some(o.id),
        None => store.by_href(&card.href)?.map(|k| k.id),
    };
    let shown = old.and_then(|o| cards::keep_photo(&o.vcard, &card.text, remote.photos_apart()));
    let wanted = (shown.is_none() || remote.photos_apart()) && remote.may_have_photo(&card.text);
    let id = store.keep(at_href, card, shown)?;
    store.set_photo_wanted(id, wanted)?;
    Ok(id)
}

/// Fetch what changed on the server. Answers whether anything did.
pub(super) fn pull(store: &Store, remote: &dyn Remote) -> Result<bool, Failure> {
    let changes = remote.changes(store)?;
    let mut any = false;
    let take = |cards: Vec<Fetched>| -> Result<bool, Failure> {
        let mut took = false;
        store
            .together(|| {
                for card in &cards {
                    took |= take_one(store, remote, card)?;
                }
                Ok(())
            })
            .map_err(local)?;
        Ok(took)
    };
    any |= take(changes.have)?;
    for hrefs in changes.fetch.chunks(remote.batch().max(1)) {
        any |= take(remote.fetch(hrefs)?)?;
    }
    let left: Vec<String> = match changes.left {
        Left::Named(l) => l,
        Left::AllBut(there) => store
            .etags()
            .map_err(local)?
            .into_keys()
            .filter(|h| !there.contains(h))
            .collect(),
    };
    store
        .together(|| {
            for href in &left {
                store.settle_deleted(href)?;
                match store.by_href(href)? {
                    Some(k) if k.state == State::Changed => store.orphan(k.id)?,
                    Some(k) => {
                        store.forget(&k)?;
                        any = true;
                    }
                    None => {}
                }
            }
            for (name, value) in &changes.marks {
                store.set_mark(name, value)?;
            }
            Ok(())
        })
        .map_err(local)?;
    Ok(any)
}

/// Take in one card the server gave, unless it was changed or deleted here
/// and that is still to be sent, which finds the two apart then.
fn take_one(store: &Store, remote: &dyn Remote, card: &Fetched) -> Result<bool, String> {
    if store.is_deleted(&card.href)? {
        return Ok(false);
    }
    let old = store.by_href(&card.href)?;
    match &old {
        Some(o) if o.state != State::Clean => return Ok(false),
        Some(o) if !card.etag.is_empty() && o.etag == card.etag && o.server == card.text => {
            return Ok(false)
        }
        _ => {}
    }
    keep_shown(store, remote, old.as_ref(), card)?;
    Ok(true)
}

/// Fetch the photos still wanted. A photo that is not to be had is not
/// asked for again until its card changes; a server that is not reached is
/// asked next time.
pub(super) fn photos(store: &Store, remote: &dyn Remote) -> Result<bool, Failure> {
    let mut any = false;
    let wanted = store.photos_wanted().map_err(local)?;
    for cards in wanted.chunks(remote.photo_batch().max(1)) {
        let got = match remote.photos(cards) {
            Ok(got) => got,
            Err(Failure::Gone | Failure::Refused(_) | Failure::Conflict) => Vec::new(),
            Err(f) => return Err(f),
        };
        let mut got = got.into_iter();
        for card in cards {
            match got.next().flatten() {
                Some((bytes, from)) => {
                    store
                        .show(card, &cards::with_photo(&card.vcard, &bytes, &from))
                        .map_err(local)?;
                    any = true;
                }
                None => {
                    // One shown from before is no longer there.
                    if remote.photos_apart() && cards::fetched_from(&card.vcard).is_some() {
                        store.show(card, &card.server).map_err(local)?;
                        any = true;
                    }
                    store.set_photo_wanted(card.id, false).map_err(local)?
                }
            }
        }
    }
    Ok(any)
}

/// A change refused after the fact, in words: the user is no longer at the
/// form it was made in.
pub(super) fn late(p: &Problem) -> String {
    match &p.lost {
        Some(_) => i18n_f(
            "{name} could not be saved on the server and is now in the Hylki Address Book. {reason}",
            &[("name", &p.name), ("reason", &p.text)],
        ),
        None => format!("{}: {}", p.name, p.text),
    }
}

#[cfg(test)]
#[path = "sync_tests.rs"]
mod tests;
