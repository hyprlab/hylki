//! The colors of events in Google calendars (#756). Google's CalDAV, which
//! Evolution Data Server speaks, drops an event's `COLOR` and never says
//! which color the event has. Google's Calendar API has both, so the color
//! alone goes that way: read into the events EDS gives, and set after EDS
//! has saved one. EDS hands out the token, for an account from GNOME Online
//! Accounts and for one added in Evolution.
//!
//! Google keeps one of eleven colors by number. What it said last is kept in
//! the cache folder with the token that asks for changes only, so the colors
//! are there from the first read on.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use gtk::gio;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::edit::Change;
use super::model::{Book, Comp};
use super::store::CalInfo;
use super::time::{Stamp, Zones};
use crate::encoding::percent;

/// Google's event colors, by `colorId` from 1, as its apps draw them. The
/// API's own list has the paler ones of before 2017.
pub(crate) const PALETTE: [&str; 11] = [
    "#7986cb", "#33b679", "#8e24aa", "#e67c73", "#f6bf26", "#f4511e", "#039be5", "#616161", "#3f51b5",
    "#0b8043", "#d50000",
];

const API: &str = "https://www.googleapis.com/calendar/v3/calendars";
const TIMEOUT: Duration = Duration::from_secs(20);

/// How long a calendar Google won't show the API is left alone.
const REFUSED_FOR: Duration = Duration::from_secs(15 * 60);

/// An event with a color of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Colored {
    /// Its `UID`.
    uid: String,
    /// Which occurrence it changes ([`rid_key`]), or empty.
    rid: String,
    /// The number Google gives the color.
    color: String,
}

/// What Google said of one calendar.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Colors {
    /// Asks for what changed since.
    token: String,
    /// By Google's own id of the event.
    events: HashMap<String, Colored>,
}

impl Colors {
    fn of(&self, uid: &str, rid: &str) -> Option<&str> {
        self.events
            .values()
            .find(|e| e.uid == uid && e.rid == rid)
            .map(|e| e.color.as_str())
    }

    /// Take in one event of an answer.
    fn read(&mut self, item: &Value) {
        let Some(id) = item["id"].as_str() else {
            return;
        };
        let gone = item["status"].as_str() == Some("cancelled");
        match (item["colorId"].as_str(), item["iCalUID"].as_str()) {
            (Some(color), Some(uid)) if !gone => {
                self.events.insert(
                    id.to_string(),
                    Colored {
                        uid: uid.to_string(),
                        rid: item_rid(item),
                        color: color.to_string(),
                    },
                );
            }
            _ => {
                self.events.remove(id);
            }
        }
    }
}

/// An event of a calendar: the calendar's source UID, the event's `UID`,
/// and which occurrence.
type Key = (String, String, String);

#[derive(Default)]
struct State {
    calendars: HashMap<String, Colors>,
    /// Colors being written, which Google's list doesn't have yet.
    pending: HashMap<Key, Option<String>>,
    /// Calendars the API would not open, and when it said so.
    refused: HashMap<String, Instant>,
}

fn state() -> MutexGuard<'static, State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE
        .get_or_init(|| {
            let calendars = file()
                .and_then(|f| std::fs::read(f).ok())
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
            Mutex::new(State {
                calendars,
                ..State::default()
            })
        })
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

fn file() -> Option<PathBuf> {
    // The tests share the user's cache folder.
    if cfg!(test) {
        return None;
    }
    Some(crate::config::cache_base()?.join("hylki").join("calendar-colors.json"))
}

fn save(calendars: &HashMap<String, Colors>) {
    let (Some(file), Ok(text)) = (file(), serde_json::to_string(calendars)) else {
        return;
    };
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = crate::config::write_private_file(&file, &text) {
        tracing::debug!("could not keep the event colors: {e}");
    }
}

/// Whether the colors of the calendar `uid` can be read and set: Google has
/// answered for it.
pub(crate) fn ready(uid: &str) -> bool {
    state().calendars.contains_key(uid)
}

/// Forget the calendars not among `uids`.
pub(super) fn keep(uids: &[&str]) {
    let mut st = state();
    let had = st.calendars.len();
    st.calendars.retain(|c, _| uids.contains(&c.as_str()));
    if st.calendars.len() != had {
        save(&st.calendars);
    }
}

/// The color Google numbers `id`.
fn hex(id: &str) -> Option<&'static str> {
    PALETTE.get(id.parse::<usize>().ok()?.checked_sub(1)?).copied()
}

/// The one of Google's colors closest to `color`, as it numbers it.
fn nearest_id(color: &str) -> Option<String> {
    let c = gtk::gdk::RGBA::parse(color.trim()).ok()?;
    let far = |hex: &str| {
        gtk::gdk::RGBA::parse(hex).map_or(f32::MAX, |p| {
            (p.red() - c.red()).powi(2) + (p.green() - c.green()).powi(2) + (p.blue() - c.blue()).powi(2)
        })
    };
    let (i, _) = PALETTE
        .iter()
        .enumerate()
        .min_by(|a, b| far(a.1).total_cmp(&far(b.1)))?;
    Some((i + 1).to_string())
}

/// The one of Google's colors closest to `color`.
pub(crate) fn nearest(color: &str) -> Option<&'static str> {
    hex(&nearest_id(color)?)
}

/// An occurrence's original start, written the same from either side: a day,
/// or Unix seconds.
fn rid_key(rid: Option<&Stamp>, zones: &mut Zones) -> String {
    match rid {
        None => String::new(),
        Some(s) if s.is_date() => s.value(),
        Some(s) => zones.unix(s).to_string(),
    }
}

/// [`rid_key`], from Google's side.
fn item_rid(item: &Value) -> String {
    let at = &item["originalStartTime"];
    if let Some(day) = at["date"].as_str() {
        return day.replace('-', "");
    }
    at["dateTime"]
        .as_str()
        .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
        .map(|t| t.timestamp().to_string())
        .unwrap_or_default()
}

/// Give the events of `book` the colors they have at Google.
pub(super) fn paint(cal: &CalInfo, book: &mut Book, zones: &mut Zones) {
    let known: HashMap<(String, String), Option<String>> = {
        let st = state();
        let Some(colors) = st.calendars.get(&cal.uid) else {
            return;
        };
        let pending = st
            .pending
            .iter()
            .filter(|((c, _, _), _)| *c == cal.uid)
            .map(|((_, uid, rid), color)| ((uid.clone(), rid.clone()), color.clone()));
        colors
            .events
            .values()
            .map(|e| ((e.uid.clone(), e.rid.clone()), Some(e.color.clone())))
            .chain(pending)
            .collect()
    };
    for (uid, series) in &mut book.series {
        for comp in series.master.iter_mut().chain(series.changed.iter_mut()) {
            let key = (uid.clone(), rid_key(comp.rid.as_ref(), zones));
            let color = known.get(&key).and_then(|c| c.as_deref()).and_then(hex);
            if comp.color.as_deref() != color {
                set_color(Arc::make_mut(comp), color);
            }
        }
    }
}

/// In the component too, so that whatever writes it back carries the color.
fn set_color(comp: &mut Comp, color: Option<&str>) {
    comp.color = color.map(str::to_string);
    match color {
        Some(c) => comp.node.replace(format!("COLOR:{c}")),
        None => comp.node.remove("COLOR"),
    }
}

/// A color to set once its event is saved.
struct Wanted {
    uid: String,
    rid: Option<Stamp>,
    key: Key,
    color: Option<String>,
}

/// The colors `changes` leave for Google to be told.
pub(super) struct Plan(Vec<Wanted>);

/// Which of `changes` give an event another color than it has at Google.
/// From here on [`paint`] shows the new ones.
pub(super) fn plan(cal: &CalInfo, changes: &[Change]) -> Plan {
    let mut zones = Zones::default();
    let mut st = state();
    let Some(colors) = st.calendars.get(&cal.uid) else {
        return Plan(Vec::new());
    };
    let wanted: Vec<Wanted> = changes
        .iter()
        .filter_map(|change| {
            let (node, new) = match change {
                Change::Create(n) => (n, true),
                Change::Replace(n) => (n, false),
                _ => return None,
            };
            let comp = Comp::read(node).filter(|c| !c.task)?;
            let color = comp.color.as_deref().and_then(nearest_id);
            let rid = rid_key(comp.rid.as_ref(), &mut zones);
            let has = |rid: &str| colors.of(&comp.uid, rid).filter(|id| hex(id).is_some());
            let same = if new {
                color.is_none()
            } else if color.is_none() {
                // An occurrence changed for the first time may take its
                // series' color.
                has(&rid).is_none() && (rid.is_empty() || has("").is_none())
            } else {
                has(&rid) == color.as_deref()
            };
            (!same).then(|| Wanted {
                key: (cal.uid.clone(), comp.uid.clone(), rid),
                uid: comp.uid,
                rid: comp.rid,
                color,
            })
        })
        .collect();
    for w in &wanted {
        st.pending.insert(w.key.clone(), w.color.clone());
    }
    Plan(wanted)
}

impl Plan {
    /// Set the colors, their events saved. Blocking.
    pub(super) fn carry_out(self, cal: &CalInfo) -> Result<(), String> {
        if self.0.is_empty() {
            return Ok(());
        }
        let mut done = Ok(());
        match Calendar::find(&cal.uid) {
            Ok(google) => {
                for w in &self.0 {
                    if let Err(e) = google.set(&cal.uid, w) {
                        tracing::warn!(calendar = %cal.uid, "Google did not take an event's color: {e}");
                        done = Err(e.to_string());
                    }
                }
            }
            Err(e) => done = Err(e),
        }
        self.drop_pending();
        // The event has a new version at Google, and EDS would have its next
        // change to it turned down for being about the old one.
        super::eds_cal::refresh(cal);
        done.map_err(|e| crate::i18n::i18n_f("Google did not take the color ({e})", &[("e", &e)]))
    }

    /// The events were not saved: nothing to set.
    pub(super) fn drop_pending(&self) {
        let mut st = state();
        for w in &self.0 {
            // Unless a later change of the same event waits by now.
            if st.pending.get(&w.key) == Some(&w.color) {
                st.pending.remove(&w.key);
            }
        }
    }
}

/// Ask Google which colors changed in `cal`. True when the events should be
/// read again. Blocking.
pub(super) fn sync(cal: &CalInfo) -> bool {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let had = {
        let st = state();
        if st.refused.get(&cal.uid).is_some_and(|at| at.elapsed() < REFUSED_FOR) {
            return false;
        }
        st.calendars.get(&cal.uid).cloned()
    };
    let asked = Calendar::find(&cal.uid)
        .map_err(Failure::Failed)
        .and_then(|google| google.changes(had.clone().unwrap_or_default()));
    let mut st = state();
    match asked {
        Ok(now) => {
            st.refused.remove(&cal.uid);
            if had.as_ref() == Some(&now) {
                return false;
            }
            let repaint = had.is_none_or(|h| h.events != now.events);
            st.calendars.insert(cal.uid.clone(), now);
            save(&st.calendars);
            repaint
        }
        Err(Failure::Refused(e)) => {
            tracing::info!(calendar = %cal.uid, "no event colors from Google: {e}");
            st.refused.insert(cal.uid.clone(), Instant::now());
            let had = st.calendars.remove(&cal.uid).is_some();
            if had {
                save(&st.calendars);
            }
            had
        }
        Err(e) => {
            tracing::debug!(calendar = %cal.uid, "event colors not asked for: {e}");
            false
        }
    }
}

#[derive(Debug)]
enum Failure {
    /// The token for changes is too old: read everything.
    Expired,
    /// Google won't open this calendar to the API.
    Refused(String),
    /// The network, a busy server, a sign-in to renew: try again next time.
    Failed(String),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Expired => f.write_str("HTTP 410"),
            Failure::Refused(e) | Failure::Failed(e) => f.write_str(e),
        }
    }
}

fn failure(e: ureq::Error) -> Failure {
    match e {
        ureq::Error::Status(code, resp) => status_failure(code, &resp.into_string().unwrap_or_default()),
        other => Failure::Failed(other.to_string()),
    }
}

fn status_failure(code: u16, body: &str) -> Failure {
    let v = serde_json::from_str::<Value>(body).unwrap_or_default();
    let what = v["error"]["message"].as_str().unwrap_or_default();
    let why = format!("HTTP {code} {what}").trim_end().to_string();
    let reason = v["error"]["errors"][0]["reason"].as_str().unwrap_or_default();
    match code {
        410 => Failure::Expired,
        // Too many requests come as a 403 as well.
        403 if reason.ends_with("LimitExceeded") => Failure::Failed(why),
        403 | 404 => Failure::Refused(why),
        _ => Failure::Failed(why),
    }
}

/// A calendar at Google, with a token to ask for it.
struct Calendar {
    /// Its events' address.
    url: String,
    token: String,
}

/// The calendar's id at Google, from its CalDAV address
/// (`/caldav/v2/ann%40gmail.com/events/`).
fn calendar_id(resource_path: &str) -> Option<String> {
    let (before, _) = resource_path.trim_end_matches('/').rsplit_once("/events")?;
    let id = percent::decode(before.rsplit('/').next()?, false);
    (!id.is_empty()).then_some(id)
}

const FIELDS: &str = "id,iCalUID,status,colorId,recurringEventId,originalStartTime";

impl Calendar {
    fn find(uid: &str) -> Result<Calendar, String> {
        let not_there = crate::contacts::directory::eds_source::not_available;
        let dest = crate::contacts::sources_dest().ok_or_else(not_there)?;
        let (path, _, data) = crate::contacts::registry_sources()
            .ok_or_else(not_there)?
            .into_iter()
            .find(|(_, u, _)| u == uid)
            .ok_or("the calendar is gone")?;
        let id = crate::desktop::platform::keyfile_value(&data, "WebDAV Backend", "ResourcePath")
            .and_then(|p| calendar_id(&p))
            .ok_or("the calendar has no address")?;
        let conn = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).map_err(|e| e.to_string())?;
        // EDS may have to renew it at Google.
        let reply = super::eds::call(
            &conn,
            (&dest, &path, "org.gnome.evolution.dataserver.Source.OAuth2Support"),
            "GetAccessToken",
            None,
            30_000,
        )?;
        let (token, _): (String, i32) = reply
            .get()
            .ok_or_else(|| format!("unexpected reply to GetAccessToken: {}", reply.type_()))?;
        Ok(Calendar {
            url: format!("{API}/{}/events", percent::encode(&id)),
            token,
        })
    }

    fn ask(&self, method: &str, url: &str, body: Option<Value>) -> Result<Value, Failure> {
        static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
        let agent = AGENT.get_or_init(|| ureq::AgentBuilder::new().timeout(TIMEOUT).max_idle_connections(0).build());
        let req = agent
            .request(method, url)
            .set("Authorization", &format!("Bearer {}", self.token));
        match body {
            Some(b) => req.send_json(b),
            None => req.call(),
        }
        .map_err(failure)?
        .into_json()
        .map_err(|e| Failure::Failed(e.to_string()))
    }

    /// `had` brought up to date.
    fn changes(&self, had: Colors) -> Result<Colors, Failure> {
        match self.pages(had) {
            Err(Failure::Expired) => self.pages(Colors::default()),
            r => r,
        }
    }

    fn pages(&self, mut colors: Colors) -> Result<Colors, Failure> {
        let mut url = format!(
            "{}?maxResults=2500&fields=nextPageToken,nextSyncToken,items({FIELDS})",
            self.url
        );
        if !colors.token.is_empty() {
            url.push_str(&format!("&syncToken={}", percent::encode(&colors.token)));
        }
        let mut page = String::new();
        loop {
            let v = self.ask("GET", &format!("{url}{page}"), None)?;
            for item in v["items"].as_array().into_iter().flatten() {
                colors.read(item);
            }
            if let Some(next) = v["nextPageToken"].as_str() {
                page = format!("&pageToken={}", percent::encode(next));
                continue;
            }
            colors.token = v["nextSyncToken"].as_str().unwrap_or_default().to_string();
            return Ok(colors);
        }
    }

    /// The event `w` colors, as Google has it.
    fn event(&self, w: &Wanted) -> Result<Option<Value>, Failure> {
        let v = self.ask(
            "GET",
            &format!("{}?iCalUID={}&fields=items({FIELDS})", self.url, percent::encode(&w.uid)),
            None,
        )?;
        let items = v["items"].as_array().cloned().unwrap_or_default();
        let master = items.iter().find(|i| i["recurringEventId"].is_null());
        let Some(rid) = &w.rid else {
            return Ok(master.cloned());
        };
        if let Some(one) = items.iter().find(|i| !i["recurringEventId"].is_null() && item_rid(i) == w.key.2) {
            return Ok(Some(one.clone()));
        }
        // An occurrence that differs from its series in nothing yet.
        let Some(master) = master.and_then(|m| m["id"].as_str()) else {
            return Ok(None);
        };
        let at = if rid.is_date() {
            rid.date().format("%Y-%m-%d").to_string()
        } else {
            w.key
                .2
                .parse()
                .ok()
                .and_then(|u| chrono::DateTime::from_timestamp(u, 0))
                .map(|t| t.to_rfc3339())
                .unwrap_or_default()
        };
        let v = self.ask(
            "GET",
            &format!(
                "{}/{}/instances?originalStart={}&fields=items({FIELDS})",
                self.url,
                percent::encode(master),
                percent::encode(&at)
            ),
            None,
        )?;
        Ok(v["items"].as_array().and_then(|i| i.first().cloned()))
    }

    /// Set the color `w` asks for, in the calendar and in what is kept of it.
    fn set(&self, calendar: &str, w: &Wanted) -> Result<(), Failure> {
        // An event just saved may take Google a moment to list.
        let mut event = self.event(w)?;
        for wait in [500, 1_000, 2_000] {
            if event.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(wait));
            event = self.event(w)?;
        }
        let mut event = event.ok_or_else(|| Failure::Failed("HTTP 404".into()))?;
        let has = event["colorId"].as_str().filter(|id| hex(id).is_some());
        if has != w.color.as_deref() {
            let id = event["id"].as_str().unwrap_or_default();
            event = self.ask(
                "PATCH",
                &format!("{}/{}?sendUpdates=none&fields={FIELDS}", self.url, percent::encode(id)),
                Some(json!({ "colorId": w.color })),
            )?;
        }
        let mut st = state();
        if let Some(colors) = st.calendars.get_mut(calendar) {
            colors.read(&event);
            save(&st.calendars);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
