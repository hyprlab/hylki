//! What Holo Mode has beside the calendar's sheet: the events of the day,
//! week, month or year on it, one under the other. Only the rows in view are
//! made, so that a year of them comes as quickly as a day.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use chrono::NaiveDate;
use gtk::{gio, glib};

use super::agenda::{day_label, event_line};
use super::ctx::{self, Act, Anchor, Shared};
use super::CalendarInput;
use crate::calendar::model::Occ;
use crate::i18n::{i18n, ni18n_f};
use crate::ui::holo::mark_of;

/// How long the list takes to come up with other days in it.
const TURN_MS: u32 = 220;

/// One row: a day, or an event on it.
#[derive(Clone)]
struct Row {
    day: NaiveDate,
    occ: Option<Rc<Occ>>,
    /// Stands for all it says.
    mark: u64,
}

#[derive(Clone)]
pub(super) struct Events {
    pub(super) root: gtk::Box,
    title: gtk::Label,
    count: gtk::Label,
    pages: gtk::Stack,
    list: gtk::ListView,
    rows: gio::ListStore,
    ctx: Shared,
    turn: adw::TimedAnimation,
    /// The days it was last filled for, and which filling that was.
    days: Rc<RefCell<Vec<NaiveDate>>>,
    fill: Rc<Cell<u64>>,
}

impl Events {
    pub(super) fn new(ctx: Shared, input: &relm4::Sender<CalendarInput>) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.add_css_class("calendar-beside");
        let title = gtk::Label::new(None);
        title.add_css_class("title-4");
        title.set_xalign(0.0);
        title.set_wrap(true);
        let count = gtk::Label::new(None);
        count.add_css_class("dim-label");
        count.add_css_class("caption");
        count.set_xalign(0.0);
        let head = gtk::Box::new(gtk::Orientation::Vertical, 2);
        head.add_css_class("calendar-beside-head");
        head.append(&title);
        head.append(&count);
        root.append(&head);

        let rows = gio::ListStore::new::<glib::BoxedAnyObject>();
        let list = gtk::ListView::new(Some(gtk::NoSelection::new(Some(rows.clone()))), Some(factory(&ctx, &root)));
        list.add_css_class("calendar-beside-list");
        let (all, act) = (rows.clone(), ctx.clone());
        // Enter on a row.
        list.connect_activate(move |_, at| {
            let row = all.item(at).and_downcast::<glib::BoxedAnyObject>();
            let key = row.and_then(|r| r.borrow::<Row>().occ.as_ref().map(|o| o.key.clone()));
            if let Some(key) = key {
                act.borrow().emit(Act::Open(key));
            }
        });
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
        scroller.set_vexpand(true);
        scroller.set_child(Some(&list));
        let empty = adw::StatusPage::new();
        empty.set_icon_name(Some("x-office-calendar-symbolic"));
        empty.set_title(&i18n("No Events"));
        empty.add_css_class("compact");
        empty.set_vexpand(true);
        let pages = gtk::Stack::new();
        pages.add_named(&scroller, Some("list"));
        pages.add_named(&empty, Some("empty"));
        root.append(&pages);

        let turn = adw::TimedAnimation::new(&pages, 0.0, 1.0, TURN_MS, adw::PropertyAnimationTarget::new(&pages, "opacity"));
        // Out of sight it is not kept up to date.
        let input = input.clone();
        root.connect_map(move |_| {
            let _ = input.send(CalendarInput::FillBeside);
        });
        Self { root, title, count, pages, list, rows, ctx, turn, days: Rc::default(), fill: Rc::default() }
    }

    /// Say what of `occs`, sorted by their start, is on `days`.
    pub(super) fn set(&self, title: &str, days: &[NaiveDate], occs: &[Occ]) {
        let (rows, count) = self.rows_of(days, occs);
        self.title.set_label(title);
        self.count.set_label(&ni18n_f("{n} Event", "{n} Events", count, &[("n", &count.to_string())]));
        self.count.set_visible(count > 0);
        self.pages.set_visible_child_name(if rows.is_empty() { "empty" } else { "list" });
        let other = *self.days.borrow() != days;
        let was: Vec<u64> = (0..self.rows.n_items()).filter_map(|i| self.rows.item(i).and_downcast::<glib::BoxedAnyObject>()).map(|r| r.borrow::<Row>().mark).collect();
        // Only what is new, so that the rest stays where it is scrolled to.
        let (from, gone, new) = if other { (0, was.len(), rows.len()) } else { changed(&was, &rows) };
        if gone + new > 0 {
            let new: Vec<_> = rows[from..from + new].iter().map(|r| glib::BoxedAnyObject::new(r.clone())).collect();
            self.rows.splice(from as u32, gone as u32, &new);
        }
        if other {
            self.days.replace(days.to_vec());
            self.fill.set(self.fill.get() + 1);
            self.turn.reset();
            self.turn.play();
            self.go_to_today(days);
        }
    }

    fn rows_of(&self, days: &[NaiveDate], occs: &[Occ]) -> (Vec<Row>, u32) {
        let occs: Vec<Rc<Occ>> = occs.iter().cloned().map(Rc::new).collect();
        let ctx = self.ctx.borrow();
        let looks = |o: &Occ| {
            let task = ctx.task(o).map(|t| (t.done, t.late, t.writable));
            let color = ctx.color(o);
            let color = [color.r, color.g, color.b].map(f64::to_bits);
            let says = (&o.comp.summary, &o.comp.location, o.start, o.end, o.all_day, o.in_series);
            mark_of((&o.key, says, color, ctx.standing(o) as u8, ctx.past(o), task))
        };
        let looks: Vec<u64> = occs.iter().map(|o| looks(o)).collect();
        let now = chrono::Local::now().date_naive();
        let (mut rows, mut seen) = (Vec::new(), vec![false; occs.len()]);
        for &day in days {
            let mut here: Vec<usize> = (0..occs.len()).filter(|i| occs[*i].first_day <= day && occs[*i].last_day >= day).collect();
            if here.is_empty() {
                continue;
            }
            here.sort_by_key(|i| (!occs[*i].all_day, occs[*i].start));
            // Its heading may say that it is today.
            rows.push(Row { day, occ: None, mark: mark_of((day, (now - day).num_days().clamp(-2, 1))) });
            for i in here {
                seen[i] = true;
                rows.push(Row { day, occ: Some(occs[i].clone()), mark: mark_of((day, looks[i])) });
            }
        }
        (rows, seen.into_iter().filter(|s| *s).count() as u32)
    }

    /// Days gone by are above what there is to see at first, where today is
    /// among them.
    fn go_to_today(&self, days: &[NaiveDate]) {
        let now = chrono::Local::now().date_naive();
        let all: Vec<_> = (0..self.rows.n_items()).filter_map(|i| self.rows.item(i).and_downcast::<glib::BoxedAnyObject>()).collect();
        let first = days.contains(&now).then(|| all.iter().position(|r| r.borrow::<Row>().day >= now)).flatten();
        let Some(first) = first.map_or((!all.is_empty()).then_some(0), Some) else { return };
        let (list, fill, last) = (self.list.clone(), self.fill.clone(), all.len() as u32 - 1);
        let filled = fill.get();
        // From below it comes to lie at the top, once the rows have a place.
        let left = Cell::new(3);
        self.list.add_tick_callback(move |_, _| {
            left.set(left.get() - 1);
            match left.get() {
                _ if fill.get() != filled => return glib::ControlFlow::Break,
                2 if first > 0 => list.scroll_to(last, gtk::ListScrollFlags::NONE, None),
                1 => list.scroll_to(first as u32, gtk::ListScrollFlags::NONE, None),
                0 => return glib::ControlFlow::Break,
                _ => {}
            }
            glib::ControlFlow::Continue
        });
    }
}

/// Where the rows begin to differ from what they `was`, how many of those are
/// gone from there on, and how many there are in their place.
fn changed(was: &[u64], now: &[Row]) -> (usize, usize, usize) {
    let same = was.iter().zip(now).take_while(|(a, b)| **a == b.mark).count();
    let (was, now) = (&was[same..], &now[same..]);
    let end = was.iter().rev().zip(now.iter().rev()).take_while(|(a, b)| **a == b.mark).count();
    (same, was.len() - end, now.len() - end)
}

fn factory(ctx: &Shared, root: &gtk::Box) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    let (ctx, root) = (ctx.clone(), root.downgrade());
    factory.connect_bind(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
        let Some(row) = item.item().and_downcast::<glib::BoxedAnyObject>().map(|r| r.borrow::<Row>().clone()) else { return };
        item.set_selectable(false);
        item.set_activatable(row.occ.is_some());
        item.set_focusable(row.occ.is_some());
        let child: gtk::Widget = match &row.occ {
            None => {
                let label = day_label(row.day);
                label.add_css_class("calendar-beside-day");
                label.upcast()
            }
            Some(occ) => {
                let line = event_line(&ctx, occ, Some(row.day), true, None);
                if let Some(root) = root.upgrade() {
                    wire(&line, occ, &ctx, &root);
                }
                line.upcast()
            }
        };
        item.set_child(Some(&child));
    });
    factory.connect_unbind(|_, item| {
        if let Some(item) = item.downcast_ref::<gtk::ListItem>() {
            item.set_child(gtk::Widget::NONE);
        }
    });
    factory
}

/// A click shows what there is to know, and a right one the menu. What opens
/// hangs on `root`, as a row goes when it is scrolled away.
fn wire(line: &gtk::Box, occ: &Rc<Occ>, ctx: &Shared, root: &gtk::Box) {
    let at = |root: &glib::WeakRef<gtk::Box>, w: &gtk::Widget, spot: Option<(f64, f64)>| {
        let root = root.upgrade()?;
        let r = w.compute_bounds(&root)?;
        let (x, y) = (f64::from(r.x()), f64::from(r.y()));
        Some(match spot {
            Some((dx, dy)) => Anchor::new(&root, x + dx, y + dy, 1.0, 1.0),
            None => Anchor::new(&root, x, y, f64::from(r.width()), f64::from(r.height())),
        })
    };
    let click = gtk::GestureClick::new();
    let (key, act, on) = (occ.key.clone(), ctx.clone(), root.downgrade());
    click.connect_released(move |g, n, _, _| {
        let anchor = g.widget().filter(|_| n == 1).and_then(|w| at(&on, &w, None));
        if anchor.is_some() {
            act.borrow().emit(Act::Select(Some(key.clone()), anchor));
        }
    });
    line.add_controller(click);
    let menu = gtk::GestureClick::new();
    menu.set_button(3);
    let (key, act, on) = (occ.key.clone(), ctx.clone(), root.downgrade());
    menu.connect_pressed(move |g, _, x, y| {
        if let Some(anchor) = g.widget().and_then(|w| at(&on, &w, Some((x, y)))) {
            act.borrow().emit(Act::Menu { key: Some(key.clone()), at: None, all_day: false, anchor });
        }
    });
    crate::ui::context_menu::hold_for_menu(line, &menu);
    line.add_controller(menu);
}

impl super::CalendarPage {
    /// The panel says what the sheet beside it has, if it is there.
    pub(super) fn fill_beside(&self) {
        let events = &self.staged.events;
        // Back in the window as a list, it still fades with the sheet's own.
        if !events.root.is_mapped() || !self.search.is_empty() || self.view == super::View::Agenda {
            return;
        }
        let (first, mut days) = self.days_in_view();
        if self.view == super::View::Month {
            days.retain(|d| ctx::month_of(*d) == first);
        }
        let last = days.last().copied().unwrap_or(first);
        events.set(&self.title_of(first, last), &days, &self.shown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_rows_that_differ_are_made_again() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        let rows = |marks: &[u64]| -> Vec<Row> { marks.iter().map(|m| Row { day, occ: None, mark: *m }).collect() };
        assert_eq!(changed(&[1, 2, 3], &rows(&[1, 2, 3])), (3, 0, 0));
        assert_eq!(changed(&[1, 2, 3], &rows(&[1, 9, 3])), (1, 1, 1));
        assert_eq!(changed(&[1, 3], &rows(&[1, 2, 3])), (1, 0, 1));
        assert_eq!(changed(&[1, 1, 1], &rows(&[1, 1])), (2, 1, 0));
        assert_eq!(changed(&[], &rows(&[4, 5])), (0, 0, 2));
        assert_eq!(changed(&[4, 5], &rows(&[])), (0, 2, 0));
    }
}
