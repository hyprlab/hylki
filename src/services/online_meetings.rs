//! Online meetings for calendar events (#898): what a meeting service does
//! ([`Service`]), the services there are, and a meeting's place in the text
//! of its event. Zoom is the first; another is a file beside `zoom.rs` and a
//! line in [`SERVICES`].

use std::fmt;

use crate::calendar::edit::Draft;
use crate::calendar::model::Comp;
use crate::calendar::time::{Stamp, Zones};
use crate::config::{KeptMeeting, MeetingAccount};
use crate::i18n::{i18n, i18n_f};

mod zoom;

/// The longest a meeting with a time of its own can be, in minutes.
const LONGEST: i64 = 24 * 60;

/// What a service is told of an event: its name, and its time where it has
/// one. The notes and the people stay here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Plan {
    pub(crate) topic: String,
    /// Unix seconds and minutes. `None` makes a meeting that is open at any
    /// time, on one link: for an event that repeats, takes whole days or
    /// lasts over a day.
    pub(crate) time: Option<(i64, u32)>,
}

impl Plan {
    pub(crate) fn of(comp: &Comp, zones: &mut Zones) -> Plan {
        let time = comp
            .anchor()
            .cloned()
            .filter(|s| !comp.repeats() && !matches!(s, Stamp::Date(_)))
            .map(|s| (zones.unix(&s), (comp.length(zones) + 59) / 60))
            .filter(|(_, minutes)| *minutes <= LONGEST)
            .map(|(start, minutes)| (start, minutes.max(1) as u32));
        Plan {
            topic: comp.summary.trim().to_string(),
            time,
        }
    }

    /// What the service was last told of `kept`.
    pub(crate) fn last(kept: &KeptMeeting) -> Plan {
        Plan {
            topic: kept.topic.clone(),
            time: kept.start.zip(kept.minutes),
        }
    }

    pub(crate) fn note_in(&self, kept: &mut KeptMeeting) {
        kept.topic = self.topic.clone();
        kept.start = self.time.map(|t| t.0);
        kept.minutes = self.time.map(|t| t.1);
    }
}

/// A meeting just made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Made {
    pub(crate) id: String,
    /// The id as people type it.
    pub(crate) shown_id: String,
    pub(crate) link: String,
    pub(crate) passcode: String,
}

/// Why a service did not do as asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Fault {
    /// It was not reached, or is busy: worth another try later.
    Later(String),
    /// The access token is no longer good.
    Expired(String),
    /// The meeting is not there.
    Gone,
    Refused(String),
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fault::Later(e) | Fault::Expired(e) | Fault::Refused(e) => f.write_str(e),
            Fault::Gone => f.write_str(&i18n("the meeting no longer exists")),
        }
    }
}

/// A service meetings are made with. Everything from the sign-in on talks to
/// it and blocks: never on the UI thread.
pub(crate) trait Service: Sync {
    /// Its id in online_meetings.toml.
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    /// The app a sign-in runs as when the user has none of their own; empty
    /// where this build carries none.
    fn client_id(&self) -> String;
    /// Where the user makes an app of their own.
    fn app_site(&self) -> &'static str;
    /// Sign in through the browser, keep the sign-in, and say who it is.
    fn sign_in(&self, client_id: &str) -> Result<String, String>;
    /// Forget the sign-in, here and at the service.
    fn sign_out(&self, account: &MeetingAccount);
    fn create(&self, account: &MeetingAccount, plan: &Plan) -> Result<Made, Fault>;
    fn update(&self, account: &MeetingAccount, id: &str, plan: &Plan) -> Result<(), Fault>;
    /// Delete a meeting; one already gone is no fault.
    fn delete(&self, account: &MeetingAccount, id: &str) -> Result<(), Fault>;
}

pub(crate) static SERVICES: [&dyn Service; 1] = [&zoom::ZOOM];

pub(crate) fn service(id: &str) -> Option<&'static dyn Service> {
    SERVICES.iter().copied().find(|s| s.id() == id)
}

/// The service new meetings are made with, and its account: the first one
/// signed in to.
pub(crate) fn connected() -> Option<(&'static dyn Service, MeetingAccount)> {
    let file = crate::config::load_online_meetings();
    SERVICES
        .iter()
        .map(|s| (*s, file.account(s.id())))
        .find(|(_, a)| !a.user.is_empty())
}

/// The service and account `kept` was made with, while still signed in to.
pub(crate) fn account_of(kept: &KeptMeeting) -> Option<(&'static dyn Service, MeetingAccount)> {
    let service = service(&kept.service)?;
    let account = crate::config::load_online_meetings().account(service.id());
    (account.user == kept.user).then_some((service, account))
}

/// A link without its query, which holds the passcode and may be written
/// differently in HTML.
fn bare(link: &str) -> &str {
    link.split(['?', '#']).next().unwrap_or(link)
}

/// Whether `text` links to `kept`.
fn mentions(text: &str, kept: &KeptMeeting) -> bool {
    let key = bare(&kept.link);
    !key.is_empty()
        && text
            .match_indices(key)
            .any(|(i, _)| !text[i + key.len()..].starts_with(|c: char| c.is_ascii_alphanumeric()))
}

/// Whether an event with these texts has `kept`.
fn in_texts(texts: [&str; 3], kept: &KeptMeeting) -> bool {
    texts.iter().any(|t| mentions(t, kept))
}

pub(crate) fn has(comp: &Comp, kept: &KeptMeeting) -> bool {
    in_texts([&comp.location, &comp.description, &comp.url], kept)
}

/// The meeting made here that `draft` has.
pub(crate) fn of_draft<'a>(draft: &Draft, kept: &'a [KeptMeeting]) -> Option<&'a KeptMeeting> {
    kept.iter()
        .find(|k| in_texts([&draft.location, &draft.description, &draft.url], k))
}

/// How to join, for the notes.
fn note(name: &str, made: &Made) -> String {
    let mut lines = vec![i18n_f(
        "Join {service} Meeting: {link}",
        &[("service", name), ("link", &made.link)],
    )];
    if !made.shown_id.is_empty() {
        lines.push(i18n_f("Meeting ID: {id}", &[("id", &made.shown_id)]));
    }
    if !made.passcode.is_empty() {
        lines.push(i18n_f("Passcode: {code}", &[("code", &made.passcode)]));
    }
    lines.join("\n")
}

/// `note` in notes that are HTML, as Google's are.
fn as_html(note: &str) -> String {
    crate::encoding::escape_html(note).replace('\n', "<br>")
}

/// Put `made` in `draft`: how to join in its notes, and the link as its
/// location where it has none. `name` is the service's. What there is to keep of it, not told a
/// time yet.
pub(crate) fn put_in(
    draft: &mut Draft,
    name: &str,
    account: &MeetingAccount,
    made: &Made,
) -> KeptMeeting {
    let note = note(name, made);
    if draft.location.trim().is_empty() {
        draft.location = made.link.clone();
    }
    let notes = draft.description.trim_end();
    draft.description = if notes.is_empty() {
        note.clone()
    } else if crate::mail::markdown::looks_like_html(notes) {
        format!("{notes}<br><br>{}", as_html(&note))
    } else {
        format!("{notes}\n\n{note}")
    };
    KeptMeeting {
        service: account.service.clone(),
        user: account.user.clone(),
        id: made.id.clone(),
        link: made.link.clone(),
        note,
        ..Default::default()
    }
}

/// Take `kept` out of `draft`, leaving the rest of its text alone.
pub(crate) fn take_out(draft: &mut Draft, kept: &KeptMeeting) {
    if mentions(&draft.url, kept) {
        draft.url.clear();
    }
    draft.location = without(&draft.location, kept);
    draft.description = without(&draft.description, kept);
    // A server's own rewriting of the notes: go by their text.
    if mentions(&draft.description, kept) {
        let text = crate::mail::markdown::plain_text(&draft.description);
        draft.description = without(&text, kept);
    }
}

fn without(text: &str, kept: &KeptMeeting) -> String {
    if !mentions(text, kept) {
        return text.to_string();
    }
    let mut out = text.to_string();
    if !kept.note.is_empty() {
        let html = as_html(&kept.note);
        for note in [&kept.note, &html] {
            out = out
                .replace(&format!("\n\n{note}"), "")
                .replace(&format!("<br><br>{note}"), "")
                .replace(note.as_str(), "");
        }
    }
    let escaped = crate::encoding::escape_html(&kept.link);
    out = out.replace(&kept.link, "").replace(&escaped, "");
    out.trim().to_string()
}

#[cfg(test)]
mod tests;
