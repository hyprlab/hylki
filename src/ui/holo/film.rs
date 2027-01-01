//! The way into the mode and back out, and the clock both run on.
//!
//! In: once all is ready (see `entry`) the window is photographed as it
//! stands, the area over it shows exactly that, and only then do the panes
//! go dark underneath and the reader move onto its sheet. The film starts
//! from there, so nothing jumps. Out is the same the other way round: the
//! panes come back unseen under the room, are photographed, and the pieces
//! land on their places.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::prelude::*;
use gtk::{gdk, glib, graphene};

use super::camera::{under_edge, Layout, Rect, DEEPEST};
use super::draw::{Arrow, Carried, Lay, Look, Painter, ReelView, View, WallView, What, DESK};
use super::lift;
use super::live::Pace;
use super::page::{self, Drawing, Inks};
use super::pane::Pane;
use super::scene::{Key, Phase, Scene};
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
/// A place at rest is drawn again after about this long.
const DRIFT_FRAME_US: i64 = 33_333;
/// And after this long where its card has the time.
const QUICK_FRAME_US: i64 = 16_667;
/// How long the panes get to draw themselves before they are photographed
/// on the way out.
const SETTLE_MS: u64 = 120;

fn rect_of(r: &graphene::Rect) -> Rect {
    Rect::new(r.x(), r.y(), r.width(), r.height())
}

/// Whether a place that was drawn `ago` is to be drawn with this frame, one
/// `frame` after the last: the closest to 30 or 60 a second of however many
/// the screen shows, or every one. They never come quite on time.
fn is_due(ago: i64, frame: i64, pace: Pace) -> bool {
    match pace {
        Pace::Thirty => ago + frame / 2 >= DRIFT_FRAME_US,
        Pace::Sixty => ago + frame / 2 >= QUICK_FRAME_US,
        Pace::Free => true,
    }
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

    /// The window's parts cut up around `keys`, whose rows and reader fly
    /// on their own: the pieces, and where each of `keys` is.
    pub(super) fn cut_up(&self, front: Option<Key>, keys: &[Key]) -> (Vec<Rect>, Vec<(Key, Option<Rect>)>) {
        let panes = &self.0.panes;
        let whole = Rect::new(0.0, 0.0, panes.width() as f32, panes.height() as f32);
        let lives = self.0.lives.borrow().clone();
        let (reader, rows) = (lives.place(panes), (lives.rows)(panes));
        let places: Vec<(Key, Option<Rect>)> = keys
            .iter()
            .map(|key| {
                let row = || rows.iter().find(|(k, _)| k == key).map(|(_, r)| r);
                // What is in front may only be a row there too.
                let at = reader.as_ref().filter(|_| Some(*key) == front).or_else(row);
                (*key, at.map(rect_of).and_then(|r| r.clip(&whole)))
            })
            .collect();
        let holes: Vec<Rect> = places.iter().filter_map(|(_, r)| *r).collect();
        let cuts: Vec<Rect> = lives.panes(panes).iter().map(rect_of).collect();
        (pieces::cut(whole, &cuts, &holes), places)
    }

    /// The colors, by the theme and the accounts of now. Pages set in other
    /// colors are set again.
    pub(super) fn dress(&self) {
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

    pub(super) fn render(&self, area: &Pane) {
        if self.0.state.get() == State::Loading {
            self.load(area);
            return;
        }
        if let Err(why) = self.try_render(area) {
            self.fail(why);
            return;
        }
        if self.0.state.get() == State::Opening {
            let this = self.clone();
            glib::idle_add_local_once(move || this.take_over());
        }
    }

    pub(super) fn fail(&self, why: String) {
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

    fn try_render(&self, area: &Pane) -> Result<(), String> {
        let inner = &self.0;
        let mut painter = inner.painter.borrow_mut();
        let Some(painter) = painter.as_mut() else { return Ok(()) };
        let look = inner.look.borrow();
        let Some((look, _)) = look.as_ref() else { return Ok(()) };
        let scene = inner.scene.borrow();
        let (wall, plan, to) = (inner.wall.borrow(), self.plan(), inner.laid(inner.stage.width(), inner.stage.height()));
        let (reel, column) = (inner.listing.reel.borrow(), self.column());
        let arrow = |i: usize| Arrow {
            stance: inner.sways.borrow()[i].stance(if i == 1 { &NEARER } else { &DEEPER }),
            usable: inner.sways.borrow()[i].usable(),
        };
        let view = View {
            layout: &self.layout(),
            scene: &scene,
            size: inner.buffer.get(),
            look,
            wants: inner.scenery.wants.get(),
            deeper: arrow(0),
            nearer: arrow(1),
            arrows: inner.controls.get() * (1.0 - scene.aside()) * self.beside_drawer(&to, &[to.deeper, to.nearer]),
            cubed: inner.controls.get() * (1.0 - scene.aside()) * self.beside_drawer(&to, &[to.slabs, to.sheaf, to.cubes]),
            kept: inner.controls.get() * (1.0 - scene.aside()) * self.beside_drawer(&to, &[to.lamp, to.waves]),
            bends: inner.shove.borrow().bends(),
            cubes: &inner.cubes_drawn.borrow(),
            slabs: &inner.slabs.drawn.borrow(),
            sheaf: &inner.sheaf.drawn.borrow(),
            lamp: inner.lamp.look(),
            waves: &inner.waves.drawn.borrow(),
            wall: Some(WallView { wall: &wall, plan: &plan }).filter(|w| w.wall.shows()),
            reel: Some(ReelView { reel: &reel, column: &column, list: &wall }).filter(|r| r.reel.shows()),
        };
        painter.draw(&view, || area.attach())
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
        self.begin_list();
        self.begin_wall();
        self.begin_desk();
        self.arm();
        self.look_around();
        self.emit(HoloEvent::TakenOver);
        self.wake();
    }

    pub(super) fn move_reader(&self, onto_sheet: bool) {
        let lives = self.0.lives.borrow();
        let to = if onto_sheet { &self.0.face } else { &lives.home };
        lives.move_to(to);
    }

    /// The list as it is now, with the open conversation at place 0.
    pub(crate) fn set_stack(&self, stack: &[(Key, i32)], accounts: Accounts) {
        let inner = &self.0;
        if !matches!(inner.state.get(), State::Loading | State::Opening | State::On) {
            return;
        }
        inner.stack.replace(stack.to_vec());
        if inner.state.get() == State::Loading {
            return;
        }
        let was = inner.scene.borrow().front();
        let now = stack.iter().find(|(_, p)| *p == 0).map(|(k, _)| *k);
        if was != now {
            // What was read keeps the look it was left with.
            if let Some(key) = was {
                self.keep_face(key, false, Lay::Now);
            }
            self.hide_face();
            inner.over.set(None);
        }
        inner.accounts.replace(accounts);
        self.dress();
        {
            let mut scene = inner.scene.borrow_mut();
            scene.flies = !self.list_up() && !self.wall_up();
            scene.set_stack(stack);
            if self.still_life() {
                scene.finish();
            } else if self.list_covers() && scene.phase == Phase::Rest && !scene.writing {
                // The stack walks out of sight there, and the message picked
                // would wait for it before the reader comes up.
                scene.finish_stack();
            }
        }
        self.turn_list(now);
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
                self.keep_face(key, false, Lay::Now);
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
    pub(super) fn keep_face(&self, key: Key, sure: bool, how: Lay) {
        let inner = &self.0;
        let arriving = inner.scene.borrow().phase == Phase::In;
        if inner.shown.get() < 0.99 && !arriving && !sure {
            return;
        }
        let Some(still) = inner.swap().picture() else { return };
        self.lay_still(key, &still, how);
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
            && !self.list_flying()
            && !inner.beside.flying()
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
        self.lay_still(key, still, Lay::Fade);
        let paper = self.layout_to().paper;
        inner.real.borrow_mut().insert(key, (mark, (paper.w, paper.h)));
        self.wake();
    }

    /// The reader looks different in `ms`: its sheet is to wear that too, for
    /// when it is all there is to see of the message.
    pub(crate) fn reader_changes(&self, ms: u64) {
        let this = self.clone();
        let front = self.0.scene.borrow().front();
        glib::timeout_add_local_once(Duration::from_millis(ms), move || {
            let now = this.0.scene.borrow().front();
            if let Some(key) = now.filter(|_| now == front && this.lies_still()) {
                this.keep_face(key, false, Lay::Soon);
                this.wake();
            }
        });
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
            if front == Some(key) && !inner.empty.get() && inner.shown.get() == 0.0 && !inner.swap().held() && this.lies_still() {
                if let Some(still) = inner.swap().picture() {
                    this.lay_still(key, &still, Lay::Fade);
                    inner.front_first.set(false);
                    inner.turned_at.set(Some(Instant::now() + 2 * NEXT_TURNS));
                    this.wake();
                }
            }
            glib::ControlFlow::Break
        });
    }

    fn lay_still(&self, key: Key, still: &gdk::Texture, how: Lay) {
        let paper = self.layout_to().paper;
        self.lay_page(key, (paper.w, paper.h), how, |inks, size, scale| {
            let live = under_edge(&Rect::new(0.0, 0.0, size.0, size.1));
            page::frame(still, &live, &inks.paper, size, scale)
        });
    }

    /// Draw `key`'s page, `size` in window pixels, and hand it to the card.
    pub(super) fn lay_page(
        &self,
        key: Key,
        size: (f32, f32),
        how: Lay,
        draw: impl FnOnce(&Inks, (f32, f32), f32) -> Drawing,
    ) {
        let Some(native) = self.0.stage.native() else { return };
        let Some(renderer) = native.renderer() else { return };
        let Some(inks) = self.0.look.borrow().as_ref().map(|(_, i)| *i) else { return };
        let scale = native.surface().map_or(1.0, |s| s.scale()) as f32;
        let page = draw(&inks, size, scale);
        let laid = if how == Lay::Now {
            let page = page.render(&renderer);
            self.with_painter(|p| p.set_page(key, &page))
        } else {
            self.with_painter(|p| p.send(What::Page(key, how == Lay::Fade), page))
        };
        if let Some(Err(why)) = laid {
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
                if !inner.swap().held() {
                    self.keep_face(key, false, Lay::Soon);
                    if has(Painter::has_page) {
                        return true;
                    }
                }
            }
            let how = if worn_out { Lay::Fade } else { Lay::Soon };
            self.lay_page(key, (to.paper.w, to.paper.h), how, |inks, size, scale| {
                page::draw(inner.stage.upcast_ref(), &page, inks, None, size, scale)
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
        let listed = f64::from(inner.listing.reel.borrow().shown());
        let reading = shown * f64::from(1.0 - scene.aside()) * (1.0 - walled);
        // On a slip it says so itself.
        inner.caption.set_opacity(reading * (1.0 - listed));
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
        for (button, on) in [&inner.deeper, &inner.nearer].into_iter().zip(self.leads()) {
            if button.is_sensitive() != on {
                button.set_sensitive(on);
            }
        }
        for button in inner.controls_there() {
            button.set_can_target(shown * f64::from(1.0 - scene.aside()) > 0.5);
        }
    }

    /// How much is left of `controls` with a drawer out, which they would show
    /// through where it lies over them. The one at the right pushes them aside
    /// if there is room for them there.
    fn beside_drawer(&self, layout: &Layout, controls: &[Rect]) -> f32 {
        let inner = &self.0;
        let from = controls.iter().map(|r| r.x).fold(f32::INFINITY, f32::min);
        let to = controls.iter().map(|r| r.x + r.w).fold(0.0, f32::max);
        let wide = |w: &super::morph::Morph| w.measure(gtk::Orientation::Horizontal, -1).1 as f32;
        let mut left = 1.0;
        if let Some(edge) = inner.pushes(layout) {
            left -= inner.drawer.get() * (1.0 - layout.squeezed_in(edge));
        } else if to > layout.width - wide(inner.panel.drawer().widget()) {
            left -= inner.drawer.get();
        }
        if from < wide(inner.side.widget()) {
            left -= inner.side_out.get();
        }
        left.max(0.0)
    }

    /// Whether the room may move of its own accord: not against the
    /// desktop's wish for no motion, nor when it saves power, nor for nobody.
    fn lively(&self) -> bool {
        thread_local! {
            static POWER: gtk::gio::PowerProfileMonitor = gtk::gio::PowerProfileMonitor::get_default();
        }
        self.0.awake.is_watched() && !self.still_life() && !POWER.with(|p| p.is_power_saver_enabled())
    }

    /// Run the clock, if it stands.
    pub(super) fn wake(&self) {
        let inner = &self.0;
        if matches!(inner.state.get(), State::Off | State::Loading | State::Opening) || inner.ticking.replace(true) {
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
        draw |= self.tick_arrows(ms) | self.tick_lamp(ms) | self.tick_waves(ms) | self.tick_shove(ms) | self.tick_hands(ms);
        draw |= inner.look.borrow_mut().as_mut().is_some_and(|(look, _)| look.settle(ms));
        draw |= inner.scene.borrow_mut().raise(inner.over.get(), ms);
        let changing = self.change_place();
        // A slow computer is not to draw the same thing over and over.
        let lively = self.lively() && !self.is_photo();
        let alive = inner.scene.borrow_mut().drift(lively, film) || changing;
        // One place turning into another has every frame, and so has flying.
        let flying = inner.scene.borrow().flying();
        draw |= flying || inner.scene.borrow().turning();
        draw |= alive && is_due(now - inner.drawn.get(), now - last, self.pace());

        if !moving {
            // Pages of sheets long walked past would pile up on the card.
            let scene = inner.scene.borrow();
            let reel = inner.listing.reel.borrow();
            self.with_painter(|p| p.keep_pages(|k| k == DESK || scene.has(k) || reel.is_out(k)));
        }
        draw |= self.set_heading();
        // One at a time, or the frames get too long after all.
        let waited = inner.painter.borrow().as_ref().is_some_and(Painter::awaits_still);
        let carried = if waited { Carried { more: true, ..Default::default() } } else { self.carry() };
        draw |= carried.up || (!carried.more && self.set_next_page());
        let turning = self.with_painter(|p| p.turn_pages(film)).unwrap_or(false);
        draw |= turning;

        // The reader comes up over the front sheet once that lies flat and
        // the message on it is the one the sheet is for.
        let on_top = self.layout_to().back == 0.0;
        let settled = inner.state.get() == State::On
            && on_top
            && !inner.wall.borrow().shows()
            && self.list_holds_front()
            && !inner.beside.flying()
            && inner.hands.get().is_none()
            && inner.scene.borrow().front_settled();
        let mut coming = false;
        if settled && !inner.empty.get() && inner.shown.get() < 1.0 {
            coming = true;
            if !inner.swap().held() && inner.changed.get().elapsed().as_millis() > REST_MS {
                // Its sheet turns light or dark with it, edge and all, and
                // the next one a moment after.
                if self.waits_for_front() {
                    inner.front_first.set(false);
                    inner.turned_at.set(Some(Instant::now() + 2 * NEXT_TURNS));
                    let front = inner.scene.borrow().front();
                    if let (Some(key), Some(still)) = (front, inner.swap().picture()) {
                        self.lay_still(key, &still, Lay::Fade);
                    }
                }
                let by = if self.still_life() { 1.0 } else { ms / COME_UP_MS };
                to(&inner.shown, 1.0, by);
                self.show_face();
                if inner.shown.get() >= 1.0 {
                    // What it shows by now: its remote pictures, say.
                    let front = inner.scene.borrow().front();
                    if let Some(key) = front {
                        self.keep_face(key, false, Lay::Soon);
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
            if let Some(key) = front.filter(|_| on_top && !inner.swap().held()) {
                self.keep_face(key, true, Lay::Soon);
                draw = true;
            }
        }
        let (drawn, writing) = self.tick_desk(ms);
        draw |= drawn;
        let (drawn, browsing) = self.tick_wall(film);
        draw |= drawn;
        let (drawn, listing) = self.tick_list(film);
        draw |= drawn | self.tick_beside(film);
        if draw {
            inner.drawn.set(now);
            if let Some(area) = inner.area.borrow().as_ref() {
                area.queue_render();
            }
        }
        let moving = inner.scene.borrow().moving() && !inner.paused.get();
        let sent = inner.painter.borrow().as_ref().is_some_and(Painter::is_sent);
        draw || moving || coming || sent || self.turns_over() || writing || browsing || listing || alive || inner.resized.get().is_some()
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
            State::Loading | State::Opening => {
                self.strike();
                self.emit(HoloEvent::Gone);
                return;
            }
            State::On => {}
        }
        self.touch();
        if let Some(front) = inner.scene.borrow().front() {
            self.keep_face(front, false, Lay::Now);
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
            if this.0.swap().held() && since.elapsed() < Duration::from_millis(350) {
                return glib::ControlFlow::Continue;
            }
            let (panes, this) = (this.0.panes.clone(), this.clone());
            crate::ui::send_morph::drawing_next_frame(&panes, move |still| {
                this.carry_still(still.map(|(node, view, _)| Drawing { node, view }), Self::close);
            });
            glib::ControlFlow::Break
        });
    }

    /// `there` is whether the window's picture is, for its pieces to fly.
    fn close(&self, there: bool) {
        let inner = &self.0;
        if inner.state.get() != State::Closing {
            return;
        }
        let (front, keys) = {
            let scene = inner.scene.borrow();
            (scene.front(), scene.by_distance())
        };
        let (cuts, places) = self.cut_up(front, &keys);
        {
            let mut scene = inner.scene.borrow_mut();
            scene.slowly = inner.slowly.take();
            scene.turn_out(cuts, &places);
            if !there || self.still_life() {
                scene.finish();
            }
        }
        inner.paused.set(false);
        self.wake();
    }

    /// Take the stage down at once and leave the panes as they were.
    fn strike(&self) {
        let inner = &self.0;
        inner.state.set(State::Off);
        self.disarm();
        self.look_around();
        inner.close_but(None);
        inner.shove.take();
        inner.hands.set(None);
        self.strike_list();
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
        self.drop_built();
        inner.empty.set(false);
        inner.pages.borrow_mut().clear();
        inner.real.borrow_mut().clear();
        self.clear_ahead();
        inner.stale.borrow_mut().clear();
        inner.worn_out.borrow_mut().clear();
        inner.reface.set(None);
        inner.over.set(None);
        *inner.scene.borrow_mut() = Scene::of(inner.lives.borrow().most);
        inner.renewed.borrow_mut().clear();
    }

    /// How many conversations each way the stage has a use for.
    pub(crate) const REACH: (i32, i32) = (2, DEEPEST);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_keeps_its_pace_on_any_screen() {
        // How many pictures a second there are of so many frames.
        let shown = |hertz: i64, pace: Pace| {
            let at = |n: i64| n * 1_000_000 / hertz;
            let mut drawn = 0;
            (1..=hertz).filter(|n| {
                let due = is_due(at(*n) - drawn, at(*n) - at(*n - 1), pace);
                if due {
                    drawn = at(*n);
                }
                due
            }).count()
        };
        for (hertz, pictures) in [(50, 50), (60, 60), (75, 75), (120, 60), (144, 72), (165, 55), (240, 60)] {
            assert_eq!(shown(hertz, Pace::Sixty), pictures, "{hertz}");
            assert_eq!(shown(hertz, Pace::Free), hertz as usize);
        }
        assert_eq!((shown(60, Pace::Thirty), shown(120, Pace::Thirty)), (30, 30));
        // One that comes a little early is still the one.
        assert!(is_due(29_800, 14_900, Pace::Thirty) && !is_due(14_900, 14_900, Pace::Thirty));
    }
}
