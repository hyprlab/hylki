//! The drawer at the right shoves the controls aside when it comes out: they
//! are hit one after another, bump into each other and the message, and spring
//! back once it has gone. What they do meanwhile, frame by frame.

use gtk::prelude::*;

use super::camera::{Layout, Rect, TIGHT};
use super::sway::Swing;
use super::{HoloStage, Inner, State};

/// The springs: in their place beside the drawer, and on the way back.
const HELD: (f32, f32) = (230.0, 12.5);
const BACK: (f32, f32) = (135.0, 9.0);
/// They make themselves small at once: there is little room to be shoved to.
const SHRINKS: (f32, f32) = (620.0, 34.0);
/// Those they lean and are squashed on.
const LEANS: (f32, f32) = (250.0, 9.5);
const GIVES: (f32, f32) = (330.0, 10.0);
/// How far they lean and are drawn out by their own speed, in window pixels a
/// second, and how hard a hit squashes them.
const LEAN: f32 = 0.00042;
const DRAWN: f32 = 0.00012;
const HIT: f32 = 0.0062;
/// The most of each.
const MOST: (f32, f32) = (0.42, 0.24);
/// How much of its picture a control fills.
const BODY: f32 = 0.86;
/// How far over and under the drawer it takes them along already: it grows
/// tall as fast as it comes out.
const WAKE: f32 = 110.0;

/// The order they are hit in: the three side by side from the drawer on, then
/// the rest.
const ORDER: [usize; 7] = [4, 3, 2, 1, 5, 0, 6];

/// How a control is bent out of shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Bend {
    pub(super) roll: f32,
    pub(super) wide: f32,
    pub(super) high: f32,
}

impl Default for Bend {
    fn default() -> Self {
        Self { roll: 0.0, wide: 1.0, high: 1.0 }
    }
}

impl Bend {
    /// Bent by both.
    pub(super) fn and(self, other: Self) -> Self {
        Self { roll: self.roll + other.roll, wide: self.wide * other.wide, high: self.high * other.high }
    }
}

/// One of the controls.
#[derive(Clone, Copy, Debug, Default)]
struct Pushed {
    /// How far it is from its place, how much of its size it has lost, how it
    /// leans and how flat it is squashed.
    off: Swing,
    less: Swing,
    lean: Swing,
    flat: Swing,
    /// It has been hit, or left behind by the others.
    goes: bool,
}

/// What pushes them.
#[derive(Clone, Copy, Debug)]
pub(super) struct Push {
    /// The drawer as far as it is out.
    pub(super) plate: Rect,
    pub(super) open: bool,
    /// It is as good as there.
    pub(super) there: bool,
    /// The edge of the message, if they are to stay clear of that.
    pub(super) wall: Option<f32>,
}

#[derive(Default)]
pub(super) struct Shove {
    all: [Pushed; 7],
    /// Where the drawer's edge was.
    edge: Option<f32>,
}

impl Shove {
    /// One frame. `rest` is where the controls stand, `to` where they go.
    pub(super) fn step(&mut self, ms: f32, rest: &[Rect; 7], to: &[Rect; 7], push: &Push, still: bool) -> bool {
        let secs = (ms / 1000.0).min(0.05);
        let was = self.edge.replace(push.plate.x).unwrap_or(push.plate.x);
        let speed = if secs > 0.0 { (push.plate.x - was) / secs } else { 0.0 };
        let mut moved = false;
        for (late, i) in ORDER.into_iter().enumerate() {
            let one = &mut self.all[i];
            one.goes = push.open && (one.goes || push.there || still);
            let middle = |r: &Rect| r.x + r.w / 2.0;
            let (off, less) = if one.goes { (middle(&to[i]) - middle(&rest[i]), 1.0 - to[i].w / rest[i].w) } else { (0.0, 0.0) };
            // The last to be hit is the last to come back.
            let (stiff, calm) = if push.open { HELD } else { BACK };
            let slow = 1.0 + 0.09 * late as f32;
            let spring = (stiff / (slow * slow), calm / slow);
            moved |= one.off.step_by(spring, off, secs, still) | one.less.step_by(if push.open { SHRINKS } else { spring }, less, secs, still);
        }
        if !still {
            // The drawer is drawn as it is a frame from now.
            let push = Push { plate: Rect { x: push.plate.x + (push.plate.x - was).min(0.0), ..push.plate }, ..*push };
            self.pinch(rest, &push);
            for pass in 0..2 {
                for i in ORDER {
                    self.bump(i, rest, &push, speed, pass == 0);
                }
            }
        }
        for one in &mut self.all {
            let lean = (-LEAN * one.off.speed).clamp(-MOST.0, MOST.0);
            moved |= one.lean.step_by(LEANS, if still { 0.0 } else { lean }, secs, still);
            moved |= one.flat.step_by(GIVES, 0.0, secs, still);
        }
        moved
    }

    /// Where a control's left and right ends are.
    fn ends(&self, i: usize, rest: &[Rect; 7]) -> (f32, f32) {
        let (one, r) = (&self.all[i], &rest[i]);
        let middle = r.x + r.w / 2.0 + one.off.at;
        let half = r.w * (1.0 - one.less.at) * BODY / 2.0;
        (middle - half, middle + half)
    }

    /// The three side by side are pressed together where the drawer leaves them
    /// less room than they need.
    fn pinch(&mut self, rest: &[Rect; 7], push: &Push) {
        let Some(wall) = push.wall.filter(|_| push.open) else { return };
        let room = push.plate.x - 0.5 * TIGHT - wall;
        let need: f32 = (2..5).map(|i| self.ends(i, rest)).map(|(left, right)| right - left).sum();
        if need > room {
            let by = (room / need).max(0.4);
            for one in &mut self.all[2..5] {
                one.less.at = 1.0 - (1.0 - one.less.at) * by;
            }
        }
    }

    /// Nothing goes through anything: not `i` through the drawer or the one
    /// to its right, which push it, nor through the message, off which it
    /// bounces.
    fn bump(&mut self, i: usize, rest: &[Rect; 7], push: &Push, speed: f32, hits: bool) {
        let r = rest[i];
        let (left, right) = self.ends(i, rest);
        let plate = push.plate;
        let mut limit = f32::INFINITY;
        let mut by = 0.0;
        if push.open && plate.y - WAKE < r.y + r.h && plate.y + plate.h + WAKE > r.y {
            (limit, by) = (plate.x - 0.5 * TIGHT, speed);
        }
        if (2..4).contains(&i) {
            let next = self.ends(i + 1, rest).0;
            if next < limit && self.all[i + 1].off.at < -1.0 {
                (limit, by) = (next, self.all[i + 1].off.speed);
            }
        }
        let one = &mut self.all[i];
        if right > limit {
            one.goes |= push.open;
            one.off.at -= right - limit;
            let hit = one.off.speed - by;
            if hit > 0.0 {
                // Thrown on a little faster than what threw it.
                one.off.speed = by - 0.15 * hit;
                if hits {
                    one.flat.speed += (HIT * hit).min(7.0);
                }
            }
        }
        let left = left - (right - limit).max(0.0);
        if let Some(wall) = push.wall.filter(|w| left < *w) {
            one.off.at += wall - left;
            let hit = -one.off.speed;
            if hit > 0.0 {
                one.off.speed = 0.35 * hit;
                if hits {
                    one.flat.speed += (HIT * hit).min(7.0);
                }
            }
        }
    }

    /// The controls as they are pushed about by now.
    pub(super) fn places(&self, rest: [Rect; 7]) -> [Rect; 7] {
        std::array::from_fn(|i| {
            let (one, r) = (&self.all[i], &rest[i]);
            if one.off.at == 0.0 && one.less.at == 0.0 {
                return *r;
            }
            let side = r.w * (1.0 - one.less.at);
            let middle = (r.x + r.w / 2.0 + one.off.at, r.y + r.h / 2.0);
            Rect::new(middle.0 - side / 2.0, middle.1 - side / 2.0, side, side)
        })
    }

    pub(super) fn bends(&self) -> [Bend; 7] {
        self.all.map(|one| {
            let flat = one.flat.at.clamp(-MOST.1, MOST.1);
            let drawn = (DRAWN * one.off.speed.abs()).min(0.12);
            Bend { roll: one.lean.at, wide: 1.0 - flat + drawn, high: 1.0 + 0.8 * flat - 0.7 * drawn }
        })
    }
}

impl Inner {
    /// Where the edge of the drawer at the right is once that is out, if the
    /// controls are in its way.
    pub(super) fn pushes(&self, layout: &Layout) -> Option<f32> {
        let clear = self.wall.borrow().is_up() || self.scene.borrow().writing || !layout.beside();
        let (_, wide, _, _) = self.panel.drawer().widget().measure(gtk::Orientation::Horizontal, -1);
        let edge = layout.width - wide as f32;
        (!clear && layout.lamp.x + layout.lamp.w.max(3.0 * layout.sheaf.w) > edge - TIGHT).then_some(edge)
    }
}

impl HoloStage {
    /// The controls' part of a frame of the clock, as far as they are pushed.
    pub(super) fn tick_shove(&self, ms: f32) -> bool {
        let inner = &self.0;
        let stage = &inner.stage;
        let rest = inner.laid(stage.width(), stage.height());
        let edge = inner.pushes(&rest);
        let drawer = inner.panel.drawer();
        let plate = drawer.widget().plate_on(stage.upcast_ref());
        let open = edge.is_some() && drawer.is_open() && inner.state.get() == State::On;
        let to = rest.squeezed(edge.unwrap_or(rest.width));
        let roomy = edge.is_some_and(|e| rest.squeezed_in(e) >= 1.0);
        let push = Push {
            plate: plate.unwrap_or(Rect::new(rest.width, 0.0, 0.0, 0.0)),
            open,
            there: drawer.widget().how_far() > 0.75,
            wall: roomy.then_some(rest.paper.x + rest.paper.w + 0.25 * TIGHT),
        };
        let moved = inner.shove.borrow_mut().step(ms, &rest.controls(), &to, &push, self.still_life());
        // It may not have come far enough yet to touch any.
        moved || (open && !push.there)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The drawer out of the edge and there, as `Morph` draws it.
    fn plate(l: &Layout, out: f32) -> Rect {
        let (w, h) = (30.0 + 270.0 * out, 160.0 + (l.height - 280.0) * out);
        Rect::new(l.width - w, (l.height - h) / 2.0, w, h)
    }

    fn run(l: &Layout, shove: &mut Shove, open: bool, mut each: impl FnMut(&Shove, f32)) {
        let to = l.squeezed(l.width - 300.0);
        let wall = l.paper.x + l.paper.w + 2.0;
        for frame in 0..400 {
            let t = (frame as f32 / 14.0).min(1.0);
            let out = if open { t } else { 1.0 - t };
            let push = Push { plate: plate(l, out), open, there: out > 0.75, wall: Some(wall) };
            let moved = shove.step(16.0, &l.controls(), &to, &push, false);
            each(shove, push.plate.x);
            if !moved && t == 1.0 {
                return;
            }
        }
        panic!("they never come to rest");
    }

    /// Hit by the drawer they keep out of it, and lie beside it at last.
    #[test]
    fn the_drawer_shoves_them_aside_and_they_spring_back() {
        let l = Layout::new(1920.0, 1080.0).before_list(1.0);
        let mut shove = Shove::default();
        let mut flattest = 0.0_f32;
        run(&l, &mut shove, true, |s, edge| {
            for i in 2..5 {
                assert!(s.ends(i, &l.controls()).1 <= edge + 1.0);
                assert!(s.ends(i, &l.controls()).0 >= l.paper.x + l.paper.w - 1.0, "under the message");
            }
            assert!(s.bends().iter().all(|b| b.roll.abs() < 0.6 && b.wide > 0.6 && b.wide < 1.4));
            flattest = flattest.min(s.bends()[4].wide - 1.0);
        });
        assert!(flattest < -0.03, "{flattest}");
        let to = l.squeezed(1620.0);
        for (a, b) in shove.places(l.controls()).iter().zip(&to) {
            assert!((a.x - b.x).abs() < 1.5 && (a.w - b.w).abs() < 1.0, "{a:?} {b:?}");
        }
        let mut past = 0.0_f32;
        run(&l, &mut shove, false, |s, _| past = past.max(s.places(l.controls())[3].x - l.sheaf.x));
        assert!(past > 3.0, "it swings past: {past}");
        assert_eq!(shove.places(l.controls()), l.controls());
        assert_eq!(shove.bends(), [Bend::default(); 7]);
    }

    /// The one nearest to the drawer goes first.
    #[test]
    fn one_goes_after_the_other() {
        let l = Layout::new(1920.0, 1080.0);
        let mut shove = Shove::default();
        let mut first = [None; 7];
        let mut frame = 0;
        run(&l, &mut shove, true, |s, _| {
            frame += 1;
            for (i, at) in first.iter_mut().enumerate() {
                if at.is_none() && s.all[i].off.at < -1.0 {
                    *at = Some(frame);
                }
            }
        });
        assert!(first[4] <= first[3] && first[3] <= first[2] && first[4] < first[0], "{first:?}");
    }

    #[test]
    fn without_animations_they_are_there_at_once() {
        let l = Layout::new(1920.0, 1080.0);
        let mut shove = Shove::default();
        let to = l.squeezed(1620.0);
        let push = Push { plate: plate(&l, 1.0), open: true, there: true, wall: None };
        shove.step(16.0, &l.controls(), &to, &push, true);
        for (a, b) in shove.places(l.controls()).iter().zip(&to) {
            assert!((a.x - b.x).abs() < 0.01, "{a:?} {b:?}");
        }
        assert_eq!(shove.bends(), [Bend::default(); 7]);
    }
}
