//! The way into the mode and back out, and the clock both run on.
//!
//! In: the window is photographed as it stands, the area opens over it
//! showing exactly that, and only then do the panes go dark underneath and
//! the reader move onto its sheet. The film starts from there, so nothing
//! jumps. Out is the same the other way round: the panes come back unseen
//! under the room, are photographed, and the pieces land on their places.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::prelude::*;
use gtk::{gdk, glib, graphene};

use super::camera::{under_edge, Rect, DEEPEST};
use super::draw::{Arrow, Look, Painter, View, WallView, DESK};
use super::lift;
use super::page::{self, Inks};
use super::scene::{Key, Phase, Scene};
use super::scenery::PATIENCE;
use super::sway::{DEEPER, NEARER};
use super::{pieces, Accounts, HoloEvent, HoloStage, Page, State};

/// How long the front sheet may take to turn light or dark before those
/// behind it do without it, and what lies between one of them and the next.
const FRONT_WAIT: Duration = Duration::from_millis(1200);
const NEXT_TURNS: Duration = Duration::from_millis(30);

/// Hidden, the reader still has to be drawn, or WebKit waits for a frame
/// that never comes and a message never reports in. This is under one step
/// of an eight-bit color.
pub(super) const UNSEEN: f64 = 0.0045;
/// The reader comes up over its picture in this long, once this long has
/// passed since the sheet became the front one.
pub(super) const COME_UP_MS: f32 = 140.0;
const REST_MS: u128 = 250;
/// A frame counts for this much at most, so a stall slows the film rather
/// than cutting it.
const LONGEST_FRAME_MS: f32 = 33.0;
/// When on the way in the reader, laid out on its sheet by then, is
/// photographed for the sheet that is still flying.
const FACE_AT_MS: f32 = 360.0;
/// The stars and lights at rest are drawn again after this long.
const DRIFT_FRAME_US: i64 = 30_000;
/// How long the panes get to draw themselves before they are photographed
/// on the way out.
const SETTLE_MS: u64 = 120;

fn rect_of(r: &graphene::Rect) -> Rect {
    Rect::new(r.x(), r.y(), r.width(), r.height())
}

/// How much slower than life the film runs, for looking at it.
fn slowness() -> f32 {
    thread_local! {
        static SLOW: f32 = std::env::var("HYLKI_HOLO_SLOW")
            .ok()
            .and_then(|v| v.parse().ok())
            .filter(|v| *v > 0.0)
            .unwrap_or(1.0);
    }
    SLOW.with(|s| *s)
}

pub(super) fn to(cell: &std::cell::Cell<f32>, target: f32, by: f32) -> bool {
    let now = cell.get();
    let next = if now < target { (now + by).min(target) } else { (now - by).max(target) };
    cell.set(next);
    next != now
}

impl HoloStage {
    pub(super) fn still_life(&self) -> bool {
        !self.0.stage.settings().is_gtk_enable_animations()
    }

    /// Before the mode comes on: whether it takes its time.
    pub(crate) fn come_slowly(&self, slowly: bool) {
        self.0.slowly.set(slowly);
    }

    /// Put the stage up. `stack` is the open conversation (place 0) and
    /// those around it.
    pub(crate) fn enter(&self, stack: Vec<(Key, i32)>, accounts: Accounts) {
        if self.0.state.get() != State::Off {
            return;
        }
        self.0.state.set(State::Opening);
        self.0.accounts.replace(accounts);
        self.0.stack.replace(stack);
        self.0.shown.set(0.0);
        self.0.controls.set(0.0);
        self.0.paused.set(false);
        self.build_place();
        self.photograph(Instant::now());
    }

    /// Take the window's picture, once a message just opened shows in it.
    fn photograph(&self, since: Instant) {
        let this = self.clone();
        let building = !self.0.scenery.is_built() && since.elapsed() < PATIENCE;
        if building || (self.0.swap.held() && since.elapsed() < Duration::from_millis(1500)) {
            glib::timeout_add_local_once(Duration::from_millis(if building { 8 } else { 30 }), move || this.photograph(since));
            return;
        }
        crate::ui::send_morph::capture_next_frame(&self.0.panes, move |still| {
            if this.0.state.get() == State::Opening {
                let stack = this.0.stack.borrow().clone();
                this.open(still.map(|(t, _)| t), &stack);
            }
        });
    }

    /// The window's parts cut up around `keys`, whose rows and reader fly
    /// on their own: the pieces, and where each of `keys` is.
    fn cut_up(&self, front: Option<Key>, keys: &[Key]) -> (Vec<Rect>, Vec<(Key, Option<Rect>)>) {
        let panes = &self.0.panes;
        let whole = Rect::new(0.0, 0.0, panes.width() as f32, panes.height() as f32);
        let m = (self.0.measure)(panes);
        let places: Vec<(Key, Option<Rect>)> = keys
            .iter()
            .map(|key| {
                let at = if Some(*key) == front {
                    m.reader.as_ref()
                } else {
                    m.rows.iter().find(|(k, _)| k == key).map(|(_, r)| r)
                };
                (*key, at.map(rect_of).and_then(|r| r.clip(&whole)))
            })
            .collect();
        let holes: Vec<Rect> = places.iter().filter_map(|(_, r)| *r).collect();
        let cuts: Vec<Rect> = m.panes.iter().map(rect_of).collect();
        (pieces::cut(whole, &cuts, &holes), places)
    }

    fn open(&self, still: Option<gdk::Texture>, stack: &[(Key, i32)]) {
        let inner = &self.0;
        let front = stack.iter().find(|(_, p)| *p == 0).map(|(k, _)| *k);
        let keys: Vec<Key> = stack.iter().map(|(k, _)| *k).collect();
        let (cuts, places) = self.cut_up(front, &keys);
        {
            let mut scene = inner.scene.borrow_mut();
            *scene = Scene::new();
            scene.slowly = inner.slowly.take();
            let from: Vec<(Key, i32, Option<Rect>)> =
                stack.iter().zip(&places).map(|((k, p), (_, r))| (*k, *p, *r)).collect();
            scene.turn_in(cuts, &from);
            if still.is_none() || self.still_life() {
                scene.finish();
            }
        }
        self.first_place();
        let size = (inner.panes.width() as f32, inner.panes.height() as f32);
        inner.still.replace(still.map(|t| (t, size)));
        self.dress();
        inner.changed.set(Instant::now());

        let area = gtk::GLArea::new();
        area.set_auto_render(false);
        area.set_has_depth_buffer(false);
        area.set_has_stencil_buffer(false);
        area.set_required_version(3, 2);
        let weak = Rc::downgrade(inner);
        area.connect_resize(move |area, w, h| {
            let Some(inner) = weak.upgrade() else { return };
            inner.buffer.set((w, h));
            inner.resized.set(Some(Instant::now()));
            area.queue_render();
            HoloStage(inner).wake();
        });
        let weak = Rc::downgrade(inner);
        area.connect_render(move |area, _| {
            if let Some(inner) = weak.upgrade() {
                HoloStage(inner).render(area);
            }
            glib::Propagation::Stop
        });
        let weak = Rc::downgrade(inner);
        area.connect_realize(move |area| {
            // Without a context there is never a frame to draw.
            if let (Some(e), Some(inner)) = (area.error(), weak.upgrade()) {
                HoloStage(inner).fail(e.to_string());
            }
        });
        let weak = Rc::downgrade(inner);
        area.connect_unrealize(move |area| {
            // The card's memory goes with the context.
            area.make_current();
            if let Some(painter) = weak.upgrade().and_then(|i| i.painter.take()) {
                painter.close();
            }
        });
        self.wire_area(&area);
        inner.stage.set_child(Some(&area));
        inner.area.replace(Some(area));
        inner.face.set_opacity(UNSEEN);
        self.show_controls();
        inner.stage.set_visible(true);
    }

    /// The colors, by the theme and the accounts of now. Pages set in other
    /// colors are set again.
    fn dress(&self) {
        let inner = &self.0;
        let inks = Inks::of(inner.panes.upcast_ref());
        let mut look = Look::new(&inks.paper, &inks.paper, &inner.accounts.borrow());
        let was = inner.look.take();
        let up = inner.state.get() == State::On;
        if let Some((old, _)) = was.as_ref().filter(|_| up && !self.still_life()) {
            look.come_from(old);
        }
        inner.look.replace(Some((look, inks)));
        if was.is_none_or(|(_, old)| old == inks) {
            return;
        }
        // Those on screen keep what they wear until the new is set, the
        // nearest first. What is in front the reader draws itself.
        inner.real.borrow_mut().clear();
        self.forget_mails();
        let scene = inner.scene.borrow();
        let front = scene.front();
        let keys = || scene.by_distance().into_iter();
        inner.stale.borrow_mut().extend(keys());
        inner.worn_out.borrow_mut().extend(keys().filter(|k| Some(*k) != front));
        self.with_painter(|p| {
            p.keep_pages(|k| k == DESK || scene.has(k));
            p.drop_heads();
            p.keep_thumbs(|_| false);
        });
    }

    /// The app has turned light or dark.
    pub(super) fn recolor(&self) {
        // The reader is drawing its message anew, unseen.
        if self.layout_to().back == 0.0 {
            self.hide_face();
        }
        self.dress();
        let inner = &self.0;
        inner.recolored.set(Some(Instant::now()));
        inner.front_first.set(inner.scene.borrow().front().is_some() && !inner.empty.get());
        self.wake();
    }

    /// Whether the front sheet has yet to turn light or dark. Those behind
    /// it wait for that, and follow it one after another.
    fn waits_for_front(&self) -> bool {
        let inner = &self.0;
        let late = inner.recolored.get().is_none_or(|at| at.elapsed() > FRONT_WAIT);
        if late || inner.shown.get() > 0.0 {
            inner.front_first.set(false);
        }
        inner.front_first.get()
    }

    /// Whether the sheets are still at it.
    fn turns_over(&self) -> bool {
        let inner = &self.0;
        let recent = inner.recolored.get().is_some_and(|at| at.elapsed() < 2 * FRONT_WAIT);
        recent && (inner.front_first.get() || !inner.worn_out.borrow().is_empty())
    }

    pub(super) fn with_painter<T>(&self, f: impl FnOnce(&mut Painter) -> T) -> Option<T> {
        let area = self.0.area.borrow().clone()?;
        let mut painter = self.0.painter.borrow_mut();
        let painter = painter.as_mut()?;
        area.make_current();
        Some(f(painter))
    }

    fn render(&self, area: &gtk::GLArea) {
        if let Err(why) = self.try_render(area) {
            self.fail(why);
            return;
        }
        if self.0.state.get() == State::Opening {
            let this = self.clone();
            glib::idle_add_local_once(move || this.take_over());
        }
    }

    fn fail(&self, why: String) {
        tracing::warn!(target: "hylki::holo", "cannot draw: {why}");
        // Not from inside the frame being drawn, or the area being set up.
        let this = self.clone();
        glib::idle_add_local_once(move || {
            if this.up() {
                this.strike();
                this.emit(HoloEvent::Failed(why));
            }
        });
    }

    fn try_render(&self, area: &gtk::GLArea) -> Result<(), String> {
        let inner = &self.0;
        let mut painter = inner.painter.borrow_mut();
        if painter.is_none() {
            let mut new = Painter::new()?;
            self.hang_first(&mut new)?;
            *painter = Some(new);
        }
        let Some(painter) = painter.as_mut() else { return Ok(()) };
        if let Some((still, size)) = inner.still.take() {
            painter.set_still(&still, size)?;
        }
        let look = inner.look.borrow();
        let Some((look, _)) = look.as_ref() else { return Ok(()) };
        let scene = inner.scene.borrow();
        let (wall, plan, to) = (inner.wall.borrow(), self.plan(), self.layout_to());
        let arrow = |i: usize, place: i32| Arrow {
            stance: inner.sways.borrow()[i].stance(if i == 1 { &NEARER } else { &DEEPER }),
            usable: if scene.has_place(place) { 1.0 } else { 0.0 },
        };
        let view = View {
            layout: &self.layout(),
            scene: &scene,
            size: inner.buffer.get(),
            look,
            wants: inner.scenery.wants.get(),
            deeper: arrow(0, 1),
            nearer: arrow(1, -1),
            arrows: inner.controls.get() * (1.0 - scene.aside()) * (1.0 - wall.shown()) * self.beside_drawer(&[to.deeper, to.nearer, to.lamp, to.waves]),
            cubed: inner.controls.get() * (1.0 - scene.aside()) * self.beside_drawer(&[to.cubes]),
            cubes: &inner.cubes_drawn.borrow(),
            lamp: inner.lamp.look(),
            waves: &inner.waves.drawn.borrow(),
            wall: Some(WallView { wall: &wall, plan: &plan }).filter(|w| w.wall.shows()),
        };
        painter.draw(&view, || area.attach_buffers())
    }

    /// The room is on screen, showing the window as it was: what is under
    /// it can change now, and the film runs.
    fn take_over(&self) {
        let inner = &self.0;
        if inner.state.get() != State::Opening {
            return;
        }
        inner.state.set(State::On);
        inner.panes.set_opacity(0.0);
        inner.panes.set_can_focus(false);
        self.move_reader(true);
        self.begin_desk();
        self.arm();
        self.keep_awake();
        self.emit(HoloEvent::TakenOver);
        self.wake();
    }

    fn move_reader(&self, onto_sheet: bool) {
        let host = self.0.swap.host();
        let to = if onto_sheet { &self.0.face } else { &self.0.home };
        if host.parent().as_ref() == Some(to.upcast_ref()) {
            return;
        }
        if let Some(from) = host.parent().and_downcast::<gtk::Box>() {
            from.remove(host);
        }
        to.append(host);
    }

    /// The list as it is now, with the open conversation at place 0.
    pub(crate) fn set_stack(&self, stack: &[(Key, i32)], accounts: Accounts) {
        let inner = &self.0;
        if !matches!(inner.state.get(), State::Opening | State::On) {
            return;
        }
        inner.stack.replace(stack.to_vec());
        if inner.area.borrow().is_none() {
            return;
        }
        let was = inner.scene.borrow().front();
        let now = stack.iter().find(|(_, p)| *p == 0).map(|(k, _)| *k);
        if was != now {
            // What was read keeps the look it was left with.
            if let Some(key) = was {
                self.keep_face(key, false);
            }
            self.hide_face();
            inner.over.set(None);
        }
        inner.accounts.replace(accounts);
        self.dress();
        {
            let mut scene = inner.scene.borrow_mut();
            scene.set_stack(stack);
            if self.still_life() {
                scene.finish();
            }
        }
        inner.pages.borrow_mut().retain(|k, _| stack.iter().any(|(s, _)| s == k));
        inner.real.borrow_mut().retain(|k, _| stack.iter().any(|(s, _)| s == k));
        self.show_controls();
        self.wake();
    }

    /// Whether the reader has a message to show. The sheet it leaves empty
    /// keeps the picture of the one it had, until the list says what comes.
    pub(crate) fn set_empty(&self, empty: bool) {
        let inner = &self.0;
        if inner.empty.replace(empty) == empty || inner.state.get() != State::On {
            return;
        }
        if empty {
            let front = inner.scene.borrow().front();
            if let Some(key) = front {
                self.keep_face(key, false);
            }
        }
        self.hide_face();
        self.wake();
    }

    pub(super) fn hide_face(&self) {
        self.0.shown.set(0.0);
        self.0.changed.set(Instant::now());
        self.show_face();
    }

    fn show_face(&self) {
        let shown = f64::from(self.0.shown.get());
        self.0.face.set_opacity(shown.max(UNSEEN));
        self.0.face.set_can_target(shown > 0.5);
    }

    /// The reader as it looks now, for `key`'s sheet. Not before it has
    /// shown that message, unless `sure` of that: until then it holds the one
    /// before.
    pub(super) fn keep_face(&self, key: Key, sure: bool) {
        let inner = &self.0;
        let arriving = inner.scene.borrow().phase == Phase::In;
        if inner.shown.get() < 0.99 && !arriving && !sure {
            return;
        }
        let Some(still) = inner.swap.picture() else { return };
        self.lay_still(key, &still, false);
        // Good until it has gone: opened again it is not where it was
        // scrolled to, and a page drawn ahead takes over.
        inner.real.borrow_mut().remove(&key);
    }

    /// Whether `key`'s sheet wears the page drawn ahead for it, and which
    /// one: the mark it came with.
    pub(crate) fn wears(&self, key: Key) -> Option<u64> {
        let paper = self.layout_to().paper;
        let real = self.0.real.borrow();
        real.get(&key).filter(|(_, size)| *size == (paper.w, paper.h)).map(|(mark, _)| *mark)
    }

    /// Whether a page drawn ahead can go on a sheet now: not while the
    /// window comes apart or together, or its sheets change their width.
    pub(crate) fn takes_pages(&self) -> bool {
        // One drawn ahead would be light or dark before its turn.
        self.lies_still() && !self.turns_over()
    }

    fn lies_still(&self) -> bool {
        let inner = &self.0;
        let scene = inner.scene.borrow();
        inner.state.get() == State::On
            && scene.phase == Phase::Rest
            && !scene.writing
            && scene.aside() == 0.0
            && !inner.wall.borrow().flying()
            && inner.resized.get().is_none()
            && !self.relaxed()
    }

    /// The reader's picture of `key`'s message, drawn before it is opened.
    pub(crate) fn set_ahead(&self, key: Key, mark: u64, still: &gdk::Texture) {
        let inner = &self.0;
        // The one being read shows what was done to it since.
        let read = inner.scene.borrow().front() == Some(key) && inner.shown.get() > 0.0;
        if read || !self.takes_pages() || !inner.scene.borrow().has(key) {
            return;
        }
        self.lay_still(key, still, true);
        let paper = self.layout_to().paper;
        inner.real.borrow_mut().insert(key, (mark, (paper.w, paper.h)));
        self.wake();
    }

    /// The reader has the message it was given: its sheet wears that at
    /// once, on its way to the front as it may still be.
    pub(super) fn reader_ready(&self) {
        let inner = &self.0;
        let Some(key) = inner.scene.borrow().front() else { return };
        if inner.empty.get() || inner.shown.get() > 0.0 || inner.real.borrow().contains_key(&key) || !self.lies_still() {
            return;
        }
        let this = self.clone();
        let left = std::cell::Cell::new(2);
        inner.face.add_tick_callback(move |_, _| {
            left.set(left.get() - 1);
            if left.get() > 0 {
                return glib::ControlFlow::Continue;
            }
            let inner = &this.0;
            let front = inner.scene.borrow().front();
            if front == Some(key) && !inner.empty.get() && inner.shown.get() == 0.0 && !inner.swap.held() && this.lies_still() {
                if let Some(still) = inner.swap.picture() {
                    this.lay_still(key, &still, true);
                    inner.front_first.set(false);
                    inner.turned_at.set(Some(Instant::now() + 2 * NEXT_TURNS));
                    this.wake();
                }
            }
            glib::ControlFlow::Break
        });
    }

    fn lay_still(&self, key: Key, still: &gdk::Texture, fade: bool) {
        let paper = self.layout_to().paper;
        self.lay_page(key, (paper.w, paper.h), fade, |renderer, inks, size, scale| {
            let live = under_edge(&Rect::new(0.0, 0.0, size.0, size.1));
            page::frame(renderer, still, &live, &inks.paper, size, scale)
        });
    }

    /// Draw `key`'s page, `size` in window pixels, and hand it to the card,
    /// where it comes up over the last one with `fade`.
    pub(super) fn lay_page(
        &self,
        key: Key,
        size: (f32, f32),
        fade: bool,
        draw: impl FnOnce(&gtk::gsk::Renderer, &Inks, (f32, f32), f32) -> gdk::Texture,
    ) {
        let Some(native) = self.0.stage.native() else { return };
        let Some(renderer) = native.renderer() else { return };
        let Some(inks) = self.0.look.borrow().as_ref().map(|(_, i)| *i) else { return };
        let scale = native.surface().map_or(1.0, |s| s.scale()) as f32;
        let texture = draw(&renderer, &inks, size, scale);
        if let Some(Err(why)) = self.with_painter(|p| p.set_page(key, &texture, fade)) {
            tracing::warn!(target: "hylki::holo", "no page for {key:?}: {why}");
        }
    }

    /// Set one page or name that is missing, the nearest first: one a frame,
    /// which leaves the film its time.
    fn set_next_page(&self) -> bool {
        let inner = &self.0;
        let (front, at, coming, keys, still) = {
            let scene = inner.scene.borrow();
            let still = scene.phase == Phase::Rest && !scene.moving();
            (scene.front(), scene.at, scene.phase == Phase::In, scene.by_distance(), still)
        };
        let to = self.layout_to();
        let native = inner.stage.native();
        let scale = native.as_ref().and_then(|n| n.surface()).map_or(1.0, |s| s.scale()) as f32;
        let waits = self.waits_for_front() || inner.turned_at.get().is_some_and(|at| at.elapsed() < NEXT_TURNS);
        for key in keys {
            let has = |f: fn(&Painter, Key) -> bool| inner.painter.borrow().as_ref().is_some_and(|p| f(p, key));
            let Some(page): Option<Page> = inner.pages.borrow().get(&key).cloned() else { continue };
            // Set again for another width only once it lies still.
            let worn_out = still && inner.worn_out.borrow().contains(&key);
            if worn_out && waits {
                continue;
            }
            let stale = still && inner.stale.borrow().contains(&key);
            if !has(Painter::has_name) || stale {
                inner.stale.borrow_mut().remove(&key);
                let renderer = native.as_ref().and_then(|n| n.renderer());
                let inks = inner.look.borrow().as_ref().map(|(_, i)| *i);
                let (Some(renderer), Some(inks)) = (renderer, inks) else { return false };
                let strip = page::strip(inner.stage.upcast_ref(), &renderer, &page, &inks, to.paper.w, scale);
                if let Some(Err(why)) = self.with_painter(|p| p.set_name(key, &strip, worn_out)) {
                    tracing::warn!(target: "hylki::holo", "no name for {key:?}: {why}");
                }
                // One that turns light or dark does so as a whole.
                if !worn_out {
                    return true;
                }
            }
            if worn_out {
                inner.worn_out.borrow_mut().remove(&key);
                inner.turned_at.set(Some(Instant::now()));
            }
            if has(Painter::has_page) && !worn_out {
                continue;
            }
            if coming && Some(key) == front {
                if at < FACE_AT_MS {
                    continue;
                }
                if !inner.swap.held() {
                    self.keep_face(key, false);
                    if has(Painter::has_page) {
                        return true;
                    }
                }
            }
            self.lay_page(key, (to.paper.w, to.paper.h), worn_out, |renderer, inks, size, scale| {
                page::draw(inner.stage.upcast_ref(), renderer, &page, inks, None, size, scale)
            });
            return true;
        }
        false
    }

    /// Set the heading of the sheet the pointer is on, which comes up for it
    /// to be read.
    fn set_heading(&self) -> bool {
        let inner = &self.0;
        let Some(key) = inner.over.get() else { return false };
        let room = {
            let scene = inner.scene.borrow();
            let Some(sheet) = scene.sheets.iter().find(|s| s.key == key && s.slot > 0.0) else { return false };
            lift::heading(&self.layout_to(), sheet.slot)
        };
        if inner.painter.borrow().as_ref().is_none_or(|p| p.has_head(key, &room)) {
            return false;
        }
        let Some(page) = inner.pages.borrow().get(&key).cloned() else { return false };
        let Some(native) = inner.stage.native() else { return false };
        let inks = inner.look.borrow().as_ref().map(|(_, i)| *i);
        let (Some(renderer), Some(inks)) = (native.renderer(), inks) else { return false };
        let scale = native.surface().map_or(1.0, |s| s.scale()) as f32;
        let head = page::heading(inner.stage.upcast_ref(), &renderer, &page, &inks, &room, scale);
        if let Some(Err(why)) = self.with_painter(|p| p.set_head(key, &head, room)) {
            tracing::warn!(target: "hylki::holo", "no heading for {key:?}: {why}");
        }
        true
    }

    /// Which arrow leads anywhere, and how far the controls have come up.
    pub(super) fn show_controls(&self) {
        let inner = &self.0;
        let shown = f64::from(inner.controls.get());
        for w in &inner.chrome {
            w.set_opacity(shown);
            w.set_can_target(shown > 0.5);
        }
        // What belongs to reading goes while something is being written.
        let scene = inner.scene.borrow();
        let walled = f64::from(inner.wall.borrow().shown());
        let reading = shown * f64::from(1.0 - scene.aside()) * (1.0 - walled);
        inner.caption.set_opacity(reading);
        // The handles are drawn by their drawers, which they turn into.
        // Not over what is being written in a narrow window.
        let covers = self.layout_to().desk.x < inner.handle.width() as f32;
        let beside = if covers { shown * f64::from(1.0 - scene.aside()) } else { shown };
        inner.side.widget().set_rest(beside);
        inner.handle.set_can_target(beside > 0.5);
        inner.panel.drawer().widget().set_rest(reading);
        inner.actions.set_can_target(reading > 0.5);
        inner.gallery.drawer().widget().set_rest(shown);
        inner.scenes.set_can_target(shown > 0.5);
        for (button, place) in [(&inner.deeper, 1), (&inner.nearer, -1)] {
            let on = scene.has_place(place);
            if button.is_sensitive() != on {
                button.set_sensitive(on);
            }
            button.set_can_target(reading > 0.5);
        }
        inner.lamp.button.set_can_target(reading > 0.5);
        inner.waves.button.set_can_target(reading > 0.5);
        inner.cubes.set_can_target(shown * f64::from(1.0 - scene.aside()) > 0.5);
    }

    /// How much is left of `controls` with a drawer out, which they would show
    /// through where it lies over them.
    fn beside_drawer(&self, controls: &[Rect]) -> f32 {
        let inner = &self.0;
        let from = controls.iter().map(|r| r.x).fold(f32::INFINITY, f32::min);
        let to = controls.iter().map(|r| r.x + r.w).fold(0.0, f32::max);
        let wide = |w: &super::morph::Morph| w.measure(gtk::Orientation::Horizontal, -1).1 as f32;
        let mut left = 1.0;
        if to > inner.stage.width() as f32 - wide(inner.panel.drawer().widget()) {
            left -= inner.drawer.get();
        }
        if from < wide(inner.side.widget()) {
            left -= inner.side_out.get();
        }
        left.max(0.0)
    }

    /// Whether the room may move of its own accord: not against the
    /// desktop's wish for no motion, nor when it saves power.
    fn lively(&self) -> bool {
        thread_local! {
            static POWER: gtk::gio::PowerProfileMonitor = gtk::gio::PowerProfileMonitor::get_default();
        }
        !self.still_life() && !POWER.with(|p| p.is_power_saver_enabled())
    }

    /// Run the clock, if it stands.
    pub(super) fn wake(&self) {
        let inner = &self.0;
        if matches!(inner.state.get(), State::Off | State::Opening) || inner.ticking.replace(true) {
            return;
        }
        inner.last.set(0);
        let weak = Rc::downgrade(inner);
        inner.stage.add_tick_callback(move |_, clock| {
            let Some(inner) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            if HoloStage(inner.clone()).tick(clock.frame_time()) {
                glib::ControlFlow::Continue
            } else {
                inner.ticking.set(false);
                glib::ControlFlow::Break
            }
        });
    }

    /// One frame of the clock; `false` once there is nothing to wait for.
    fn tick(&self, now: i64) -> bool {
        let inner = &self.0;
        let last = inner.last.replace(now);
        if inner.state.get() == State::Off {
            return false;
        }
        let ms = if last == 0 { 0.0 } else { ((now - last) as f32 / 1000.0).min(LONGEST_FRAME_MS) };
        let film = ms * inner.scene.borrow().pace() / slowness();
        self.check_size();
        let mut draw = last == 0;

        let moving = inner.scene.borrow().moving();
        if moving && !inner.paused.get() {
            let aside = inner.scene.borrow().aside();
            inner.scene.borrow_mut().step(film);
            if inner.scene.borrow().aside() != aside {
                self.show_controls();
            }
            draw = true;
        }
        let phase = inner.scene.borrow().phase;
        if phase == Phase::Gone {
            self.strike();
            self.emit(HoloEvent::Gone);
            return false;
        }
        if phase == Phase::Rest && !inner.paused.get() {
            self.with_painter(Painter::drop_still);
        }

        let up = inner.state.get() == State::On && (phase == Phase::Rest || inner.scene.borrow().at > 1150.0);
        draw |= self.tick_relax(ms);
        if self.tick_controls(up, film) {
            self.show_controls();
            draw = true;
        }
        for (out, drawer) in [&inner.drawer, &inner.side_out, &inner.gallery_out].into_iter().zip(inner.drawers()) {
            if to(out, if drawer.is_open() { 1.0 } else { 0.0 }, ms / 200.0) {
                self.show_controls();
                draw = true;
            }
        }
        self.tick_hint();
        draw |= self.tick_arrows(ms) | self.tick_lamp(ms) | self.tick_waves(ms);
        draw |= inner.look.borrow_mut().as_mut().is_some_and(|(look, _)| look.settle(ms));
        draw |= inner.scene.borrow_mut().raise(inner.over.get(), ms);
        let changing = self.change_place();
        // A slow computer is not to draw the same thing over and over.
        let lively = self.lively() && !self.is_photo();
        let alive = inner.scene.borrow_mut().drift(lively, film) || changing;
        // One place turning into another has every frame, and so has flying.
        let flying = inner.scene.borrow().flying();
        draw |= flying || inner.scene.borrow().turning();
        // Slow as the stars are, half the frames do for them.
        draw |= alive && now - inner.drawn.get() >= DRIFT_FRAME_US;

        if !moving {
            // Pages of sheets long walked past would pile up on the card.
            let scene = inner.scene.borrow();
            self.with_painter(|p| p.keep_pages(|k| k == DESK || scene.has(k)));
        }
        draw |= self.set_heading();
        draw |= self.set_next_page();
        let turning = self.with_painter(|p| p.turn_pages(film)).unwrap_or(false);
        draw |= turning;

        // The reader comes up over the front sheet once that lies flat and
        // the message on it is the one the sheet is for.
        let on_top = self.layout_to().back == 0.0;
        let settled = inner.state.get() == State::On
            && on_top
            && !inner.wall.borrow().shows()
            && inner.scene.borrow().front_settled();
        let mut coming = false;
        if settled && !inner.empty.get() && inner.shown.get() < 1.0 {
            coming = true;
            if !inner.swap.held() && inner.changed.get().elapsed().as_millis() > REST_MS {
                // Its sheet turns light or dark with it, edge and all, and
                // the next one a moment after.
                if self.waits_for_front() {
                    inner.front_first.set(false);
                    inner.turned_at.set(Some(Instant::now() + 2 * NEXT_TURNS));
                    let front = inner.scene.borrow().front();
                    if let (Some(key), Some(still)) = (front, inner.swap.picture()) {
                        self.lay_still(key, &still, true);
                    }
                }
                let by = if self.still_life() { 1.0 } else { ms / COME_UP_MS };
                to(&inner.shown, 1.0, by);
                self.show_face();
                if inner.shown.get() >= 1.0 {
                    // What it shows by now: its remote pictures, say.
                    let front = inner.scene.borrow().front();
                    if let Some(key) = front {
                        self.keep_face(key, false);
                        draw = true;
                    }
                    self.emit(HoloEvent::Settled);
                }
            }
        }
        // The reader has laid itself out for the other width by now, unseen:
        // the sheet takes that on while it is still moving.
        if inner.reface.get().is_some_and(|at| at.elapsed() > Duration::from_millis(260)) {
            inner.reface.set(None);
            let front = inner.scene.borrow().front();
            if let Some(key) = front.filter(|_| on_top && !inner.swap.held()) {
                self.keep_face(key, true);
                draw = true;
            }
        }
        let (drawn, writing) = self.tick_desk(ms);
        draw |= drawn;
        let (drawn, browsing) = self.tick_wall(film);
        draw |= drawn;
        if draw {
            inner.drawn.set(now);
            if let Some(area) = inner.area.borrow().as_ref() {
                area.queue_render();
            }
        }
        let moving = inner.scene.borrow().moving() && !inner.paused.get();
        draw || moving || coming || self.turns_over() || writing || browsing || alive || inner.resized.get().is_some()
    }

    /// The window has another size: the pages are set for it once it stops
    /// changing.
    fn check_size(&self) {
        let inner = &self.0;
        let paper = self.layout_to().paper;
        if inner.set_for.get() == (paper.w, paper.h) {
            inner.resized.set(None);
            return;
        }
        if inner.scene.borrow().phase == Phase::Rest
            && inner.resized.get().is_none_or(|at| at.elapsed() > Duration::from_millis(200))
        {
            inner.set_for.set((paper.w, paper.h));
            inner.resized.set(None);
            inner.real.borrow_mut().clear();
            self.with_painter(|p| p.keep_pages(|k| k == DESK));
        } else if inner.scene.borrow().phase != Phase::Rest {
            // Set for this size to begin with.
            inner.set_for.set((paper.w, paper.h));
        }
    }

    /// Put the window together again. The app has its panes as they are to
    /// be by now.
    pub(crate) fn leave(&self) {
        let inner = &self.0;
        match inner.state.get() {
            State::Off | State::Closing => return,
            State::Opening => {
                self.strike();
                self.emit(HoloEvent::Gone);
                return;
            }
            State::On => {}
        }
        self.touch();
        if let Some(front) = inner.scene.borrow().front() {
            self.keep_face(front, false);
        }
        inner.close_but(None);
        inner.shown.set(0.0);
        self.show_face();
        // The tiles go back to the stack as that goes back to the list.
        self.lower_wall();
        inner.state.set(State::Closing);
        inner.over.set(None);
        inner.paused.set(true);
        self.move_reader(false);
        inner.panes.set_opacity(1.0);
        inner.panes.set_can_focus(true);
        self.wake();
        let this = self.clone();
        let since = Instant::now();
        glib::timeout_add_local(Duration::from_millis(SETTLE_MS), move || {
            // The reader may be going back to the app's own colors.
            if this.0.swap.held() && since.elapsed() < Duration::from_millis(350) {
                return glib::ControlFlow::Continue;
            }
            let (panes, this) = (this.0.panes.clone(), this.clone());
            crate::ui::send_morph::capture_next_frame(&panes, move |still| this.close(still.map(|(t, _)| t)));
            glib::ControlFlow::Break
        });
    }

    fn close(&self, still: Option<gdk::Texture>) {
        let inner = &self.0;
        if inner.state.get() != State::Closing {
            return;
        }
        let (front, keys) = {
            let scene = inner.scene.borrow();
            (scene.front(), scene.by_distance())
        };
        let (cuts, places) = self.cut_up(front, &keys);
        let size = (inner.panes.width() as f32, inner.panes.height() as f32);
        {
            let mut scene = inner.scene.borrow_mut();
            scene.slowly = inner.slowly.take();
            scene.turn_out(cuts, &places);
            if still.is_none() || self.still_life() {
                scene.finish();
            }
        }
        inner.still.replace(still.map(|t| (t, size)));
        inner.paused.set(false);
        self.wake();
    }

    /// Take the stage down at once and leave the panes as they were.
    fn strike(&self) {
        let inner = &self.0;
        inner.state.set(State::Off);
        self.disarm();
        self.keep_awake();
        inner.close_but(None);
        self.strike_wall();
        while let Some(left) = inner.desk.first_child() {
            inner.desk.remove(&left);
        }
        inner.desk.set_visible(false);
        self.move_reader(false);
        inner.panes.set_opacity(1.0);
        inner.panes.set_can_focus(true);
        inner.stage.set_visible(false);
        self.with_painter(|_| ());
        if let Some(painter) = inner.painter.take() {
            painter.close();
        }
        inner.stage.set_child(None::<&gtk::Widget>);
        inner.area.replace(None);
        inner.still.replace(None);
        self.drop_built();
        inner.empty.set(false);
        inner.pages.borrow_mut().clear();
        inner.real.borrow_mut().clear();
        self.clear_ahead();
        inner.stale.borrow_mut().clear();
        inner.worn_out.borrow_mut().clear();
        inner.reface.set(None);
        inner.over.set(None);
        *inner.scene.borrow_mut() = Scene::new();
    }

    /// How many conversations each way the stage has a use for.
    pub(crate) const REACH: (i32, i32) = (2, DEEPEST);
}
