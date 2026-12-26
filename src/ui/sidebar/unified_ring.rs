//! The ring around the account rail's Inboxes button, in its accounts'
//! colors. Under the pointer it turns and glows in those colors, both
//! easing in and out rather than starting or stopping at once.
//!
//! The rail is built anew on every pick, so where the ring is lives
//! outside the widget (`MOTION`): a new ring starts where the last one
//! was, still and turned as it was left, or still easing out.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;

/// The ring's width, and its gap from the disc: an account circle's
/// (see `load_account_css`).
const RING_WIDTH: f64 = 2.0;
const RING_GAP: i32 = 1;
/// How far the glow reaches past the ring. The drawing area is this much
/// larger than the button on every side, so the glow is not cut off.
const GLOW: i32 = 7;
/// The glow is this many faint layers, each reaching a little further
/// than the last: their sum fades smoothly outward, where a few wide ones
/// showed as bands.
const GLOW_LAYERS: usize = 14;
/// The first layer's strength at full hover; the rest fade from it.
const GLOW_STRENGTH: f64 = 0.11;
/// A full turn's time at full speed, and the time hover takes to come on
/// or go, in seconds.
const TURN_SECS: f64 = 2.4;
const EASE_SECS: f64 = 0.45;

/// Where the ring's animation is: the hover level from 0 to 1, whether
/// the pointer is on it, how far it has turned, and the frame it was last
/// moved on. Every ring the rail builds shares it, and only the first
/// tick of a frame moves it, however many rings are ticking.
pub(super) struct Motion {
    /// A full turn's time at full speed.
    turn_secs: f64,
    /// The time hover takes to come on or go.
    ease_secs: f64,
    level: Cell<f64>,
    hovered: Cell<bool>,
    angle: Cell<f64>,
    last_frame: Cell<Option<i64>>,
    /// What it stands for is under way: it is lit, whether the pointer is on
    /// it or not, and goes round after round.
    busy: Cell<bool>,
    /// It goes round under the pointer too, at an easier pace.
    plays: bool,
    /// How far this round has come, 0 to 1, and how fast it goes by now.
    round: Cell<f64>,
    pace: Cell<f64>,
}

/// A round's time at an even pace, which it does not keep: it is quickest
/// halfway, and slower by this part where one ends and the next begins.
const ROUND_SECS: f64 = 0.60;
const ROUND_SWING: f64 = 0.70;
/// The pace under the pointer, to 1 for what is under way, or for a round to
/// be over soon once the pointer is gone.
const PLAY_PACE: f64 = 0.50;
/// The time the first round takes to get going.
const START_SECS: f64 = 0.22;
/// A frame counts for this much of a round at most, so that a stall holds it
/// up and does not make it jump.
const LONGEST_FRAME: f64 = 0.034;

impl Motion {
    pub(super) fn new(turn_secs: f64, ease_secs: f64) -> Self {
        Self {
            turn_secs,
            ease_secs,
            level: Cell::default(),
            hovered: Cell::default(),
            angle: Cell::default(),
            last_frame: Cell::default(),
            busy: Cell::default(),
            plays: false,
            round: Cell::default(),
            pace: Cell::default(),
        }
    }

    /// One that goes round for as long as the pointer is on it.
    pub(super) fn playful(self) -> Self {
        Self { plays: true, ..self }
    }

    /// How far this round has come: 0 at rest, and again once it is over.
    pub(super) fn round(&self) -> f64 {
        self.round.get()
    }

    pub(super) fn is_busy(&self) -> bool {
        self.busy.get()
    }

    /// Whether one round is about over or the next has hardly begun, when it
    /// goes so slowly that a held-up frame does not show.
    pub(super) fn is_between_rounds(&self) -> bool {
        (std::f64::consts::TAU * self.round.get()).cos() > 0.8
    }

    /// Go no further, and be as at rest: for when nobody sees it.
    pub(super) fn drop_round(&self) {
        self.busy.set(false);
        self.round.set(0.0);
        self.pace.set(0.0);
        self.level.set(if self.hovered.get() { 1.0 } else { 0.0 });
    }

    /// A round once begun is seen through, or it would break off halfway.
    fn go_round(&self, dt: f64) {
        let (busy, round) = (self.busy.get(), self.round.get());
        let plays = !busy && self.plays && self.hovered.get();
        let goes = busy || plays;
        if !goes && round == 0.0 {
            return;
        }
        let dt = dt.clamp(0.0, LONGEST_FRAME);
        let (was, step) = (self.pace.get(), dt / START_SECS);
        let pace = if plays { PLAY_PACE } else { 1.0 }.clamp(was - step, was + step);
        let swing = 1.0 - ROUND_SWING * (std::f64::consts::TAU * round).cos();
        let next = round + pace * swing * dt / ROUND_SECS;
        let over = next >= 1.0 && !goes;
        self.pace.set(if over { 0.0 } else { pace });
        self.round.set(if over { 0.0 } else { next.fract() });
    }

    fn is_lit(&self) -> bool {
        self.hovered.get() || self.busy.get() || self.round.get() > 0.0
    }

    /// How far everything drawn by it has turned.
    pub(super) fn angle(&self) -> f64 {
        self.angle.get()
    }

    /// The hover level eased at both ends, for the speed and the glow.
    pub(super) fn eased(&self) -> f64 {
        let t = self.level.get();
        t * t * (3.0 - 2.0 * t)
    }

    /// The hover level at an even pace, only its ends a little softened: the
    /// same on the way back as on the way there.
    pub(super) fn even(&self) -> f64 {
        0.6 * self.level.get() + 0.4 * self.eased()
    }

    /// Move to the frame at `now`: the level a step toward the hover, the
    /// ring turned at the speed it gives. Nothing moves on a frame already
    /// counted, nor on the first after a pause (a rest, or no ring on
    /// screen), which would jump by the whole pause.
    fn advance(&self, now: i64) {
        let Some(then) = self.last_frame.replace(Some(now)) else {
            return;
        };
        let dt = (now - then) as f64 / 1_000_000.0;
        self.go_round(dt);
        if dt <= 0.0 || dt > 0.1 {
            return;
        }
        let target = if self.is_lit() { 1.0 } else { 0.0 };
        let step = dt / self.ease_secs;
        let level = self.level.get();
        self.level.set(if target > level {
            (level + step).min(target)
        } else {
            (level - step).max(target)
        });
        let turn = std::f64::consts::TAU / self.turn_secs * self.eased() * dt;
        self.angle.set((self.angle.get() + turn) % std::f64::consts::TAU);
    }

    /// Whether there is nothing left to animate.
    fn at_rest(&self) -> bool {
        self.level.get() == 0.0 && !self.is_lit()
    }
}

thread_local! {
    static MOTION: Motion = Motion::new(TURN_SECS, EASE_SECS);
}

/// The motion several drawings share, one after the other.
pub(super) type Shared = &'static std::thread::LocalKey<Motion>;
/// A drawing's own frame callback, while it is animating.
pub(super) type Tick = Rc<RefCell<Option<gtk::TickCallbackId>>>;

/// `circle` in a ring whose colors blend from one of `colors` to the next
/// around it, the first at the top. It takes no room of its own, as an
/// account circle's ring takes none (`.rail-unified-ring`'s margin gives
/// back what the ring adds).
pub(super) fn ringed(circle: &gtk::Box, colors: &[&str]) -> gtk::Widget {
    let colors: Vec<gtk::gdk::RGBA> = colors
        .iter()
        .filter_map(|c| gtk::gdk::RGBA::parse(*c).ok())
        .collect();
    if colors.is_empty() {
        return circle.clone().upcast();
    }
    let out = RING_GAP + RING_WIDTH as i32;
    circle.set_margin_start(out);
    circle.set_margin_end(out);
    circle.set_margin_top(out);
    circle.set_margin_bottom(out);
    let ring = gtk::DrawingArea::new();
    ring.set_can_target(false);
    ring.set_draw_func(move |_, cr, w, h| {
        let (angle, glow) = MOTION.with(|m| (m.angle.get(), m.eased()));
        draw_ring(cr, w, h, &colors, angle, glow);
    });
    let overlay = gtk::Overlay::new();
    overlay.add_css_class("rail-unified-ring");
    overlay.set_halign(gtk::Align::Center);
    overlay.set_valign(gtk::Align::Center);
    overlay.set_child(Some(circle));
    overlay.add_overlay(&ring);
    // The ring's area spills past the button by the glow's reach; the
    // button's own size, and the unread badge placed on it, stay as they
    // were.
    overlay.connect_get_child_position(|o, _| {
        Some(gtk::gdk::Rectangle::new(
            -GLOW,
            -GLOW,
            o.width() + 2 * GLOW,
            o.height() + 2 * GLOW,
        ))
    });
    follow_hover(&MOTION, &overlay, &ring);
    overlay.upcast()
}

/// Let `motion` go by whether the pointer is on `over`, and `drawing` be
/// drawn anew as it does: with the callback given back.
pub(super) fn follow_hover(motion: Shared, over: &impl IsA<gtk::Widget>, drawing: &gtk::DrawingArea) -> Tick {
    let tick: Tick = Rc::default();
    let hover = gtk::EventControllerMotion::new();
    let (t, d) = (tick.clone(), drawing.clone());
    hover.connect_enter(move |_, _, _| set_hovered(motion, &t, &d, true));
    // One built under a pointer that rests may get its enter before the leave
    // of the one it takes the place of, and be left unlit with it.
    let (t, d) = (tick.clone(), drawing.clone());
    hover.connect_motion(move |_, _, _| {
        if !motion.with(|m| m.hovered.get()) {
            set_hovered(motion, &t, &d, true);
        }
    });
    let (t, d) = (tick.clone(), drawing.clone());
    hover.connect_leave(move |_| set_hovered(motion, &t, &d, false));
    over.add_controller(hover);
    // Built while the last one was still easing out (the click that
    // rebuilt the rail was on another item): this one carries it on.
    // The pointer is not on a widget just built; one that is gets an enter.
    motion.with(|m| m.hovered.set(false));
    if !motion.with(Motion::at_rest) {
        start_tick(motion, &tick, drawing);
    }
    tick
}

/// The pointer came onto the button or left it: the drawing eases toward
/// turning and glowing, or back to rest, a frame at a time.
fn set_hovered(motion: Shared, tick: &Tick, drawing: &gtk::DrawingArea, on: bool) {
    motion.with(|m| m.hovered.set(on));
    light(motion, tick, drawing);
}

/// What `drawing` stands for is under way, or no more.
pub(super) fn set_busy(motion: Shared, tick: &Tick, drawing: &gtk::DrawingArea, on: bool) {
    motion.with(|m| m.busy.set(on));
    light(motion, tick, drawing);
}

fn light(motion: Shared, tick: &Tick, drawing: &gtk::DrawingArea) {
    // With the desktop's animations off, the glow comes and goes at once
    // and nothing turns.
    if !animations_on(drawing) {
        motion.with(|m| m.level.set(if m.is_lit() { 1.0 } else { 0.0 }));
        drawing.queue_draw();
        return;
    }
    start_tick(motion, tick, drawing);
}

/// Animate `drawing` a frame at a time until the motion is at rest.
fn start_tick(motion: Shared, tick: &Tick, drawing: &gtk::DrawingArea) {
    if tick.borrow().is_some() {
        return;
    }
    let t = tick.clone();
    let id = drawing.add_tick_callback(move |drawing, clock| {
        let done = motion.with(|m| {
            m.advance(clock.frame_time());
            m.at_rest()
        });
        drawing.queue_draw();
        if done {
            t.borrow_mut().take();
            gtk::glib::ControlFlow::Break
        } else {
            gtk::glib::ControlFlow::Continue
        }
    });
    *tick.borrow_mut() = Some(id);
}

fn animations_on(w: &impl IsA<gtk::Widget>) -> bool {
    w.settings().is_gtk_enable_animations()
}

/// The ring in the box `w` by `h`, `GLOW` in from its edges: short arcs,
/// each in the color its angle falls on between two of `colors`, the last
/// blending back into the first, turned by `angle`. At a `glow` above 0,
/// wider and fainter arcs of the same colors spread outward from it.
fn draw_ring(
    cr: &gtk::cairo::Context,
    w: i32,
    h: i32,
    colors: &[gtk::gdk::RGBA],
    angle: f64,
    glow: f64,
) {
    let (cx, cy) = (w as f64 / 2.0, h as f64 / 2.0);
    let r = cx.min(cy) - f64::from(GLOW) - RING_WIDTH / 2.0;
    if glow > 0.0 {
        // Outside in, each layer's inner edge on the ring's, so the glow
        // spreads away from the disc rather than over it.
        for i in (0..GLOW_LAYERS).rev() {
            let k = (i + 1) as f64 / GLOW_LAYERS as f64;
            let reach = f64::from(GLOW) * k;
            let strength = GLOW_STRENGTH * (1.0 - k + 1.0 / GLOW_LAYERS as f64).powf(1.5);
            let width = RING_WIDTH + reach;
            stroke_gradient(cr, cx, cy, r + reach / 2.0, width, colors, angle, strength * glow, 72);
        }
    }
    stroke_gradient(cr, cx, cy, r, RING_WIDTH, colors, angle, 1.0, 180);
}

/// One circle of radius `r` and line `width` in the blended `colors`,
/// turned by `angle`, at `alpha` of their own opacity.
#[allow(clippy::too_many_arguments)]
fn stroke_gradient(
    cr: &gtk::cairo::Context,
    cx: f64,
    cy: f64,
    r: f64,
    width: f64,
    colors: &[gtk::gdk::RGBA],
    angle: f64,
    alpha: f64,
    steps: usize,
) {
    use std::f64::consts::{FRAC_PI_2, TAU};
    cr.set_line_width(width);
    let n = colors.len();
    let steps = if n == 1 { 1 } else { steps };
    for i in 0..steps {
        let t = i as f64 / steps as f64;
        let pos = t * n as f64;
        let (a, b) = (colors[pos as usize % n], colors[(pos as usize + 1) % n]);
        let f = pos.fract() as f32;
        let mix = |x: f32, y: f32| f64::from(x + (y - x) * f);
        cr.set_source_rgba(
            mix(a.red(), b.red()),
            mix(a.green(), b.green()),
            mix(a.blue(), b.blue()),
            mix(a.alpha(), b.alpha()) * alpha,
        );
        // A solid ring runs a hair over each step, so no seam shows; a
        // faint one would show the overlap darker instead.
        let over = if alpha >= 1.0 { 0.01 } else { 0.0 };
        let start = -FRAC_PI_2 + angle + t * TAU;
        let end = start + TAU / steps as f64 + over;
        cr.new_sub_path();
        cr.arc(cx, cy, r, start, end);
        let _ = cr.stroke();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far it has come after each of `frames`, at 60 a second.
    fn rounds(motion: &Motion, from: i64, frames: i64) -> Vec<f64> {
        (from..from + frames)
            .map(|n| {
                motion.advance(n * 16_667);
                motion.round()
            })
            .collect()
    }

    #[test]
    fn a_playful_one_goes_round_under_the_pointer_and_sees_the_round_through() {
        let motion = Motion::new(7.0, 0.3).playful();
        motion.hovered.set(true);
        let on = rounds(&motion, 0, 240);
        assert!(on.windows(2).filter(|two| two[1] < two[0]).count() >= 2, "round after round");
        motion.hovered.set(false);
        let off = rounds(&motion, 240, 200);
        assert!(off[0] > 0.0 && off.windows(2).all(|two| two[1] == 0.0 || two[1] > two[0]), "no way back");
        assert!(motion.at_rest() && motion.round() == 0.0);
    }

    #[test]
    fn the_ring_only_turns_under_the_pointer() {
        let motion = Motion::new(2.4, 0.45);
        motion.hovered.set(true);
        assert!(rounds(&motion, 0, 60).iter().all(|round| *round == 0.0) && motion.angle() > 0.0);
    }
}
