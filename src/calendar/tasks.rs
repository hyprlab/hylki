//! Tasks as the task panel shows them (#783): what a task list holds, put
//! in order by when it is due, and the changes the panel makes to a task.
//! The calendar's views place them too (see `place`).
//!
//! A change touches only the properties it is about. What else the task
//! carries (Google's position, an alarm, another app's own lines) goes back
//! to the server as it came.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use chrono::{Duration, NaiveDate, NaiveDateTime, NaiveTime};

use super::model::{Book, Comp, Status};
use super::recur;
use super::time::{local_day, local_unix, local_wall, utc_now_value, Stamp, Zones};
use super::tree::Node;

mod place;
#[cfg(test)]
mod tests;

pub(crate) use place::{late, occ, reschedule, Due};

/// Which task, in which list.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct TaskKey {
    pub(crate) list: String,
    pub(crate) uid: String,
}

/// One task of a list.
#[derive(Debug, Clone)]
pub(crate) struct Task {
    pub(crate) key: TaskKey,
    pub(crate) comp: Arc<Comp>,
    /// The local day it is due.
    pub(crate) due: Option<NaiveDate>,
    /// The moment it is due, where it has a time (Google's never do).
    pub(crate) due_at: Option<i64>,
    /// Completed, or cancelled in another app.
    pub(crate) done: bool,
    /// The task it is a step of, by UID.
    pub(crate) parent: Option<String>,
    /// When it was completed, in UTC as iCalendar writes it, to sort by.
    completed: String,
    /// Google's place for it among its siblings, to sort by.
    position: String,
}

impl Task {
    fn read(list: &str, comp: &Arc<Comp>, zones: &mut Zones) -> Task {
        let due = shown_due(comp).cloned();
        let due_at = due.as_ref().filter(|d| !d.is_date()).map(|d| zones.unix(d));
        Task {
            key: TaskKey {
                list: list.to_string(),
                uid: comp.uid.clone(),
            },
            due: due.map(|d| due_at.map_or_else(|| d.date(), local_day)),
            due_at,
            done: matches!(comp.status, Status::Completed | Status::Cancelled),
            parent: comp
                .node
                .all("RELATED-TO")
                .into_iter()
                .find(|l| l.param("RELTYPE").is_none_or(|t| t.eq_ignore_ascii_case("PARENT")))
                .map(|l| l.value.trim().to_string())
                .filter(|p| !p.is_empty() && *p != comp.uid),
            completed: comp.node.text("COMPLETED"),
            position: comp.node.text("X-EVOLUTION-GTASKS-POSITION"),
            comp: comp.clone(),
        }
    }

    pub(crate) fn repeats(&self) -> bool {
        self.comp.rrule.is_some()
    }
}

/// When a task is due: its `DUE`, or for a repeating one that has none, the
/// start its rule counts from.
fn shown_due(comp: &Comp) -> Option<&Stamp> {
    comp.due
        .as_ref()
        .or_else(|| comp.start.as_ref().filter(|_| comp.rrule.is_some()))
}

/// Every task of the list `list`. A repeating one is there once, as it
/// stands now.
pub(crate) fn read(list: &str, book: &Book, zones: &mut Zones) -> Vec<Task> {
    book.series
        .values()
        .filter_map(|s| s.master.as_ref().or(s.changed.last()))
        .filter(|c| c.task)
        .map(|c| Task::read(list, c, zones))
        .collect()
}

/// When a task is due, as the panel's headings have it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Section {
    Overdue,
    Today,
    Tomorrow,
    /// The rest of the seven days from today.
    Week,
    Later,
    Undated,
}

impl Section {
    fn of(due: Option<NaiveDate>, today: NaiveDate) -> Section {
        match due.map(|d| (d - today).num_days()) {
            None => Section::Undated,
            Some(n) if n < 0 => Section::Overdue,
            Some(0) => Section::Today,
            Some(1) => Section::Tomorrow,
            Some(n) if n < 7 => Section::Week,
            Some(_) => Section::Later,
        }
    }
}

/// The panel's contents, in order.
#[derive(Debug, Default)]
pub(crate) struct Arranged {
    /// Each section that has any, with how deep each task is nested.
    pub(crate) open: Vec<(Section, Vec<(Task, usize)>)>,
    /// What is done, the latest first.
    pub(crate) done: Vec<Task>,
}

/// Sort `tasks` into sections. A step stays under its task when both are in
/// the same section or the step has no date of its own; one due at another
/// time is listed there by itself, as is one whose task is already done.
pub(crate) fn arrange(tasks: Vec<Task>, today: NaiveDate) -> Arranged {
    let (mut done, open): (Vec<Task>, Vec<Task>) = tasks.into_iter().partition(|t| t.done);
    done.sort_by(|a, b| {
        b.completed
            .cmp(&a.completed)
            .then_with(|| a.comp.summary.cmp(&b.comp.summary))
    });

    let by_key: HashMap<TaskKey, &Task> = open.iter().map(|t| (t.key.clone(), t)).collect();
    let parent_of = |t: &Task| -> Option<&Task> {
        let key = TaskKey {
            list: t.key.list.clone(),
            uid: t.parent.clone()?,
        };
        by_key.get(&key).copied()
    };
    // The date a task is placed by: its own, or the nearest above it.
    let placed = |t: &Task| -> Option<NaiveDate> {
        let mut at = t;
        for _ in 0..MAX_DEPTH {
            if at.due.is_some() {
                break;
            }
            match parent_of(at) {
                Some(p) => at = p,
                None => break,
            }
        }
        at.due
    };
    let mut roots: Vec<&Task> = Vec::new();
    let mut steps: HashMap<TaskKey, Vec<&Task>> = HashMap::new();
    for t in &open {
        let section = Section::of(placed(t), today);
        match parent_of(t).filter(|p| Section::of(placed(p), today) == section) {
            Some(p) => steps.entry(p.key.clone()).or_default().push(t),
            None => roots.push(t),
        }
    }
    let order = |a: &&Task, b: &&Task| {
        (placed(a).is_none(), placed(a), a.due_at.is_some(), a.due_at, &a.key.list, &a.position, &a.comp.summary, &a.key.uid).cmp(
            &(placed(b).is_none(), placed(b), b.due_at.is_some(), b.due_at, &b.key.list, &b.position, &b.comp.summary, &b.key.uid),
        )
    };
    roots.sort_by(order);
    for s in steps.values_mut() {
        s.sort_by(order);
    }

    let mut sections: Vec<(Section, Vec<(Task, usize)>)> = Vec::new();
    let mut seen: HashSet<TaskKey> = HashSet::new();
    let mut place = |root: &Task| {
        let section = Section::of(placed(root), today);
        if sections.last().is_none_or(|(s, _)| *s != section) {
            sections.push((section, Vec::new()));
        }
        let mut stack = vec![(root, 0)];
        while let Some((t, depth)) = stack.pop() {
            if !seen.insert(t.key.clone()) {
                continue;
            }
            if let Some((_, rows)) = sections.last_mut() {
                rows.push((t.clone(), depth));
            }
            let under = steps.get(&t.key).into_iter().flatten().rev();
            stack.extend(under.map(|s| (*s, depth + 1)));
        }
    };
    for r in roots {
        place(r);
    }
    // Two tasks each a step of the other have no root: listed all the same.
    let lost: Vec<&Task> = open.iter().filter(|t| !seen.contains(&t.key)).collect();
    for t in lost {
        let section = Section::of(t.due, today);
        match sections.iter_mut().find(|(s, _)| *s == section) {
            Some((_, rows)) => rows.push((t.clone(), 0)),
            None => sections.push((section, vec![(t.clone(), 0)])),
        }
    }
    sections.sort_by_key(|(s, _)| *s);
    Arranged { open: sections, done }
}

/// The deepest a chain of steps is followed.
const MAX_DEPTH: usize = 32;

/// Every step under the task `uid` of `book`, and theirs, deepest last.
pub(crate) fn steps(book: &Book, uid: &str) -> Vec<Arc<Comp>> {
    let mut zones = Zones::default();
    let all = read("", book, &mut zones);
    let mut out: Vec<Arc<Comp>> = Vec::new();
    let mut seen: HashSet<String> = HashSet::from([uid.to_string()]);
    let mut next = vec![uid.to_string()];
    while let Some(parent) = next.pop() {
        for t in all.iter().filter(|t| t.parent.as_deref() == Some(&parent)) {
            if seen.insert(t.key.uid.clone()) {
                out.push(t.comp.clone());
                next.push(t.key.uid.clone());
            }
        }
    }
    out
}

/// A new task.
pub(crate) fn create(summary: &str, notes: &str, due: Option<NaiveDate>) -> Node {
    let mut node = Node::new("VTODO");
    node.push(format!("UID:{}", super::new_uid()));
    node.push(format!("DTSTAMP:{}", utc_now_value()));
    node.push(format!("CREATED:{}", utc_now_value()));
    node.set_text("SUMMARY", summary.trim());
    node.set_text("DESCRIPTION", notes.trim());
    if let Some(d) = due {
        node.push(Stamp::Date(d).line("DUE"));
    }
    node.push("STATUS:NEEDS-ACTION".into());
    node
}

/// The task ticked off. One that repeats moves on to the next time it is
/// due, from `today` on, unless its server does that itself
/// (`server_repeats`) or there is no next time.
pub(crate) fn complete(comp: &Comp, server_repeats: bool, today: NaiveDate, zones: &mut Zones) -> Node {
    if !server_repeats {
        if let Some(node) = next_time(comp, today, zones) {
            return node;
        }
    }
    let mut node = comp.node.clone();
    node.replace("STATUS:COMPLETED".into());
    node.replace("PERCENT-COMPLETE:100".into());
    node.replace(format!("COMPLETED:{}", utc_now_value()));
    touch(&mut node, comp);
    node
}

/// The task to do again.
pub(crate) fn reopen(comp: &Comp) -> Node {
    let mut node = comp.node.clone();
    node.replace("STATUS:NEEDS-ACTION".into());
    node.remove("PERCENT-COMPLETE");
    node.remove("COMPLETED");
    touch(&mut node, comp);
    node
}

/// The task with the title, the notes and the due day given.
pub(crate) fn edit(comp: &Comp, summary: &str, notes: &str, due: Option<NaiveDate>, zones: &mut Zones) -> Node {
    let mut node = comp.node.clone();
    if summary.trim() != comp.summary {
        node.set_text("SUMMARY", summary);
    }
    if notes.trim() != comp.description.trim() {
        node.set_text("DESCRIPTION", notes);
    }
    set_due(&mut node, comp, due, zones);
    touch(&mut node, comp);
    node
}

/// Put a new due day in `node`, keeping the time of day it was due at.
fn set_due(node: &mut Node, comp: &Comp, due: Option<NaiveDate>, zones: &mut Zones) {
    let was = shown_due(comp).map(|d| {
        if d.is_date() {
            d.date()
        } else {
            local_day(zones.unix(d))
        }
    });
    if was == due {
        return;
    }
    let Some(day) = due else {
        // Without a date there is nothing for a rule to count from.
        for name in ["DUE", "DURATION", "RRULE", "RDATE", "EXDATE"] {
            node.remove(name);
        }
        if comp.rrule.is_some() {
            node.remove("DTSTART");
        }
        return;
    };
    // A series with no DUE is placed by DTSTART alone.
    if comp.due.is_none() && comp.rrule.is_some() {
        if let Some(start) = &comp.start {
            node.replace(on_local_day(start, day, zones).line("DTSTART"));
            return;
        }
    }
    let due = match &comp.due {
        Some(d) => on_local_day(d, day, zones),
        None => {
            node.remove("DURATION");
            // The two are dates or times alike (RFC 5545, 3.8.2.3).
            match &comp.start {
                Some(s) if !s.is_date() => on_local_day(s, day, zones),
                _ => Stamp::Date(day),
            }
        }
    };
    node.replace(due.line("DUE"));
    let Some(start) = &comp.start else { return };
    let mut next = start.clone();
    if let Some(old) = &comp.due {
        if comp.rrule.is_some() {
            // Keep the series anchored to the same interval in calendar days.
            next = start.with_wall(start.wall() + (due.date() - old.date()));
        }
    }
    let deadline = zones.unix(&due);
    if zones.unix(&next) > deadline {
        // Keep the original clock time on the latest day it fits.
        let last = zones.wall_of(deadline, start).date();
        next = start.with_wall(last.and_time(start.wall().time()));
        if zones.unix(&next) > deadline {
            next = start.with_wall(next.wall() - Duration::days(1));
        }
    }
    if next.wall() != start.wall() {
        node.replace(next.line("DTSTART"));
    }
}

/// Keep the task's own clock time when possible. A change in offset can
/// shift that time past local midnight, or skip a local date altogether.
fn on_local_day(stamp: &Stamp, day: NaiveDate, zones: &mut Zones) -> Stamp {
    if stamp.is_date() {
        return Stamp::Date(day);
    }
    let original = local_wall(zones.unix(stamp));
    let shifted = stamp.wall() + (day - original.date());
    let candidate = stamp.with_wall(shifted);
    let actual = local_day(zones.unix(&candidate));
    if actual == day {
        return candidate;
    }
    let adjusted = stamp.with_wall(shifted + (day - actual));
    if local_day(zones.unix(&adjusted)) == day {
        return adjusted;
    }
    // Neither adjacent wall day works. Preserve the panel's local time.
    stamp.with_wall(zones.wall_of(local_unix(day.and_time(original.time())), stamp))
}

/// A repeating task moved on to the next time it is due: the first one after
/// this that is not already past. `None` when it doesn't repeat or this was
/// the last.
fn next_time(comp: &Comp, today: NaiveDate, zones: &mut Zones) -> Option<Node> {
    let rule = comp.rrule.as_ref()?;
    let first = comp.anchor()?;
    let here = first.wall();
    let due = comp.due.as_ref().unwrap_or(first);
    // What is due today counts as still to come; compared by the due date,
    // which a series that starts earlier reaches later.
    // The panel's midnight can be on a different date in the due zone.
    // Shift that boundary back by the same wall interval used below.
    let midnight = today.and_time(NaiveTime::MIN);
    let boundary = if due.is_date() {
        midnight
    } else {
        zones.wall_of(local_unix(midnight), due)
    };
    let ahead = due.wall() - here;
    let from = (boundary - ahead).max(here + Duration::seconds(1));
    let starts = {
        let zones = std::cell::RefCell::new(&mut *zones);
        let to_utc = |w: NaiveDateTime| match first {
            Stamp::Zoned(_, tz) => zones.borrow_mut().wall_to_unix(w, tz),
            Stamp::Utc(_) => w.and_utc().timestamp(),
            _ => local_unix(w),
        };
        let horizon = from + Duration::days(HORIZON_DAYS);
        recur::expand(rule, here, from, horizon, &to_utc, comp.exdates.len() + 1)
    };
    let skipped = |w: &NaiveDateTime| {
        comp.exdates
            .iter()
            .any(|e| e.wall() == *w || e.is_date() && e.date() == w.date())
    };
    let next = starts.into_iter().find(|w| !skipped(w))?;
    let by = next - here;
    let mut node = comp.node.clone();
    if let Some(s) = &comp.start {
        node.replace(s.with_wall(s.wall() + by).line("DTSTART"));
    }
    if let Some(d) = &comp.due {
        node.replace(d.with_wall(d.wall() + by).line("DUE"));
    }
    if let Some(count) = rule.count {
        // The times gone by are used up.
        let gone = recur::expand(rule, here, here, next, &|w| w.and_utc().timestamp(), count as usize).len();
        let mut left = rule.clone();
        left.count = Some(count.saturating_sub(gone as u32).max(1));
        node.replace(format!("RRULE:{}", left.to_ical()));
    }
    node.replace("STATUS:NEEDS-ACTION".into());
    node.remove("PERCENT-COMPLETE");
    node.remove("COMPLETED");
    touch(&mut node, comp);
    Some(node)
}

/// How far ahead the next time is looked for: far enough for 29 February.
const HORIZON_DAYS: i64 = 366 * 9;

/// The task as another list takes it: new there, with nothing of the old
/// server's, nor a place under a task that stays behind.
pub(crate) fn for_another_list(node: &Node) -> Node {
    let mut out = node.clone();
    out.lines.retain(|l| {
        let name = l.split([':', ';']).next().unwrap_or_default().to_ascii_uppercase();
        !name.starts_with("X-EVOLUTION-") && name != "RELATED-TO"
    });
    out.replace(format!("UID:{}", super::new_uid()));
    out
}

/// Mark `node` as changed now.
fn touch(node: &mut Node, was: &Comp) {
    node.replace(format!("SEQUENCE:{}", was.sequence + 1));
    node.replace(format!("DTSTAMP:{}", utc_now_value()));
    node.replace(format!("LAST-MODIFIED:{}", utc_now_value()));
}

/// A line typed in the panel: the title, and the day it names ("Pay rent on
/// Friday"). A time is kept in the title, where it can still be read: a due
/// date here has none.
pub(crate) fn typed(text: &str, words: &super::Words, today: NaiveDate) -> (String, Option<NaiveDate>) {
    let text = text.trim();
    let found = super::find(text, words, today);
    let title = match found.date {
        Some(_) if found.start.is_none() => super::title(text, &found.spans),
        _ => None,
    };
    // A date alone is no title.
    (title.unwrap_or_else(|| text.to_string()), found.date)
}
