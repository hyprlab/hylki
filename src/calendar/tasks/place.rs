//! Tasks in the calendar's views (#783): a task placed on the day it is due,
//! at its time where it has one, and moved to another day or time by a drag.

use chrono::{Duration, NaiveDate};

use super::{edit, shown_due, touch, Task};
use crate::calendar::model::{Comp, Occ, OccKey};
use crate::calendar::time::{day_start, local_day, Stamp, Zones};
use crate::calendar::tree::Node;

/// How tall a task due at a time is drawn on the hour grid, in minutes: a
/// deadline is a moment, which would be too thin to read or grab.
pub(crate) const TIMED_MINUTES: i64 = 30;

/// Where a task is moved to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Due {
    /// A day, keeping any time it is due at.
    Day(NaiveDate),
    /// A moment, Unix seconds.
    At(i64),
}

/// Whether an open task's due day has gone by.
pub(crate) fn late(task: &Task, today: NaiveDate) -> bool {
    !task.done && task.due.is_some_and(|d| d < today)
}

/// The task as the calendar's views place it: on the day it is due, on the
/// hour grid where it is due at a time. With `roll`, an open task overdue
/// goes on `today` instead, all day, where it is still to be done. A task
/// with no date has no place.
pub(crate) fn occ(task: &Task, today: NaiveDate, roll: bool) -> Option<Occ> {
    let due = task.due?;
    let rolled = roll && late(task, today);
    let key = OccKey {
        calendar: task.key.list.clone(),
        uid: task.key.uid.clone(),
        rid: String::new(),
    };
    let (start, end, all_day) = match task.due_at {
        Some(at) if !rolled => (at, at + TIMED_MINUTES * 60, false),
        _ => {
            let day = if rolled { today } else { due };
            (day_start(day), day_start(day + Duration::days(1)), true)
        }
    };
    Some(Occ {
        key,
        comp: task.comp.clone(),
        start,
        end,
        all_day,
        first_day: local_day(start),
        last_day: local_day((end - 1).max(start)),
        in_series: task.repeats(),
        rid: None,
    })
}

/// The task moved to `to`. A day keeps the time it was due at; a moment
/// takes its start along by as much, so a task that has one keeps the time
/// it has to do it in.
pub(crate) fn reschedule(comp: &Comp, to: Due, zones: &mut Zones) -> Node {
    match to {
        Due::Day(day) => edit(comp, &comp.summary, &comp.description, Some(day), zones),
        Due::At(at) => {
            let mut node = comp.node.clone();
            let Some(was) = shown_due(comp).cloned() else {
                return node;
            };
            let by = at - zones.unix(&was);
            let moved = |s: &Stamp, zones: &mut Zones| -> Stamp {
                if s.is_date() {
                    let day = local_day(zones.unix(s) + by);
                    Stamp::Date(day)
                } else {
                    let unix = zones.unix(s) + by;
                    s.with_wall(zones.wall_of(unix, s))
                }
            };
            match &comp.due {
                Some(d) => {
                    node.replace(moved(d, zones).line("DUE"));
                    if let Some(s) = &comp.start {
                        node.replace(moved(s, zones).line("DTSTART"));
                    }
                }
                // A series with no DUE is placed by DTSTART alone.
                None => node.replace(moved(&was, zones).line("DTSTART")),
            }
            touch(&mut node, comp);
            node
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::model::Book;
    use crate::calendar::tasks::read;
    use crate::calendar::time::local_unix;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn task(body: &str) -> (Task, Zones) {
        let mut zones = Zones::default();
        let text = format!("BEGIN:VTODO\nUID:t\nSUMMARY:t\n{body}END:VTODO\n");
        let book = Book::read(&[text], &mut zones);
        let t = read("list", &book, &mut zones).remove(0);
        (t, zones)
    }

    #[test]
    fn a_task_goes_on_its_day_or_its_hour() {
        let today = d(2026, 12, 10);
        let (t, _) = task("DUE;VALUE=DATE:20261214\n");
        let o = occ(&t, today, true).unwrap();
        assert!(o.all_day && o.first_day == d(2026, 12, 14) && o.last_day == o.first_day);
        assert_eq!((o.key.calendar.as_str(), o.key.uid.as_str()), ("list", "t"));

        let (t, _) = task("DUE:20261214T150000\n");
        let o = occ(&t, today, true).unwrap();
        assert!(!o.all_day);
        assert_eq!(
            o.start,
            local_unix(d(2026, 12, 14).and_hms_opt(15, 0, 0).unwrap())
        );
        assert_eq!(o.end - o.start, TIMED_MINUTES * 60);

        let (t, _) = task("");
        assert!(occ(&t, today, true).is_none());
    }

    #[test]
    fn an_overdue_task_waits_on_today() {
        let today = d(2026, 12, 10);
        for body in ["DUE;VALUE=DATE:20261201\n", "DUE:20261201T090000\n"] {
            let (t, _) = task(body);
            assert!(late(&t, today));
            let o = occ(&t, today, true).unwrap();
            assert!(o.all_day && o.first_day == today, "{body}");
            let o = occ(&t, today, false).unwrap();
            assert_eq!(o.first_day, d(2026, 12, 1), "{body}");
        }
        // Done, it stays where it was due.
        let (t, _) = task("DUE;VALUE=DATE:20261201\nSTATUS:COMPLETED\n");
        assert!(!late(&t, today));
        assert_eq!(occ(&t, today, true).unwrap().first_day, d(2026, 12, 1));
    }

    #[test]
    fn a_drag_moves_the_deadline_and_the_start_with_it() {
        let (t, mut zones) = task("DTSTART:20261214T130000\nDUE:20261214T150000\n");
        let to = local_unix(d(2026, 12, 15).and_hms_opt(9, 30, 0).unwrap());
        let n = reschedule(&t.comp, Due::At(to), &mut zones);
        assert_eq!(n.text("DUE"), "20261215T093000");
        assert_eq!(n.text("DTSTART"), "20261215T073000");
        assert_eq!(n.text("SEQUENCE"), "1");

        let n = reschedule(&t.comp, Due::Day(d(2026, 12, 18)), &mut zones);
        assert_eq!(n.text("DUE"), "20261218T150000");
    }

    #[test]
    fn a_drag_keeps_the_deadlines_zone() {
        let (t, mut zones) = task("DUE;TZID=Europe/Paris:20261214T150000\n");
        let was = zones.unix(t.comp.due.as_ref().unwrap());
        let n = reschedule(&t.comp, Due::At(was + 3_600), &mut zones);
        assert_eq!(n.text("DUE"), "20261214T160000");
        assert_eq!(n.prop("DUE").unwrap().param("TZID"), Some("Europe/Paris"));
    }

    #[test]
    fn a_series_without_a_deadline_moves_its_start() {
        let (t, mut zones) = task("DTSTART:20261214T080000\nRRULE:FREQ=WEEKLY\n");
        let was = zones.unix(t.comp.start.as_ref().unwrap());
        let n = reschedule(&t.comp, Due::At(was + 7_200), &mut zones);
        assert_eq!(n.text("DTSTART"), "20261214T100000");
        assert!(n.prop("DUE").is_none());
    }
}
