//! The month view: the weeks of a month in rows, each day's events in it.
//! Events of a day or more are bars across their days; a timed event is a
//! line with its calendar's dot and its time. What doesn't fit becomes
//! "N more", which lists the day.

use std::cell::RefCell;
use std::rc::Rc;

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use gtk::prelude::*;
use gtk::{cairo, glib};

use super::ctx::{week_number, weekday_short, Act, Anchor, Shared};
use super::paint::{self, Font, Theme};
use crate::calendar::model::Occ;
use crate::calendar::time::{day_start, local_day, local_unix, local_wall};

const DAY_FONT: Font = Font::new(0.88).bold().tabular();
const EVENT_FONT: Font = Font::new(0.8);
const WEEKDAY_FONT: Font = Font::new(0.85).bold();

#[derive(Clone, Copy)]
struct MonthRows {
    day_height: f64,
    lane_height: f64,
}

impl MonthRows {
    fn measure(area: &gtk::DrawingArea) -> Self {
        let day = paint::measure(area, "28", DAY_FONT).1;
        let event = paint::measure(area, "Ag", EVENT_FONT.bold()).1
            .max(paint::measure(area, "Ag", EVENT_FONT).1);
        Self {
            day_height: (day + 10.0).max(26.0),
            lane_height: (event + 4.0).max(20.0),
        }
    }

    fn lane_top(self, lane: usize) -> f64 {
        self.day_height + lane as f64 * self.lane_height
    }

    fn lanes(self, cell_height: f64) -> usize {
        ((cell_height - self.day_height - 2.0) / self.lane_height).floor() as usize
    }
}

#[derive(Debug, Clone)]
struct Item {
    occ: usize,
    week: usize,
    first: usize,
    last: usize,
    lane: usize,
    /// Drawn as a bar (all-day or over several days) rather than a line.
    bar: bool,
}

#[derive(Debug, Clone)]
enum Drag {
    Pending { x: f64, y: f64, on: Option<usize> },
    Move { item: usize, days: i64 },
    Create { from: NaiveDate, to: NaiveDate },
}

struct Month {
    ctx: Shared,
    rows: MonthRows,
    // Use the painted bounds for picking, including on short weeks.
    numbers: Vec<cairo::Rectangle>,
    overflow: Vec<cairo::Rectangle>,
    month: NaiveDate,
    first: NaiveDate,
    weeks: usize,
    occs: Rc<Vec<Occ>>,
    items: Vec<Item>,
    drag: Option<Drag>,
    turn: Turn,
}

/// How far, in pixels, two fingers move on a touchpad before the month turns.
const SWIPE_TURN: f64 = 24.0;

/// What scrolling over the month adds up to. A wheel turns a month a notch. A
/// touchpad reports pixels, dozens of times in one swipe, so a swipe turns one
/// month however long it is, and the next turn takes another swipe.
#[derive(Default)]
struct Turn {
    sum: f64,
    swiped: bool,
}

impl Turn {
    /// The fingers were put down.
    fn begin(&mut self) {
        *self = Self::default();
    }

    /// The months to turn for a scroll of `dy`: 1, -1 or 0.
    fn scroll(&mut self, unit: gtk::gdk::ScrollUnit, dy: f64) -> i32 {
        let wheel = unit == gtk::gdk::ScrollUnit::Wheel;
        if !wheel && self.swiped {
            return 0;
        }
        self.sum += dy;
        if self.sum.abs() < if wheel { 1.0 } else { SWIPE_TURN } {
            return 0;
        }
        let step = self.sum.signum() as i32;
        self.sum = 0.0;
        self.swiped = !wheel;
        step
    }
}

#[derive(Clone)]
pub(crate) struct MonthGrid {
    pub(crate) root: gtk::Box,
    head: gtk::DrawingArea,
    body: gtk::DrawingArea,
    model: Rc<RefCell<Month>>,
    /// Set by the second press of a double click: the press's release
    /// ends the drag gesture too, and must not count as a click of its own
    /// (it would close the popover the double click just opened).
    double: Rc<std::cell::Cell<bool>>,
}

impl Month {
    fn left(&self) -> f64 {
        if self.ctx.borrow().week_numbers {
            34.0
        } else {
            0.0
        }
    }

    fn cell(&self, w: f64, h: f64) -> (f64, f64) {
        ((w - self.left()) / 7.0, h / self.weeks.max(1) as f64)
    }

    fn day_at(&self, week: usize, col: usize) -> NaiveDate {
        self.first + Duration::days((week * 7 + col) as i64)
    }

    /// Place every occurrence in its weeks: bars first, in the first lane
    /// free across their days, then each day's timed events below them.
    fn layout(&mut self) {
        let mut items = Vec::new();
        for week in 0..self.weeks {
            let wfirst = self.day_at(week, 0);
            let wlast = self.day_at(week, 6);
            let mut lanes: Vec<Vec<(usize, usize)>> = Vec::new();
            let take = |a: usize, b: usize, lanes: &mut Vec<Vec<(usize, usize)>>| -> usize {
                let l = lanes
                    .iter()
                    .position(|l| l.iter().all(|&(x, y)| b < x || a > y))
                    .unwrap_or_else(|| {
                        lanes.push(Vec::new());
                        lanes.len() - 1
                    });
                lanes[l].push((a, b));
                l
            };
            let mut here: Vec<(usize, &Occ)> = self
                .occs
                .iter()
                .enumerate()
                .filter(|(_, o)| o.last_day >= wfirst && o.first_day <= wlast)
                .collect();
            // Longer bars first, then by start.
            here.sort_by_key(|(_, o)| {
                (
                    !o.in_day_row() && o.first_day == o.last_day,
                    o.first_day.max(wfirst),
                    std::cmp::Reverse(o.last_day.min(wlast) - o.first_day.max(wfirst)),
                    !o.all_day,
                    o.start,
                )
            });
            for (i, o) in here {
                let a = (o.first_day.max(wfirst) - wfirst).num_days() as usize;
                let b = (o.last_day.min(wlast) - wfirst).num_days() as usize;
                let bar = o.in_day_row() || a != b;
                let lane = take(a, b, &mut lanes);
                items.push(Item {
                    occ: i,
                    week,
                    first: a,
                    last: b,
                    lane,
                    bar,
                });
            }
        }
        self.items = items;
    }

    fn item_rect(&self, it: &Item, w: f64, h: f64) -> (f64, f64, f64, f64) {
        let (cw, ch) = self.cell(w, h);
        let x = self.left() + it.first as f64 * cw + 3.0;
        let y = it.week as f64 * ch + self.rows.lane_top(it.lane);
        let width = (it.last - it.first + 1) as f64 * cw - 6.0;
        (x, y, width, self.rows.lane_height - 2.0)
    }

    /// Whether an item fits its cells, or goes into "N more".
    fn shown(&self, it: &Item, ch: f64) -> bool {
        let lanes = self.rows.lanes(ch);
        let crowded = (it.first..=it.last).any(|c| {
            self.items.iter().any(|o| o.week == it.week && o.first <= c && o.last >= c && o.lane >= lanes)
        });
        if crowded {
            it.lane + 1 < lanes
        } else {
            it.lane < lanes
        }
    }

    fn more_at(&self, x: f64, y: f64) -> bool {
        self.overflow.iter().any(|r| {
            x >= r.x() && x < r.x() + r.width() && y >= r.y() && y < r.y() + r.height()
        })
    }

    fn draw_head(&self, area: &gtk::DrawingArea, cr: &cairo::Context, w: f64, h: f64) {
        let theme = Theme::of(area);
        let (cw, _) = self.cell(w, 1.0);
        let mut height = 28;
        for c in 0..7 {
            let day = self.day_at(0, c);
            let name = weekday_short(day);
            let text_h = paint::measure(area, &name, WEEKDAY_FONT).1;
            height = height.max(text_h as i32 + 10);
            paint::centred(
                cr,
                area,
                &name,
                self.left() + c as f64 * cw + cw / 2.0,
                (h - text_h) / 2.0,
                WEEKDAY_FONT,
                theme.dim,
            );
        }
        // CSS and font scaling can change while the calendar is open.
        // Request the new allocation outside the draw callback.
        if area.content_height() != height {
            let head = area.downgrade();
            glib::idle_add_local_once(move || {
                if let Some(head) = head.upgrade() {
                    head.set_content_height(height);
                }
            });
        }
        theme.line.set(cr);
        cr.rectangle(0.0, h - 1.0, w, 1.0);
        let _ = cr.fill();
    }

    fn draw(&mut self, area: &gtk::DrawingArea, cr: &cairo::Context, w: f64, h: f64) {
        self.rows = MonthRows::measure(area);
        let ctx = self.ctx.borrow();
        let theme = Theme::of(area);
        let (cw, ch) = self.cell(w, h);
        let lanes = self.rows.lanes(ch);
        let today = chrono::Local::now().date_naive();
        let left = self.left();
        self.numbers.clear();
        let mut font = DAY_FONT;
        let mut pad = 6.0;
        if lanes == 0 {
            // Leave space under the date for a count on a narrow day.
            let (dw, dh) = paint::measure(area, "28", font);
            let label = paint::measure(area, " +99", EVENT_FONT).0;
            if cw < dw + label + 24.0 {
                pad = 2.0;
                font.scale *= ((cw - 12.0) / dw).min(ch * 0.56 / dh).clamp(0.4, 1.0);
            }
        }
        for week in 0..self.weeks {
            for c in 0..7 {
                let day = self.day_at(week, c);
                let x = left + c as f64 * cw;
                let y = week as f64 * ch;
                let other = day.month() != self.month.month();
                if other || matches!(day.weekday(), Weekday::Sat | Weekday::Sun) {
                    theme.shade.set(cr);
                    cr.rectangle(x, y, cw, ch);
                    let _ = cr.fill();
                }
                let _ = cr.save();
                cr.rectangle(x, y, cw, ch);
                cr.clip();
                let mut num = if day.day() == 1 && lanes > 0 {
                    format!("{} {}", super::ctx::fmt(day, "%b"), day.day())
                } else {
                    day.day().to_string()
                };
                // The month's name only where the cell has room for it (a
                // phone's month has not, #728).
                if paint::measure(area, &num, font).0 > cw - 12.0 {
                    num = day.day().to_string();
                }
                let (nw, nh) = paint::measure(area, &num, font);
                let nx = x + 8.0;
                self.numbers.push(cairo::Rectangle::new(x + 3.0, y + pad - 2.0, nw + 10.0, nh + 4.0));
                if day == today {
                    paint::rounded(cr, nx - 5.0, y + pad - 2.0, nw + 10.0, nh + 4.0, (nh + 4.0) / 2.0);
                    theme.accent.set(cr);
                    let _ = cr.fill();
                    paint::text(cr, area, &num, nx, y + pad, None, font, theme.accent_fg);
                } else {
                    let tone = if other { theme.faint } else { theme.fg };
                    paint::text(cr, area, &num, nx, y + pad, None, font, tone);
                }
                let _ = cr.restore();
            }
            if ctx.week_numbers {
                let label = week_number(self.day_at(week, 0)).to_string();
                paint::centred(cr, area, &label, left / 2.0, week as f64 * ch + 7.0, Font::new(0.75), theme.faint);
            }
        }
        theme.line.set(cr);
        for week in 0..=self.weeks {
            cr.rectangle(0.0, (week as f64 * ch).round(), w, 1.0);
        }
        for c in 0..=7 {
            cr.rectangle((left + c as f64 * cw).round(), 0.0, 1.0, h);
        }
        let _ = cr.fill();

        let moving = match &self.drag {
            Some(Drag::Move { item, days }) => Some((*item, *days)),
            _ => None,
        };
        for (idx, it) in self.items.iter().enumerate() {
            if !self.shown(it, ch) {
                continue;
            }
            let occ = &self.occs[it.occ];
            let (x, y, iw, ih) = self.item_rect(it, w, h);
            let faded = moving.is_some_and(|(m, _)| m == idx);
            let _ = cr.save();
            cr.rectangle(x, y, iw.max(0.0), ih);
            cr.clip();
            self.paint_item(area, cr, &ctx, &theme, occ, it, (x, y, iw, ih), faded);
            let _ = cr.restore();
        }
        // "N more" where a day holds more than its cell shows.
        self.overflow.clear();
        for week in 0..self.weeks {
            for c in 0..7 {
                let hidden = self
                    .items
                    .iter()
                    .filter(|it| it.week == week && it.first <= c && it.last >= c && !self.shown(it, ch))
                    .count();
                if hidden > 0 {
                    let x = left + c as f64 * cw;
                    let y = week as f64 * ch;
                    let mut text = crate::i18n::ni18n_f(
                        "{n} more", "{n} more", hidden as u32, &[("n", &hidden.to_string())],
                    );
                    let mut font = Font::new(0.78).bold();
                    let (tw, th) = paint::measure(area, &text, font);
                    let (dx, dy) = if lanes > 0 {
                        (4.0, self.rows.lane_top(lanes - 1))
                    } else {
                        let number = self.numbers[week * 7 + c];
                        if number.width() + tw + 14.0 <= cw {
                            (number.width() + 6.0, 4.0)
                        } else {
                            // On a narrow day, put a short count below the
                            // date, keeping both digits of the date visible.
                            (4.0, number.height() + pad - 3.0)
                        }
                    };
                    let width = (cw - dx - 2.0).max(1.0);
                    let height = (ch - dy - 1.0).min(th + 4.0).max(1.0);
                    if tw + 4.0 > width || th > height {
                        text = format!("+{hidden}");
                        let (sw, sh) = paint::measure(area, &text, font);
                        font.scale *= ((width - 4.0) / sw).min(height / sh).clamp(0.4, 1.0);
                    }
                    let top = y + dy;
                    let target = (paint::measure(area, &text, font).0 + 8.0).min(width);
                    self.overflow.push(cairo::Rectangle::new(x + dx, top, target, height));
                    let _ = cr.save();
                    cr.rectangle(x + dx, top, width, height);
                    cr.clip();
                    paint::text(cr, area, &text, x + dx + 2.0, top, Some(width - 2.0), font, theme.dim);
                    let _ = cr.restore();
                }
            }
        }
        if lanes == 0 {
            return;
        }
        // Where a drag would put it.
        if let Some((idx, days)) = moving {
            let it = &self.items[idx];
            let occ = &self.occs[it.occ];
            let start = self.day_at(it.week, it.first) + Duration::days(days);
            let dropped = (start - self.first).num_days();
            if (0..(self.weeks * 7) as i64).contains(&dropped) {
                let week = dropped as usize / 7;
                let col = dropped as usize % 7;
                let len = it.last - it.first;
                let ghost = Item {
                    occ: it.occ,
                    week,
                    first: col,
                    last: (col + len).min(6),
                    lane: 0,
                    bar: it.bar,
                };
                let (x, y, iw, ih) = self.item_rect(&ghost, w, h);
                let colors = theme.event(ctx.color(occ), true, false);
                paint::event_box(cr, &colors, x, y, iw, ih, false, false);
                paint::text(cr, area, &occ.comp.summary, x + 6.0, y + 1.0, Some(iw - 10.0), EVENT_FONT.bold(), colors.text);
            }
        }
        if let Some(Drag::Create { from, to }) = &self.drag {
            let (a, b) = ((*from).min(*to), (*from).max(*to));
            let colors = theme.event(theme.accent, false, false);
            let mut d = a;
            while d <= b {
                let i = (d - self.first).num_days();
                if (0..(self.weeks * 7) as i64).contains(&i) {
                    let (week, col) = (i as usize / 7, i as usize % 7);
                    let x = left + col as f64 * cw + 3.0;
                    let y = week as f64 * ch + self.rows.day_height;
                    paint::event_box(cr, &colors, x, y, cw - 6.0, self.rows.lane_height - 2.0, false, false);
                }
                d += Duration::days(1);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_item(
        &self,
        area: &gtk::DrawingArea,
        cr: &cairo::Context,
        ctx: &super::ctx::Ctx,
        theme: &Theme,
        occ: &Occ,
        it: &Item,
        (x, y, w, h): (f64, f64, f64, f64),
        faded: bool,
    ) {
        let standing = ctx.standing(occ);
        let selected = ctx.is_selected(occ);
        let base = ctx.color(occ);
        let past = ctx.past(occ);
        let colors = theme.event(base, selected, standing.faded() || past || faded);
        let mut title = occ.comp.summary.clone();
        if title.is_empty() {
            title = crate::i18n::i18n("Untitled");
        }
        let font = EVENT_FONT.bold().strike(standing.struck());
        let (_, th) = paint::measure(area, "Ag", font);
        let ty = y + (h - th) / 2.0;
        let task = ctx.task(occ);
        if it.bar {
            paint::event_box(cr, &colors, x, y, w, h, standing.hatched(), false);
            let mut text = title;
            if occ.first_day < self.day_at(it.week, it.first) {
                text = format!("‹ {text}");
            }
            if !occ.all_day {
                text = format!("{} {text}", crate::datefmt::time(occ.start));
            }
            let mut lead = 6.0;
            if let Some(t) = task {
                let color = super::grid_draw::check_color(t, &colors, selected);
                paint::check(cr, x + 4.0 + paint::CHECK_R, y + h / 2.0, paint::CHECK_R, color, t.done);
                lead = super::ctx::CHECK_ROOM;
            }
            paint::text(cr, area, &text, x + lead, ty, Some(w - lead - 4.0), font, colors.text);
            return;
        }
        if selected {
            paint::rounded(cr, x, y, w, h, 5.0);
            base.set(cr);
            let _ = cr.fill();
        }
        let dot_color = if selected { colors.text } else { base.with_alpha(if past || faded { 0.5 } else { 1.0 }) };
        match task {
            Some(t) => {
                let color = super::grid_draw::check_color(t, &colors, selected);
                let color = if selected || t.late { color } else { dot_color.with_alpha(colors.edge.a) };
                paint::check(cr, x + 7.0, y + h / 2.0, paint::CHECK_R - 1.0, color, t.done);
            }
            None => paint::dot(cr, x + 7.0, y + h / 2.0, 3.5, dot_color),
        }
        let time = crate::datefmt::time(occ.start);
        let tfont = Font::new(0.75).tabular();
        let (tw, _) = paint::measure(area, &time, tfont);
        let title_color = if selected { colors.text } else { theme.fg.with_alpha(if standing.faded() || past || faded { 0.5 } else { 1.0 }) };
        let time_color = if selected { colors.sub } else { theme.dim };
        let room = w - 16.0;
        if room > tw + 40.0 {
            paint::text(cr, area, &title, x + 15.0, ty, Some(room - tw - 6.0), EVENT_FONT.strike(standing.struck()), title_color);
            paint::text(cr, area, &time, x + w - tw - 4.0, ty + 0.5, None, tfont, time_color);
        } else {
            paint::text(cr, area, &title, x + 15.0, ty, Some(room), EVENT_FONT, title_color);
        }
        if standing.hatched() && !selected {
            paint::hatch(cr, x, y, w, h, base.with_alpha(0.14));
        }
    }
}

impl MonthGrid {
    pub(crate) fn new(ctx: Shared) -> MonthGrid {
        let body = gtk::DrawingArea::new();
        let model = Rc::new(RefCell::new(Month {
            ctx,
            rows: MonthRows::measure(&body),
            numbers: Vec::new(),
            overflow: Vec::new(),
            month: chrono::Local::now().date_naive(),
            first: chrono::Local::now().date_naive(),
            weeks: 6,
            occs: Rc::new(Vec::new()),
            items: Vec::new(),
            drag: None,
            turn: Turn::default(),
        }));
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.add_css_class("calendar-month");
        let head = gtk::DrawingArea::new();
        head.set_content_height(28);
        body.set_vexpand(true);
        root.append(&head);
        root.append(&body);
        let grid = MonthGrid {
            root,
            head,
            body,
            model,
            double: Rc::new(std::cell::Cell::new(false)),
        };
        let m = grid.model.clone();
        grid.head
            .set_draw_func(move |a, cr, w, h| m.borrow().draw_head(a, cr, f64::from(w), f64::from(h)));
        let m = grid.model.clone();
        grid.body
            .set_draw_func(move |a, cr, w, h| m.borrow_mut().draw(a, cr, f64::from(w), f64::from(h)));
        grid.connect_gestures();
        // Events fade as they end when past ones are dimmed.
        let body = grid.body.downgrade();
        glib::timeout_add_seconds_local(30, move || match body.upgrade() {
            Some(b) => {
                if b.is_mapped() {
                    b.queue_draw();
                }
                glib::ControlFlow::Continue
            }
            None => glib::ControlFlow::Break,
        });
        grid
    }

    /// The first and the day after the last day shown for `month`.
    pub(crate) fn span(month: NaiveDate, week_start: Weekday) -> (NaiveDate, usize) {
        let first_of = super::ctx::month_of(month);
        let first = super::ctx::week_of(first_of, week_start);
        let days_in = crate::calendar::time::days_in_month(first_of.year(), first_of.month()) as i64;
        let last = first_of + Duration::days(days_in - 1);
        let weeks = ((last - first).num_days() / 7 + 1) as usize;
        (first, weeks)
    }

    pub(crate) fn set(&self, month: NaiveDate, occs: Rc<Vec<Occ>>) {
        {
            let mut m = self.model.borrow_mut();
            let start = m.ctx.borrow().week_start;
            let (first, weeks) = MonthGrid::span(month, start);
            m.month = super::ctx::month_of(month);
            m.first = first;
            m.weeks = weeks;
            m.occs = occs;
            m.drag = None;
            m.numbers.clear();
            m.overflow.clear();
            m.layout();
        }
        self.redraw();
    }

    pub(crate) fn redraw(&self) {
        self.head.queue_draw();
        self.body.queue_draw();
    }

    fn emit(&self, act: Act) {
        let ctx = self.model.borrow().ctx.clone();
        let ctx = ctx.borrow();
        ctx.emit(act);
    }

    /// The day under a point, and the item there if one is drawn there.
    fn hit(&self, x: f64, y: f64) -> (NaiveDate, Option<usize>, bool) {
        let m = self.model.borrow();
        let (w, h) = (f64::from(self.body.width()), f64::from(self.body.height()));
        let (cw, ch) = m.cell(w, h);
        let col = (((x - m.left()) / cw).floor().max(0.0) as usize).min(6);
        let week = ((y / ch).floor().max(0.0) as usize).min(m.weeks.saturating_sub(1));
        let day = m.day_at(week, col);
        let item = m.items.iter().position(|it| {
            if !m.shown(it, ch) {
                return false;
            }
            let (ix, iy, iw, ih) = m.item_rect(it, w, h);
            x >= ix && x <= ix + iw && y >= iy && y <= iy + ih
        });
        // The "N more" line, and the day number.
        // A single digit paints narrower than a fingertip, so the date
        // takes at least 32 px; a count beside it still wins the overlap.
        let number = m.numbers.get(week * 7 + col).is_some_and(|r| {
            let width = r.width().max(32.0);
            x >= r.x() && x < r.x() + width && y >= r.y() && y < r.y() + r.height()
        });
        (day, item, m.more_at(x, y) || number)
    }

    fn more_or_number(&self, day: NaiveDate, x: f64, y: f64) {
        let m = self.model.borrow();
        let (w, h) = (f64::from(self.body.width()), f64::from(self.body.height()));
        let (cw, ch) = m.cell(w, h);
        let week = ((y / ch).floor().max(0.0) as usize).min(m.weeks.saturating_sub(1));
        let col = (((x - m.left()) / cw).floor().max(0.0) as usize).min(6);
        let number = !m.more_at(x, y);
        let ctx = m.ctx.clone();
        drop(m);
        if number {
            ctx.borrow().emit(Act::Show(day, Some(crate::calendar::prefs::View::Day)));
        } else {
            let m = self.model.borrow();
            let anchor = Anchor::new(&self.body, m.left() + col as f64 * cw, week as f64 * ch, cw, ch);
            drop(m);
            ctx.borrow().emit(Act::DayList(day, anchor));
        }
    }

    fn connect_gestures(&self) {
        let drag = gtk::GestureDrag::new();
        drag.set_button(1);
        let this = self.clone();
        drag.connect_drag_begin(move |_, x, y| {
            let (_, item, _) = this.hit(x, y);
            this.model.borrow_mut().drag = Some(Drag::Pending { x, y, on: item });
        });
        let this = self.clone();
        drag.connect_drag_update(move |g, dx, dy| {
            let Some((sx, sy)) = g.start_point() else {
                return;
            };
            let (day, _, _) = this.hit(sx + dx, sy + dy);
            let current = this.model.borrow().drag.clone();
            let next = match current {
                Some(Drag::Pending { x, y, on }) => {
                    if dx.hypot(dy) < 5.0 {
                        return;
                    }
                    let (from, _, _) = this.hit(x, y);
                    match on {
                        Some(item) => {
                            let m = this.model.borrow();
                            let occ = &m.occs[m.items[item].occ];
                            if !m.ctx.borrow().can_change(occ) {
                                None
                            } else {
                                Some(Drag::Move {
                                    item,
                                    days: (day - from).num_days(),
                                })
                            }
                        }
                        None => Some(Drag::Create { from, to: day }),
                    }
                }
                Some(Drag::Move { item, .. }) => {
                    let (from, _, _) = this.hit(sx, sy);
                    Some(Drag::Move {
                        item,
                        days: (day - from).num_days(),
                    })
                }
                Some(Drag::Create { from, .. }) => Some(Drag::Create { from, to: day }),
                None => None,
            };
            this.model.borrow_mut().drag = next;
            this.body.queue_draw();
        });
        let this = self.clone();
        drag.connect_drag_end(move |g, _, _| {
            let current = this.model.borrow_mut().drag.take();
            match current {
                Some(Drag::Pending { .. }) if this.double.replace(false) => {}
                Some(Drag::Pending { x, y, on }) => match on {
                    Some(item) => {
                        let (key, anchor, tick) = {
                            let m = this.model.borrow();
                            let (w, h) = (f64::from(this.body.width()), f64::from(this.body.height()));
                            let (ix, iy, iw, ih) = m.item_rect(&m.items[item], w, h);
                            let occ = &m.occs[m.items[item].occ];
                            let tick = m.ctx.borrow().on_check(occ, x - ix);
                            (occ.key.clone(), Anchor::new(&this.body, ix, iy, iw, ih), tick)
                        };
                        if tick {
                            this.emit(Act::Tick(key));
                        } else {
                            this.emit(Act::Select(Some(key), Some(anchor)));
                        }
                    }
                    None => {
                        let (day, _, special) = this.hit(x, y);
                        if special {
                            this.more_or_number(day, x, y);
                        } else {
                            this.emit(Act::Select(None, None));
                        }
                    }
                },
                Some(Drag::Move { item, days }) if days != 0 => {
                    let (key, start, end) = {
                        let m = this.model.borrow();
                        let o = &m.occs[m.items[item].occ];
                        let shift = |t: i64| {
                            let day = local_day(t) + Duration::days(days);
                            local_unix(day.and_time(local_wall(t).time()))
                        };
                        (o.key.clone(), shift(o.start), shift(o.end))
                    };
                    this.emit(Act::Move { key, start, end });
                }
                Some(Drag::Create { from, to }) => {
                    let (a, b) = (from.min(to), from.max(to));
                    let anchor = g
                        .start_point()
                        .map(|(x, y)| Anchor::new(&this.body, x, y, 1.0, 1.0))
                        .unwrap_or_else(|| Anchor::new(&this.body, 0.0, 0.0, 1.0, 1.0));
                    this.emit(Act::Create {
                        start: day_start(a),
                        end: day_start(b + Duration::days(1)),
                        all_day: true,
                        anchor,
                    });
                }
                _ => {}
            }
            this.double.set(false);
            this.body.queue_draw();
        });
        self.body.add_controller(drag);

        let click = gtk::GestureClick::new();
        click.set_button(1);
        let this = self.clone();
        click.connect_pressed(move |_, n, x, y| {
            if n != 2 {
                return;
            }
            this.double.set(true);
            let (day, item, special) = this.hit(x, y);
            match item {
                Some(i) => {
                    let key = {
                        let m = this.model.borrow();
                        m.occs[m.items[i].occ].key.clone()
                    };
                    this.emit(Act::Open(key));
                }
                None if !special => {
                    // A new event on the day, at the start of the working
                    // day, as Calendar on the Mac makes one.
                    let (hour, minutes) = {
                        let m = this.model.borrow();
                        let c = m.ctx.borrow();
                        (c.work.0, 60)
                    };
                    let start = local_unix(day.and_hms_opt(hour, 0, 0).unwrap_or_default());
                    this.emit(Act::Create {
                        start,
                        end: start + minutes * 60,
                        all_day: false,
                        anchor: Anchor::new(&this.body, x, y, 1.0, 1.0),
                    });
                }
                None => {}
            }
        });
        self.body.add_controller(click);

        let menu = gtk::GestureClick::new();
        menu.set_button(3);
        let this = self.clone();
        menu.connect_pressed(move |_, _, x, y| {
            let (day, item, _) = this.hit(x, y);
            let key = item.map(|i| {
                let m = this.model.borrow();
                m.occs[m.items[i].occ].key.clone()
            });
            this.emit(Act::Menu {
                key,
                at: Some(day_start(day)),
                all_day: true,
                anchor: Anchor::new(&this.body, x, y, 1.0, 1.0),
            });
        });
        crate::ui::context_menu::hold_for_menu(&self.body, &menu);
        self.body.add_controller(menu);

        // The wheel, or a swipe on a touchpad, turns the months.
        let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        let this = self.clone();
        scroll.connect_scroll_begin(move |_| this.model.borrow_mut().turn.begin());
        let this = self.clone();
        scroll.connect_scroll(move |c, _, dy| {
            let (step, month) = {
                let mut m = this.model.borrow_mut();
                (m.turn.scroll(c.unit(), dy), m.month)
            };
            if step != 0 {
                this.emit(Act::Show(super::ctx::add_months(month, step), None));
            }
            glib::Propagation::Stop
        });
        self.body.add_controller(scroll);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gtk::gdk::ScrollUnit::{Surface, Wheel};

    #[test]
    fn a_swipe_turns_one_month() {
        let mut turn = Turn::default();
        for (dy, step) in [(8.0, 1), (-15.0, -1)] {
            turn.begin();
            assert_eq!((0..40).map(|_| turn.scroll(Surface, dy)).sum::<i32>(), step);
        }
        turn.begin();
        assert_eq!(turn.scroll(Surface, 3.0), 0, "a touch is not a swipe");
    }

    #[test]
    fn each_wheel_notch_turns_a_month() {
        let mut turn = Turn::default();
        assert_eq!((0..3).map(|_| turn.scroll(Wheel, 1.0)).sum::<i32>(), 3);
        // A high-resolution wheel reports parts of a notch.
        assert_eq!((0..8).map(|_| turn.scroll(Wheel, -0.25)).sum::<i32>(), -2);
    }

    #[test]
    #[ignore = "needs a display"]
    fn month_text_fits_at_desktop_font_scales() {
        gtk::init().expect("a display");
        let area = gtk::DrawingArea::new();
        let settings = area.settings();
        for dpi in [96, 120, 144, 192] {
            settings.set_gtk_xft_dpi(dpi * 1024);
            let sample = "予定 12:00 PM";
            let native = area.create_pango_layout(Some(sample)).pixel_size();
            let measured = paint::measure(&area, sample, Font::new(1.0));
            assert_eq!(measured, (f64::from(native.0), f64::from(native.1)), "{dpi} DPI");
            let rows = MonthRows::measure(&area);
            assert!(rows.day_height >= 8.0 + paint::measure(&area, "27", Font::new(0.88).bold()).1);
            assert!(rows.lane_height >= 2.0 + paint::measure(&area, sample, Font::new(0.8)).1);
        }
    }

    #[test]
    #[ignore = "needs a display"]
    fn empty_cells_have_no_overflow_target() {
        gtk::init().expect("a display");
        let grid = MonthGrid::new(Rc::new(RefCell::new(super::super::ctx::Ctx {
            colors: Default::default(),
            writable: Default::default(),
            selected: None,
            week_start: Weekday::Sun,
            week_numbers: false,
            work: (8, 18),
            dim_past: false,
            me: Vec::new(),
            tasks: Default::default(),
            act: Rc::new(|_| {}),
        })));
        for width in [700, 360] {
            grid.body.allocate(width, 210, -1, None);
            let image = cairo::ImageSurface::create(cairo::Format::ARgb32, width, 210).unwrap();
            let cr = cairo::Context::new(&image).unwrap();
            grid.model.borrow_mut().draw(&grid.body, &cr, f64::from(width), 210.0);
            let m = grid.model.borrow();
            let (cw, ch) = m.cell(f64::from(width), 210.0);
            assert_eq!(m.rows.lanes(ch), 0);
            assert!(!grid.hit(cw * 0.75, ch * 0.75).2);
            assert!(grid.hit(12.0, 10.0).2);
        }
    }
}
