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

use super::camera::{Rect, DEEPEST};
use super::draw::{Arrow, Look, Painter, View};
use super::page::{self, Inks};
use super::scene::{Key, Phase, Scene};
use super::{pieces, Accounts, MagicEvent, MagicStage, Page, State};

/// Hidden, the reader still has to be drawn, or WebKit waits for a frame
/// that never comes and a message never reports in. This is under one step
/// of an eight-bit color.
const UNSEEN: f64 = 0.0045;
/// The reader comes up over its picture in this long, once this long has
/// passed since the sheet became the front one.
const COME_UP_MS: f32 = 140.0;
const REST_MS: u128 = 250;
/// A frame counts for this much at most, so a stall slows the film rather
/// than cutting it.
const LONGEST_FRAME_MS: f32 = 33.0;
/// When on the way in the reader, laid out on its sheet by then, is
/// photographed for the sheet that is still flying.
const FACE_AT_MS: f32 = 360.0;
/// How long the panes get to draw themselves before they are photographed
/// on the way out.
const SETTLE_MS: u64 = 120;

fn rect_of(r: &graphene::Rect) -> Rect {
    Rect::new(r.x(), r.y(), r.width(), r.height())
}

/// How much slower than life the film runs, for looking at it.
fn slowness() -> f32 {
    thread_local! {
        static SLOW: f32 = std::env::var("HYLKI_MAGIC_SLOW")
            .ok()
            .and_then(|v| v.parse().ok())
            .filter(|v| *v > 0.0)
            .unwrap_or(1.0);
    }
    SLOW.with(|s| *s)
}

fn to(cell: &std::cell::Cell<f32>, target: f32, by: f32) -> bool {
    let now = cell.get();
    let next = if now < target { (now + by).min(target) } else { (now - by).max(target) };
    cell.set(next);
    next != now
}

impl MagicStage {
    fn still_life(&self) -> bool {
        !self.0.stage.settings().is_gtk_enable_animations()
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
        self.photograph(Instant::now());
    }

    /// Take the window's picture, once a message just opened shows in it.
    fn photograph(&self, since: Instant) {
        let this = self.clone();
        if self.0.swap.held() && since.elapsed() < Duration::from_millis(1500) {
            glib::timeout_add_local_once(Duration::from_millis(30), move || this.photograph(since));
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
            let from: Vec<(Key, i32, Option<Rect>)> =
                stack.iter().zip(&places).map(|((k, p), (_, r))| (*k, *p, *r)).collect();
            scene.turn_in(cuts, &from);
            if still.is_none() || self.still_life() {
                scene.finish();
            }
        }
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
            MagicStage(inner).wake();
        });
        let weak = Rc::downgrade(inner);
        area.connect_render(move |area, _| {
            if let Some(inner) = weak.upgrade() {
                MagicStage(inner).render(area);
            }
            glib::Propagation::Stop
        });
        let weak = Rc::downgrade(inner);
        area.connect_realize(move |area| {
            // Without a context there is never a frame to draw.
            if let (Some(e), Some(inner)) = (area.error(), weak.upgrade()) {
                MagicStage(inner).fail(e.to_string());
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
        let look = Look::new(&inks.paper, &inks.paper, &inner.accounts.borrow());
        let was = inner.look.replace(Some((look, inks)));
        if was.is_some_and(|(_, old)| old != inks) {
            self.with_painter(|p| p.keep_pages(|_| false));
        }
    }

    fn with_painter<T>(&self, f: impl FnOnce(&mut Painter) -> T) -> Option<T> {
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
        tracing::warn!(target: "hylki::magic", "cannot draw: {why}");
        // Not from inside the frame being drawn, or the area being set up.
        let this = self.clone();
        glib::idle_add_local_once(move || {
            if this.up() {
                this.strike();
                this.emit(MagicEvent::Failed(why));
            }
        });
    }

    fn try_render(&self, area: &gtk::GLArea) -> Result<(), String> {
        let inner = &self.0;
        let mut painter = inner.painter.borrow_mut();
        if painter.is_none() {
            *painter = Some(Painter::new()?);
        }
        let Some(painter) = painter.as_mut() else { return Ok(()) };
        if let Some((still, size)) = inner.still.take() {
            painter.set_still(&still, size)?;
        }
        let look = inner.look.borrow();
        let Some((look, _)) = look.as_ref() else { return Ok(()) };
        let scene = inner.scene.borrow();
        let arrow = |level: usize, pressed: usize, place: i32| Arrow {
            level: inner.levels[level].get(),
            pressed: inner.levels[pressed].get(),
            usable: if scene.has_place(place) { 1.0 } else { 0.0 },
        };
        let view = View {
            layout: &self.layout(),
            scene: &scene,
            size: inner.buffer.get(),
            look,
            lit: inner.lit.get().map(|k| (k, inner.glow.get())),
            deeper: arrow(0, 1, 1),
            nearer: arrow(2, 3, -1),
            controls: inner.controls.get(),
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
        self.emit(MagicEvent::TakenOver);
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
                self.keep_face(key);
            }
            self.hide_face();
            inner.lit.set(None);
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
        self.show_controls();
        self.wake();
    }

    fn hide_face(&self) {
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
    /// shown that message: until then it holds the one before.
    fn keep_face(&self, key: Key) {
        let inner = &self.0;
        let arriving = inner.scene.borrow().phase == Phase::In;
        if inner.shown.get() < 0.99 && !arriving {
            return;
        }
        let Some(still) = inner.swap.picture() else { return };
        self.lay_page(key, |renderer, inks, size, scale| {
            page::frame(renderer, &still, &inks.paper, size, scale)
        });
        inner.read.borrow_mut().insert(key);
    }

    fn lay_page(&self, key: Key, draw: impl FnOnce(&gtk::gsk::Renderer, &Inks, (f32, f32), f32) -> gdk::Texture) {
        let Some(native) = self.0.stage.native() else { return };
        let Some(renderer) = native.renderer() else { return };
        let Some(inks) = self.0.look.borrow().as_ref().map(|(_, i)| *i) else { return };
        let scale = native.surface().map_or(1.0, |s| s.scale()) as f32;
        let paper = self.layout().paper;
        let texture = draw(&renderer, &inks, (paper.w, paper.h), scale);
        if let Some(Err(why)) = self.with_painter(|p| p.set_page(key, &texture)) {
            tracing::warn!(target: "hylki::magic", "no page for {key:?}: {why}");
        }
    }

    /// Set one page that is missing, the nearest first: one a frame, which
    /// leaves the film its time.
    fn set_next_page(&self) -> bool {
        let inner = &self.0;
        let (front, at, coming) = {
            let scene = inner.scene.borrow();
            (scene.front(), scene.at, scene.phase == Phase::In)
        };
        let missing = {
            let painter = inner.painter.borrow();
            let Some(painter) = painter.as_ref() else { return false };
            let mut keys = inner.scene.borrow().by_distance();
            let scene = inner.scene.borrow();
            let read = inner.read.borrow();
            // Back in the stack, only the top of a sheet shows, and that
            // says which message it is on a page alone.
            keys.retain(|k| !painter.has_page(*k) || (read.contains(k) && scene.rests_behind(*k)));
            keys
        };
        for key in missing {
            if coming && Some(key) == front {
                if at < FACE_AT_MS {
                    continue;
                }
                if !inner.swap.held() {
                    self.keep_face(key);
                    if inner.painter.borrow().as_ref().is_some_and(|p| p.has_page(key)) {
                        return true;
                    }
                }
            }
            let page: Option<Page> = inner.pages.borrow().get(&key).cloned();
            if let Some(page) = page {
                self.lay_page(key, |renderer, inks, size, scale| {
                    page::draw(inner.stage.upcast_ref(), renderer, &page, inks, size, scale)
                });
                inner.read.borrow_mut().remove(&key);
                return true;
            }
        }
        false
    }

    /// Which arrow leads anywhere, and how far the controls have come up.
    fn show_controls(&self) {
        let inner = &self.0;
        let shown = f64::from(inner.controls.get());
        for w in &inner.chrome {
            w.set_opacity(shown);
            w.set_can_target(shown > 0.5);
        }
        let scene = inner.scene.borrow();
        for (button, place) in [(&inner.deeper, 1), (&inner.nearer, -1)] {
            let on = scene.has_place(place);
            if button.is_sensitive() != on {
                button.set_sensitive(on);
            }
            button.set_can_target(shown > 0.5);
        }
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
            if MagicStage(inner.clone()).tick(clock.frame_time()) {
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
        let film = ms / slowness();
        self.check_size();
        let mut draw = last == 0;

        let moving = inner.scene.borrow().moving();
        if moving && !inner.paused.get() {
            inner.scene.borrow_mut().step(film);
            draw = true;
        }
        let phase = inner.scene.borrow().phase;
        if phase == Phase::Gone {
            self.strike();
            self.emit(MagicEvent::Gone);
            return false;
        }
        if phase == Phase::Rest && !inner.paused.get() {
            self.with_painter(Painter::drop_still);
        }

        let up = inner.state.get() == State::On && (phase == Phase::Rest || inner.scene.borrow().at > 1150.0);
        if to(&inner.controls, if up { 1.0 } else { 0.0 }, film / 260.0) {
            self.show_controls();
            draw = true;
        }
        for (i, button) in [&inner.deeper, &inner.nearer].into_iter().enumerate() {
            let flags = button.state_flags();
            let is = |f: gtk::StateFlags| if flags.contains(f) { 1.0 } else { 0.0 };
            draw |= to(&inner.levels[2 * i], is(gtk::StateFlags::PRELIGHT), ms / 170.0);
            draw |= to(&inner.levels[2 * i + 1], is(gtk::StateFlags::ACTIVE), ms / 80.0);
        }
        draw |= inner.lit.get().is_some() && to(&inner.glow, 1.0, ms / 150.0);

        let paged = self.set_next_page();
        draw |= paged;

        // The reader comes up over the front sheet once that lies flat and
        // the message on it is the one the sheet is for.
        let settled = inner.state.get() == State::On && inner.scene.borrow().front_settled();
        let mut coming = false;
        if settled && inner.shown.get() < 1.0 {
            coming = true;
            if !inner.swap.held() && inner.changed.get().elapsed().as_millis() > REST_MS {
                let by = if self.still_life() { 1.0 } else { ms / COME_UP_MS };
                to(&inner.shown, 1.0, by);
                self.show_face();
                if inner.shown.get() >= 1.0 {
                    // The page's own heading would show above the reader.
                    let front = inner.scene.borrow().front();
                    if let Some(key) = front {
                        self.keep_face(key);
                        draw = true;
                    }
                    self.emit(MagicEvent::Settled);
                }
            }
        }
        if draw {
            if let Some(area) = inner.area.borrow().as_ref() {
                area.queue_render();
            }
        }
        let moving = inner.scene.borrow().moving() && !inner.paused.get();
        draw || moving || coming || inner.resized.get().is_some()
    }

    /// The window has another size: the pages are set for it once it stops
    /// changing.
    fn check_size(&self) {
        let inner = &self.0;
        let paper = self.layout().paper;
        if inner.set_for.get() == (paper.w, paper.h) {
            inner.resized.set(None);
            return;
        }
        if inner.scene.borrow().phase == Phase::Rest
            && inner.resized.get().is_none_or(|at| at.elapsed() > Duration::from_millis(200))
        {
            inner.set_for.set((paper.w, paper.h));
            inner.resized.set(None);
            self.with_painter(|p| p.keep_pages(|_| false));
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
                self.emit(MagicEvent::Gone);
                return;
            }
            State::On => {}
        }
        if let Some(front) = inner.scene.borrow().front() {
            self.keep_face(front);
        }
        inner.shown.set(0.0);
        self.show_face();
        inner.state.set(State::Closing);
        inner.lit.set(None);
        inner.paused.set(true);
        self.move_reader(false);
        inner.panes.set_opacity(1.0);
        inner.panes.set_can_focus(true);
        self.wake();
        let this = self.clone();
        glib::timeout_add_local_once(Duration::from_millis(SETTLE_MS), move || {
            let panes = this.0.panes.clone();
            crate::ui::send_morph::capture_next_frame(&panes, move |still| this.close(still.map(|(t, _)| t)));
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
        inner.pages.borrow_mut().clear();
        inner.read.borrow_mut().clear();
        inner.lit.set(None);
        *inner.scene.borrow_mut() = Scene::new();
    }

    /// How many conversations each way the stage has a use for.
    pub(crate) const REACH: (i32, i32) = (2, DEEPEST);
}
