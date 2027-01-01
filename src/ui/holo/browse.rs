//! Bringing up the wall of all messages (`wall`) and picking one from it:
//! the cubes that do so, the pointer, the wheel and the keys over it, and
//! the pages on its tiles.

use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::prelude::*;
use gtk::{gdk, glib};


use super::camera::Rect;
use super::draw::Lay;
use super::page::{self, Page};
use super::scene::{Key, Phase};
use super::wall::{Plan, Tile, Wall, BEYOND};
use super::{HoloEvent, HoloStage, State};

/// The paper a tile's page is set on, in pixels across: narrow, so that it
/// can be read at a tile's size.
pub(super) const PAPER: f32 = 350.0;
/// A tile's page is drawn this much larger than the tile, for when that is
/// pointed at.
const LARGER: f32 = 1.12;
/// As many tiles are asked for at a time, and so long is spent on their
/// pages in one frame.
const ASK: usize = 30;
const BUDGET: Duration = Duration::from_millis(6);
/// The message picked is waited for this long before the wall goes.
const PATIENCE: Duration = Duration::from_millis(900);
/// Those in view count once they have kept still for so long, or if nothing
/// was told for this long.
const STILL: Duration = Duration::from_millis(110);
const UNTOLD: Duration = Duration::from_millis(450);
/// A notch of the wheel, in rows.
const NOTCH: f64 = 0.55;

/// The widgets over the wall, and what it is waiting for.
pub(super) struct Browse {
    pub(super) bar: gtk::Scrollbar,
    /// What the cubes do, beside them: a tooltip would lie on them.
    pub(super) hint: gtk::Label,
    /// Which of the controls that is for, as the layout counts them.
    pub(super) hinted: std::cell::Cell<usize>,
    /// Those in view, as the app was last told, and when; and those that are,
    /// since when.
    pub(super) seen: std::cell::RefCell<Range<usize>>,
    told_at: std::cell::Cell<Option<Instant>>,
    seeing: std::cell::RefCell<Option<(Range<usize>, Instant)>>,
    /// Tiles asked for and not come yet.
    asked: std::cell::RefCell<Range<usize>>,
    /// The message picked, and since when.
    picked: std::cell::Cell<Option<(Key, Instant)>>,
    /// Where the pointer is on the wall, and whether the tile pointed at is
    /// its choice or the keyboard's.
    at: std::cell::Cell<Option<(f64, f64)>>,
    by_pointer: std::cell::Cell<bool>,
    /// Where the pointer is on the cubes, from -1 to 1 each way.
    pub(super) on_cubes: std::cell::Cell<Option<(f32, f32)>>,
}

impl Browse {
    pub(super) fn forget_pick(&self) {
        self.picked.set(None);
    }

    pub(super) fn new() -> Self {
        let bar = gtk::Scrollbar::new(gtk::Orientation::Vertical, Some(&gtk::Adjustment::default()));
        bar.add_css_class("holo-bar");
        bar.set_visible(false);
        let hint = gtk::Label::new(None);
        hint.add_css_class("holo-tip");
        hint.add_css_class("holo-hint");
        hint.set_can_target(false);
        Self {
            hint,
            hinted: std::cell::Cell::new(2),
            bar,
            seen: Default::default(),
            told_at: Default::default(),
            seeing: Default::default(),
            asked: Default::default(),
            picked: Default::default(),
            at: Default::default(),
            by_pointer: Default::default(),
            on_cubes: Default::default(),
        }
    }
}

/// Under a control, or over it where the window ends.
pub(super) fn hint_place(control: &Rect, hint: &gtk::Widget, w: i32, h: i32) -> gdk::Rectangle {
    let (_, wide, _, _) = hint.measure(gtk::Orientation::Horizontal, -1);
    let (_, high, _, _) = hint.measure(gtk::Orientation::Vertical, -1);
    let x = ((control.x + control.w / 2.0) as i32 - wide / 2).min(w - 12 - wide).max(12);
    let under = (control.y + control.h) as i32 + 4;
    let y = if under + high > h - 8 { control.y as i32 - 4 - high } else { under };
    gdk::Rectangle::new(x, y, wide, high)
}

impl HoloStage {
    pub(super) fn plan(&self) -> Plan {
        let stage = &self.0.stage;
        Plan::new(stage.width().max(1) as f32, stage.height().max(1) as f32)
    }

    pub(super) fn wall_up(&self) -> bool {
        self.0.wall.borrow().is_up()
    }

    pub(super) fn wire_cubes(&self) {
        let button = &self.0.cubes;
        self.follow(button, |this, at| {
            this.0.browse.on_cubes.set(at);
            if at.is_some() {
                // The tiles are made ready before the click.
                this.look_at_list();
            }
        });
        let weak = Rc::downgrade(&self.0);
        button.connect_clicked(move |_| {
            if let Some(inner) = weak.upgrade() {
                inner.cubes_drawn.borrow_mut().ripple();
                HoloStage(inner).toggle_wall();
            }
        });
        let weak = Rc::downgrade(&self.0);
        self.0.browse.bar.adjustment().connect_value_changed(move |bar| {
            // Moved by hand, not to where the wall is going anyway.
            if let Some(inner) = weak.upgrade() {
                let this = HoloStage(inner);
                let going = this.0.wall.borrow().target();
                if (bar.value() - going).abs() > 0.5 {
                    this.0.wall.borrow_mut().scroll_to(bar.value(), &this.plan());
                    this.wake();
                }
            }
        });
    }

    pub(super) fn look_at_list(&self) {
        let told = std::mem::replace(&mut self.0.wall.borrow_mut().told, true);
        if !told {
            self.emit(HoloEvent::Browse(true));
        }
    }

    /// The list needs not be told of any more.
    fn leave_list(&self) {
        *self.0.wall.borrow_mut() = Wall::default();
        self.0.browse.bar.set_visible(false);
        self.0.browse.seen.replace(0..0);
        self.0.browse.asked.replace(0..0);
        self.0.browse.picked.set(None);
        self.with_painter(|p| {
            p.keep_thumbs(|_| false);
            p.keep_slips(|_| false);
        });
        self.emit(HoloEvent::Browse(false));
    }

    fn toggle_wall(&self) {
        if self.wall_up() {
            self.leave_wall();
        } else {
            self.raise_wall();
            // Nothing comes up over what is being written.
            if !self.writing() {
                self.pick_wall(true);
            }
        }
    }

    /// Down from it to what is under it, to stay there.
    fn leave_wall(&self) {
        self.lower_wall();
        self.pick_wall(false);
    }

    pub(super) fn raise_wall(&self) {
        let inner = &self.0;
        // The window may still be coming apart: its parts then go where they
        // hang on the wall.
        let rest = matches!(inner.scene.borrow().phase, Phase::Rest | Phase::In);
        if inner.state.get() != State::On || !rest || self.writing() || !self.clear_for_wall() {
            return;
        }
        self.look_at_list();
        self.close_drawers();
        let front = inner.scene.borrow().front();
        if let Some(front) = front {
            self.keep_face(front, false, Lay::Now);
        }
        self.hide_face();
        inner.over.set(None);
        inner.browse.at.set(None);
        {
            let mut wall = inner.wall.borrow_mut();
            wall.raise(&self.plan());
            if self.still_life() {
                wall.finish();
            }
        }
        self.free_keys();
        self.wall_changed();
    }

    /// Back to the stack.
    pub(crate) fn lower_wall(&self) {
        let inner = &self.0;
        if !self.wall_up() {
            return;
        }
        inner.browse.picked.set(None);
        {
            // What moved in the stack meanwhile did so out of sight.
            let mut scene = inner.scene.borrow_mut();
            if scene.phase == Phase::Rest && !scene.writing {
                scene.finish_stack();
            }
            let mut wall = inner.wall.borrow_mut();
            wall.lower();
            if self.still_life() {
                wall.finish();
            }
        }
        inner.changed.set(Instant::now());
        self.wall_changed();
    }

    /// Which of the three views is up, for those who cannot see it.
    pub(super) fn tell_view(&self) {
        let inner = &self.0;
        let (wall, list) = (self.wall_up(), self.list_up() || self.pane_leads() || inner.beside.is_up());
        for (button, on) in [(&inner.slabs.button, list && !wall), (&inner.sheaf.button, !list && !wall), (&inner.cubes, wall)] {
            let on = if on { gtk::AccessibleTristate::True } else { gtk::AccessibleTristate::False };
            button.update_state(&[gtk::accessible::State::Pressed(on)]);
        }
        for (button, way) in [&inner.deeper, &inner.nearer].into_iter().zip(self.ways()) {
            button.update_property(&[gtk::accessible::Property::Label(&self.way_name(way))]);
        }
    }

    /// An arrow was clicked that leads `way`.
    pub(super) fn go(&self, way: i32) {
        if !self.wall_up() {
            return self.emit(HoloEvent::Step(way));
        }
        let plan = self.plan();
        self.0.wall.borrow_mut().turn(way, &plan);
        self.wake();
    }

    fn wall_changed(&self) {
        self.tell_view();
        self.0.stage.queue_allocate();
        self.show_controls();
        self.wake();
    }

    /// The list as it is now, in the order it has: how many conversations,
    /// and at which of them the open one is.
    pub(crate) fn set_wall(&self, total: usize, open: Option<usize>, key_at: impl Fn(usize) -> Option<Key>) {
        let inner = &self.0;
        let plan = self.plan();
        let changed = {
            let mut wall = inner.wall.borrow_mut();
            if !wall.told {
                return;
            }
            let known = wall.known();
            let (was, first) = (wall.open, wall.total == 0);
            let changed = wall.tell(total, open, &plan, key_at);
            // Another folder, or the way here before the list was known.
            if wall.is_up() && (first || (wall.open != was && inner.browse.picked.get().is_none())) {
                let open = wall.open;
                wall.jump_to(open, &plan);
            }
            let mut reel = inner.listing.reel.borrow_mut();
            if reel.shows() {
                reel.tell(total, wall.open, &known, |key| wall.place_of(key), &self.column());
            }
            changed
        };
        if changed {
            inner.browse.asked.replace(0..0);
            let bare = inner.wall.borrow().shows() && inner.wall.borrow().known().is_empty();
            if bare {
                // By the next frame, or that one has an empty wall.
                let (seen, all) = self.wanted(&plan);
                self.ask_tiles(&seen, &all);
            }
            self.wake();
        }
    }

    /// What the messages known are said to be, and whether each has a face.
    pub(crate) fn known_marks(&self) -> Vec<(usize, Key, super::Marks, bool)> {
        let wall = self.0.wall.borrow();
        let known = wall.known();
        known.into_iter().filter_map(|(key, i)| wall.tile(i).map(|t| (i, key, t.page.marks, t.page.face.is_some()))).collect()
    }

    pub(crate) fn add_tiles(&self, tiles: Vec<(usize, Key, Page)>) {
        {
            let mut wall = self.0.wall.borrow_mut();
            for (index, key, page) in tiles {
                wall.add(index, Tile { key, page });
            }
        }
        self.0.browse.asked.replace(0..0);
        self.wake();
    }

    /// The tiles there is a use for: those in view, and some round them.
    pub(super) fn wanted(&self, plan: &Plan) -> (Range<usize>, Range<usize>) {
        let wall = self.0.wall.borrow();
        let at = wall.rests_at(plan);
        let beyond = if wall.shows() { BEYOND * self.0.stage.height() as f32 } else { 0.0 };
        (plan.visible(at, wall.total, 0.0), plan.visible(at, wall.total, beyond))
    }

    /// Tell the app which are in view once those are others, but not of all
    /// that only fly past. Whether it still is to be told.
    pub(super) fn tell_seen(&self, seen: &Range<usize>) -> bool {
        let browse = &self.0.browse;
        if seen.is_empty() || *browse.seen.borrow() == *seen {
            return false;
        }
        let since = {
            let mut seeing = browse.seeing.borrow_mut();
            match &*seeing {
                Some((was, since)) if was == seen => *since,
                _ => seeing.insert((seen.clone(), Instant::now())).1,
            }
        };
        let first = browse.seen.borrow().is_empty();
        let late = browse.told_at.get().is_none_or(|at| at.elapsed() > UNTOLD);
        if !first && !late && since.elapsed() < STILL {
            return true;
        }
        browse.seen.replace(seen.clone());
        browse.told_at.set(Some(Instant::now()));
        self.emit(HoloEvent::InView(seen.clone()));
        false
    }

    /// Ask for tiles that are not known, those in view first.
    pub(super) fn ask_tiles(&self, seen: &Range<usize>, all: &Range<usize>) -> bool {
        if !self.0.browse.asked.borrow().is_empty() {
            return true;
        }
        let missing = {
            let wall = self.0.wall.borrow();
            let next = seen.clone().chain(all.clone()).find(|i| wall.tile(*i).is_none());
            next.map(|from| {
                let to = (from..all.end).take(ASK).take_while(|i| wall.tile(*i).is_none()).count();
                from..from + to
            })
        };
        let Some(missing) = missing else { return false };
        self.0.browse.asked.replace(missing.clone());
        self.emit(HoloEvent::Tiles(missing));
        true
    }

    /// Set pages of tiles for as long as a frame can spare.
    fn set_thumbs(&self, plan: &Plan, seen: &Range<usize>, all: &Range<usize>) -> (bool, bool) {
        let inner = &self.0;
        let Some(native) = inner.stage.native() else { return (false, false) };
        let inks = inner.look.borrow().as_ref().map(|(_, i)| *i);
        let (Some(renderer), Some(inks)) = (native.renderer(), inks) else { return (false, false) };
        let scale = native.surface().map_or(1.0, |s| s.scale()) as f32;
        let width = plan.tile.0;
        let since = Instant::now();
        let mut set = false;
        for index in seen.clone().chain(all.clone()) {
            let (key, page) = {
                let wall = inner.wall.borrow();
                let Some(tile) = wall.tile(index) else { continue };
                let has = inner.painter.borrow().as_ref().is_none_or(|p| p.has_thumb(tile.key, width));
                if has && !inner.mails.is_new(tile.key) && !inner.renewed.borrow().contains(&tile.key) {
                    continue;
                }
                (tile.key, tile.page.clone())
            };
            if set && since.elapsed() > BUDGET {
                return (true, true);
            }
            inner.renewed.borrow_mut().remove(&key);
            let size = (PAPER, PAPER * plan.tile.1 / width);
            let finer = width * LARGER / PAPER * scale;
            let texture = page::draw(inner.stage.upcast_ref(), &page, &inks, inner.mails.take(key).as_ref(), size, finer).render(&renderer);
            let in_view = inner.wall.borrow().shows() && seen.contains(&index);
            if let Some(Err(why)) = self.with_painter(|p| p.set_thumb(key, &texture, width, in_view)) {
                tracing::warn!(target: "hylki::holo", "no tile for {key:?}: {why}");
            }
            set = true;
        }
        (set, false)
    }

    /// The wall's part of a frame of the clock: whether there is something
    /// new to draw, and whether something is still to come.
    pub(super) fn tick_wall(&self, ms: f32) -> (bool, bool) {
        let inner = &self.0;
        let still = self.still_life();
        let on = inner.state.get() == State::On;
        let (at, pressed) = (
            inner.browse.on_cubes.get().filter(|_| on),
            inner.cubes.state_flags().contains(gtk::StateFlags::ACTIVE),
        );
        let shown = inner.wall.borrow().shown();
        let swinging = inner.cubes_drawn.borrow_mut().step(ms, at, pressed, shown, still);
        if !inner.wall.borrow().told {
            return (swinging, false);
        }
        if on && (self.writing() || inner.drawer.get() > 0.0) {
            self.lower_wall();
        }
        let plan = self.plan();
        let (showed, mut draw) = {
            let mut wall = inner.wall.borrow_mut();
            let showed = wall.shows();
            // The window may have changed its size.
            let to = wall.target();
            wall.scroll_to(to, &plan);
            let moved = wall.step(ms);
            if still && moved {
                wall.finish();
            }
            (showed, moved)
        };
        // The wall moves under a pointer that stands still.
        if inner.browse.by_pointer.get() && inner.wall.borrow().moving() {
            draw |= self.point_at();
        }
        let up = self.wall_up();
        // Only looked at in passing, and for the cubes alone.
        let idle = !inner.wall.borrow().shows() && at.is_none() && (showed || !inner.cubes.has_focus());
        let listed = self.list_shows() || inner.slabs.at.get().is_some();
        if idle && !listed {
            self.leave_list();
            self.show_controls();
            return (true, false);
        }
        let (seen, all) = if idle { (0..0, 0..0) } else { self.wanted(&plan) };
        if up || !inner.wall.borrow().shows() {
            let slips = if listed { self.slips_wanted(&self.column()).1 } else { 0..0 };
            let (known, on_slips): (HashSet<Key>, HashSet<Key>) = {
                let mut wall = inner.wall.borrow_mut();
                wall.keep(&[all.clone(), slips.clone()]);
                let keys = |range: Range<usize>| range.filter_map(|i| wall.key_at(i)).collect();
                (keys(all.clone()), keys(slips))
            };
            let reel = inner.listing.reel.borrow();
            self.with_painter(|p| {
                p.keep_thumbs(|k| known.contains(&k));
                p.keep_slips(|k| on_slips.contains(&k) || reel.is_out(k));
            });
        }
        if idle {
            if showed {
                inner.browse.bar.set_visible(false);
                self.show_controls();
            }
            return (draw || swinging || showed, false);
        }
        let untold = self.tell_seen(&seen);
        let asking = self.ask_tiles(&seen, &all);
        self.ask_mails(&seen);
        let (set, more) = self.set_thumbs(&plan, &seen, &all);
        let coming = self.with_painter(|p| p.bring_thumbs(ms)).unwrap_or(false);
        draw |= set || coming;
        self.follow_pick();
        if inner.wall.borrow().shows() {
            self.move_bar(&plan);
            if draw {
                self.show_controls();
            }
        }
        let moving = inner.wall.borrow().moving();
        (draw || swinging, asking || untold || more || moving || inner.browse.picked.get().is_some())
    }

    /// The wall goes once the stack is where the message picked puts it, and
    /// the nearest sheets have something on them.
    fn follow_pick(&self) {
        let inner = &self.0;
        let Some((key, since)) = inner.browse.picked.get() else { return };
        let there = inner.scene.borrow().front() == Some(key) && {
            let near = inner.scene.borrow().by_distance();
            let painter = inner.painter.borrow();
            near.iter().take(4).all(|k| painter.as_ref().is_some_and(|p| p.shows_page(*k)))
        };
        if there || since.elapsed() > PATIENCE {
            self.lower_wall();
        }
    }

    pub(super) fn pick_tile(&self, index: usize) {
        let inner = &self.0;
        let key = inner.wall.borrow().tile(index).map(|t| t.key);
        let Some(key) = key.filter(|_| inner.browse.picked.get().is_none()) else { return };
        if inner.wall.borrow().open == index {
            self.leave_wall();
            return;
        }
        self.pick_wall(false);
        inner.browse.picked.set(Some((key, Instant::now())));
        self.emit(HoloEvent::Open(key));
        self.wake();
    }

    // ---- The pointer, the wheel and the keys ----

    /// The pointer over the wall, or gone from it. `false` when there is
    /// none, and it is over the stack.
    pub(super) fn hover_wall(&self, at: Option<(f64, f64)>) -> bool {
        let inner = &self.0;
        if !inner.wall.borrow().shows() {
            return false;
        }
        // GTK tells of a pointer that stands still too, each time something
        // was laid out under it.
        if inner.browse.at.replace(at) != at {
            inner.browse.by_pointer.set(true);
            if self.point_at() {
                self.wake();
            }
        }
        true
    }

    /// The tile under the pointer is the one pointed at. Whether that is
    /// another one now.
    fn point_at(&self) -> bool {
        let inner = &self.0;
        let at = inner.browse.at.get().filter(|_| self.wall_up());
        let over = at.and_then(|(x, y)| inner.wall.borrow().pick(&self.layout(), &self.plan(), x as f32, y as f32));
        if over == inner.wall.borrow().over {
            return false;
        }
        inner.wall.borrow_mut().over = over;
        self.point(over.is_some());
        true
    }

    /// A click on the wall. `false` when there is none.
    pub(super) fn click_wall(&self, x: f64, y: f64) -> bool {
        let inner = &self.0;
        if !inner.wall.borrow().shows() {
            return false;
        }
        if self.wall_up() {
            let on = inner.wall.borrow().pick(&self.layout(), &self.plan(), x as f32, y as f32);
            if let Some(index) = on {
                self.pick_tile(index);
            }
        }
        true
    }

    /// Scroll the wall by `notches` of a wheel, or by `pixels`. `false` when
    /// there is none.
    pub(super) fn scroll_wall(&self, notches: f64, pixels: f64) -> bool {
        if !self.0.wall.borrow().shows() {
            return false;
        }
        let plan = self.plan();
        {
            let mut wall = self.0.wall.borrow_mut();
            let to = wall.target() + notches * NOTCH * f64::from(plan.tile.1) + pixels;
            wall.scroll_to(to, &plan);
        }
        self.wake();
        true
    }

    /// A key while the wall is up: it has them all but those held with
    /// Ctrl or Alt, or a Delete would go to the message behind it.
    pub(super) fn wall_key(&self, key: gdk::Key) -> glib::Propagation {
        use gdk::Key as K;
        let inner = &self.0;
        let plan = self.plan();
        inner.browse.by_pointer.set(false);
        let page = ((inner.stage.height() as f32 / (plan.tile.1 * 1.12)) as i64 - 1).max(1);
        let (columns, rows) = match key {
            K::Escape => {
                self.leave_wall();
                return glib::Propagation::Stop;
            }
            K::Return | K::KP_Enter | K::space => {
                let over = inner.wall.borrow().over;
                if let Some(over) = over {
                    self.pick_tile(over);
                }
                return glib::Propagation::Stop;
            }
            K::Left | K::KP_Left => (-1, 0),
            K::Right | K::KP_Right => (1, 0),
            K::Up | K::KP_Up => (0, -1),
            K::Down | K::KP_Down => (0, 1),
            K::Page_Up | K::KP_Page_Up => (0, -page),
            K::Page_Down | K::KP_Page_Down => (0, page),
            K::Home | K::KP_Home | K::End | K::KP_End => {
                let end = matches!(key, K::End | K::KP_End);
                let mut wall = inner.wall.borrow_mut();
                let last = wall.total.saturating_sub(1);
                wall.over = (wall.total > 0).then_some(if end { last } else { 0 });
                wall.scroll_to(if end { f64::INFINITY } else { 0.0 }, &plan);
                drop(wall);
                self.wake();
                return glib::Propagation::Stop;
            }
            K::Delete | K::KP_Delete | K::BackSpace => return glib::Propagation::Stop,
            _ if key.to_unicode().is_some_and(|c| !c.is_control()) => return glib::Propagation::Stop,
            _ => return glib::Propagation::Proceed,
        };
        {
            let mut wall = inner.wall.borrow_mut();
            wall.over = wall.step_from(columns, rows, &plan);
            if let Some(over) = wall.over {
                wall.show(over, &plan);
            }
        }
        self.wake();
        glib::Propagation::Stop
    }

    /// A finger drags the wall as it would a page.
    pub(super) fn wire_drag(&self, area: &impl IsA<gtk::Widget>) {
        let drag = gtk::GestureDrag::new();
        drag.set_touch_only(true);
        let from = Rc::new(std::cell::Cell::new(None::<(f64, Instant, f64)>));
        let weak = Rc::downgrade(&self.0);
        let start = from.clone();
        drag.connect_drag_begin(move |_, _, _| {
            let target = weak.upgrade().filter(|i| i.wall.borrow().is_up()).map(|i| i.wall.borrow().target());
            start.set(target.map(|t| (t, Instant::now(), 0.0)));
        });
        let weak = Rc::downgrade(&self.0);
        let last = from.clone();
        drag.connect_drag_update(move |drag, _, dy| {
            let (Some(inner), Some((base, _, _))) = (weak.upgrade(), last.get()) else { return };
            if dy.abs() > 8.0 {
                drag.set_state(gtk::EventSequenceState::Claimed);
                last.set(Some((base, Instant::now(), dy)));
                let this = HoloStage(inner);
                this.0.wall.borrow_mut().scroll_to(base - dy, &this.plan());
                this.wake();
            }
        });
        let weak = Rc::downgrade(&self.0);
        drag.connect_drag_end(move |_, _, dy| {
            let (Some(inner), Some((_, at, before))) = (weak.upgrade(), from.take()) else { return };
            // Let go while it moves, it goes on a little.
            let secs = at.elapsed().as_secs_f64();
            if secs < 0.05 && before != 0.0 {
                HoloStage(inner).scroll_wall(0.0, (before - dy) * 12.0);
            }
        });
        area.add_controller(drag);
    }

    pub(super) fn point(&self, hand: bool) {
        let name = hand.then_some("pointer");
        if let Some(area) = self.0.area.borrow().as_ref() {
            area.set_cursor_from_name(name);
        }
        self.0.strip.set_cursor_from_name(name);
    }

    // ---- What lies over it ----

    fn move_bar(&self, plan: &Plan) {
        let inner = &self.0;
        let wall = inner.wall.borrow();
        let (most, target, shown) = (plan.most(wall.total), wall.target(), wall.shown());
        drop(wall);
        let bar = &inner.browse.bar;
        bar.set_visible(most > 0.0 && shown > 0.0);
        bar.set_opacity(f64::from(shown * inner.controls.get()));
        bar.set_can_target(self.wall_up() && inner.controls.get() > 0.5);
        let page = f64::from(inner.stage.height());
        let adjustment = bar.adjustment();
        if (adjustment.upper(), adjustment.page_size(), adjustment.value()) != (most + page, page, target) {
            adjustment.configure(target, 0.0, most + page, page * 0.1, page * 0.9, page);
        }
    }

    /// The wall is gone with the stage.
    pub(super) fn strike_wall(&self) {
        let told = self.0.wall.borrow().told;
        self.0.browse.on_cubes.set(None);
        *self.0.cubes_drawn.borrow_mut() = Default::default();
        *self.0.sways.borrow_mut() = Default::default();
        if told {
            self.leave_list();
            self.tell_view();
        }
    }
}
