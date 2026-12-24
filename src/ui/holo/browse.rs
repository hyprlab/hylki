//! Bringing up the wall of all messages (`wall`) and picking one from it:
//! the cubes that do so, the pointer, the wheel and the keys over it, and
//! the pages on its tiles.

use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::prelude::*;
use gtk::{gdk, glib};

use crate::i18n::i18n;

use super::camera::{Layout, Rect};
use super::page::{self, Page};
use super::scene::{Key, Phase};
use super::wall::{Plan, Tile, Wall, BEYOND};
use super::{HoloEvent, HoloStage, State};

/// The paper a tile's page is set on, in pixels across: narrow, so that it
/// can be read at a tile's size.
const PAPER: f32 = 350.0;
/// A tile's page is drawn this much larger than the tile, for when that is
/// pointed at.
const LARGER: f32 = 1.12;
/// As many tiles are asked for at a time, and so long is spent on their
/// pages in one frame.
const ASK: usize = 30;
const BUDGET: Duration = Duration::from_millis(6);
/// The message picked is waited for this long before the wall goes.
const PATIENCE: Duration = Duration::from_millis(900);
/// A notch of the wheel, in rows.
const NOTCH: f64 = 0.55;

/// The widgets over the wall, and what it is waiting for.
pub(super) struct Browse {
    pub(super) tip: gtk::Box,
    subject: gtk::Label,
    sender: gtk::Label,
    pub(super) bar: gtk::Scrollbar,
    /// What the cubes do, beside them: a tooltip would lie on them.
    pub(super) hint: gtk::Label,
    /// The tile the tip speaks of.
    named: std::cell::Cell<Option<usize>>,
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
    pub(super) fn new() -> Self {
        let label = |class: &str| {
            let label = gtk::Label::new(None);
            label.add_css_class(class);
            label.set_xalign(0.0);
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            label.set_max_width_chars(44);
            label
        };
        let (subject, sender) = (label("heading"), label("holo-tip-sender"));
        subject.set_wrap(true);
        subject.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        subject.set_lines(2);
        let tip = gtk::Box::new(gtk::Orientation::Vertical, 2);
        tip.add_css_class("holo-tip");
        tip.set_can_target(false);
        tip.set_opacity(0.0);
        tip.append(&subject);
        tip.append(&sender);
        let bar = gtk::Scrollbar::new(gtk::Orientation::Vertical, Some(&gtk::Adjustment::default()));
        bar.add_css_class("holo-bar");
        bar.set_visible(false);
        let hint = gtk::Label::new(Some(&i18n("Show all messages")));
        hint.add_css_class("holo-tip");
        hint.add_css_class("holo-hint");
        hint.set_can_target(false);
        Self {
            hint,
            tip,
            subject,
            sender,
            bar,
            named: Default::default(),
            asked: Default::default(),
            picked: Default::default(),
            at: Default::default(),
            by_pointer: Default::default(),
            on_cubes: Default::default(),
        }
    }
}

/// Under the cubes, or over them where the window ends.
pub(super) fn hint_place(cubes: &Rect, hint: &gtk::Widget, w: i32, h: i32) -> gdk::Rectangle {
    let (_, wide, _, _) = hint.measure(gtk::Orientation::Horizontal, -1);
    let (_, high, _, _) = hint.measure(gtk::Orientation::Vertical, -1);
    let x = ((cubes.x + cubes.w / 2.0) as i32 - wide / 2).min(w - 12 - wide).max(12);
    let under = (cubes.y + cubes.h) as i32 + 4;
    let y = if under + high > h - 8 { cubes.y as i32 - 4 - high } else { under };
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
        let motion = gtk::EventControllerMotion::new();
        let weak = Rc::downgrade(&self.0);
        let over = move |motion: &gtk::EventControllerMotion, x: f64, y: f64| {
            let (Some(inner), Some(on)) = (weak.upgrade(), motion.widget()) else { return };
            let part = |at: f64, of: i32| (at / f64::from(of.max(1)) * 2.0 - 1.0).clamp(-1.0, 1.0) as f32;
            inner.browse.on_cubes.set(Some((part(x, on.width()), -part(y, on.height()))));
            let this = HoloStage(inner);
            // The tiles are made ready before the click.
            this.look_at_list();
            this.wake();
        };
        let enter = over.clone();
        motion.connect_enter(move |m, x, y| enter(m, x, y));
        motion.connect_motion(move |m, x, y| over(m, x, y));
        let weak = Rc::downgrade(&self.0);
        motion.connect_leave(move |_| {
            if let Some(inner) = weak.upgrade() {
                inner.browse.on_cubes.set(None);
                HoloStage(inner).wake();
            }
        });
        button.add_controller(motion);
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

    fn look_at_list(&self) {
        let told = std::mem::replace(&mut self.0.wall.borrow_mut().told, true);
        if !told {
            self.emit(HoloEvent::Browse(true));
        }
    }

    /// The list needs not be told of any more.
    fn leave_list(&self) {
        *self.0.wall.borrow_mut() = Wall::default();
        self.0.browse.bar.set_visible(false);
        self.0.browse.tip.set_opacity(0.0);
        self.0.browse.named.set(None);
        self.0.browse.asked.replace(0..0);
        self.0.browse.picked.set(None);
        self.with_painter(|p| p.keep_thumbs(|_| false));
        self.emit(HoloEvent::Browse(false));
    }

    pub(super) fn toggle_wall(&self) {
        if self.wall_up() {
            self.lower_wall();
        } else {
            self.raise_wall();
        }
    }

    fn raise_wall(&self) {
        let inner = &self.0;
        let rest = inner.scene.borrow().phase == Phase::Rest;
        if inner.state.get() != State::On || !rest || self.writing() {
            return;
        }
        self.look_at_list();
        self.close_drawers();
        let front = inner.scene.borrow().front();
        if let Some(front) = front {
            self.keep_face(front, false);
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
    pub(super) fn lower_wall(&self) {
        let inner = &self.0;
        if !self.wall_up() {
            return;
        }
        inner.browse.picked.set(None);
        {
            // What moved in the stack meanwhile did so out of sight.
            let mut scene = inner.scene.borrow_mut();
            if scene.phase == Phase::Rest && !scene.writing {
                scene.finish();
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

    fn name_cubes(&self, up: bool) {
        let name = if up { i18n("Back to the message") } else { i18n("Show all messages") };
        self.0.browse.hint.set_label(&name);
        self.0.cubes.update_property(&[gtk::accessible::Property::Label(&name)]);
    }

    fn wall_changed(&self) {
        let up = self.wall_up();
        self.name_cubes(up);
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
            let (was, first) = (wall.open, wall.total == 0);
            let changed = wall.tell(total, open, &plan, key_at);
            // Another folder, or the way here before the list was known.
            if wall.is_up() && (first || (wall.open != was && inner.browse.picked.get().is_none())) {
                let open = wall.open;
                wall.jump_to(open, &plan);
            }
            changed
        };
        if changed {
            inner.browse.asked.replace(0..0);
            self.wake();
        }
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
    fn wanted(&self, plan: &Plan) -> (Range<usize>, Range<usize>) {
        let wall = self.0.wall.borrow();
        let at = wall.rests_at(plan);
        let beyond = if wall.shows() { BEYOND * self.0.stage.height() as f32 } else { 0.0 };
        (plan.visible(at, wall.total, 0.0), plan.visible(at, wall.total, beyond))
    }

    /// Ask for tiles that are not known, those in view first.
    fn ask_tiles(&self, seen: &Range<usize>, all: &Range<usize>) -> bool {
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
                if has {
                    continue;
                }
                (tile.key, tile.page.clone())
            };
            if set && since.elapsed() > BUDGET {
                return (true, true);
            }
            let size = (PAPER, PAPER * plan.tile.1 / width);
            let finer = width * LARGER / PAPER * scale;
            let texture = page::draw(inner.stage.upcast_ref(), &renderer, &page, &inks, size, finer);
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
        let hint = &inner.browse.hint;
        // Not while it goes from where the cubes were to where they will be.
        if at.is_some() && !inner.wall.borrow().flying() {
            hint.add_css_class("shown");
        } else {
            hint.remove_css_class("shown");
        }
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
        if !inner.wall.borrow().shows() && at.is_none() && (showed || !inner.cubes.has_focus()) {
            self.leave_list();
            self.show_controls();
            return (true, false);
        }
        let (seen, all) = self.wanted(&plan);
        if up || !inner.wall.borrow().shows() {
            let known: std::collections::HashSet<Key> = {
                let mut wall = inner.wall.borrow_mut();
                wall.keep(&all);
                all.clone().filter_map(|i| wall.tile(i)).map(|t| t.key).collect()
            };
            self.with_painter(|p| p.keep_thumbs(|k| known.contains(&k)));
        }
        let asking = self.ask_tiles(&seen, &all);
        let (set, more) = self.set_thumbs(&plan, &seen, &all);
        let coming = self.with_painter(|p| p.bring_thumbs(ms)).unwrap_or(false);
        draw |= set || coming;
        self.follow_pick();
        if inner.wall.borrow().shows() {
            self.name_tile(&plan);
            self.move_bar(&plan);
            if draw {
                self.show_controls();
            }
        }
        let moving = inner.wall.borrow().moving();
        (draw || swinging, asking || more || moving || inner.browse.picked.get().is_some())
    }

    /// The wall goes once the stack is where the message picked puts it, and
    /// the nearest sheets have something on them.
    fn follow_pick(&self) {
        let inner = &self.0;
        let Some((key, since)) = inner.browse.picked.get() else { return };
        let there = inner.scene.borrow().front() == Some(key) && {
            let near = inner.scene.borrow().by_distance();
            let painter = inner.painter.borrow();
            near.iter().take(4).all(|k| painter.as_ref().is_some_and(|p| p.has_page(*k)))
        };
        if there || since.elapsed() > PATIENCE {
            self.lower_wall();
        }
    }

    fn pick_tile(&self, index: usize) {
        let inner = &self.0;
        let key = inner.wall.borrow().tile(index).map(|t| t.key);
        let Some(key) = key.filter(|_| inner.browse.picked.get().is_none()) else { return };
        if inner.wall.borrow().open == index {
            self.lower_wall();
            return;
        }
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
                self.lower_wall();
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

    /// Say whose message the tile pointed at is, and what about.
    fn name_tile(&self, plan: &Plan) {
        let inner = &self.0;
        let browse = &inner.browse;
        let over = inner.wall.borrow().over;
        if let Some(index) = over {
            let wall = inner.wall.borrow();
            let Some(tile) = wall.tile(index) else {
                browse.tip.set_opacity(0.0);
                return;
            };
            let who = if tile.page.date.is_empty() {
                tile.page.sender.clone()
            } else {
                format!("{} · {}", tile.page.sender, tile.page.date)
            };
            if browse.named.replace(Some(index)) != Some(index) || browse.sender.label() != who {
                browse.subject.set_label(&tile.page.subject);
                browse.sender.set_label(&who);
            }
        }
        let light = browse.named.get().map_or(0.0, |i| {
            let wall = inner.wall.borrow();
            wall.light(i) * wall.come(i, plan) * if over.is_some_and(|o| o != i) { 0.0 } else { 1.0 }
        });
        browse.tip.set_opacity(f64::from(light));
        if light > 0.0 {
            inner.stage.queue_allocate();
        } else if over.is_none() {
            browse.named.set(None);
        }
    }

    /// Where the tip goes: under its tile, or over it where that is too low.
    pub(super) fn tip_place(&self, w: i32, h: i32) -> gdk::Rectangle {
        let inner = &self.0;
        let tip = &inner.browse.tip;
        let layout: Layout = self.layout();
        // With none pointed at it is not seen, wherever it is.
        let index = inner.browse.named.get().unwrap_or(0);
        let placed = inner.wall.borrow().hangs(index, &self.plan());
        let tile = layout.project_rect(&placed.rect, placed.pose.z);
        let (_, natural, _, _) = tip.measure(gtk::Orientation::Horizontal, -1);
        let wide = natural.min(w - 24).max(1);
        let (_, high, _, _) = tip.measure(gtk::Orientation::Vertical, wide);
        let x = ((tile.x + tile.w / 2.0) as i32 - wide / 2).clamp(12, (w - 12 - wide).max(12));
        let under = (tile.y + tile.h) as i32 + 10;
        let y = if under + high > h - 12 { tile.y as i32 - 10 - high } else { under };
        gdk::Rectangle::new(x, y.clamp(12, (h - 12 - high).max(12)), wide, high.max(1))
    }

    fn move_bar(&self, plan: &Plan) {
        let inner = &self.0;
        let wall = inner.wall.borrow();
        let (most, target, shown) = (plan.most(wall.total), wall.target(), wall.shown());
        drop(wall);
        let bar = &inner.browse.bar;
        bar.set_visible(most > 0.0 && shown > 0.0);
        bar.set_opacity(f64::from(shown));
        bar.set_can_target(self.wall_up());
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
        if told {
            self.leave_list();
            self.name_cubes(false);
        }
    }
}
