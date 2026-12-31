//! What Holo Mode (`ui::holo`) shows of the calendar: the days, weeks, months
//! or years around the one in view as sheets, slips and tiles, what is to come
//! deeper in, and the view itself, header included, on the sheet in front.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use adw::prelude::*;
use chrono::{Datelike, Duration, NaiveDate, Timelike, Weekday};
use gtk::{gdk, glib};

use super::beside::Events;
use super::ctx::{self, add_months, fmt, long_day, month_of, month_year, week_number, week_of, Act};
use super::{CalendarInput, CalendarOutput, CalendarPage};
use crate::calendar::model::Occ;
use crate::calendar::prefs::View;
use crate::calendar::time::{day_start, local_wall, Zones};
use crate::i18n::{i18n, i18n_f, ni18n_f};
use crate::ui::context_menu::MenuEntry;
use crate::ui::holo::{key_of, mark_of, ActionGroup, Beside, Day, Event, Key, Leaf, Lives, Marks, Page, Period, Shape, Shelved};
use crate::ui::reader_swap::ReaderSwap;

/// How wide the calendar's sheets get.
const WIDE: f32 = 1240.0;
/// How many the list goes past the one in view, once that is far off.
const BEYOND: i32 = 6;

pub(super) struct Staged {
    pub(super) swap: ReaderSwap,
    /// What there is on it, one under the other, for beside it.
    pub(super) events: Events,
    /// Where the view is otherwise.
    home: gtk::Box,
    input: relm4::Sender<CalendarInput>,
    /// In its header, of no use on a sheet.
    beside: Vec<gtk::Widget>,
    views: gtk::Stack,
    toggle: adw::ToggleGroup,
    /// The segment for the list while the view is on a sheet: the events are
    /// beside that already.
    list: RefCell<Option<adw::Toggle>>,
    /// The view and the time it was last filled for.
    filled: Cell<Option<(View, NaiveDate)>>,
    /// The number of the sheet in front, and how far the numbers of the view
    /// are off from those that its days, weeks, months or years have.
    sheet: Cell<(i32, i32)>,
    /// Goes up as the events do or their looks change, and what a sheet says
    /// with them.
    edition: Cell<u64>,
    /// The stage has yet to hear of it.
    news: Cell<bool>,
    /// The calendars' own, kept for as long as an edition.
    zones: RefCell<HashMap<String, Zones>>,
}

impl Staged {
    /// Make `pane` one that can be taken along.
    pub(super) fn new(home: &gtk::Box, pane: &adw::ToolbarView, (views, toggle): (&gtk::Stack, &adw::ToggleGroup), beside: Vec<gtk::Widget>, events: Events, input: relm4::Sender<CalendarInput>) -> Self {
        let swap = ReaderSwap::new();
        swap.host().set_hexpand(true);
        swap.set_pane(pane);
        home.append(swap.host());
        Self {
            swap,
            events,
            home: home.clone(),
            input,
            beside,
            views: views.clone(),
            toggle: toggle.clone(),
            list: RefCell::default(),
            filled: Cell::default(),
            sheet: Cell::default(),
            edition: Cell::default(),
            news: Cell::default(),
            zones: RefCell::default(),
        }
    }

    /// The view is on a sheet of the stage's.
    fn on(&self) -> bool {
        self.swap.host().parent().as_ref() != Some(self.home.upcast_ref())
    }
}

/// How many to each side of today are listed, whatever is in them.
fn reach(view: View) -> i32 {
    match view {
        View::Day => 120,
        View::Week => 78,
        View::Month | View::Agenda => 48,
        View::Year => 10,
    }
}

/// The first day of what `view` shows around `day`.
fn begins(view: View, day: NaiveDate, week: Weekday) -> NaiveDate {
    match view {
        View::Day => day,
        View::Week => week_of(day, week),
        View::Month | View::Agenda => month_of(day),
        View::Year => month_of(day).with_month(1).unwrap_or(day),
    }
}

/// The first day of the one `n` on from that of `first`.
fn further(view: View, first: NaiveDate, n: i32) -> NaiveDate {
    match view {
        View::Day => first + Duration::days(i64::from(n)),
        View::Week => first + Duration::days(7 * i64::from(n)),
        View::Month | View::Agenda => add_months(first, n),
        View::Year => add_months(first, 12 * n),
    }
}

/// How many on from that of `from` the one of `to` is, both first days.
fn between(view: View, from: NaiveDate, to: NaiveDate) -> i32 {
    let months = (to.year() - from.year()) * 12 + to.month0() as i32 - from.month0() as i32;
    let days = (to - from).num_days();
    match view {
        View::Day => days as i32,
        View::Week => days.div_euclid(7) as i32,
        View::Month | View::Agenda => months,
        View::Year => to.year() - from.year(),
    }
}

/// Which one it is that begins with `first`, of all there are of its kind.
fn number(view: View, first: NaiveDate) -> i32 {
    let some = NaiveDate::from_ymd_opt(2001, 1, 1).unwrap_or_default();
    between(view, begins(view, some, first.weekday()), first)
}

/// The sheet in front, `was` its number and what they were off by, once it is
/// for the `now`th of its kind. Those of another view go on from it: the
/// sheets stay the same ones, and only what is on them changes.
fn sheet(was: (i32, i32), now: i32, same_view: bool) -> (i32, i32) {
    let (front, off) = was;
    if same_view { (now - off, off) } else { (front, now - front) }
}

/// From the first listed to the last, counted from today's.
fn listed(view: View, open: i32) -> (i32, i32) {
    let reach = reach(view);
    ((-reach).min(open - BEYOND), reach.max(open + BEYOND))
}

/// When in `day` something is that goes from `start` to `end`, in hours.
fn hours(day: NaiveDate, start: i64, end: i64) -> (f32, f32) {
    let of = |unix: i64, before: f32, after: f32| {
        let at = local_wall(unix);
        match at.date().cmp(&day) {
            std::cmp::Ordering::Less => before,
            std::cmp::Ordering::Equal => at.num_seconds_from_midnight() as f32 / 3600.0,
            std::cmp::Ordering::Greater => after,
        }
    };
    (of(start, 0.0, 0.0), of(end, 0.0, 24.0))
}

fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

fn time_of(occ: &Occ) -> String {
    if occ.all_day {
        return i18n("All day");
    }
    let t = crate::datefmt::time;
    if occ.end > occ.start && occ.first_day == occ.last_day {
        format!("{} – {}", t(occ.start), t(occ.end))
    } else {
        t(occ.start)
    }
}

impl CalendarPage {
    fn shows(&self) -> Option<(View, NaiveDate)> {
        Some((self.view, self.first_of(self.anchor)))
    }

    /// The view is about to show another time, or itself another way: on its
    /// sheet it does so as one.
    pub(super) fn hold(&self) {
        if self.staged.on() && self.staged.filled.get() != self.shows() {
            self.staged.swap.freeze();
        }
    }

    /// It is about to be filled.
    pub(super) fn on_fill(&self) {
        self.hold();
        let staged = &self.staged;
        staged.news.set(true);
        let now = self.shows();
        let was = staged.filled.replace(now);
        if let Some((view, first)) = now {
            let same = was.is_none_or(|(before, _)| before == view);
            staged.sheet.set(sheet(staged.sheet.get(), number(view, first), same));
        }
        if was == now {
            // The same is filled again for something in it.
            staged.edition.set(staged.edition.get() + 1);
            staged.zones.borrow_mut().clear();
        }
    }

    /// The stage is to be told, if the view is on it.
    pub(super) fn tell_stage(&self, sender: &relm4::ComponentSender<Self>) {
        if self.staged.news.take() && self.staged.on() {
            let _ = sender.output(CalendarOutput::Restaged);
        }
    }

    fn first_of(&self, day: NaiveDate) -> NaiveDate {
        let work = self.view == View::Week && self.prefs.work_week;
        let week = if work { Weekday::Mon } else { self.ctx.borrow().week_start };
        begins(self.view, day, week)
    }

    /// Where the one in view is, counted from today's.
    fn open(&self) -> i32 {
        between(self.view, self.first_of(today()), self.first_of(self.anchor))
    }

    fn first_at(&self, index: usize) -> Option<NaiveDate> {
        let (from, to) = listed(self.view, self.open());
        let n = from + i32::try_from(index).ok()?;
        (n <= to).then(|| further(self.view, self.first_of(today()), n))
    }

    /// The days a sheet has that begins with `first`: all there are of its
    /// weeks for a month.
    fn days_from(&self, first: NaiveDate) -> Vec<NaiveDate> {
        match self.view {
            View::Day => vec![first],
            View::Week => ctx::days(first, if self.prefs.work_week { 5 } else { 7 }),
            View::Month | View::Agenda => {
                let (from, weeks) = super::month::MonthGrid::span(first, self.ctx.borrow().week_start);
                ctx::days(from, weeks as i64 * 7)
            }
            View::Year => ctx::days(first, (further(self.view, first, 1) - first).num_days()),
        }
    }

    /// The first day of the one in view, and all that its sheet has.
    pub(super) fn days_in_view(&self) -> (NaiveDate, Vec<NaiveDate>) {
        let first = self.first_of(self.anchor);
        (first, self.days_from(first))
    }

    /// Whether `view` can be picked where the page is.
    pub(super) fn has_view(&self, view: View) -> bool {
        view != View::Agenda || self.staged.list.borrow().is_none()
    }

    /// On a sheet there is no list to pick, and whoever had it has the month
    /// there. The window has it again, unless another was picked meanwhile.
    pub(super) fn on_staged(&mut self, on: bool) {
        if on != self.staged.list.borrow().is_none() {
            return;
        }
        let toggle = self.staged.toggle.clone();
        if on {
            if self.view == View::Agenda {
                self.view = View::Month;
                self.show_view();
            }
            let list = toggle.toggle_by_name("agenda");
            if let Some(list) = &list {
                toggle.remove(list);
            }
            self.staged.list.replace(list);
        } else {
            if let Some(list) = self.staged.list.take() {
                toggle.add(list);
            }
            if self.view != self.prefs.view {
                self.view = self.prefs.view;
                self.show_view();
            }
        }
    }

    /// The events are to be beside the sheet, which they are not of what a
    /// search found.
    pub(super) fn bring_beside(&self) {
        if !self.search.is_empty() {
            let entry = self.parts.search_bar.child().and_then(|c| c.first_child());
            if let Some(entry) = entry.and_downcast::<gtk::SearchEntry>() {
                entry.set_text("");
            }
        }
    }

    /// What there is from `first` to `last`, as the view lists it.
    fn events(&self, first: NaiveDate, last: NaiveDate) -> Vec<Occ> {
        let (from, to) = (day_start(first), day_start(last + Duration::days(1)));
        let mut zones = self.staged.zones.borrow_mut();
        let mut out = Vec::new();
        for (uid, l) in self.loaded.iter().filter(|(uid, _)| !self.hidden.contains(*uid)) {
            let zones = zones.entry(uid.clone()).or_insert_with(|| l.zones.clone());
            out.extend(l.book.occurrences(uid, zones, from, to));
        }
        self.in_order(out, from, to)
    }

    fn drawn(&self, occ: &Occ, day: NaiveDate) -> Event {
        let ctx = self.ctx.borrow();
        let mut color: gdk::RGBA = ctx.color(occ).into();
        if ctx.standing(occ).faded() || ctx.past(occ) {
            color.set_alpha(0.5);
        }
        let what = occ.comp.summary.trim();
        Event {
            color,
            hours: (!occ.all_day).then(|| hours(day, occ.start, occ.end)),
            when: time_of(occ),
            what: if what.is_empty() { i18n("Untitled") } else { what.to_string() },
        }
    }

    fn page_of(&self, first: NaiveDate) -> Page {
        let dates = self.days_from(first);
        let last = dates.last().copied().unwrap_or(first);
        let occs = self.events(first.min(dates[0]), last);
        let mut on: BTreeMap<NaiveDate, Vec<Event>> = BTreeMap::new();
        // A month has days of others at its ends, which it says nothing of.
        let within = |d: NaiveDate| !matches!(self.view, View::Month | View::Agenda) || month_of(d) == first;
        let (mut count, mut named) = (0u32, Vec::new());
        for occ in &occs {
            let (from, to) = (occ.first_day.max(dates[0]), occ.last_day.min(last));
            let of = ctx::days(from, (to - from).num_days() + 1);
            if of.iter().any(|d| within(*d)) {
                count += 1;
                // What comes back every day is said once.
                let name = occ.comp.summary.trim();
                if named.len() < 3 && !name.is_empty() && !named.contains(&name) {
                    named.push(name);
                }
            }
            for day in of {
                on.entry(day).or_default().push(self.drawn(occ, day));
            }
        }
        let now = today();
        let days: Vec<Day> = dates
            .iter()
            .map(|d| Day { date: *d, today: *d == now, inside: within(*d), events: on.remove(d).unwrap_or_default() })
            .collect();
        let (shape, heads) = match self.view {
            View::Day => (Shape::Day, vec![ctx::weekday_short(first)]),
            View::Week => (Shape::Week, dates.iter().map(|d| ctx::weekday_short(*d)).collect()),
            View::Month | View::Agenda => (Shape::Month, dates.iter().take(7).map(|d| ctx::weekday_short(*d)).collect()),
            View::Year => (Shape::Year, (0..12).map(|m| ctx::month_name(add_months(first, m))).collect()),
        };
        let badge = match self.view {
            View::Day => [ctx::weekday_short(first), first.day().to_string()],
            View::Week => [fmt(first, "%b"), first.day().to_string()],
            View::Month | View::Agenda => [first.year().to_string(), fmt(first, "%b")],
            View::Year => [String::new(), first.year().to_string()],
        };
        let short = match self.view {
            View::Day => name_of_week(first),
            View::Week => week_name(first),
            _ => String::new(),
        };
        let empty = i18n("No Events");
        Page {
            subject: self.title_of(first, last),
            sender: match count {
                0 => empty.clone(),
                n => ni18n_f("{n} Event", "{n} Events", n, &[("n", &n.to_string())]),
            },
            begins: named.join("  ·  "),
            short,
            leaf: Leaf::Period(Rc::new(Period {
                shape,
                days,
                heads,
                badge,
                empty,
                accent: adw::StyleManager::default().accent_color_rgba(),
            })),
            ..Page::default()
        }
    }

    /// A sheet's name, which the view's own title is too short for where
    /// there are many of them.
    pub(super) fn title_of(&self, first: NaiveDate, last: NaiveDate) -> String {
        match self.view {
            View::Day => long_day(first),
            View::Week => {
                let t = |d: NaiveDate| crate::datefmt::day_month(ctx::noon(d));
                format!("{} – {}", t(first), t(last))
            }
            View::Month | View::Agenda => month_year(first),
            View::Year => first.year().to_string(),
        }
    }
}

/// The week that begins with `first` is numbered by its Thursday, or one that
/// begins on a Sunday would have the number of the week before.
fn week_name(first: NaiveDate) -> String {
    let thursday = first + Duration::days(i64::from((3 + 7 - first.weekday().num_days_from_monday()) % 7));
    name_of_week(thursday)
}

fn name_of_week(day: NaiveDate) -> String {
    i18n_f("Week {n}", &[("n", &week_number(day).to_string())])
}

impl Shelved for CalendarPage {
    fn lives(&self) -> Lives {
        Lives {
            swap: self.staged.swap.clone(),
            home: self.staged.home.clone(),
            most: WIDE,
            // Of whichever view is picked by then.
            words: [i18n("Next"), i18n("Previous")],
            actions: i18n("Show calendar actions"),
            wall: false,
            cards: false,
            beside: Some(Beside {
                pane: self.staged.events.root.clone().upcast(),
                name: i18n("Events"),
                bring: {
                    let input = self.staged.input.clone();
                    Rc::new(move || {
                        let _ = input.send(CalendarInput::BringBeside);
                    })
                },
            }),
            rows: Rc::new(|_| Vec::new()),
            cuts: vec![self.staged.swap.host().clone().upcast::<gtk::Widget>().downgrade()],
        }
    }

    fn has_beside(&self) -> bool {
        self.search.is_empty()
    }

    fn staged(&self, on: bool, _seen: bool) {
        for w in &self.staged.beside {
            w.set_visible(!on);
        }
        let _ = self.staged.input.send(CalendarInput::Staged(on));
        // Its keys come before the mail's there too.
        let views = self.staged.views.clone();
        glib::idle_add_local_once(move || {
            views.grab_focus();
        });
    }

    fn count(&self) -> usize {
        if !self.search.is_empty() {
            return 0;
        }
        let (from, to) = listed(self.view, self.open());
        (to - from + 1).max(0) as usize
    }

    fn front(&self) -> Option<usize> {
        let open = self.open();
        self.search.is_empty().then(|| (open - listed(self.view, open).0) as usize)
    }

    fn key_at(&self, index: usize) -> Option<Key> {
        self.first_at(index).map(|first| key_of(("days", number(self.view, first) - self.staged.sheet.get().1)))
    }

    fn mark_at(&self, index: usize) -> u64 {
        // Of another view the same sheet has something else on it.
        mark_of((self.staged.edition.get(), today(), self.view as u8, self.first_at(index)))
    }

    fn page_at(&self, index: usize) -> Option<Page> {
        let mut page = self.page_of(self.first_at(index)?);
        page.marks = Marks { words: self.mark_at(index), ..Marks::default() };
        Some(page)
    }

    fn caption(&self) -> String {
        if !self.search.is_empty() {
            return String::new();
        }
        let first = self.first_of(self.anchor);
        match self.view {
            View::Day => name_of_week(first),
            View::Week => week_name(first),
            View::Month | View::Agenda => first.year().to_string(),
            View::Year => String::new(),
        }
    }

    /// What a search found is a sheet by itself.
    fn loose(&self) -> Option<(Key, Page)> {
        let empty = String::new();
        let period = Period {
            shape: Shape::List,
            days: Vec::new(),
            heads: Vec::new(),
            badge: Default::default(),
            empty,
            accent: gdk::RGBA::BLACK,
        };
        let page = Page { subject: self.title(), leaf: Leaf::Period(Rc::new(period)), ..Page::default() };
        (!self.search.is_empty()).then(|| (key_of(("days", "found")), page))
    }

    fn actions(&self) -> Vec<ActionGroup> {
        let entry = |name: String, icon: &str, message: fn() -> CalendarInput| {
            let input = self.staged.input.clone();
            MenuEntry::new(name, move || {
                let _ = input.send(message());
            })
            .icon(icon)
        };
        let view = |name: String, view: View| {
            let input = self.staged.input.clone();
            let entry = MenuEntry::new(name, move || {
                let _ = input.send(CalendarInput::View(view));
            });
            if self.view == view { entry.icon("object-select-symbolic") } else { entry }
        };
        let group = |closes: bool, entries: Vec<MenuEntry>| ActionGroup { closes, entries };
        vec![
            group(true, vec![entry(i18n("New Event…"), "list-add-symbolic", || CalendarInput::NewEvent)]),
            group(true, vec![entry(i18n("Go to Today"), "x-office-calendar-symbolic", || CalendarInput::Today)]),
            group(
                false,
                vec![
                    view(i18n("Day"), View::Day),
                    view(i18n("Week"), View::Week),
                    view(i18n("Month"), View::Month),
                    view(i18n("Year"), View::Year),
                ],
            ),
            group(false, vec![entry(i18n("Refresh"), "view-refresh-symbolic", || CalendarInput::Reload)]),
        ]
    }

    fn menu(&self, index: usize) -> Vec<Vec<MenuEntry>> {
        let Some(day) = self.day_at(index) else { return Vec::new() };
        let entry = |name: String, icon: &str, message: Rc<dyn Fn() -> CalendarInput>| {
            let input = self.staged.input.clone();
            MenuEntry::new(name, move || {
                let _ = input.send(message());
            })
            .icon(icon)
        };
        let new = entry(i18n("New Event…"), "list-add-symbolic", Rc::new(move || CalendarInput::NewEventOn(day)));
        let today = entry(i18n("Go to Today"), "x-office-calendar-symbolic", Rc::new(|| CalendarInput::Today));
        vec![vec![new], vec![today]]
    }

    fn pick(&self, index: usize) {
        if let Some(day) = self.day_at(index) {
            let _ = self.staged.input.send(CalendarInput::Act(Act::Show(day, None)));
        }
    }
}

impl CalendarPage {
    /// The day that stands for a sheet: today where that is on it.
    fn day_at(&self, index: usize) -> Option<NaiveDate> {
        let (first, now) = (self.first_at(index)?, today());
        Some(if self.first_of(now) == first { now } else { first })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn a_sheet_is_as_many_on_as_it_was_counted() {
        let now = d(2026, 12, 31);
        for view in [View::Day, View::Week, View::Month, View::Year, View::Agenda] {
            let first = begins(view, now, Weekday::Mon);
            for n in [-70, -13, -1, 0, 1, 12, 70] {
                let there = further(view, first, n);
                assert_eq!(between(view, first, there), n, "{view:?} {n}");
                assert_eq!(begins(view, there, Weekday::Mon), there, "{view:?} {n}");
            }
        }
    }

    #[test]
    fn another_view_goes_on_from_the_sheet_in_front() {
        let now = d(2026, 12, 31);
        let of = |view, day| number(view, begins(view, day, Weekday::Sun));
        for view in [View::Day, View::Week, View::Month, View::Year] {
            assert_eq!(of(view, further(view, now, 3)) - of(view, now), 3, "{view:?}");
        }
        let day = sheet((0, 0), of(View::Day, now), true);
        let week = sheet(day, of(View::Week, now), false);
        assert_eq!(week.0, day.0);
        // Two weeks on it is the second behind that.
        let on = sheet(week, of(View::Week, now + Duration::days(14)), true);
        assert_eq!(on.0, week.0 + 2);
        assert_eq!(sheet(on, of(View::Day, now), false).0, on.0);
    }

    #[test]
    fn one_far_off_has_others_around_it() {
        assert_eq!(listed(View::Year, 0), (-10, 10));
        assert_eq!(listed(View::Year, 9), (-10, 15));
        assert_eq!(listed(View::Year, -40), (-46, 10));
    }

    #[test]
    fn a_night_is_split_at_midnight() {
        let at = |day: u32, h: u32| crate::calendar::time::local_unix(d(2026, 6, day).and_hms_opt(h, 30, 0).unwrap());
        let (start, end) = (at(3, 22), at(5, 6));
        assert_eq!(hours(d(2026, 6, 3), start, end), (22.5, 24.0));
        assert_eq!(hours(d(2026, 6, 4), start, end), (0.0, 24.0));
        assert_eq!(hours(d(2026, 6, 5), start, end), (0.0, 6.5));
    }

    #[test]
    fn a_week_has_the_number_of_most_of_its_days() {
        assert_eq!(week_name(d(2026, 12, 27)), name_of_week(d(2026, 12, 31)));
        assert_eq!(week_name(d(2026, 12, 28)), name_of_week(d(2026, 12, 31)));
        assert_eq!(week_name(d(2026, 12, 26)), name_of_week(d(2026, 12, 31)));
        assert_eq!(week_name(d(2027, 1, 3)), name_of_week(d(2027, 1, 7)));
    }
}
