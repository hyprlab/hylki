//! What is on a sheet or a tile that is no message: a contact, a file, or a
//! day, week, month or year of the calendar. On a sheet it is what there is
//! until the live one has been drawn for it, so it only has to begin the same
//! way. On a tile it is all there is.

use std::rc::Rc;

use chrono::{Datelike, NaiveDate};
use gtk::prelude::*;
use gtk::{gdk, graphene, gsk, pango};

use super::camera::PAPER_EDGE;
use super::page::{set, Inks, Page};
use crate::ui::initials::InitialsPaintable;

#[derive(Clone, Debug, Default)]
pub(crate) enum Leaf {
    #[default]
    Mail,
    /// A contact, or a group of them, with the lines on the card.
    Person { group: bool, lines: Vec<String> },
    /// A file: what it looks like, or the icon for its kind, with that kind's
    /// color on light paper and on dark.
    File { picture: Option<gdk::Texture>, icon: &'static str, tints: Option<[gdk::RGBA; 2]> },
    Period(Rc<Period>),
}

/// How a part of the calendar is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    Day,
    Week,
    Month,
    Year,
    /// All that is in it, one after the other.
    List,
}

#[derive(Debug)]
pub(crate) struct Period {
    pub(crate) shape: Shape,
    /// Every day of it, whole weeks for a month.
    pub(crate) days: Vec<Day>,
    /// The weekdays' names from the first of the week, or the months'.
    pub(crate) heads: Vec<String>,
    /// What a small leaf says: the month over the day, say.
    pub(crate) badge: [String; 2],
    /// What is said of there being nothing in it.
    pub(crate) empty: String,
    pub(crate) accent: gdk::RGBA,
}

#[derive(Clone, Debug)]
pub(crate) struct Day {
    pub(crate) date: NaiveDate,
    pub(crate) today: bool,
    /// Of the month it is shown in, and not of the one beside it.
    pub(crate) inside: bool,
    pub(crate) events: Vec<Event>,
}

#[derive(Clone, Debug)]
pub(crate) struct Event {
    pub(crate) color: gdk::RGBA,
    /// From and to in hours of the day, or all of it.
    pub(crate) hours: Option<(f32, f32)>,
    pub(crate) when: String,
    pub(crate) what: String,
}

/// A page narrower than this is on a tile.
const NARROW: f32 = 380.0;
const MARGIN: f32 = 22.0;
/// The hours a week shows, whatever is in it.
const HOURS: (f32, f32) = (7.0, 21.0);

/// Draws on one page.
struct Pen<'a> {
    widget: &'a gtk::Widget,
    snap: &'a gtk::Snapshot,
    inks: &'a Inks,
}

impl Pen<'_> {
    fn faint(&self, a: f32) -> gdk::RGBA {
        gdk::RGBA::new(self.inks.ink.red(), self.inks.ink.green(), self.inks.ink.blue(), a)
    }

    fn set(&self, text: &str, px: f32, weight: pango::Weight, lines: i32, width: f32) -> pango::Layout {
        set(self.widget, text, px, weight, lines, width.max(1.0))
    }

    fn put(&self, layout: &pango::Layout, x: f32, y: f32, color: &gdk::RGBA) -> f32 {
        self.snap.save();
        self.snap.translate(&graphene::Point::new(x, y));
        self.snap.append_layout(layout, color);
        self.snap.restore();
        layout.pixel_size().1 as f32
    }

    /// `text` with its middle at `x`; how high it is.
    fn middle(&self, text: &str, px: f32, weight: pango::Weight, lines: i32, width: f32, at: (f32, f32), color: &gdk::RGBA) -> f32 {
        let layout = self.set(text, px, weight, lines, width);
        layout.set_alignment(pango::Alignment::Center);
        self.put(&layout, at.0 - width / 2.0, at.1, color)
    }

    fn fill(&self, rect: &graphene::Rect, round: f32, color: &gdk::RGBA) {
        self.snap.push_rounded_clip(&gsk::RoundedRect::from_rect(*rect, round));
        self.snap.append_color(color, rect);
        self.snap.pop();
    }

    fn icon(&self, name: &str, size: f32, at: (f32, f32), color: gdk::RGBA) {
        icon(self.widget, self.snap, name, size, at, color);
    }
}

pub(super) fn icon(widget: &gtk::Widget, snap: &gtk::Snapshot, name: &str, size: f32, at: (f32, f32), color: gdk::RGBA) {
    let theme = gtk::IconTheme::for_display(&widget.display());
    let found = theme.lookup_icon(name, &[], size as i32, 2, widget.direction(), gtk::IconLookupFlags::FORCE_SYMBOLIC);
    snap.save();
    snap.translate(&graphene::Point::new(at.0, at.1));
    found.snapshot_symbolic(snap, f64::from(size), f64::from(size), &[color]);
    snap.restore();
}

/// `picture` in all of `room`, its top kept where it is too high for that.
fn cover(snap: &gtk::Snapshot, picture: &gdk::Texture, room: &graphene::Rect) {
    let (w, h) = (picture.width().max(1) as f32, picture.height().max(1) as f32);
    let k = (room.width() / w).max(room.height() / h);
    let over = (h * k - room.height()).max(0.0);
    // A page is read from its top, a picture is looked at in the middle.
    let up = if h > 1.2 * w { 0.0 } else { over / 2.0 };
    let at = graphene::Rect::new(room.x() - (w * k - room.width()) / 2.0, room.y() - up, w * k, h * k);
    snap.append_scaled_texture(picture, gsk::ScalingFilter::Trilinear, &at);
}

/// The face of a contact or a group in a disc.
fn face(widget: &gtk::Widget, snap: &gtk::Snapshot, page: &Page, group: bool, circle: &graphene::Rect, inks: &Inks) {
    let disc = gsk::RoundedRect::from_rect(*circle, circle.width() / 2.0);
    snap.push_rounded_clip(&disc);
    if let Some(face) = &page.face {
        cover(snap, face, circle);
    } else if let Some(initials) = InitialsPaintable::for_name(&page.subject).filter(|_| !group) {
        snap.save();
        snap.translate(&graphene::Point::new(circle.x(), circle.y()));
        initials.snapshot(snap.upcast_ref::<gdk::Snapshot>(), f64::from(circle.width()), f64::from(circle.height()));
        snap.restore();
    } else {
        let ink = gdk::RGBA::new(inks.ink.red(), inks.ink.green(), inks.ink.blue(), 0.12);
        snap.append_color(&ink, circle);
        let size = circle.width() * 0.5;
        let name = if group { "system-users-symbolic" } else { "avatar-default-symbolic" };
        icon(widget, snap, name, size, (circle.x() + size / 2.0, circle.y() + size / 2.0), inks.ink);
    }
    snap.pop();
}

/// What stands for `page` at the left of its slip, in `room`. `false` for a
/// message, which has the sender's face there.
pub(super) fn sign(widget: &gtk::Widget, snap: &gtk::Snapshot, page: &Page, room: &graphene::Rect, inks: &Inks, ink: &gdk::RGBA) -> bool {
    let pen = Pen { widget, snap, inks };
    let soft = gdk::RGBA::new(ink.red(), ink.green(), ink.blue(), 0.12);
    match &page.leaf {
        Leaf::Mail => return false,
        Leaf::Person { group, .. } => face(widget, snap, page, *group, room, inks),
        Leaf::File { picture, icon: name, tints } => {
            // On the one that is open all is in one color.
            let tint = tints.filter(|_| *ink == inks.ink).map_or(*ink, |t| t[usize::from(inks.dark())]);
            snap.push_rounded_clip(&gsk::RoundedRect::from_rect(*room, 7.0));
            snap.append_color(&soft, room);
            match picture {
                Some(picture) => cover(snap, picture, room),
                None => {
                    let size = (room.width().min(room.height()) * 0.5).round();
                    pen.icon(name, size, (room.x() + (room.width() - size) / 2.0, room.y() + (room.height() - size) / 2.0), tint);
                }
            }
            snap.pop();
        }
        Leaf::Period(period) => {
            pen.fill(room, 9.0, &soft);
            let x = room.x() + room.width() / 2.0;
            let [small, large] = &period.badge;
            let px = if large.chars().count() > 3 { 12.5 } else { 17.0 };
            let high = if small.is_empty() { 0.0 } else { pen.middle(small, 9.5, pango::Weight::Bold, 1, room.width(), (x, room.y() + 5.0), ink) };
            let big = pen.set(large, px, pango::Weight::Bold, 1, room.width());
            let left = room.height() - 5.0 - high;
            let y = room.y() + if high > 0.0 { 3.0 } else { 2.5 } + high + (left - big.pixel_size().1 as f32) / 2.0;
            pen.middle(large, px, pango::Weight::Bold, 1, room.width(), (x, y), ink);
        }
    }
    true
}

/// All of `page` but its paper, which is there already.
pub(super) fn draw(widget: &gtk::Widget, snap: &gtk::Snapshot, page: &Page, inks: &Inks, size: (f32, f32)) {
    let pen = Pen { widget, snap, inks };
    match &page.leaf {
        Leaf::Mail => {}
        Leaf::Person { group, lines } => person(&pen, page, *group, lines, size),
        Leaf::File { picture, icon, tints } => {
            let tint = tints.map_or(pen.faint(0.6), |t| t[usize::from(inks.dark())]);
            file(&pen, page, picture.as_ref(), (icon, tint), size);
        }
        Leaf::Period(of) => period(&pen, page, of, size),
    }
}

fn person(pen: &Pen, page: &Page, group: bool, lines: &[String], (w, h): (f32, f32)) {
    let tile = w < NARROW;
    let across = (w - 2.0 * MARGIN).min(560.0);
    let x = w / 2.0;
    let wide = if tile { 116.0 } else { 96.0 };
    // Where the live card has it, under its header.
    let mut y = if tile { 34.0 } else { PAPER_EDGE + 71.0 };
    face(pen.widget, pen.snap, page, group, &graphene::Rect::new(x - wide / 2.0, y, wide, wide), pen.inks);
    y += wide + if tile { 16.0 } else { 12.0 };
    y += pen.middle(&page.subject, if tile { 21.0 } else { 26.0 }, pango::Weight::Bold, 2, across, (x, y), &pen.inks.ink) + 4.0;
    if !page.sender.is_empty() {
        y += pen.middle(&page.sender, 14.0, pango::Weight::Normal, 1, across, (x, y), &pen.faint(0.66)) + 2.0;
    }
    y += 14.0;
    if !tile {
        return;
    }
    for line in lines {
        if y + 18.0 > h - 16.0 {
            break;
        }
        y += pen.middle(line, 14.0, pango::Weight::Normal, 1, across, (x, y), &pen.faint(0.88)) + 6.0;
    }
}

fn file(pen: &Pen, page: &Page, picture: Option<&gdk::Texture>, (name, tint): (&str, gdk::RGBA), (w, h): (f32, f32)) {
    if w >= NARROW {
        // The bar at its top, and under that the file with room round it.
        let title = pen.set(&page.subject, 14.5, pango::Weight::Bold, 1, w * 0.6);
        pen.put(&title, MARGIN + 2.0, PAPER_EDGE + 14.0, &pen.inks.ink);
        let room = graphene::Rect::new(64.0, PAPER_EDGE + 56.0, w - 128.0, (h - PAPER_EDGE - 116.0).max(1.0));
        if let Some(picture) = picture {
            let (pw, ph) = (picture.width().max(1) as f32, picture.height().max(1) as f32);
            let k = (room.width() / pw).min(room.height() / ph);
            let at = graphene::Rect::new(
                room.x() + (room.width() - pw * k) / 2.0,
                room.y() + (room.height() - ph * k) / 2.0,
                pw * k,
                ph * k,
            );
            pen.snap.append_scaled_texture(picture, gsk::ScalingFilter::Trilinear, &at);
        } else {
            pen.icon(name, 96.0, (w / 2.0 - 48.0, h / 2.0 - 60.0), tint);
        }
        return;
    }
    let room = graphene::Rect::new(14.0, 14.0, w - 28.0, (h - 14.0 - 92.0).max(1.0));
    pen.snap.push_rounded_clip(&gsk::RoundedRect::from_rect(room, 9.0));
    pen.snap.append_color(&pen.faint(0.07), &room);
    match picture {
        Some(picture) => cover(pen.snap, picture, &room),
        None => pen.icon(name, 84.0, (w / 2.0 - 42.0, room.y() + room.height() / 2.0 - 42.0), tint),
    }
    pen.snap.pop();
    let across = w - 2.0 * MARGIN;
    let mut y = h - 80.0;
    let title = pen.set(&page.subject, 16.5, pango::Weight::Bold, 1, across);
    // The end of a file's name says what it is.
    title.set_ellipsize(pango::EllipsizeMode::Middle);
    y += pen.put(&title, MARGIN, y, &pen.inks.ink) + 3.0;
    y += pen.put(&pen.set(&page.sender, 14.0, pango::Weight::Normal, 1, across), MARGIN, y, &pen.faint(0.82)) + 3.0;
    let size = pen.set(&page.account, 13.0, pango::Weight::Normal, 1, across * 0.4);
    let wide = size.pixel_size().0 as f32;
    pen.put(&size, w - MARGIN - wide, y, &pen.faint(0.62));
    pen.put(&pen.set(&page.date, 13.0, pango::Weight::Normal, 1, across - wide - 10.0), MARGIN, y, &pen.faint(0.62));
}

fn period(pen: &Pen, page: &Page, of: &Period, (w, h): (f32, f32)) {
    let tile = w < NARROW;
    let mut y = if tile { 18.0 } else { PAPER_EDGE + 58.0 };
    let note = pen.set(&page.sender, if tile { 13.0 } else { 14.0 }, pango::Weight::Normal, 1, w * 0.36);
    let wide = note.pixel_size().0 as f32;
    let title = pen.set(&page.subject, if tile { 21.0 } else { 28.0 }, pango::Weight::Bold, 1, w - 2.0 * MARGIN - wide - 10.0);
    let high = pen.put(&title, MARGIN, y, &pen.inks.ink);
    if tile {
        pen.put(&note, w - MARGIN - wide, y + (high - note.pixel_size().1 as f32) / 2.0 + 1.0, &pen.faint(0.62));
    }
    y += high + 12.0;
    let room = graphene::Rect::new(if tile { 14.0 } else { 0.0 }, y, if tile { w - 28.0 } else { w }, h - y - if tile { 12.0 } else { 0.0 });
    match of.shape {
        Shape::Day if tile => day(pen, of, &room, tile),
        Shape::List => day(pen, of, &room, tile),
        Shape::Day | Shape::Week => week(pen, of, &room, tile),
        Shape::Month => month(pen, of, &room, tile),
        Shape::Year => year(pen, of, &room),
    }
}

fn heads(pen: &Pen, of: &Period, room: &graphene::Rect, tile: bool) -> f32 {
    let wide = room.width() / of.heads.len().max(1) as f32;
    for (i, head) in of.heads.iter().enumerate() {
        let short: String = if tile { head.chars().take(1).collect() } else { head.clone() };
        let at = (room.x() + (i as f32 + 0.5) * wide, room.y());
        pen.middle(&short, if tile { 11.5 } else { 13.0 }, pango::Weight::Semibold, 1, wide, at, &pen.faint(0.55));
    }
    if tile { 20.0 } else { 28.0 }
}

fn month(pen: &Pen, of: &Period, room: &graphene::Rect, tile: bool) {
    let top = heads(pen, of, room, tile);
    let weeks = of.days.len().div_ceil(7).max(1);
    let (cw, ch) = (room.width() / 7.0, (room.height() - top) / weeks as f32);
    for (i, day) in of.days.iter().enumerate() {
        let (x, y) = (room.x() + (i % 7) as f32 * cw, room.y() + top + (i / 7) as f32 * ch);
        let ink = if day.inside { pen.inks.ink } else { pen.faint(0.32) };
        let number = day.date.day().to_string();
        if tile {
            let middle = x + cw / 2.0;
            // On the wall today is on one month's tile, and not on the next's too.
            let today = day.today && day.inside;
            if today {
                pen.fill(&graphene::Rect::new(middle - 13.0, y + 2.0, 26.0, 26.0), 13.0, &of.accent);
            }
            let ink = if today { gdk::RGBA::WHITE } else { ink };
            let weight = if today { pango::Weight::Bold } else { pango::Weight::Medium };
            pen.middle(&number, 14.5, weight, 1, cw, (middle, y + 5.5), &ink);
            let dots = day.events.len().min(3);
            for (n, event) in day.events.iter().take(dots).enumerate() {
                let at = middle + (n as f32 - (dots - 1) as f32 / 2.0) * 8.0 - 3.0;
                let mut color = event.color;
                color.set_alpha(if day.inside { 1.0 } else { 0.4 });
                pen.fill(&graphene::Rect::new(at, y + 31.0, 6.0, 6.0), 3.0, &color);
            }
            continue;
        }
        pen.snap.append_color(&pen.faint(0.10), &graphene::Rect::new(x, y, cw, 1.0));
        pen.snap.append_color(&pen.faint(0.10), &graphene::Rect::new(x, y, 1.0, ch));
        if day.today {
            pen.fill(&graphene::Rect::new(x + 3.0, y + 4.0, 26.0, 21.0), 10.5, &of.accent);
        }
        let ink = if day.today { gdk::RGBA::WHITE } else { ink };
        pen.put(&pen.set(&number, 14.0, pango::Weight::Bold, 1, cw), x + 8.0, y + 6.0, &ink);
        let lines = ((ch - 32.0) / 22.0).max(0.0) as usize;
        for (n, event) in day.events.iter().take(lines).enumerate() {
            let at = graphene::Rect::new(x + 3.0, y + 29.0 + n as f32 * 22.0, cw - 6.0, 20.0);
            block(pen, event, &at, 12.5);
        }
    }
}

/// An event in its color, with its name where there is room for that.
fn block(pen: &Pen, event: &Event, at: &graphene::Rect, px: f32) {
    let mut ground = event.color;
    ground.set_alpha(0.24);
    pen.fill(at, 4.0, &ground);
    pen.fill(&graphene::Rect::new(at.x(), at.y(), 3.0, at.height()), 1.5, &event.color);
    if at.width() > 40.0 && at.height() > px + 2.0 {
        let what = pen.set(&event.what, px, pango::Weight::Medium, 1, at.width() - 12.0);
        pen.put(&what, at.x() + 8.0, at.y() + ((at.height() - what.pixel_size().1 as f32) / 2.0).min(3.0), &pen.faint(0.92));
    }
}

fn week(pen: &Pen, of: &Period, room: &graphene::Rect, tile: bool) {
    let top = heads(pen, of, room, tile);
    let count = of.days.len().max(1) as f32;
    let cw = room.width() / count;
    let head = top + if tile { 30.0 } else { 36.0 };
    let (from, to) = HOURS;
    let high = (room.height() - head - 2.0).max(1.0);
    // What lasts all day lies over the hours, as deep as the fullest day has it.
    let (bar, apart) = if tile { (5.0, 7.0) } else { (20.0, 22.0) };
    let whole = |d: &Day| d.events.iter().filter(|e| e.hours.is_none()).count().min(4);
    let over = of.days.iter().map(whole).max().unwrap_or(0) as f32 * apart;
    for (i, day) in of.days.iter().enumerate() {
        let x = room.x() + i as f32 * cw;
        let middle = x + cw / 2.0;
        if day.today {
            pen.fill(&graphene::Rect::new(middle - 13.0, room.y() + top - 2.0, 26.0, 26.0), 13.0, &of.accent);
        }
        let ink = if day.today { gdk::RGBA::WHITE } else { pen.inks.ink };
        pen.middle(&day.date.day().to_string(), 15.0, pango::Weight::Bold, 1, cw, (middle, room.y() + top + 1.0), &ink);
        let lane = graphene::Rect::new(x + 2.0, room.y() + head, cw - 4.0, high);
        pen.fill(&lane, 5.0, &pen.faint(0.05));
        let mut nth = 0;
        for event in &day.events {
            let (y, high) = match event.hours {
                None if nth == 4 => continue,
                None => {
                    nth += 1;
                    (1.0 + (nth - 1) as f32 * apart, bar)
                }
                Some((a, b)) => {
                    let y = |hour: f32| over + ((hour - from) / (to - from)).clamp(0.0, 0.98) * (high - over);
                    (y(a), (y(b) - y(a)).max(6.0))
                }
            };
            let at = graphene::Rect::new(lane.x() + 1.0, lane.y() + y, lane.width() - 2.0, high);
            if tile {
                let mut color = event.color;
                color.set_alpha(0.85);
                pen.fill(&at, 3.0, &color);
            } else {
                block(pen, event, &at, 12.5);
            }
        }
    }
}

fn day(pen: &Pen, of: &Period, room: &graphene::Rect, tile: bool) {
    let events = of.days.first().map(|d| d.events.as_slice()).unwrap_or_default();
    let left = room.x() + if tile { 8.0 } else { MARGIN };
    let across = room.width() - 2.0 * (left - room.x());
    if events.is_empty() {
        pen.put(&pen.set(&of.empty, 15.0, pango::Weight::Normal, 1, across), left, room.y() + 4.0, &pen.faint(0.55));
        return;
    }
    let mut y = room.y() + 2.0;
    for event in events {
        if y + 42.0 > room.y() + room.height() {
            break;
        }
        pen.fill(&graphene::Rect::new(left, y + 2.0, 4.0, 36.0), 2.0, &event.color);
        let what = pen.set(&event.what, 15.0, pango::Weight::Semibold, 1, across - 14.0);
        let high = pen.put(&what, left + 14.0, y, &pen.inks.ink);
        pen.put(&pen.set(&event.when, 13.0, pango::Weight::Normal, 1, across - 14.0), left + 14.0, y + high + 1.0, &pen.faint(0.62));
        y += 47.0;
    }
}

fn year(pen: &Pen, of: &Period, room: &graphene::Rect) {
    let (columns, rows) = if room.width() > 700.0 { (4, 3) } else { (3, 4) };
    let (cw, ch) = (room.width() / columns as f32, room.height() / rows as f32);
    for (m, name) in of.heads.iter().enumerate().take(12) {
        let (x, y) = (room.x() + (m % columns) as f32 * cw + 7.0, room.y() + (m / columns) as f32 * ch);
        let high = pen.put(&pen.set(name, 12.0, pango::Weight::Bold, 1, cw - 14.0), x, y, &pen.faint(0.8)) + 4.0;
        let side = ((cw - 14.0) / 7.0).min((ch - high - 10.0) / 6.0);
        let first = of.days.iter().find(|d| d.date.month0() as usize == m).map_or(0, |d| d.date.weekday().num_days_from_monday());
        for day in of.days.iter().filter(|d| d.date.month0() as usize == m) {
            let at = (first + day.date.day0()) as usize;
            let spot = graphene::Rect::new(x + (at % 7) as f32 * side, y + high + (at / 7) as f32 * side, side - 1.5, side - 1.5);
            let color = match (day.today, day.events.first()) {
                (true, _) => of.accent,
                (_, Some(event)) => event.color,
                _ => pen.faint(0.11),
            };
            pen.fill(&spot, 2.0, &color);
        }
    }
}
