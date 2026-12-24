//! The calendar's settings and its remembered layout, in
//! `~/.config/hylki/calendar.toml`.

use chrono::Weekday;
use serde::{Deserialize, Serialize};

use super::model::Occ;

/// Occurrences of a meeting the user deleted as a guest: declined with
/// the organizer, and hidden here even where declined meetings show.
/// Google keeps a guest's copy of each occurrence however it is deleted,
/// and gives it back declined (#815).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Dropped {
    pub(crate) calendar: String,
    pub(crate) uid: String,
    /// The occurrence, as its `RECURRENCE-ID` writes it.
    pub(crate) rid: String,
    /// With every one after it: those that start from `from` on (Unix
    /// seconds).
    #[serde(default)]
    pub(crate) following: bool,
    #[serde(default)]
    pub(crate) from: i64,
}

impl Dropped {
    pub(crate) fn covers(&self, occ: &Occ) -> bool {
        occ.key.calendar == self.calendar
            && occ.key.uid == self.uid
            && if self.following {
                occ.start >= self.from
            } else {
                occ.key.rid == self.rid
            }
    }
}

/// Which view the calendar shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum View {
    Day,
    #[default]
    Week,
    Month,
    Year,
    Agenda,
}

/// The first day of the week.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum WeekStart {
    /// What the system's locale says.
    #[default]
    System,
    Sunday,
    Monday,
    Saturday,
}

impl WeekStart {
    pub(crate) fn weekday(self) -> Weekday {
        match self {
            WeekStart::Sunday => Weekday::Sun,
            WeekStart::Monday => Weekday::Mon,
            WeekStart::Saturday => Weekday::Sat,
            WeekStart::System => system_week_start(),
        }
    }
}

/// When Hylki shows an event's alarms itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Reminders {
    /// Only when the desktop's own alarm service isn't running.
    #[default]
    Automatic,
    Always,
    Never,
}

/// What the panel on the window's right holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SidePanel {
    Day,
    Tasks,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct CalendarPrefs {
    pub(crate) view: View,
    pub(crate) week_start: WeekStart,
    pub(crate) week_numbers: bool,
    /// The working day, in hours: shaded outside, and where a day or week
    /// view opens scrolled to.
    pub(crate) work_start: u32,
    pub(crate) work_end: u32,
    /// Whether Week shows the five working days only.
    pub(crate) work_week: bool,
    /// A new event's length, in minutes.
    pub(crate) default_minutes: u32,
    /// A new event's alarm, in minutes before; `None` for no alarm.
    pub(crate) default_alarm: Option<u32>,
    pub(crate) show_declined: bool,
    /// Occurrences deleted as a guest (#815).
    pub(crate) dropped: Vec<Dropped>,
    /// Events that have ended drawn faded, like declined ones (#760).
    pub(crate) dim_past: bool,
    pub(crate) reminders: Reminders,
    /// Where a new event goes, by calendar UID.
    pub(crate) default_calendar: String,
    /// Calendars hidden from the views, by UID.
    pub(crate) hidden: Vec<String>,
    /// The calendars and task lists on this computer left out altogether,
    /// by UID: EDS's own Personal ones can't be deleted (#800).
    pub(crate) left_out: Vec<String>,
    /// The names given to calendars and task lists here, by UID, in place
    /// of their own, which their servers keep (#878).
    pub(crate) aliases: std::collections::BTreeMap<String, String>,
    /// Accounts set up in more than one place, and which one shows (#845).
    pub(crate) duplicates: Vec<super::twins::Choice>,
    /// The height of an hour in the day and week views, in pixels.
    pub(crate) hour_height: f64,
    /// Whether the day panel shows on the right of the window.
    pub(crate) day_panel: bool,
    /// Whether the task panel shows there instead (#783).
    pub(crate) task_panel: bool,
    /// The task list it shows, by UID; empty for all of them.
    pub(crate) task_list: String,
    /// Task lists hidden from the task panel, by UID: apart from `hidden`,
    /// since one EDS source can hold a calendar and a task list.
    pub(crate) hidden_tasks: Vec<String>,
    /// Whether the views show the tasks due on their days too (#783).
    pub(crate) calendar_tasks: bool,
    /// Whether they show completed tasks as well.
    pub(crate) calendar_done_tasks: bool,
    /// Whether an open task overdue shows on today rather than its day.
    pub(crate) overdue_today: bool,
    /// The width of whichever shows, in pixels.
    pub(crate) day_panel_width: i32,
    /// Whether the day panel shows the day's hours above Coming Up (#773).
    pub(crate) day_panel_hours: bool,
    /// The days Coming Up looks ahead, after the day shown (#773).
    pub(crate) coming_up_days: u32,
}

/// The look-aheads Settings offers for Coming Up, in days.
pub(crate) const COMING_UP_DAYS: [u32; 5] = [7, 14, 30, 60, 90];

impl Default for CalendarPrefs {
    fn default() -> Self {
        CalendarPrefs {
            view: View::Week,
            week_start: WeekStart::System,
            week_numbers: false,
            work_start: 8,
            work_end: 18,
            work_week: false,
            default_minutes: 60,
            default_alarm: Some(15),
            show_declined: true,
            dropped: Vec::new(),
            dim_past: true,
            reminders: Reminders::Automatic,
            default_calendar: String::new(),
            hidden: Vec::new(),
            left_out: Vec::new(),
            aliases: Default::default(),
            duplicates: Vec::new(),
            hour_height: 48.0,
            day_panel: false,
            task_panel: false,
            task_list: String::new(),
            hidden_tasks: Vec::new(),
            calendar_tasks: false,
            calendar_done_tasks: false,
            overdue_today: true,
            day_panel_width: 320,
            day_panel_hours: true,
            coming_up_days: 7,
        }
    }
}

fn path() -> Option<std::path::PathBuf> {
    crate::config::config_file("calendar.toml")
}

impl CalendarPrefs {
    pub(crate) fn load() -> CalendarPrefs {
        let mut p: CalendarPrefs = crate::config::read_toml(path()).unwrap_or_default();
        p.work_start = p.work_start.min(23);
        p.work_end = p.work_end.clamp(p.work_start + 1, 24);
        p.default_minutes = p.default_minutes.clamp(5, 24 * 60);
        p.hour_height = p.hour_height.clamp(24.0, 160.0);
        p.coming_up_days = p.coming_up_days.clamp(1, 366);
        p
    }

    /// Whether the views show `occ`: not a meeting declined, unless they
    /// keep those, nor one deleted as a guest.
    pub(crate) fn shows(&self, occ: &Occ, me: &[String]) -> bool {
        (self.show_declined || occ.comp.my_status(me) != Some("DECLINED"))
            && !self.dropped.iter().any(|d| d.covers(occ))
    }

    /// Call the calendar `uid` `alias` here, or by its `own` name again when
    /// that is blank or the same.
    pub(crate) fn set_alias(&mut self, uid: &str, own: &str, alias: &str) {
        let alias = alias.trim();
        if alias.is_empty() || alias == own {
            self.aliases.remove(uid);
        } else {
            self.aliases.insert(uid.to_string(), alias.to_string());
        }
    }

    /// The panel docked on the window's right.
    pub(crate) fn side_panel(&self) -> Option<SidePanel> {
        if self.task_panel {
            Some(SidePanel::Tasks)
        } else {
            self.day_panel.then_some(SidePanel::Day)
        }
    }

    pub(crate) fn set_side_panel(&mut self, panel: Option<SidePanel>) {
        self.day_panel = panel == Some(SidePanel::Day);
        self.task_panel = panel == Some(SidePanel::Tasks);
    }

    /// Change what is on disk now: the page, the panels and Settings each
    /// keep settings of their own in the same file.
    pub(crate) fn update(f: impl FnOnce(&mut CalendarPrefs)) {
        let mut p = CalendarPrefs::load();
        f(&mut p);
        p.save();
    }

    pub(crate) fn save(&self) {
        crate::config::save_private_toml(path(), self, "calendar.toml", true);
    }
}

/// The locale's first day of the week, as GTK's own calendar reads it.
pub(crate) fn system_week_start() -> Weekday {
    static FIRST: std::sync::OnceLock<Weekday> = std::sync::OnceLock::new();
    *FIRST.get_or_init(|| {
        // glibc's _NL_TIME_FIRST_WEEKDAY: 1 is Sunday. Its week begins on
        // _NL_TIME_WEEK_1STDAY, which every glibc locale sets to a Sunday.
        const NL_TIME_FIRST_WEEKDAY: libc::nl_item = 0x20068;
        // SAFETY: nl_langinfo returns a pointer into the locale's static
        // data, valid until the locale changes; only its first byte is read.
        let first = unsafe {
            let p = libc::nl_langinfo(NL_TIME_FIRST_WEEKDAY);
            if p.is_null() {
                2
            } else {
                *p as u8
            }
        };
        match first {
            1 => Weekday::Sun,
            7 => Weekday::Sat,
            _ => Weekday::Mon,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::model::Book;
    use crate::calendar::time::Zones;

    /// A meeting the user's Google address was invited to, daily for four
    /// days from 18 December 2026, 15:00 UTC.
    fn occs() -> Vec<Occ> {
        let text = "BEGIN:VEVENT\nUID:m\nDTSTART:20261218T150000Z\nDTEND:20261218T153000Z\n\
                    RRULE:FREQ=DAILY;COUNT=4\nORGANIZER:mailto:a@icloud.com\n\
                    ATTENDEE;PARTSTAT=DECLINED:mailto:b@gmail.com\nEND:VEVENT\n";
        let mut zones = Zones::default();
        let book = Book::read(&[text.to_string()], &mut zones);
        let mut out = book.occurrences("c", &mut zones, 1_796_083_200, 1_798_761_600);
        out.sort_by_key(|o| o.start);
        out
    }

    #[test]
    fn an_occurrence_deleted_as_a_guest_is_hidden_even_with_declined_shown() {
        let o = occs();
        let me = ["b@gmail.com".to_string()];
        let mut p = CalendarPrefs::default();
        assert!(o.iter().all(|x| p.shows(x, &me)));
        p.dropped.push(Dropped {
            calendar: "c".into(),
            uid: "m".into(),
            rid: o[1].key.rid.clone(),
            following: false,
            from: o[1].start,
        });
        let shown: Vec<bool> = o.iter().map(|x| p.shows(x, &me)).collect();
        assert_eq!(shown, [true, false, true, true]);
        p.dropped[0].following = true;
        let shown: Vec<bool> = o.iter().map(|x| p.shows(x, &me)).collect();
        assert_eq!(shown, [true, false, false, false]);
        p.dropped.clear();
        p.show_declined = false;
        assert!(o.iter().all(|x| !p.shows(x, &me)));
    }
}
