//! Settings → Calendars (#715): the calendar on or off, the accounts its
//! calendars come from and CalDAV accounts of its own, the day panel, the shape of the week and the working day, what a new event
//! starts with, and declined meetings and reminders. Saved to
//! `calendar.toml`, which the calendar reads; the switch for the whole
//! calendar is in `privacy.toml`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;

use crate::calendar::prefs::{CalendarPrefs, Reminders, WeekStart, COMING_UP_DAYS};
use crate::i18n::{i18n, i18n_c, ni18n_f};
use crate::ui::calendar_item::{alarm_label, ALARMS};

mod accounts;
mod online;

pub(crate) use accounts::Accounts;

const LENGTHS: [u32; 6] = [15, 30, 45, 60, 90, 120];

fn length_label(m: u32) -> String {
    if m.is_multiple_of(60) {
        let h = m / 60;
        ni18n_f("{n} hour", "{n} hours", h, &[("n", &h.to_string())])
    } else if m > 60 {
        crate::i18n::i18n_f(
            "{n} hours",
            &[("n", &format!("{:.1}", f64::from(m) / 60.0))],
        )
    } else {
        ni18n_f("{n} minute", "{n} minutes", m, &[("n", &m.to_string())])
    }
}

fn combo(title: &str, labels: &[String], selected: usize) -> adw::ComboRow {
    let row = adw::ComboRow::new();
    row.set_title(title);
    let l: Vec<&str> = labels.iter().map(String::as_str).collect();
    row.set_model(Some(&gtk::StringList::new(&l)));
    row.set_selected(selected as u32);
    row
}

/// Have New Events' Calendar `row` offer the calendars that take events,
/// the chosen one picked; the call it answers reads them again. They come
/// from EDS, which can take a moment.
fn calendar_choice(row: &adw::ComboRow, changed: Rc<dyn Fn(CalendarPrefs)>) -> Rc<dyn Fn()> {
    let uids: Rc<RefCell<Vec<String>>> = Rc::default();
    let filling = Rc::new(Cell::new(false));
    {
        let (uids, filling) = (uids.clone(), filling.clone());
        row.connect_selected_notify(move |r| {
            if filling.get() {
                return;
            }
            if let Some(uid) = uids.borrow().get(r.selected() as usize).cloned() {
                let mut p = CalendarPrefs::load();
                p.default_calendar = uid;
                p.save();
                changed(p);
            }
        });
    }
    row.set_factory(Some(&crate::ui::contacts_page::book_label_factory(true)));
    row.set_list_factory(Some(&crate::ui::contacts_page::book_label_factory(false)));
    let row = row.clone();
    Rc::new(move || {
        let (row, uids, filling) = (row.clone(), uids.clone(), filling.clone());
        gtk::glib::spawn_future_local(async move {
            let list = gtk::gio::spawn_blocking(|| {
                let backend = crate::calendar::store::backend();
                let mail = crate::config::load().unwrap_or_default();
                let names = crate::calendar::AccountNames::of(&mail);
                crate::calendar::store::calendars(backend, names).unwrap_or_default()
            })
            .await
            .unwrap_or_default();
            let list: Vec<_> = list
                .into_iter()
                .filter(|c| c.writable && !c.tasks)
                .collect();
            let names: Vec<String> = list.iter().map(|c| c.full_name()).collect();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let chosen = CalendarPrefs::load().default_calendar;
            filling.set(true);
            row.set_model(Some(&gtk::StringList::new(&names)));
            row.set_selected(list.iter().position(|c| c.uid == chosen).unwrap_or(0) as u32);
            filling.set(false);
            row.set_sensitive(!list.is_empty());
            *uids.borrow_mut() = list.into_iter().map(|c| c.uid).collect();
        });
    })
}

/// What Settings gets told by the page.
pub(crate) struct Hooks {
    /// The calendar's switch changed.
    pub(crate) switched: Box<dyn Fn(bool)>,
    /// The settings after a change, saved.
    pub(crate) changed: Box<dyn Fn(CalendarPrefs)>,
    /// An account's page is up (or gone), holding a form or not.
    pub(crate) page_open: Box<dyn Fn(bool, bool)>,
    /// A CalDAV account was added, changed or removed.
    pub(crate) accounts_changed: Box<dyn Fn()>,
    /// The calendars hidden now, saved.
    pub(crate) hidden: Box<dyn Fn(Vec<String>)>,
}

/// Tasks in the views (#783): whether they show, and which.
fn tasks_group(prefs: &CalendarPrefs, update: &Rc<impl Fn(&dyn Fn(&mut CalendarPrefs)) + 'static>) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::new();
    group.set_title(&i18n("Tasks"));
    let switch = |title: String, on: bool, set: fn(&mut CalendarPrefs, bool)| {
        let row = adw::SwitchRow::new();
        row.set_title(&title);
        row.set_active(on);
        let u = update.clone();
        row.connect_active_notify(move |r| {
            let on = r.is_active();
            u(&|p| set(p, on));
        });
        group.add(&row);
        row
    };
    let shown = switch(i18n("Show tasks in the calendar"), prefs.calendar_tasks, |p, on| p.calendar_tasks = on);
    shown.set_subtitle(&i18n("Each task with a due date, on its day beside the events."));
    let done = switch(i18n("Show completed tasks"), prefs.calendar_done_tasks, |p, on| p.calendar_done_tasks = on);
    let late = switch(i18n("Show overdue tasks on today"), prefs.overdue_today, |p, on| p.overdue_today = on);
    // Greyed out, a row says why, as Settings → Sidebar's do.
    let sync = move |on: bool| {
        let tip = (!on).then(|| i18n("Disabled when tasks are not shown in the calendar"));
        for row in [&done, &late] {
            row.set_sensitive(on);
            row.set_tooltip_text(tip.as_deref());
        }
    };
    sync(prefs.calendar_tasks);
    shown.connect_active_notify(move |r| sync(r.is_active()));
    group
}

/// The page, its accounts' handle and the calendar's switch (Settings →
/// Sidebar → Footer shows it too). `on` is whether the calendar is
/// switched on.
pub(crate) fn build(on: bool, hooks: Hooks) -> (gtk::Widget, Accounts, adw::SwitchRow) {
    let Hooks {
        switched,
        changed,
        page_open,
        accounts_changed,
        hidden,
    } = hooks;
    let changed: Rc<dyn Fn(CalendarPrefs)> = Rc::from(changed);
    let page = adw::PreferencesPage::new();
    let master = adw::PreferencesGroup::new();
    let enabled = adw::SwitchRow::new();
    enabled.set_title(&i18n("Calendars"));
    enabled.set_subtitle(&i18n(
        "Off removes it from the sidebar and stops its reminders.",
    ));
    enabled.set_active(on);
    master.add(&enabled);
    page.add(&master);
    // New events' calendar, filled again when the calendars change.
    let cal_row = adw::ComboRow::new();
    cal_row.set_title(&i18n("Calendar"));
    cal_row.set_sensitive(false);
    let fill_calendars = calendar_choice(&cal_row, changed.clone());
    fill_calendars();
    let accounts_changed: Box<dyn Fn()> = Box::new(move || {
        accounts_changed();
        fill_calendars();
    });
    let (handle, [servers, suggested], root) = Accounts::new(
        &page,
        accounts::Calls {
            page_open,
            changed: accounts_changed,
            hidden,
        },
    );
    page.add(&servers);
    page.add(&suggested);
    let prefs = CalendarPrefs::load();
    // Each row changes one field of what is on disk now: the page keeps
    // its own layout (the view, hidden calendars) in the same file.
    let update = {
        let changed = changed.clone();
        move |f: &dyn Fn(&mut CalendarPrefs)| {
            let mut p = CalendarPrefs::load();
            f(&mut p);
            p.save();
            changed(p);
        }
    };
    let update = Rc::new(update);

    let look = adw::PreferencesGroup::new();
    look.set_title(&i18n("Appearance"));
    let past = adw::SwitchRow::new();
    past.set_title(&i18n("Dim past events"));
    past.set_active(prefs.dim_past);
    let u = update.clone();
    past.connect_active_notify(move |r| {
        let on = r.is_active();
        u(&|p| p.dim_past = on);
    });
    look.add(&past);
    page.add(&look);

    let tasks = tasks_group(&prefs, &update);
    page.add(&tasks);

    let panel = adw::PreferencesGroup::new();
    panel.set_title(&i18n("Day Panel"));
    let hours = adw::SwitchRow::new();
    hours.set_title(&i18n("Show the day's hours"));
    hours.set_active(prefs.day_panel_hours);
    let u = update.clone();
    hours.connect_active_notify(move |r| {
        let on = r.is_active();
        u(&|p| p.day_panel_hours = on);
    });
    panel.add(&hours);
    let spans: Vec<String> = COMING_UP_DAYS
        .iter()
        .map(|&d| {
            if d % 7 == 0 && d <= 28 {
                let w = d / 7;
                ni18n_f("{n} week", "{n} weeks", w, &[("n", &w.to_string())])
            } else {
                ni18n_f("{n} day", "{n} days", d, &[("n", &d.to_string())])
            }
        })
        .collect();
    let ahead = combo(
        &i18n("Coming Up shows"),
        &spans,
        COMING_UP_DAYS
            .iter()
            .position(|d| *d == prefs.coming_up_days)
            .unwrap_or(0),
    );
    let u = update.clone();
    ahead.connect_selected_notify(move |r| {
        let d = COMING_UP_DAYS[r.selected() as usize % COMING_UP_DAYS.len()];
        u(&|p| p.coming_up_days = d);
    });
    panel.add(&ahead);
    page.add(&panel);

    let week = adw::PreferencesGroup::new();
    week.set_title(&i18n("Week"));
    let starts = [
        WeekStart::System,
        WeekStart::Sunday,
        WeekStart::Monday,
        WeekStart::Saturday,
    ];
    let start_row = combo(
        &i18n("First day of the week"),
        &[
            i18n("As the system has it"),
            i18n("Sunday"),
            i18n("Monday"),
            i18n("Saturday"),
        ],
        starts
            .iter()
            .position(|s| *s == prefs.week_start)
            .unwrap_or(0),
    );
    let u = update.clone();
    start_row.connect_selected_notify(move |r| {
        let s = starts[r.selected() as usize % 4];
        u(&|p| p.week_start = s);
    });
    week.add(&start_row);
    let days_row = combo(
        &i18n("Week view shows"),
        &[i18n("All seven days"), i18n("Monday to Friday")],
        usize::from(prefs.work_week),
    );
    let u = update.clone();
    days_row.connect_selected_notify(move |r| {
        let on = r.selected() == 1;
        u(&|p| p.work_week = on);
    });
    week.add(&days_row);
    let numbers = adw::SwitchRow::new();
    numbers.set_title(&i18n("Show week numbers"));
    numbers.set_active(prefs.week_numbers);
    let u = update.clone();
    numbers.connect_active_notify(move |r| {
        let on = r.is_active();
        u(&|p| p.week_numbers = on);
    });
    week.add(&numbers);
    page.add(&week);

    let day = adw::PreferencesGroup::new();
    day.set_title(&i18n("Working Hours"));
    day.set_description(Some(&i18n(
        "Shaded outside them. Day and Week open scrolled to their start.",
    )));
    let hours: Vec<String> = (0..=24).map(crate::ui::calendar_page::hour_name).collect();
    let from = combo(&i18n_c("time range", "From"), &hours[..24], prefs.work_start as usize);
    let to = combo(
        &i18n_c("time range", "To"),
        &hours[1..],
        prefs.work_end.saturating_sub(1) as usize,
    );
    let u = update.clone();
    from.connect_selected_notify(move |r| {
        let h = r.selected();
        u(&|p| {
            p.work_start = h;
            p.work_end = p.work_end.max(h + 1);
        });
    });
    let u = update.clone();
    to.connect_selected_notify(move |r| {
        let h = r.selected() + 1;
        u(&|p| {
            p.work_end = h;
            p.work_start = p.work_start.min(h - 1);
        });
    });
    day.add(&from);
    day.add(&to);
    page.add(&day);

    let new = adw::PreferencesGroup::new();
    new.set_title(&i18n("New Events"));
    let lengths: Vec<String> = LENGTHS.iter().map(|m| length_label(*m)).collect();
    let length = combo(
        &i18n("Length"),
        &lengths,
        LENGTHS
            .iter()
            .position(|m| *m == prefs.default_minutes)
            .unwrap_or(3),
    );
    let u = update.clone();
    length.connect_selected_notify(move |r| {
        let m = LENGTHS[r.selected() as usize % LENGTHS.len()];
        u(&|p| p.default_minutes = m);
    });
    new.add(&length);
    let alerts: Vec<String> = ALARMS.iter().map(|a| alarm_label(*a)).collect();
    let alert = combo(
        &i18n("Alert"),
        &alerts,
        ALARMS
            .iter()
            .position(|a| *a == prefs.default_alarm)
            .unwrap_or(0),
    );
    let u = update.clone();
    alert.connect_selected_notify(move |r| {
        let a = ALARMS.get(r.selected() as usize).copied().flatten();
        u(&|p| p.default_alarm = a);
    });
    new.add(&alert);
    new.add(&cal_row);
    page.add(&new);

    let other = adw::PreferencesGroup::new();
    other.set_title(&i18n("Meetings and Reminders"));
    let declined = adw::SwitchRow::new();
    declined.set_title(&i18n("Show declined meetings"));
    declined.set_active(prefs.show_declined);
    let u = update.clone();
    declined.connect_active_notify(move |r| {
        let on = r.is_active();
        u(&|p| p.show_declined = on);
    });
    other.add(&declined);
    let kinds = [Reminders::Automatic, Reminders::Always, Reminders::Never];
    let reminders = combo(
        &i18n("Show reminders"),
        &[i18n("Automatic"), i18n("Always"), i18n("Never")],
        kinds
            .iter()
            .position(|k| *k == prefs.reminders)
            .unwrap_or(0),
    );
    reminders.set_subtitle(&i18n(
        "Automatic leaves them to the desktop where it shows them.",
    ));
    let u = update.clone();
    reminders.connect_selected_notify(move |r| {
        let k = kinds[r.selected() as usize % 3];
        u(&|p| p.reminders = k);
    });
    other.add(&reminders);
    page.add(&other);
    let meetings = online::group();
    page.add(&meetings);
    // The rest only matters with the calendar on.
    let groups = [servers, suggested, look, tasks, panel, week, day, new, other, meetings];
    for g in &groups {
        g.set_sensitive(on);
    }
    enabled.connect_active_notify(move |r| {
        for g in &groups {
            g.set_sensitive(r.is_active());
        }
        switched(r.is_active());
    });
    (root.upcast(), handle, enabled)
}
