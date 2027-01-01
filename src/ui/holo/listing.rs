//! Bringing up the list of messages (`reel`) and picking one from it: the
//! slabs that do so, the pointer, the wheel and the keys over it, and what is
//! on its slips. What is on the list the wall is told (`browse`), whichever of
//! the two asks for it.

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::prelude::*;
use gtk::{gdk, glib};

use crate::config::HoloView;
use crate::i18n::{i18n, i18n_c};

use super::camera::Layout;
use super::draw::Lay;
use super::film::to;
use super::column::{Column, HIGH};
use super::reel::{Reel, BEYOND};
use super::scene::{Key, Phase};
use super::{slip, HoloEvent, HoloStage, State};

/// So long is spent on slips in one frame.
const BUDGET: Duration = Duration::from_millis(5);
/// The message picked in a narrow window is waited for this long before the
/// list goes.
const PATIENCE: Duration = Duration::from_millis(900);
/// A notch of the wheel, in slips.
const NOTCH: f64 = 1.3;
/// How long the scrollbar stays after the wheel.
const LINGERS: Duration = Duration::from_millis(900);
/// A slip is drawn this much larger than it hangs, for when it comes nearer.
const LARGER: f32 = 1.12;

pub(super) struct Listing {
    pub(super) reel: RefCell<Reel>,
    pub(super) bar: gtk::Scrollbar,
    /// How what is there stands, of what was picked for it. The wall may be
    /// down for something else, such as a reply.
    wanted: Cell<HoloView>,
    /// In a window too narrow for both the message is up and not the list, or
    /// is to be once it is this one.
    stowed: Cell<bool>,
    stows: Cell<Option<(Key, Instant)>>,
    /// The card that was clicked: the list stays as it is for that one.
    clicked: Cell<Option<Key>>,
    /// The wall is to come up once the list has gone.
    to_wall: Cell<bool>,
    /// Where the pointer is, and whether the slip pointed at is its choice.
    at: Cell<Option<(f64, f64)>>,
    by_pointer: Cell<bool>,
    /// How much of the scrollbar shows, and when the list was last scrolled.
    bar_shown: Cell<f32>,
    scrolled: Cell<Option<Instant>>,
}

impl Listing {
    pub(super) fn new() -> Self {
        let bar = gtk::Scrollbar::new(gtk::Orientation::Vertical, Some(&gtk::Adjustment::default()));
        bar.add_css_class("holo-bar");
        bar.add_css_class("slim");
        bar.set_visible(false);
        Self {
            reel: RefCell::default(),
            bar,
            wanted: Cell::default(),
            stowed: Cell::default(),
            stows: Cell::default(),
            clicked: Cell::default(),
            to_wall: Cell::default(),
            at: Cell::default(),
            by_pointer: Cell::default(),
            bar_shown: Cell::default(),
            scrolled: Cell::default(),
        }
    }

    pub(super) fn is_stowed(&self) -> bool {
        self.stowed.get()
    }

    pub(super) fn stow(&self, stowed: bool) {
        self.stowed.set(stowed);
    }

    /// Beside the list, between that and the message.
    pub(super) fn bar_place(&self, layout: &Layout) -> gdk::Rectangle {
        let (_, wide, _, _) = self.bar.measure(gtk::Orientation::Horizontal, -1);
        let (list, off) = (layout.list, if layout.split { 25.0 } else { 0.0 });
        let x = ((list.x + list.w + off) as i32).min(layout.width as i32 - wide);
        gdk::Rectangle::new(x, list.y as i32 + 24, wide, (list.h as i32 - 48).max(1))
    }
}

impl HoloStage {
    pub(super) fn column(&self) -> Column {
        let stage = &self.0.stage;
        let (most, cards) = (self.0.lives.borrow().most, self.0.lives.borrow().cards);
        Column::new(&Layout::cut(stage.width().max(1) as f32, stage.height().max(1) as f32, most).before_list(1.0, cards))
    }

    /// Whether the list is up, so that the keys and arrows go up and down it.
    pub(super) fn list_up(&self) -> bool {
        self.0.listing.reel.borrow().is_up()
    }

    /// Whether anything asks for what is on the list.
    pub(super) fn list_shows(&self) -> bool {
        self.0.listing.reel.borrow().shows()
    }

    pub(super) fn wire_slabs(&self) {
        let button = &self.0.slabs.button;
        self.follow(button, |this, at| {
            this.0.slabs.at.set(at);
            if at.is_some() {
                // The slips are made ready before the click.
                this.look_at_list();
            }
        });
        let weak = Rc::downgrade(&self.0);
        button.connect_clicked(move |_| {
            if let Some(inner) = weak.upgrade().filter(|i| i.state.get() == State::On) {
                inner.slabs.drawn.borrow_mut().ripple();
                HoloStage(inner).toggle_list();
            }
        });
        let weak = Rc::downgrade(&self.0);
        self.0.listing.bar.adjustment().connect_value_changed(move |bar| {
            // Moved by hand, not to where the list is going anyway.
            if let Some(inner) = weak.upgrade() {
                let this = HoloStage(inner);
                let going = this.0.listing.reel.borrow().target();
                if (bar.value() - going).abs() > 0.5 {
                    this.0.listing.reel.borrow_mut().scroll_to(bar.value(), &this.column());
                    this.wake();
                }
            }
        });
    }

    pub(super) fn wire_sheaf(&self) {
        let button = &self.0.sheaf.button;
        self.follow(button, |this, at| this.0.sheaf.at.set(at));
        let weak = Rc::downgrade(&self.0);
        button.connect_clicked(move |_| {
            if let Some(inner) = weak.upgrade().filter(|i| i.state.get() == State::On) {
                inner.sheaf.drawn.borrow_mut().ripple();
                HoloStage(inner).back_to_stack();
            }
        });
    }

    /// What is there is to stand like this, once it next comes up.
    pub(crate) fn want(&self, view: HoloView) {
        self.0.listing.wanted.set(view);
    }

    pub(super) fn wants_list(&self) -> bool {
        self.0.listing.wanted.get().list
    }

    pub(super) fn wants_wall(&self) -> bool {
        self.0.listing.wanted.get().grid
    }

    /// It was picked that it stands like this.
    fn pick_view(&self, view: HoloView) {
        if self.0.listing.wanted.replace(view) != view {
            self.emit(HoloEvent::View(view));
        }
    }

    /// The wall was picked, or what is under it.
    pub(super) fn pick_wall(&self, grid: bool) {
        self.pick_view(HoloView { grid, ..self.0.listing.wanted.get() });
    }

    /// The mode comes on: with the message in front where there is not room
    /// for both.
    pub(super) fn begin_list(&self) {
        self.0.listing.stowed.set(true);
        self.0.listing.stows.set(None);
        if self.wants_list() && !self.has_pane() {
            self.look_at_list();
        }
    }

    fn toggle_list(&self) {
        if self.has_pane() {
            return self.toggle_beside();
        }
        let listing = &self.0.listing;
        if self.wall_up() {
            // From one to the other, whether the list was up before or not.
            self.lower_wall();
            listing.stowed.set(false);
            self.pick_view(HoloView { list: true, grid: false });
        } else if self.list_up() && !self.column().split {
            listing.stowed.set(true);
        } else {
            listing.stowed.set(false);
            self.pick_view(HoloView { list: !self.list_up(), grid: false });
        }
        self.wake();
    }

    /// From the list or the wall, or from the wall with the list under it.
    fn back_to_stack(&self) {
        self.0.listing.to_wall.set(false);
        self.lower_wall();
        self.pick_view(HoloView::default());
        self.wake();
    }

    /// Before the wall comes up: a list that covers the message goes first.
    pub(super) fn clear_for_wall(&self) -> bool {
        if self.list_shows() && !self.column().split {
            self.0.listing.stowed.set(true);
            self.0.listing.to_wall.set(true);
            self.wake();
            return false;
        }
        !self.0.listing.reel.borrow().flying()
    }

    /// The list up or gone, by all there is to it. It makes way for what is
    /// being written, and comes back after that.
    pub(super) fn sync_list(&self) {
        let inner = &self.0;
        let listing = &inner.listing;
        if inner.state.get() == State::Closing && inner.paused.get() {
            return;
        }
        let column = self.column();
        let to = inner.state.get() == State::On
            && self.wants_list()
            && !self.has_pane()
            && !inner.scene.borrow().writing
            && (column.split || !listing.stowed.get());
        if to == self.list_up() {
            return;
        }
        let on = inner.state.get() == State::On;
        let front = inner.scene.borrow().front();
        if on {
            self.look_at_list();
            if let Some(front) = front {
                self.keep_face(front, false, Lay::Now);
            }
            self.hide_face();
        }
        inner.over.set(None);
        listing.at.set(None);
        self.point(false);
        {
            let mut reel = listing.reel.borrow_mut();
            if to {
                let wall = inner.wall.borrow();
                reel.raise(front, wall.open, wall.total, &column);
            } else {
                reel.lower();
            }
            if self.still_life() {
                reel.finish(&column);
            }
        }
        self.tell_view();
        if on {
            self.paper_changed(front);
        }
    }

    /// Which way through the messages the two arrows lead. The upper one goes
    /// into the stack, and up the list or the wall.
    pub(super) fn ways(&self) -> [i32; 2] {
        if self.list_up() || self.wall_up() { [-1, 1] } else { [1, -1] }
    }

    /// Whether there is anything where each of them leads.
    pub(super) fn leads(&self) -> [bool; 2] {
        let inner = &self.0;
        let (wall, plan) = (inner.wall.borrow(), self.plan());
        self.ways().map(|way| if wall.is_up() { wall.leads(way, &plan) } else { inner.scene.borrow().has_place(way) })
    }

    /// What an arrow does that leads so far.
    pub(super) fn way_name(&self, way: i32) -> String {
        let [next, before] = self.0.lives.borrow().words.clone();
        match (self.wall_up(), way > 0) {
            (false, true) => next,
            (false, false) => before,
            (true, true) => i18n("Scroll down"),
            (true, false) => i18n("Scroll up"),
        }
    }

    /// The stack has another message in front.
    pub(super) fn turn_list(&self, front: Option<Key>) {
        let listing = &self.0.listing;
        if listing.stows.get().is_some_and(|(key, _)| front == Some(key)) {
            listing.stows.set(None);
            listing.stowed.set(true);
        }
        let open = self.0.wall.borrow().open;
        let mut reel = listing.reel.borrow_mut();
        reel.turn_to(front, open);
        if reel.shows() {
            let column = self.column();
            // Where it is it was seen well enough to be clicked, and among
            // cards that have all moved it would have to be looked for.
            let clicked = listing.clicked.take().is_some_and(|key| front == Some(key));
            if !(clicked && column.cards()) {
                reel.show(open, &column);
            }
            if self.still_life() {
                reel.finish(&column);
            }
        }
    }

    /// The list's part of a frame of the clock: whether there is something
    /// new to draw, and whether something is still to come.
    pub(super) fn tick_list(&self, ms: f32) -> (bool, bool) {
        let inner = &self.0;
        let listing = &inner.listing;
        let still = self.still_life();
        let on = inner.state.get() == State::On;
        self.sync_list();
        // The one of the three stands that shows how the messages do.
        let listed = if self.pane_leads() { 1.0 } else { listing.reel.borrow().shown().max(inner.beside.shown()) };
        let rest = 1.0 - inner.wall.borrow().shown();
        let mut swinging = false;
        for (slabs, up) in [(&inner.slabs, listed * rest), (&inner.sheaf, (1.0 - listed) * rest)] {
            let at = slabs.at.get().filter(|_| on);
            let pressed = slabs.button.state_flags().contains(gtk::StateFlags::ACTIVE);
            swinging |= slabs.drawn.borrow_mut().step(ms, at, pressed, up, still);
        }
        if !self.list_shows() {
            if listing.to_wall.take() {
                self.raise_wall();
            }
            return (swinging, false);
        }
        if inner.paused.get() {
            return (swinging, true);
        }
        if listing.stows.get().is_some_and(|(_, since)| since.elapsed() > PATIENCE) {
            listing.stows.set(None);
            listing.stowed.set(true);
        }
        let column = self.column();
        let mut draw = {
            let (mut reel, wall) = (listing.reel.borrow_mut(), inner.wall.borrow());
            // The window may have changed its size.
            reel.fit(&column);
            let moved = reel.step(ms, &column, |i| wall.key_at(i));
            if still && moved {
                reel.finish(&column);
            }
            moved
        };
        // The list moves under a pointer that stands still.
        if listing.by_pointer.get() && listing.reel.borrow().moving() {
            draw |= self.point_at_slip();
        }
        let (seen, all) = self.slips_wanted(&column);
        let walled = self.0.wall.borrow().shows();
        let clear = {
            let wall = self.0.wall.borrow();
            column.clear(listing.reel.borrow().rests_at(wall.open, wall.total, &column), wall.total)
        };
        let untold = !walled && self.tell_seen(&clear);
        let asking = self.ask_tiles(&seen, &all);
        let (set, more) = self.set_slips(&column, &seen, &all);
        draw |= set | self.with_painter(|p| p.bring_slips(ms)).unwrap_or(false);
        draw |= self.tick_list_bar(&column, ms);
        self.move_list_bar(&column);
        if draw {
            self.show_controls();
        }
        let moving = listing.reel.borrow().moving();
        (draw || swinging, asking || untold || more || moving || listing.stows.get().is_some())
    }

    /// The slips in view, and those there is a use for soon.
    pub(super) fn slips_wanted(&self, column: &Column) -> (Range<usize>, Range<usize>) {
        let wall = self.0.wall.borrow();
        let reel = self.0.listing.reel.borrow();
        let at = reel.rests_at(wall.open, wall.total, column);
        let beyond = if reel.shows() { BEYOND } else { 0.0 };
        (column.visible(at, wall.total, 0.0), column.visible(at, wall.total, beyond))
    }

    /// Draw slips that are not there or say something else by now, for as
    /// long as a frame can spare. Whether any was, and whether one is left.
    fn set_slips(&self, column: &Column, seen: &Range<usize>, all: &Range<usize>) -> (bool, bool) {
        let inner = &self.0;
        let Some(native) = inner.stage.native() else { return (false, false) };
        let inks = inner.look.borrow().as_ref().map(|(_, i)| *i);
        let (Some(renderer), Some(inks)) = (native.renderer(), inks) else { return (false, false) };
        let scale = native.surface().map_or(1.0, |s| s.scale()) as f32 * LARGER;
        // Asked for each time, as the desktop can change it at any moment.
        let accent = slip::Accent::of(inner.stage.upcast_ref());
        let since = Instant::now();
        let mut set = false;
        for index in seen.clone().chain(all.clone()) {
            let (key, page, open, mark) = {
                let wall = inner.wall.borrow();
                let Some(tile) = wall.tile(index) else { continue };
                let open = inner.listing.reel.borrow().is_open(tile.key).then_some(accent);
                let mark = slip::mark(&tile.page, open, (column.wide, column.high), &inks, scale);
                if inner.painter.borrow().as_ref().is_none_or(|p| p.has_slip(tile.key, mark)) {
                    continue;
                }
                (tile.key, tile.page.clone(), open, mark)
            };
            if set && since.elapsed() > BUDGET {
                return (true, true);
            }
            let draw = if column.cards() { slip::card } else { slip::draw };
            let texture = draw(inner.stage.upcast_ref(), &renderer, &page, open, &inks, (column.wide, column.high), scale);
            if let Some(Err(why)) = self.with_painter(|p| p.set_slip(key, &texture, mark)) {
                tracing::warn!(target: "hylki::holo", "no slip for {key:?}: {why}");
            }
            set = true;
        }
        (set, false)
    }

    // ---- The pointer, the wheel and the keys ----

    /// The pointer over the list or beside it. `false` when there is none,
    /// and it is over the stack.
    pub(super) fn hover_list(&self, at: Option<(f64, f64)>) -> bool {
        if !self.list_shows() {
            return false;
        }
        let listing = &self.0.listing;
        if listing.at.replace(at) != at {
            listing.by_pointer.set(true);
            if self.point_at_slip() {
                self.wake();
            }
        }
        true
    }

    pub(super) fn slip_at(&self, x: f64, y: f64) -> Option<usize> {
        let wall = self.0.wall.borrow();
        let reel = self.0.listing.reel.borrow();
        reel.pick(&self.layout(), &self.column(), |i| wall.key_at(i), x as f32, y as f32)
    }

    fn point_at_slip(&self) -> bool {
        let listing = &self.0.listing;
        let at = listing.at.get().filter(|_| self.list_up() && !self.wall_up());
        let over = at.and_then(|(x, y)| self.slip_at(x, y));
        let touch = {
            let (reel, wall) = (listing.reel.borrow(), self.0.wall.borrow());
            let key = over.and_then(|i| Some((i, wall.key_at(i)?))).zip(at);
            key.map_or(reel.touch, |((i, key), (x, y))| reel.touched(&self.layout(), &self.column(), i, key, x as f32, y as f32))
        };
        {
            let mut reel = listing.reel.borrow_mut();
            let pile = at.filter(|_| over.is_none()).map_or(0, |(x, y)| reel.pile_at(&self.column(), x as f32, y as f32));
            if (reel.over, reel.touch, reel.pile) == (over, touch, pile) {
                return false;
            }
            (reel.over, reel.touch, reel.pile) = (over, touch, pile);
            self.point(over.is_some() || pile != 0);
        }
        true
    }

    /// A click beside the message. `false` with no list.
    pub(super) fn click_list(&self, x: f64, y: f64) -> bool {
        if !self.list_shows() {
            return false;
        }
        if !self.list_up() {
            return true;
        }
        if let Some(index) = self.slip_at(x, y) {
            self.pick_slip(index);
            return true;
        }
        // A pile is leafed through.
        let column = self.column();
        let mut reel = self.0.listing.reel.borrow_mut();
        let pile = reel.pile_at(&column, x as f32, y as f32);
        if pile != 0 {
            reel.leaf(pile, &column);
            drop(reel);
            self.0.listing.scrolled.set(Some(Instant::now()));
            self.wake();
        }
        true
    }

    pub(super) fn pick_slip(&self, index: usize) {
        let listing = &self.0.listing;
        let Some(key) = self.0.wall.borrow().key_at(index) else { return };
        let split = self.column().split;
        if self.0.scene.borrow().front() == Some(key) {
            listing.stowed.set(true);
        } else {
            listing.clicked.set(Some(key));
            if !split {
                listing.stows.set(Some((key, Instant::now())));
            }
            self.emit(HoloEvent::Open(key));
        }
        self.wake();
    }

    /// Scroll the list by `notches` of a wheel, or by `pixels`. `false` when
    /// there is none.
    pub(super) fn scroll_list(&self, notches: f64, pixels: f64) -> bool {
        if !self.list_shows() {
            return false;
        }
        let column = self.column();
        {
            let mut reel = self.0.listing.reel.borrow_mut();
            let to = reel.target() + notches * NOTCH * f64::from(HIGH) + pixels;
            reel.scroll_to(to, &column);
        }
        self.0.listing.scrolled.set(Some(Instant::now()));
        self.wake();
        true
    }

    /// A key while the list is up, which goes up and down as that does. With
    /// the message beside it each step opens one; without, Enter does.
    pub(super) fn list_key(&self, key: gdk::Key) -> glib::Propagation {
        use gdk::Key as K;
        let listing = &self.0.listing;
        let cards = self.column().cards();
        let way = match key {
            K::Up | K::KP_Up if cards => (0, -1),
            K::Down | K::KP_Down if cards => (0, 1),
            K::Up | K::KP_Up | K::Left | K::KP_Left => (-1, 0),
            K::Down | K::KP_Down | K::Right | K::KP_Right => (1, 0),
            K::Escape if self.column().split => {
                self.emit(HoloEvent::Back);
                return glib::Propagation::Stop;
            }
            K::Escape => {
                listing.stowed.set(true);
                self.wake();
                return glib::Propagation::Stop;
            }
            K::Return | K::KP_Enter | K::space if !self.column().split => {
                let on = listing.reel.borrow().stands();
                if let Some(on) = on {
                    self.pick_slip(on);
                }
                return glib::Propagation::Stop;
            }
            _ => return glib::Propagation::Proceed,
        };
        let column = self.column();
        if column.split {
            let by = {
                let reel = listing.reel.borrow();
                let to = reel.led(reel.open(), way, &column).filter(|_| cards);
                to.map(|to| to as i32 - reel.open() as i32)
            };
            // The list of messages knows best what the next one is.
            if let Some(by) = by.or((!cards).then_some(way.0)) {
                self.emit(HoloEvent::Step(by));
            }
            return glib::Propagation::Stop;
        }
        listing.by_pointer.set(false);
        {
            let mut reel = listing.reel.borrow_mut();
            let to = reel.stands().and_then(|on| reel.led(on, way, &column).or(Some(on)));
            reel.over = to;
            reel.touch = (0.0, 0.0);
            if let Some(over) = reel.over {
                reel.show(over, &column);
            }
        }
        self.wake();
        glib::Propagation::Stop
    }

    /// The scrollbar is there for the pointer over the list and while that
    /// scrolls, but not in the way of a message on its way over it.
    fn tick_list_bar(&self, column: &Column, ms: f32) -> bool {
        let listing = &self.0.listing;
        let near = listing.at.get().is_some_and(|(x, _)| !column.split || (x as f32) < column.list.x + column.list.w + 40.0);
        let held = listing.bar.state_flags().intersects(gtk::StateFlags::PRELIGHT | gtk::StateFlags::ACTIVE);
        let recent = listing.scrolled.get().is_some_and(|at| at.elapsed() < LINGERS);
        let clear = listing.reel.borrow().unfolded().iter().all(|u| u.out == 0.0 || u.out == 1.0);
        let to_show = clear && (near || held || recent);
        to(&listing.bar_shown, f32::from(u8::from(to_show)), ms / if clear { 240.0 } else { 40.0 }) || recent
    }

    fn move_list_bar(&self, column: &Column) {
        let inner = &self.0;
        let bar = &inner.listing.bar;
        let (target, shown, up) = {
            let reel = inner.listing.reel.borrow();
            (reel.target(), reel.shown(), reel.is_up())
        };
        let most = column.most(inner.wall.borrow().total);
        let shown = shown * inner.listing.bar_shown.get() * inner.controls.get() * (1.0 - inner.wall.borrow().shown()) * (1.0 - inner.side_out.get());
        bar.set_visible(most > 0.0 && shown > 0.0);
        bar.set_opacity(f64::from(shown));
        bar.set_can_target(up && shown > 0.5);
        let page = f64::from(column.list.h);
        let adjustment = bar.adjustment();
        if (adjustment.upper(), adjustment.page_size(), adjustment.value()) != (most + page, page, target) {
            adjustment.configure(target, 0.0, most + page, page * 0.1, page * 0.9, page);
        }
    }

    /// The list is gone with the stage.
    pub(super) fn strike_list(&self) {
        self.strike_reel();
        self.0.beside.strike();
        self.0.slabs.strike();
        self.0.sheaf.strike();
    }

    pub(super) fn strike_reel(&self) {
        let listing = &self.0.listing;
        *listing.reel.borrow_mut() = Reel::default();
        listing.bar.set_visible(false);
        listing.stows.set(None);
        listing.to_wall.set(false);
        listing.at.set(None);
    }

    /// Whether the message in front is where the reader can come up over it.
    pub(super) fn list_holds_front(&self) -> bool {
        self.0.listing.reel.borrow().holds_front(&self.column())
    }

    /// Whether a message is in the middle at all, or a list in its place.
    pub(super) fn list_holds_place(&self) -> bool {
        !self.list_shows() || self.column().split
    }

    /// Whether the list is all the way up with the message beside it: nothing
    /// shows of the stack then.
    pub(super) fn list_covers(&self) -> bool {
        let reel = self.0.listing.reel.borrow();
        reel.is_up() && !reel.flying() && self.column().split
    }

    /// Whether what the list is made of can be left as it is for now.
    pub(super) fn list_flying(&self) -> bool {
        self.0.scene.borrow().phase == Phase::Rest && self.0.listing.reel.borrow().flying()
    }
}

/// What the three icons are called, from the left.
pub(super) fn views() -> [String; 3] {
    [i18n_c("message layout", "List"), i18n_c("message layout", "Stack"), i18n_c("message layout", "Grid")]
}
