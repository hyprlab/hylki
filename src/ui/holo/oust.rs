//! Up and down the list there is no need for the arrows. The other controls
//! come up to the middle as it comes, each hitting the one before it, and the
//! last of them throws the arrows out. With the stack those drop in again and
//! knock the rest back down. In a narrow window the same goes on sideways, in
//! the row under the message.

use gtk::prelude::*;

use super::camera::{smooth, Layout, Rect};
use super::shove::Bend;
use super::sway::Swing;
use super::{HoloStage, State};

/// The springs that take them where they go, and the one the arrows lose
/// their size on, which swings past nothing.
const GOES: (f32, f32) = (150.0, 12.0);
const SHRINKS: (f32, f32) = (260.0, 30.0);
/// Those they lean and are squashed on.
const LEANS: (f32, f32) = (230.0, 10.0);
const GIVES: (f32, f32) = (330.0, 11.0);
/// How hard a hit squashes, how much faster than what hit it something is
/// thrown on, and how far they are drawn out by their speed, in window pixels
/// a second.
const HIT: f32 = 0.0068;
const THROWN: f32 = 0.18;
const DRAWN: f32 = 0.00012;
const MOST: f32 = 0.26;
/// How far each leans as it flies, by its speed: no two alike, and those in
/// the middle hardly.
const LEAN: [f32; 7] = [0.00050, -0.00036, 0.00020, -0.00005, -0.00023, 0.00008, -0.00006];
/// Each on a spring a little slower or faster, so that they do not come to
/// rest as one.
const SLOW: [f32; 7] = [1.0, 1.04, 1.07, 1.0, 1.12, 1.05, 1.1];
/// How much of its picture a control fills, and how much of its size an arrow
/// has lost by the time it is out of sight.
const BODY: f32 = 0.86;
const LOST: f32 = 0.6;
/// One that nothing has hit goes by itself after so many seconds, times its
/// place in the row.
const WAITS: f32 = 0.075;
/// So long they are too much on the move for one to be pointed out.
const BUSY: f32 = 0.6;

#[derive(Clone, Copy, Debug, Default)]
struct Thrown {
    /// How far it is from its place with the stack, how much of it has gone,
    /// how it leans and how flat it is squashed.
    off: Swing,
    less: Swing,
    lean: Swing,
    flat: Swing,
    /// It stays as it was until it is hit, or has waited long enough.
    waits: bool,
}

#[derive(Default)]
pub(super) struct Oust {
    all: [Thrown; 7],
    /// The arrows are out, or on their way.
    out: bool,
    /// Seconds since that changed.
    since: f32,
    busy: bool,
    /// The controls are in a row under the message, and this goes sideways.
    row: bool,
}

impl Oust {
    /// Which are abreast of each other: the three side by side are hit at
    /// once, unless all of them are in a row.
    fn rank(&self, i: usize) -> usize {
        if self.row { i } else { [0, 1, 2, 2, 2, 3, 4][i] }
    }

    fn middle(&self, r: &Rect) -> f32 {
        if self.row { r.x + r.w / 2.0 } else { r.y + r.h / 2.0 }
    }

    /// One frame, on the way to having the arrows `out` or back. `stand` is
    /// where the controls are with the stack, `gone` with the list.
    pub(super) fn step(&mut self, ms: f32, out: bool, stand: &[Rect; 7], gone: &[Rect; 7], still: bool) -> bool {
        let secs = (ms / 1000.0).min(0.05);
        if std::mem::replace(&mut self.out, out) != out {
            self.since = 0.0;
            self.all.iter_mut().for_each(|one| one.waits = true);
        }
        self.since += secs;
        self.busy = !still && self.since < BUSY;
        let last = self.rank(6);
        let mut moved = false;
        for i in 0..7 {
            // The lowest starts it on the way up, the arrows on the way down.
            let turn = if out { last - self.rank(i) } else { self.rank(i).saturating_sub(1) };
            let far = self.middle(&gone[i]) - self.middle(&stand[i]);
            let one = &mut self.all[i];
            one.waits &= !still && self.since <= WAITS * turn as f32;
            let there = out != one.waits;
            let slow = SLOW[i];
            let spring = (GOES.0 / (slow * slow), GOES.1 / slow);
            moved |= one.off.step_by(spring, if there { far } else { 0.0 }, secs, still);
            moved |= one.less.step_by(SHRINKS, if there && i < 2 { 1.0 } else { 0.0 }, secs, still);
            moved |= one.waits;
        }
        if !still {
            self.bump(stand);
        }
        for (one, lean) in self.all.iter_mut().zip(LEAN) {
            let lean = if still { 0.0 } else { (lean * one.off.speed).clamp(-0.4, 0.4) };
            moved |= one.lean.step_by(LEANS, lean, secs, still);
            moved |= one.flat.step_by(GIVES, 0.0, secs, still);
        }
        moved
    }

    /// Nothing goes through what is before it: that is pushed on.
    fn bump(&mut self, stand: &[Rect; 7]) {
        let half = |one: &Thrown, r: &Rect| r.w * (1.0 - LOST * one.less.at.clamp(0.0, 1.0)) * BODY / 2.0;
        // In the order they hit each other in, and the way that goes.
        let way = if self.out { -1.0 } else { 1.0 };
        for turn in 0..7 {
            let by = if self.out { 6 - turn } else { turn };
            for i in 0..7 {
                let next = if self.out { self.rank(i) + 1 == self.rank(by) } else { self.rank(i) == self.rank(by) + 1 };
                if !next {
                    continue;
                }
                let (hits, hit) = (self.all[by], self.all[i]);
                let between = way * (self.middle(&stand[i]) + hit.off.at - self.middle(&stand[by]) - hits.off.at);
                let over = half(&hits, &stand[by]) + half(&hit, &stand[i]) - between;
                if over <= 0.0 {
                    continue;
                }
                let speed = way * (hits.off.speed - hit.off.speed);
                let one = &mut self.all[i];
                one.waits = false;
                one.off.at += way * over;
                if speed > 0.0 {
                    one.off.speed = hits.off.speed + way * THROWN * speed;
                    one.flat.speed += (HIT * speed).min(7.0);
                    self.all[by].flat.speed += (0.5 * HIT * speed).min(3.5);
                }
            }
        }
    }

    /// The controls, which stand at `stand` with the stack, as they are now.
    pub(super) fn places(&self, stand: [Rect; 7]) -> [Rect; 7] {
        std::array::from_fn(|i| {
            let (one, r) = (&self.all[i], stand[i]);
            if one.off.at == 0.0 && one.less.at == 0.0 {
                return r;
            }
            let side = r.w * (1.0 - LOST * one.less.at.clamp(0.0, 1.0));
            let (x, y) = if self.row { (one.off.at, 0.0) } else { (0.0, one.off.at) };
            Rect::new(r.x + x + (r.w - side) / 2.0, r.y + y + (r.h - side) / 2.0, side, side)
        })
    }

    pub(super) fn is_out(&self) -> bool {
        self.out
    }

    pub(super) fn is_busy(&self) -> bool {
        self.busy
    }

    /// How much of an arrow there is to see.
    pub(super) fn left(&self, arrow: usize) -> f32 {
        1.0 - smooth(0.3, 0.95, self.all[arrow].less.at)
    }

    pub(super) fn bends(&self) -> [Bend; 7] {
        self.all.map(|one| {
            let flat = one.flat.at.clamp(-MOST, MOST);
            let drawn = (DRAWN * one.off.speed.abs()).min(0.12);
            let (along, across) = (1.0 - flat + drawn, 1.0 + 0.8 * flat - 0.7 * drawn);
            let (wide, high) = if self.row { (along, across) } else { (across, along) };
            Bend { roll: one.lean.at, wide, high }
        })
    }
}

impl HoloStage {
    /// The arrows' and the other controls' part of a frame of the clock, as
    /// far as the list sends them about.
    pub(super) fn tick_oust(&self, ms: f32) -> bool {
        let inner = &self.0;
        let stand = Layout::new(inner.stage.width().max(1) as f32, inner.stage.height().max(1) as f32);
        // Not for a list that only makes way for something else, with the
        // controls out of sight.
        let waits = inner.state.get() != State::On || inner.scene.borrow().writing || self.wall_up() || self.list_leads_to_wall();
        let mut oust = inner.oust.borrow_mut();
        let out = if waits { oust.out } else { self.list_up() };
        oust.row = !stand.beside();
        // Nobody sees them on their way before they have come up.
        let still = self.still_life() || inner.controls.get() == 0.0;
        oust.step(ms, out, &stand.controls(), &stand.without_arrows().controls(), still)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [(f32, f32); 5] = [(1400.0, 900.0), (1920.0, 1080.0), (1000.0, 600.0), (2560.0, 1440.0), (600.0, 900.0)];

    fn ready(l: &Layout) -> Oust {
        Oust { row: !l.beside(), ..Oust::default() }
    }

    /// Until it is at rest. How many frames of 16 ms that took.
    fn run(l: &Layout, oust: &mut Oust, out: bool, mut each: impl FnMut(&Oust)) -> usize {
        for frame in 0..400 {
            let moved = oust.step(16.0, out, &l.controls(), &l.without_arrows().controls(), false);
            each(oust);
            if !moved {
                return frame;
            }
        }
        panic!("they never come to rest");
    }

    #[test]
    fn the_arrows_are_thrown_out_and_drop_in_again() {
        for (w, h) in SIZES {
            let l = Layout::new(w, h);
            let mut oust = ready(&l);
            let mut flattest = 0.0_f32;
            let took = run(&l, &mut oust, true, |o| flattest = o.all.iter().fold(flattest, |f, one| f.max(one.flat.at)));
            assert!(flattest > 0.03, "{w}: nothing hits anything, {flattest}");
            assert!(took < 220, "{w}: {took}");
            assert_eq!((oust.left(0), oust.left(1), oust.is_busy()), (0.0, 0.0, false));
            for (a, b) in oust.places(l.controls()).iter().zip(&l.without_arrows().controls()).skip(2) {
                assert!((a.x - b.x).abs() < 0.1 && (a.y - b.y).abs() < 0.1 && a.w == b.w, "{w}: {a:?} {b:?}");
            }
            let took = run(&l, &mut oust, false, |_| ());
            assert!(took < 220, "{w}: {took}");
            assert_eq!((oust.left(0), oust.left(1)), (1.0, 1.0));
            assert_eq!(oust.places(l.controls()), l.controls());
            assert_eq!(oust.bends(), [Bend::default(); 7]);
        }
    }

    /// From below upward with the list, and from above with the stack.
    #[test]
    fn one_goes_after_the_other() {
        let l = Layout::new(1400.0, 900.0);
        let mut oust = ready(&l);
        for (out, order) in [(true, [6, 5, 3, 1, 0]), (false, [1, 3, 5, 6, 6])] {
            let was = oust.all.map(|one| one.off.at);
            let mut first = [usize::MAX; 7];
            let mut frame = 0;
            run(&l, &mut oust, out, |o| {
                frame += 1;
                for i in 0..7 {
                    if first[i] == usize::MAX && (o.all[i].off.at - was[i]).abs() > 1.0 {
                        first[i] = frame;
                    }
                }
            });
            assert!(order.windows(2).all(|w| first[w[0]] <= first[w[1]]), "{out}: {first:?}");
            assert!(first[order[0]] < first[order[4]], "{out}: {first:?}");
        }
    }

    /// Changing one's mind halfway throws nothing off.
    #[test]
    fn they_turn_round_on_the_way() {
        let l = Layout::new(1400.0, 900.0);
        let mut oust = ready(&l);
        for i in 0..9 {
            for _ in 0..12 {
                oust.step(16.0, i % 2 == 0, &l.controls(), &l.without_arrows().controls(), false);
                assert!(oust.places(l.controls()).iter().all(|r| r.y > -150.0 && r.y < 900.0));
            }
        }
        run(&l, &mut oust, false, |_| ());
        assert_eq!(oust.places(l.controls()), l.controls());
    }

    #[test]
    fn without_animations_they_are_there_at_once() {
        let l = Layout::new(1400.0, 900.0);
        let (stand, gone) = (l.controls(), l.without_arrows().controls());
        let mut oust = ready(&l);
        assert!(oust.step(16.0, true, &stand, &gone, true));
        assert_eq!(oust.places(stand)[2..], gone[2..]);
        assert_eq!((oust.left(0), oust.left(1)), (0.0, 0.0));
        assert_eq!(oust.bends(), [Bend::default(); 7]);
        assert!(!oust.step(16.0, true, &stand, &gone, true));
    }
}
