//! Answering a meeting that repeats: one occurrence, that one and those
//! after it, or the whole series (#777).
//!
//! Neither iCalendar files nor mailed answers have a "from here on" every
//! calendar reads (`RANGE=THISANDFUTURE` is ignored by Google and Exchange),
//! and splitting the series, as an edit does, would give the organizer's
//! meeting a UID the organizer never made. So the series takes the new
//! answer, and the occurrences before the chosen one are written out on
//! their own with the answer they had.

use chrono::NaiveDateTime;

use super::edit::{detached, set_partstat, Change, Scope};
use super::model::{Book, Comp, Occ, Series};
use super::time::{utc_now_value, vtimezone, Stamp, Zones};
use super::tree::Node;
use crate::mail::invite::{Answered, ReplyTo};

/// The most occurrences kept at their old answer when a later one is
/// answered "from here on", the latest first. Each is a write to the
/// server, and a daily meeting may have years behind it.
const KEPT: usize = 100;

/// The most occurrences still to come that are answered one by one when
/// those from one on are, as many again that are over, and how far ahead
/// they are looked for. Each is a write to the server too.
const FOLLOWING: usize = 100;
const AHEAD: i64 = 2 * 366 * 86_400;

/// An answer, worked out: what to write, and what to tell the organizer.
#[derive(Debug)]
pub(crate) struct Answer {
    pub(crate) changes: Vec<Change>,
    pub(crate) reply: ReplyTo,
    /// The invited address that answers.
    pub(crate) address: String,
}

/// `status` (a PARTSTAT) given for `occ` over `scope`. `now` in Unix
/// seconds: the organizer isn't told about occurrences that are over.
pub(crate) fn answer(
    occ: &Occ,
    series: &Series,
    me: &[String],
    status: &str,
    scope: Scope,
    now: i64,
    zones: &mut Zones,
) -> Answer {
    let mut out = Answer {
        changes: Vec::new(),
        reply: ReplyTo::default(),
        address: String::new(),
    };
    let rid = occ.rid.clone().or_else(|| occ.comp.rid.clone());
    let master = series.master.as_deref().filter(|m| m.repeats());
    let (Some(master), Some(rid)) = (master, rid) else {
        // A single meeting, or the one occurrence of a series the user was
        // invited to.
        out.give(&occ.comp, occ.comp.node.clone(), me, status, zones);
        return out;
    };
    if scope == Scope::This {
        let node = if occ.comp.rid.is_some() {
            occ.comp.node.clone()
        } else {
            one_of(master, &rid, zones)
        };
        out.give(&occ.comp, node, me, status, zones);
        return out;
    }

    let at = zones.unix(&rid);
    let first = master.anchor().map(|a| zones.unix(a)).unwrap_or(at);
    let from = if scope == Scope::All || at <= first { i64::MIN } else { at };
    let had = master.my_status(me).unwrap_or_default().to_string();
    let mut kept = Vec::new();
    if from > first && !had.eq_ignore_ascii_case(status) {
        let mut before: Vec<Occ> = series
            .until(&occ.key.calendar, zones, from)
            .into_iter()
            .filter(|o| o.comp.rid.is_none())
            .collect();
        before.sort_by_key(|o| o.start);
        kept = before.split_off(before.len().saturating_sub(KEPT));
    }
    // Written before the series changes, so a server that mails answers
    // itself sees nothing new in them.
    for o in &kept {
        if let Some(r) = &o.rid {
            out.changes.push(Change::Replace(one_of(master, r, zones)));
        }
    }
    out.give(master, master.node.clone(), me, status, zones);
    // Those still to come keep their answer with the organizer too.
    for o in kept.iter().filter(|o| o.end > now) {
        out.tell(&o.comp, o.rid.as_ref(), &had, zones);
    }
    for c in &series.changed {
        let Some(r) = &c.rid else {
            continue;
        };
        let Some(theirs) = c.my_status(me) else {
            continue;
        };
        let start = c.anchor().map(|a| zones.unix(a)).unwrap_or_default();
        let over = start + c.length(zones) <= now;
        if zones.unix(r) < from {
            // Its own component already holds the answer it had.
            if !over {
                out.tell(c, Some(r), theirs, zones);
            }
        } else if !theirs.eq_ignore_ascii_case(status) {
            let told = out.reply.events.len();
            out.give(c, c.node.clone(), me, status, zones);
            if over {
                out.reply.events.truncate(told);
            }
        }
    }
    out
}

/// The occurrences to answer one by one for those from one on.
#[derive(Debug)]
pub(crate) struct Following {
    pub(crate) occs: Vec<Occ>,
    /// The start of the last one, where the series goes on after it.
    pub(crate) until: Option<i64>,
}

/// `occ` and those after it that don't have the answer `status` yet, for
/// [`each`].
pub(crate) fn following(occ: &Occ, book: &Book, me: &[String], status: &str, now: i64, zones: &mut Zones) -> Following {
    let mut find = |from: i64, to: i64| -> Vec<Occ> {
        let mut v = book.occurrences(&occ.key.calendar, zones, from, to);
        v.retain(|o| {
            o.key.uid == occ.key.uid
                && o.start >= from
                && o.key.rid != occ.key.rid
                && !o.comp.my_status(me).is_some_and(|s| s.eq_ignore_ascii_case(status))
        });
        v
    };
    let end = occ.start + AHEAD;
    let mut found = find(occ.start, end);
    let beyond = !find(end, end + AHEAD).is_empty();
    found.sort_by_key(|o| o.start);
    let (mut over, mut coming): (Vec<Occ>, Vec<Occ>) = found.into_iter().partition(|o| o.end <= now);
    let more = beyond || coming.len() >= FOLLOWING;
    coming.truncate(FOLLOWING - 1);
    let mut occs = vec![occ.clone()];
    occs.extend(over.split_off(over.len().saturating_sub(FOLLOWING)));
    occs.extend(coming);
    let until = occs.last().filter(|_| more).map(|o| o.start);
    Following { occs, until }
}

/// `status` given for each of `occs` on its own, as one answer: for
/// Google, which keeps what a guest says of an occurrence but not of the
/// series from one on (#815). The organizer is told about the first, and
/// about the others that aren't over.
pub(crate) fn each(occs: &[Occ], series: &Series, me: &[String], status: &str, now: i64, zones: &mut Zones) -> Answer {
    let mut out = Answer {
        changes: Vec::new(),
        reply: ReplyTo::default(),
        address: String::new(),
    };
    for (i, occ) in occs.iter().enumerate() {
        let a = answer(occ, series, me, status, Scope::This, now, zones);
        out.changes.extend(a.changes);
        if i > 0 && occ.end <= now {
            continue;
        }
        out.reply.events.extend(a.reply.events);
        for z in a.reply.zones {
            if !out.reply.zones.iter().any(|x| x.text("TZID") == z.text("TZID")) {
                out.reply.zones.push(z);
            }
        }
        if !a.address.is_empty() {
            out.address = a.address;
        }
    }
    out
}

impl Answer {
    /// Write `node`, an occurrence or the whole of `comp`, with the answer
    /// on it, and tell the organizer.
    fn give(&mut self, comp: &Comp, mut node: Node, me: &[String], status: &str, zones: &mut Zones) {
        for line in &mut node.lines {
            let Some(p) = crate::mail::invite::ics::split_line(line) else {
                continue;
            };
            if !p.name.eq_ignore_ascii_case("ATTENDEE") {
                continue;
            }
            let email = p.raw.trim().trim_start_matches("mailto:").trim_start_matches("MAILTO:");
            if me.iter().any(|m| m.eq_ignore_ascii_case(email)) {
                self.address = email.to_string();
                *line = set_partstat(line, status);
            }
        }
        node.replace(format!("DTSTAMP:{}", utc_now_value()));
        let rid = node.prop("RECURRENCE-ID").and_then(|l| Stamp::read(&l));
        self.changes.push(Change::Replace(node));
        self.tell(comp, rid.as_ref(), status, zones);
    }

    /// Put an answer in the reply. The occurrence is named as the organizer
    /// wrote it, its zone along; in UTC where the zone can't be described.
    fn tell(&mut self, comp: &Comp, rid: Option<&Stamp>, status: &str, zones: &mut Zones) {
        let occurrence = rid.map(|r| {
            let Some(tz) = r.tzid() else {
                return r.line("RECURRENCE-ID");
            };
            if !self.reply.zones.iter().any(|z| z.text("TZID") == tz) {
                let Some(z) = vtimezone(tz) else {
                    let utc = Stamp::Utc(NaiveDateTime::MIN);
                    let unix = zones.unix(r);
                    return utc.with_wall(zones.wall_of(unix, &utc)).line("RECURRENCE-ID");
                };
                self.reply.zones.push(z);
            }
            r.line("RECURRENCE-ID")
        });
        self.reply.events.push(Answered {
            occurrence: occurrence.unwrap_or_default(),
            sequence: comp.sequence,
            status: status.to_string(),
        });
    }
}

/// The occurrence `rid` of `master` as a component of its own, at its own
/// time.
fn one_of(master: &Comp, rid: &Stamp, zones: &mut Zones) -> Node {
    let mut node = detached(master, rid);
    if let (Some(start), Some(end)) = (&master.start, &master.end) {
        let same_clock = std::mem::discriminant(start) == std::mem::discriminant(end) && start.tzid() == end.tzid();
        let wall = if same_clock {
            rid.wall() + (end.wall() - start.wall())
        } else {
            let unix = zones.unix(rid) + master.length(zones);
            zones.wall_of(unix, end)
        };
        node.replace(end.with_wall(wall).line("DTEND"));
    }
    node.replace(rid.line("DTSTART"));
    node
}

pub(crate) mod received;
#[cfg(test)]
mod tests;
