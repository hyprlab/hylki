//! The agenda: what is coming up, day by day, as a list. The same list
//! shows search results, and one day's events for the month view's
//! "N more".

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use chrono::{Duration, NaiveDate};

use super::ctx::{long_day, Act, Anchor, Shared};
use crate::calendar::model::Occ;
use crate::i18n::i18n;

#[derive(Clone)]
pub(crate) struct Agenda {
    pub(crate) root: gtk::Stack,
    list: gtk::ListBox,
    empty: adw::StatusPage,
    ctx: Shared,
    /// Narrow: the day panel's list, its times one column of start times.
    compact: bool,
    /// Bumped each time the list is refilled, so a search's rows still
    /// being added stop when the next search or view takes the list.
    fill: Rc<Cell<u64>>,
}

/// Opens the calendar on a day.
pub(crate) type OpenDay = Rc<dyn Fn(NaiveDate)>;

/// The width of an event's dot, and of a task's check in its place.
const SWATCH: i32 = 13;

/// Search rows added at a time: a search that finds thousands keeps the
/// window answering while the rest come in.
const BATCH: usize = 150;

impl Agenda {
    pub(crate) fn new(ctx: Shared) -> Agenda {
        Agenda::build(ctx, false)
    }

    /// The day panel's narrow list.
    pub(crate) fn compact(ctx: Shared) -> Agenda {
        Agenda::build(ctx, true)
    }

    fn build(ctx: Shared, compact: bool) -> Agenda {
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("calendar-agenda");
        let clamp = adw::Clamp::new();
        clamp.set_maximum_size(760);
        clamp.set_child(Some(&list));
        let edge = if compact { 4 } else { 12 };
        clamp.set_margin_top(6);
        clamp.set_margin_bottom(18);
        clamp.set_margin_start(edge);
        clamp.set_margin_end(edge);
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
        scroller.set_vexpand(true);
        scroller.set_child(Some(&clamp));
        let empty = adw::StatusPage::new();
        empty.set_icon_name(Some("x-office-calendar-symbolic"));
        empty.add_css_class("compact");
        let root = gtk::Stack::new();
        root.add_named(&scroller, Some("list"));
        root.add_named(&empty, Some("empty"));
        Agenda {
            root,
            list,
            empty,
            ctx,
            compact,
            fill: Rc::new(Cell::new(0)),
        }
    }

    /// Empty the list, and stop any search rows still being added.
    fn clear(&self) {
        self.fill.set(self.fill.get() + 1);
        while let Some(row) = self.list.first_child() {
            self.list.remove(&row);
        }
    }

    /// Show `occs` (sorted by start), from `from` on, grouped by day. An
    /// event over several days is listed on each day it takes, up to
    /// `days` days. With `open`, each day's heading carries a button that
    /// opens the calendar on that day. Returns whether any day was listed.
    pub(crate) fn set(
        &self,
        occs: &[Occ],
        from: NaiveDate,
        days: i64,
        empty: (&str, &str),
        open: Option<&OpenDay>,
    ) -> bool {
        self.clear();
        let mut any = false;
        for i in 0..days {
            let day = from + Duration::days(i);
            let mut here: Vec<&Occ> = occs
                .iter()
                .filter(|o| o.first_day <= day && o.last_day >= day)
                .collect();
            if here.is_empty() {
                continue;
            }
            here.sort_by_key(|o| (!o.all_day, o.start));
            any = true;
            self.list.append(&day_heading(day, open));
            for o in here {
                self.list.append(&event_row(&self.ctx, o, Some(day), self.compact, None));
            }
        }
        self.empty.set_title(empty.0);
        self.empty.set_description(Some(empty.1));
        self.root
            .set_visible_child_name(if any { "list" } else { "empty" });
        any
    }

    /// Search results, in the order given: each occurrence once, under its
    /// own day. The first rows show at once and the rest follow in batches.
    pub(crate) fn results(&self, occs: Rc<Vec<Occ>>) {
        self.clear();
        let fill = self.fill.get();
        self.empty.set_title(&i18n("No Events Found"));
        self.empty.set_description(Some(&i18n("Try other words.")));
        self.root
            .set_visible_child_name(if occs.is_empty() { "empty" } else { "list" });
        let this = self.clone();
        let mut next = 0;
        let mut last: Option<NaiveDate> = None;
        // Whether rows are left to add.
        let mut add = move || {
            if this.fill.get() != fill {
                return false;
            }
            let end = (next + BATCH).min(occs.len());
            for o in &occs[next..end] {
                if last != Some(o.first_day) {
                    this.list.append(&day_heading(o.first_day, None));
                    last = Some(o.first_day);
                }
                this.list.append(&event_row(&this.ctx, o, None, this.compact, None));
            }
            next = end;
            next < occs.len()
        };
        if add() {
            gtk::glib::idle_add_local(move || {
                if add() {
                    gtk::glib::ControlFlow::Continue
                } else {
                    gtk::glib::ControlFlow::Break
                }
            });
        }
    }
}

/// What a list of events has over those of `day`.
pub(super) fn day_label(day: NaiveDate) -> gtk::Label {
    let today = chrono::Local::now().date_naive();
    let text = if day == today {
        format!("{} · {}", i18n("Today"), long_day(day))
    } else if day == today + Duration::days(1) {
        format!("{} · {}", i18n("Tomorrow"), long_day(day))
    } else {
        long_day(day)
    };
    let label = gtk::Label::new(Some(&text));
    label.set_halign(gtk::Align::Start);
    label.set_hexpand(true);
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.add_css_class("heading");
    if day == today {
        label.add_css_class("accent");
    }
    label
}

fn day_heading(day: NaiveDate, open: Option<&OpenDay>) -> gtk::ListBoxRow {
    let label = day_label(day);
    let row = gtk::ListBoxRow::new();
    row.set_activatable(false);
    row.set_selectable(false);
    row.add_css_class("calendar-agenda-day");
    match open {
        Some(open) => {
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            line.append(&label);
            let button = gtk::Button::from_icon_name("adw-external-link-symbolic");
            button.set_tooltip_text(Some(&i18n("Open in Calendar")));
            button.add_css_class("flat");
            button.add_css_class("calendar-agenda-open");
            button.set_valign(gtk::Align::Center);
            let open = open.clone();
            button.connect_clicked(move |_| open(day));
            line.append(&button);
            row.set_child(Some(&line));
        }
        None => row.set_child(Some(&label)),
    }
    row
}

/// What an event's row says of it.
pub(super) fn event_line(
    ctx: &Shared,
    o: &Occ,
    on: Option<NaiveDate>,
    compact: bool,
    times: Option<&gtk::SizeGroup>,
) -> gtk::Box {
    let c = ctx.borrow();
    let color = c.color(o);
    let standing = c.standing(o);
    let past = c.past(o);
    let task = c.task(o).copied();
    drop(c);
    let color = if past { color.with_alpha(0.5) } else { color };
    let hbox = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    hbox.add_css_class("calendar-agenda-event");
    match task {
        Some(t) => hbox.append(&task_check(ctx, o, &t)),
        None => {
            let swatch = gtk::DrawingArea::new();
            swatch.set_content_width(SWATCH);
            swatch.set_content_height(SWATCH);
            swatch.set_valign(gtk::Align::Center);
            swatch.set_draw_func(move |_, cr, w, h| {
                super::paint::dot(cr, f64::from(w) / 2.0, f64::from(h) / 2.0, 5.0, color);
            });
            hbox.append(&swatch);
        }
    }
    // Narrow, the start alone; the whole span is in the tooltip.
    let full = match task {
        Some(t) => task_time(o, &t),
        None => time_text(o, on),
    };
    let shown = if compact && !o.all_day && o.end > o.start && o.first_day == o.last_day {
        crate::datefmt::time(o.start)
    } else {
        full.clone()
    };
    let time = gtk::Label::new(Some(&shown));
    time.set_tooltip_text(Some(&full));
    time.add_css_class("dim-label");
    time.add_css_class("numeric");
    time.set_xalign(0.0);
    match times {
        Some(group) => group.add_widget(&time),
        None => time.set_width_chars(if compact { 8 } else { 18 }),
    }
    time.set_valign(gtk::Align::Start);
    hbox.append(&time);
    let words = gtk::Box::new(gtk::Orientation::Vertical, 2);
    words.set_hexpand(true);
    let mut title_text = o.comp.summary.clone();
    if title_text.is_empty() {
        title_text = i18n("Untitled");
    }
    let title = gtk::Label::new(Some(&title_text));
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    if times.is_some() {
        title.set_max_width_chars(POPOVER_TITLE_CHARS);
    }
    if standing.faded() || past {
        title.add_css_class("dim-label");
    }
    if standing.struck() {
        let attrs = gtk::pango::AttrList::new();
        attrs.insert(gtk::pango::AttrInt::new_strikethrough(true));
        title.set_attributes(Some(&attrs));
    }
    words.append(&title);
    if !o.comp.location.is_empty() {
        let place = gtk::Label::new(Some(&o.comp.location));
        place.set_xalign(0.0);
        place.add_css_class("dim-label");
        place.add_css_class("caption");
        place.set_ellipsize(gtk::pango::EllipsizeMode::End);
        if times.is_some() {
            place.set_max_width_chars(POPOVER_TITLE_CHARS);
        }
        words.append(&place);
    }
    hbox.append(&words);
    if o.in_series {
        let icon = gtk::Image::from_icon_name("media-playlist-repeat-symbolic");
        icon.add_css_class("dim-label");
        icon.set_tooltip_text(Some(&i18n("Repeats")));
        hbox.append(&icon);
    }
    hbox
}

/// One event, as the agenda, a search or a day's list shows it.
/// With `times`, for the month view's day popover: the time column is as
/// wide as the widest time in that group rather than a fixed width, and
/// the title asks for no more than a popover's width, wrapping past it.
pub(crate) fn event_row(
    ctx: &Shared,
    o: &Occ,
    on: Option<NaiveDate>,
    compact: bool,
    times: Option<&gtk::SizeGroup>,
) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_child(Some(&event_line(ctx, o, on, compact, times)));
    let key = o.key.clone();
    let ctx2 = ctx.clone();
    let click = gtk::GestureClick::new();
    click.connect_released(move |g, n, _, _| {
        let Some(w) = g.widget() else {
            return;
        };
        let act = if n == 2 {
            Act::Open(key.clone())
        } else {
            let (ww, hh) = (f64::from(w.width()), f64::from(w.height()));
            Act::Select(Some(key.clone()), Some(Anchor::new(&w, 0.0, 0.0, ww, hh)))
        };
        ctx2.borrow().emit(act);
    });
    row.add_controller(click);
    let key = o.key.clone();
    let ctx3 = ctx.clone();
    let menu = gtk::GestureClick::new();
    menu.set_button(3);
    menu.connect_pressed(move |g, _, x, y| {
        let Some(w) = g.widget() else {
            return;
        };
        ctx3.borrow().emit(Act::Menu {
            key: Some(key.clone()),
            at: None,
            all_day: false,
            anchor: Anchor::new(&w, x, y, 1.0, 1.0),
        });
    });
    crate::ui::context_menu::hold_for_menu(&row, &menu);
    row.add_controller(menu);
    row
}

/// A task's check in a list (#783): drawn as the views draw it, in the
/// place of an event's dot, so the times and titles stay in line.
fn task_check(ctx: &Shared, o: &Occ, t: &super::ctx::TaskMark) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_width(SWATCH);
    area.set_content_height(SWATCH);
    area.set_valign(gtk::Align::Center);
    let (mark, color) = (*t, if t.late { super::paint::NOW } else { t.color });
    area.set_draw_func(move |_, cr, w, h| {
        let r = f64::from(w.min(h)) / 2.0 - 1.0;
        super::paint::check(cr, f64::from(w) / 2.0, f64::from(h) / 2.0, r, color, mark.done);
    });
    if !t.writable {
        return area;
    }
    area.set_tooltip_text(Some(&if t.done {
        i18n("Mark as Not Completed")
    } else {
        i18n("Mark as Completed")
    }));
    area.set_cursor_from_name(Some("pointer"));
    let click = gtk::GestureClick::new();
    click.set_button(1);
    // Ahead of the row's own click, which would select the task instead.
    click.connect_pressed(|g, _, _, _| {
        g.set_state(gtk::EventSequenceState::Claimed);
    });
    let (key, ctx) = (o.key.clone(), ctx.clone());
    click.connect_released(move |_, _, _, _| ctx.borrow().emit(Act::Tick(key.clone())));
    area.add_controller(click);
    area
}

/// When a task is due, in a list under its day: overdue, at a time, or on
/// the day.
fn task_time(o: &Occ, t: &super::ctx::TaskMark) -> String {
    if t.late {
        i18n("Overdue")
    } else if o.all_day {
        i18n("Due")
    } else {
        crate::datefmt::time(o.start)
    }
}

/// "All day", "9:30 – 10:00", or for one day of a longer event, where it
/// starts or ends.
fn time_text(o: &Occ, on: Option<NaiveDate>) -> String {
    if o.all_day {
        return i18n("All day");
    }
    let t = crate::datefmt::time;
    match on {
        Some(day) if o.first_day != o.last_day => {
            if day == o.first_day {
                format!("{} –", t(o.start))
            } else if day == o.last_day {
                format!("– {}", t(o.end))
            } else {
                i18n("All day")
            }
        }
        _ if o.end > o.start => format!("{} – {}", t(o.start), t(o.end)),
        _ => t(o.start),
    }
}

/// The widest a title asks to be in the day popover before it wraps.
const POPOVER_TITLE_CHARS: i32 = 36;

/// A popover listing one day's events, for the month view's "N more".
pub(crate) fn day_popover(ctx: &Shared, day: NaiveDate, occs: &[Occ], anchor: &Anchor) {
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("calendar-agenda");
    let mut here: Vec<&Occ> = occs
        .iter()
        .filter(|o| o.first_day <= day && o.last_day >= day)
        .collect();
    here.sort_by_key(|o| (!o.all_day, o.start));
    let times = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
    for o in here {
        list.append(&event_row(ctx, o, Some(day), false, Some(&times)));
    }
    let title = gtk::Label::new(Some(&long_day(day)));
    title.add_css_class("heading");
    title.set_halign(gtk::Align::Start);
    let bx = gtk::Box::new(gtk::Orientation::Vertical, 6);
    bx.append(&title);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
    // As wide as the titles want (#762): without the natural width the
    // popover stayed at its minimum and the titles wrapped letter by letter.
    scroller.set_propagate_natural_height(true);
    scroller.set_propagate_natural_width(true);
    scroller.set_max_content_height(420);
    scroller.set_min_content_width(320);
    scroller.set_child(Some(&list));
    bx.append(&scroller);
    let pop = gtk::Popover::new();
    pop.set_child(Some(&bx));
    pop.set_parent(&anchor.widget);
    pop.set_pointing_to(Some(&anchor.rect));
    pop.connect_closed(|p| {
        let p = p.clone();
        gtk::glib::idle_add_local_once(move || p.unparent());
    });
    crate::ui::context_menu::popup(&pop);
}
