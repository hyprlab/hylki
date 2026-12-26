//! The relaxation timer: left alone for some minutes, or at a click on the
//! waves, the messages sink away one after the other and the controls fade, until only the place itself is
//! there. Anything the hands do brings them back at once.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::{gdk, glib};

use crate::config::HoloSettings;
use crate::ui::keymap::{focus_in_compose, focus_is_text};

use super::camera::{smooth, Layout};
use super::draw::DESK;
use super::film::{to, UNSEEN};
use super::scene::{hump, toward, Phase, Placed, Sheet};
use super::{HoloStage, State};

/// How long a sheet takes to sink away, how long each waits for the one
/// before it, and how long the first lets the controls go ahead.
const SINK_MS: f32 = 2100.0;
const SINK_GAP_MS: f32 = 150.0;
const SINK_AFTER_MS: f32 = 500.0;
/// The same on the way back, where the one in front waits for nothing.
const RISE_MS: f32 = 540.0;
const RISE_GAP_MS: f32 = 24.0;
/// The last sheet that falls. Those behind it melt away where they are.
const FALLING: f32 = 3.5;
/// How long the controls take to fade away.
pub(super) const FADE_MS: f32 = 1100.0;
/// How much later than the first tile of the wall the last one goes, as a
/// part of the time one takes.
const LATE: f32 = 0.45;

/// How far the pointer has to go to count as moved, in pixels.
const MOVED: f64 = 1.5;
/// The same after a click on the waves, with the hand still on the mouse: at
/// first nothing counts, and then more than letting go of it.
const LET_GO: Duration = Duration::from_millis(1500);
const JOGGED: f64 = 12.0;
/// How long a second click there is still part of the first.
const DOUBLE: Duration = Duration::from_millis(450);
/// How soon a click is tried again when something still moves.
const SOON: Duration = Duration::from_millis(120);
/// How long after waking the hands may still mean the bare scene: the W of a
/// Ctrl+W, whose Ctrl woke it, or the second half of a double click.
const DAZED: Duration = Duration::from_millis(600);
/// How soon another look is taken when something stood in the way.
const AGAIN: Duration = Duration::from_secs(5);

/// How far everything has sunk away, for the scene.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Calm {
    on: bool,
    /// How long it has been so, in milliseconds.
    since: f32,
    /// The wall's tiles and the sheet being written on, 0 there, 1 gone.
    veil: f32,
}

impl Calm {
    pub(super) fn is_on(&self) -> bool {
        self.on
    }

    /// Where a sheet that joins the stack now begins.
    pub(super) fn begins(&self) -> f32 {
        f32::from(u8::from(self.on))
    }

    pub(super) fn set(&mut self, on: bool) {
        if self.on != on {
            (self.on, self.since) = (on, 0.0);
        }
    }

    /// One frame of `ms`, or all of it `at_once`. Whether anything moved or
    /// is about to.
    pub(super) fn step(&mut self, sheets: &mut [Sheet], ms: f32, at_once: bool) -> bool {
        let to = self.begins();
        if at_once {
            let there = self.veil == to && sheets.iter().all(|s| s.away == to);
            self.veil = to;
            sheets.iter_mut().for_each(|s| s.away = to);
            return !there;
        }
        self.since += ms;
        let (over, gap, after) = if self.on { (SINK_MS, SINK_GAP_MS, SINK_AFTER_MS) } else { (RISE_MS, RISE_GAP_MS, 0.0) };
        let mut moving = false;
        for s in sheets.iter_mut() {
            moving |= s.away != to;
            // Those far back go first, unseen behind the ones before them, or
            // they would be left hanging there as one dark pane.
            let turn = if self.on && s.slot > FALLING { 0.0 } else { s.slot.max(0.0) };
            if self.since > after + gap * turn {
                toward(&mut s.away, to, ms / over);
            }
        }
        moving |= self.veil != to;
        if self.since > after {
            toward(&mut self.veil, to, ms / over);
        }
        moving
    }

    /// Whether what one reads or writes on is all there.
    pub(super) fn is_over(&self, sheets: &[Sheet]) -> bool {
        !self.on && self.veil == 0.0 && sheets.iter().all(|s| s.away == 0.0 || !s.is_front())
    }

    /// How far the tile `index` of `columns` side by side has gone, or with
    /// none the sheet being written on.
    pub(super) fn tile(&self, index: Option<usize>, columns: usize) -> f32 {
        // Not in rows, but here and there.
        let wait = index.map_or(0.0, |i| LATE * (((i % columns.max(1)) * 5 + (i / columns.max(1)) * 3) % 7) as f32 / 6.0);
        (self.veil * (1.0 + LATE) - wait).clamp(0.0, 1.0)
    }
}

/// Which way one drifts off on its way down, and how far, -1 to 1: no two in a
/// row the same, or they would lie on each other as one dark slab.
pub(super) fn drifts(number: usize) -> f32 {
    let far = 0.35 + 0.65 * ((number * 5) % 7) as f32 / 6.0;
    if number.is_multiple_of(2) { far } else { -far }
}

/// `placed` sunk `t` of the way: like a leaf in still water it leans back,
/// goes down and to a `side`, and is no more.
pub(super) fn sink(placed: &mut Placed, t: f32, side: f32, layout: &Layout) {
    if t <= 0.0 {
        return;
    }
    let e = smooth(0.0, 1.0, t);
    placed.rect.y += 1.15 * layout.height * e * e;
    placed.rect.x += 0.34 * layout.width * side * e * t;
    let pose = &mut placed.pose;
    let far = (-pose.z / 700.0).clamp(0.0, 1.0);
    pose.z -= 160.0 * e;
    pose.tilt += 0.62 * e;
    pose.turn += 0.30 * side * e;
    pose.roll += 0.20 * side * e;
    pose.bend += 30.0 * hump(t);
    pose.alpha *= 1.0 - smooth(0.38 * (1.0 - far), 0.88 - 0.46 * far, t);
}

/// When the hands last did something, and what is to come of it.
#[derive(Default)]
pub(super) struct Relax {
    /// How long they have to be still, if it is wanted at all.
    after: Cell<Option<Duration>>,
    touched: Cell<Option<Instant>>,
    timer: RefCell<Option<glib::SourceId>>,
    woke: Cell<Option<Instant>>,
    /// A click asked for it, and when it was so by a click.
    asked: Cell<bool>,
    by_hand: Cell<Option<Instant>>,
    pointer: Cell<(f64, f64)>,
    /// Lies over everything meanwhile, so that nothing below has a tooltip or
    /// a pointer of its own.
    cover: gtk::Box,
    /// What is being written comes back as it was left, the cursor included.
    kept_desk: Cell<bool>,
}

/// So many seconds instead of minutes, for looking at it.
fn hurried() -> Option<Duration> {
    let secs = std::env::var("HYLKI_HOLO_RELAX").ok()?.parse().ok()?;
    Some(Duration::from_secs(secs))
}

impl Relax {
    pub(super) fn takes_kept_desk(&self) -> bool {
        self.kept_desk.take()
    }

    /// Whether the click that sent all away was less than `long` ago.
    fn just_sent(&self, long: Duration) -> bool {
        self.by_hand.get().is_some_and(|t| t.elapsed() < long)
    }

    fn dazed(&self) -> bool {
        self.woke.get().is_some_and(|t| t.elapsed() < DAZED)
    }

    fn left(&self) -> Option<Duration> {
        let still = self.touched.get().map_or(Duration::ZERO, |t| t.elapsed());
        self.after.get().map(|after| after.saturating_sub(still))
    }
}

impl HoloStage {
    /// The timer by the settings. With no place to look at there is none.
    pub(super) fn set_relax(&self, settings: &HoloSettings) {
        let after = Duration::from_secs(60 * u64::from(settings.relax_minutes()));
        let wanted = (settings.relax && settings.background).then(|| hurried().unwrap_or(after));
        if self.0.relax.after.replace(wanted) != wanted {
            self.touch();
            self.arm();
        }
    }

    /// The mode is on: the timer runs from here.
    pub(super) fn arm(&self) {
        let relax = &self.0.relax;
        relax.touched.set(Some(Instant::now()));
        self.wait(relax.left());
    }

    fn wait(&self, left: Option<Duration>) {
        if let Some(old) = self.0.relax.timer.take() {
            old.remove();
        }
        let Some(left) = left.filter(|_| self.0.state.get() == State::On) else { return };
        let weak = Rc::downgrade(&self.0);
        let id = glib::timeout_add_local_once(left.max(Duration::from_millis(20)), move || {
            let Some(inner) = weak.upgrade() else { return };
            inner.relax.timer.take();
            let this = HoloStage(inner);
            if this.0.relax.asked.get() {
                if !this.may_relax() {
                    return this.wait(Some(SOON));
                }
                this.0.relax.asked.set(false);
                this.0.relax.by_hand.set(Some(Instant::now()));
                return this.relax();
            }
            match this.0.relax.left() {
                Some(left) if left.is_zero() && !this.has_window_over() && this.may_relax() => this.relax(),
                Some(left) if left.is_zero() => this.wait(Some(AGAIN)),
                left => this.wait(left),
            }
        });
        self.0.relax.timer.replace(Some(id));
    }

    pub(super) fn disarm(&self) {
        self.0.relax.asked.set(false);
        self.0.relax.by_hand.set(None);
        self.wait(None);
        self.0.relax.cover.set_visible(false);
    }

    /// Now, whatever the timer says and even without one.
    pub(super) fn relax_by_hand(&self) {
        self.0.relax.asked.set(true);
        self.wait(Some(Duration::ZERO));
    }

    /// Whether only the place is there, or soon will be.
    pub(crate) fn relaxed(&self) -> bool {
        self.0.scene.borrow().calm.is_on()
    }

    /// Not amid a change, nor with a menu or a dialog open: that would be
    /// left standing there.
    fn may_relax(&self) -> bool {
        let inner = &self.0;
        let window = inner.root.root().and_downcast::<gtk::Window>();
        let dialog = window.as_ref().and_then(|w| w.downcast_ref::<adw::ApplicationWindow>()).is_some_and(|w| w.visible_dialog().is_some());
        let settled = {
            let scene = inner.scene.borrow();
            scene.phase == Phase::Rest && !scene.moving() && !scene.turning()
        };
        settled
            && !dialog
            && !inner.wall.borrow().flying()
            && !inner.listing.reel.borrow().moving()
            && !window.is_some_and(|w| crate::ui::has_open_popover(w.upcast_ref()))
    }

    /// Whether another window of the app's, such as Settings, is open over
    /// this one: who is busy there is not away.
    fn has_window_over(&self) -> bool {
        let Some(window) = self.0.root.root().and_downcast::<gtk::Window>() else { return false };
        let windows = gtk::Window::list_toplevels();
        windows.iter().filter_map(|w| w.downcast_ref::<gtk::Window>()).any(|w| w.is_visible() && w.transient_for().as_ref() == Some(&window))
    }

    fn relax(&self) {
        let inner = &self.0;
        if self.relaxed() {
            return;
        }
        tracing::debug!(target: "hylki::holo", "only the scene");
        // The live widgets leave their pictures on the sheets, which then go.
        let front = inner.scene.borrow().front();
        if let Some(front) = front {
            self.keep_face(front, false);
        }
        self.hide_face();
        if self.writing() {
            self.stow_desk();
            inner.relax.kept_desk.set(true);
        }
        self.free_keys();
        inner.close_but(None);
        inner.over.set(None);
        self.hover_list(None);
        self.point(false);
        inner.relax.cover.set_visible(true);
        inner.stage.trigger_tooltip_query();
        inner.scene.borrow_mut().calm.set(true);
        self.wake();
    }

    /// The composer gives way to its picture.
    fn stow_desk(&self) {
        let inner = &self.0;
        if inner.desk_shown.get() > 0.5 && self.with_painter(|p| p.keep_pages(|k| k != DESK)).is_some() {
            self.keep_desk();
        }
        inner.desk_shown.set(0.0);
        inner.desk.set_opacity(UNSEEN);
        inner.desk.set_can_target(false);
    }

    /// The hands did something: everything comes back, if it was gone.
    pub(super) fn touch(&self) -> bool {
        let inner = &self.0;
        inner.relax.touched.set(Some(Instant::now()));
        if !self.relaxed() {
            return false;
        }
        inner.scene.borrow_mut().calm.set(false);
        inner.changed.set(Instant::now());
        inner.relax.woke.set(Some(Instant::now()));
        inner.relax.by_hand.set(None);
        inner.relax.cover.set_visible(false);
        self.wait(inner.relax.left());
        self.wake();
        true
    }

    /// One frame of it. Whether there is something new to draw.
    pub(super) fn tick_relax(&self, ms: f32) -> bool {
        let mut scene = self.0.scene.borrow_mut();
        let scene = &mut *scene;
        scene.calm.step(&mut scene.sheets, ms, self.still_life())
    }

    /// The controls on their way: slowly out, and in as ever.
    pub(super) fn tick_controls(&self, up: bool, ms: f32) -> bool {
        let relaxed = self.relaxed();
        let over = if relaxed { FADE_MS } else { 260.0 };
        to(&self.0.controls, if up && !relaxed { 1.0 } else { 0.0 }, ms / over)
    }

    /// Go by all that is done in `window`, before anything in it does. What
    /// wakes the stage does no more than that: a Delete is not to go to a
    /// message nobody sees.
    pub(crate) fn watch(&self, window: &adw::ApplicationWindow) {
        let cover = &self.0.relax.cover;
        cover.set_visible(false);
        cover.set_cursor_from_name(Some("none"));
        self.0.root.add_overlay(cover);
        let input = gtk::EventControllerLegacy::new();
        input.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(&self.0);
        input.connect_event(move |input, event| {
            let Some(inner) = weak.upgrade().filter(|i| i.state.get() == State::On) else {
                return glib::Propagation::Proceed;
            };
            let this = HoloStage(inner);
            let dazed = this.0.relax.dazed();
            let idle = match event.event_type() {
                // GTK tells of a pointer that stands still too, each time
                // something was laid out under it.
                gdk::EventType::MotionNotify | gdk::EventType::EnterNotify => {
                    if this.pointer_moved(event) {
                        this.touch();
                    }
                    return glib::Propagation::Proceed;
                }
                gdk::EventType::ButtonPress if this.0.relax.just_sent(DOUBLE) => true,
                gdk::EventType::KeyPress => {
                    let woke = this.touch();
                    (woke && !types(input, event, false)) || (dazed && !types(input, event, true))
                }
                gdk::EventType::ButtonPress
                | gdk::EventType::TouchBegin
                | gdk::EventType::Scroll
                | gdk::EventType::TouchpadSwipe
                | gdk::EventType::TouchpadPinch
                | gdk::EventType::TouchpadHold
                | gdk::EventType::PadButtonPress => this.touch() || dazed,
                _ => false,
            };
            if idle { glib::Propagation::Stop } else { glib::Propagation::Proceed }
        });
        window.add_controller(input);
        self.watch_awake(window);
        // Back from another window, by keys this one never got.
        let weak = Rc::downgrade(&self.0);
        window.connect_is_active_notify(move |window| {
            if let Some(inner) = weak.upgrade().filter(|_| window.is_active()) {
                HoloStage(inner).touch();
            }
        });
    }

    fn pointer_moved(&self, event: &gdk::Event) -> bool {
        let Some((x, y)) = event.position() else { return false };
        let (was_x, was_y) = self.0.relax.pointer.get();
        // Small steps add up, as the place is kept until they count.
        let relax = &self.0.relax;
        let settling = relax.just_sent(LET_GO);
        let enough = if relax.by_hand.get().is_some() { JOGGED } else { MOVED };
        let moved = (x - was_x).hypot(y - was_y) >= enough;
        if moved || settling {
            relax.pointer.set((x, y));
        }
        moved && !settling
    }
}

/// Whether a key writes a character into a text field, which is not to lose
/// it, or does `any` thing there that no chord does.
fn types(input: &gtk::EventControllerLegacy, event: &gdk::Event, any: bool) -> bool {
    let Some(window) = input.widget().and_downcast::<adw::ApplicationWindow>() else { return false };
    let held = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK | gdk::ModifierType::SUPER_MASK;
    let letter = event
        .downcast_ref::<gdk::KeyEvent>()
        .is_some_and(|k| any || k.keyval().to_unicode().is_some_and(|c| !c.is_control()));
    letter && !event.modifier_state().intersects(held) && (focus_is_text(&window) || focus_in_compose(&window))
}
