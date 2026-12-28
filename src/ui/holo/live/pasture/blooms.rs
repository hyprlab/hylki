//! What flowers in the pasture. Every petal is bent and has its own size, no
//! two heads look the same way, and what is over and still to come stands
//! among them.

use std::f32::consts::{PI, TAU};

use super::super::shape::{add, cross, mix, noise, on, times, unit, Curve, Dice, Shape, V3};
use super::blades::{bow, named, open, stalk, BELL, BUTTERCUP, CLOVER, CORNFLOWER, DAISY, DARK, HEART, LEAF, PARSLEY, POPPY, SAGE, STEM};

const STRAP: &Curve = &[(0.0, 0.50), (0.15, 0.82), (0.45, 1.0), (0.78, 0.94), (0.92, 0.70), (1.0, 0.30)];
const ROUND: &Curve = &[(0.0, 0.16), (0.10, 0.34), (0.30, 0.70), (0.55, 0.97), (0.72, 1.0), (0.88, 0.84), (1.0, 0.46)];
const BROAD: &Curve = &[(0.0, 0.20), (0.10, 0.48), (0.28, 0.80), (0.52, 1.0), (0.72, 0.98), (0.88, 0.78), (1.0, 0.44)];
const OVAL: &Curve = &[(0.0, 0.10), (0.12, 0.52), (0.35, 0.94), (0.52, 1.0), (0.72, 0.82), (0.90, 0.42), (1.0, 0.0)];
const POINTED: &Curve = &[(0.0, 0.70), (0.30, 1.0), (0.60, 0.76), (0.85, 0.34), (1.0, 0.0)];
/// Cut in on both sides again and again, as leaves of many of them are.
const JAGGED: &Curve = &[(0.0, 0.18), (0.16, 0.30), (0.24, 0.78), (0.31, 0.32), (0.42, 1.0), (0.50, 0.38), (0.61, 0.92), (0.69, 0.34), (0.79, 0.66), (0.87, 0.26), (1.0, 0.0)];
const FLARED: &Curve = &[(0.0, 0.16), (0.40, 0.26), (0.62, 0.66), (0.74, 1.0), (0.84, 0.62), (1.0, 0.20)];

/// A petal, or a leaf.
#[derive(Clone, Copy)]
struct Petal {
    kind: f32,
    long: f32,
    wide: f32,
    edge: &'static Curve,
    /// How steeply it leaves the middle, and how that changes on the way out.
    up: f32,
    curl: f32,
    /// How far its sides stand up, and how crumpled it is.
    trough: f32,
    ruffled: f32,
    /// Along it, and across.
    cells: (usize, usize),
}

/// The two ways across `axis`.
fn across(axis: V3) -> (V3, V3) {
    let side = unit(cross(axis, [0.31, 0.92, 0.22]));
    (side, cross(axis, side))
}

/// How closely a flower is made: petal by petal, as Medium has it near by, or
/// for where only its color and its size tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Grade {
    Fine,
    Plain,
    Far,
}

impl Grade {
    fn of<T>(self, fine: T, plain: T, far: T) -> T {
        match self {
            Self::Fine => fine,
            Self::Plain => plain,
            Self::Far => far,
        }
    }
}

/// What is put together.
struct Bloom {
    shape: Shape,
    dice: Dice,
    grade: Grade,
    fine: bool,
    /// How high the grass about it reaches.
    canopy: f32,
}

impl Bloom {
    fn new(seed: u32, grade: Grade) -> Self {
        Self { shape: Shape::default(), dice: Dice::new(seed), grade, fine: grade == Grade::Fine, canopy: 0.36 }
    }

    /// One petal at `at`, `r` from the middle, that lies toward the angle `a`
    /// about `axis`.
    fn petal(&mut self, at: V3, axis: V3, a: f32, r: f32, p: Petal, lit: f32) {
        let (side, other) = across(axis);
        let out = add(times(side, a.cos()), times(other, a.sin()));
        let flat = cross(axis, out);
        let which = self.dice.roll();
        let (seed, bent) = ((which * 9000.0) as u32, self.dice.about(0.12));
        let (rows, columns) = p.cells;
        let (first, from) = (self.shape.len(), self.shape.order.len());
        let mut mid = add(at, times(out, r));
        for i in 0..=rows {
            let t = i as f32 / rows as f32;
            let e = p.up + bent + p.curl * t;
            let (ahead, above) = (add(times(out, e.cos()), times(axis, e.sin())), add(times(out, -e.sin()), times(axis, e.cos())));
            let half = 0.5 * p.wide * on(p.edge, t);
            for k in 0..=columns {
                let v = 2.0 * k as f32 / columns as f32 - 1.0;
                let wave = p.ruffled * p.wide * t * (noise(3.0 * v + 7.0, 2.6 * t, seed) - 0.5);
                let place = add(add(mid, times(flat, v * half)), times(above, p.trough * half * v * v + wave));
                let z = if p.kind == LEAF { open(place[2], self.canopy) } else { lit };
                self.shape.point(place, above, [named(p.kind, which), v, z, t]);
            }
            mid = add(mid, times(ahead, p.long / rows as f32));
        }
        let w = columns as u32 + 1;
        for i in 0..rows as u32 {
            for k in 0..columns as u32 {
                let a = first as u32 + i * w + k;
                self.shape.quad(a, a + 1, a + w + 1, a + w);
            }
        }
        self.shape.smooth_from(first, from);
    }

    /// A ring of them.
    fn ring(&mut self, at: V3, axis: V3, count: usize, r: f32, p: Petal, lit: f32) {
        let turn = self.dice.roll() * TAU;
        for k in 0..count {
            let a = turn + TAU * k as f32 / count as f32 + self.dice.about(0.30 / count as f32 * PI);
            let size = self.dice.between(0.86, 1.08);
            let one = Petal { long: p.long * size, wide: p.wide * self.dice.between(0.88, 1.10), up: p.up + self.dice.about(0.10), curl: p.curl + self.dice.about(0.14), ..p };
            self.petal(at, axis, a, r, one, lit);
        }
    }

    /// Something round: `r` at its widest, `high` along `axis`, more pointed
    /// or flatter by `edge`.
    fn knob(&mut self, at: V3, axis: V3, (r, high): (f32, f32), edge: &Curve, kind: f32, which: f32, lit: f32) {
        let (side, other) = across(axis);
        let cells = self.grade.of((5, 8), (3, 6), (2, 5));
        self.shape.loft(
            cells,
            |t, a| {
                let r = r * on(edge, t).max(0.02);
                add(add(at, times(axis, high * t)), add(times(side, r * a.cos()), times(other, r * a.sin())))
            },
            |t, a| [named(kind, which), a.cos(), lit * mix(0.75, 1.0, t), t],
        );
    }

    /// Where a stalk ends, and which way its head looks: up, on, and a little
    /// to where it is seen from.
    fn stalk(&mut self, foot: V3, turn: f32, high: f32, lean: f32, r: (f32, f32), kind: f32) -> (V3, V3) {
        let which = self.dice.roll();
        stalk(&mut self.shape, (foot, turn, high, lean), r, self.grade.of((7, 4), (4, 3), (2, 3)), kind, which, self.canopy);
        let (at, way) = bow(foot, turn, high, lean, 1.0);
        let looks = [way[0] + self.dice.about(0.38) + 0.12, way[1] + self.dice.about(0.38) - 0.42, way[2]];
        (at, unit(looks))
    }

    fn leaf(&mut self, at: V3, turn: f32, up: f32, long: f32, wide: f32, edge: &'static Curve) {
        let cells = self.grade.of((if edge.len() > 8 { 11 } else { 6 }, 2), (4, 1), (3, 2));
        self.petal(at, [0.0, 0.0, 1.0], turn, 0.0, Petal { kind: LEAF, long, wide, edge, up, curl: -1.1 * up - 0.25, trough: 0.35, ruffled: 0.10, cells }, 1.0);
    }

    /// Leaves about the foot.
    fn rosette(&mut self, count: usize, (long, wide): (f32, f32), edge: &'static Curve) {
        for k in 0..count {
            let (up, long) = (self.dice.between(0.55, 1.15), long * self.dice.between(0.7, 1.2));
            let turn = 2.4 * k as f32 + self.dice.about(0.4);
            let wide = wide * self.dice.between(0.8, 1.2);
            self.leaf([0.0, 0.0, 0.005], turn, up, long, wide, edge);
        }
    }

    /// Hair-fine things that stand about the middle of a flower, each with a
    /// dark or a yellow end.
    fn threads(&mut self, at: V3, axis: V3, count: usize, (r, long): (f32, f32), spread: f32, kind: f32) {
        let (side, other) = across(axis);
        for k in 0..count {
            let a = 2.4 * k as f32 + self.dice.about(0.3);
            let out = add(times(side, a.cos()), times(other, a.sin()));
            let way = unit(add(axis, times(out, spread * self.dice.between(0.4, 1.3))));
            let from = add(at, times(out, r));
            let tip = add(from, times(way, long * self.dice.between(0.75, 1.15)));
            let flat = times(cross(way, out), 0.00035);
            let which = self.dice.roll();
            let tint = |t: f32| [named(kind, which), 0.0, 0.85, t];
            let [a, b] = [-1.0, 1.0].map(|s| self.shape.point(add(from, times(flat, s)), out, tint(0.2)));
            let c = self.shape.point(tip, out, tint(0.3));
            self.shape.face(a, b, c);
            // The end of it.
            let d = 0.0011;
            let ends = [add(tip, times(way, d)), add(tip, times(out, d * 0.7)), add(tip, times(way, -d)), add(tip, times(out, -d * 0.7))].map(|p| self.shape.point(p, unit(add(axis, out)), tint(1.0)));
            self.shape.quad(ends[0], ends[1], ends[2], ends[3]);
        }
    }
}

const DOME: &Curve = &[(0.0, 1.0), (0.35, 0.95), (0.62, 0.78), (0.85, 0.45), (1.0, 0.0)];
const URN: &Curve = &[(0.0, 0.35), (0.25, 0.90), (0.50, 1.0), (0.80, 0.80), (1.0, 0.62)];
const EGG: &Curve = &[(0.0, 0.0), (0.12, 0.55), (0.40, 1.0), (0.70, 0.80), (0.92, 0.38), (1.0, 0.0)];

/// An ox-eye daisy: one large head to a stalk, some still shut, some with
/// their rays laid back.
fn daisy(seed: u32, grade: Grade) -> Shape {
    let mut p = Bloom::new(seed, grade);
    let fine = p.fine;
    let stalks = if fine { 3 } else { 2 };
    for n in 0..stalks {
        let foot = [p.dice.about(0.05), p.dice.about(0.05), -0.02];
        let (turn, high) = (p.dice.roll() * TAU, p.dice.between(0.34, 0.60));
        let lean = p.dice.between(0.05, 0.35);
        let (at, axis) = p.stalk(foot, turn, high, lean, (0.0016, 0.0013), STEM);
        let bud = fine && n == 2 && p.dice.roll() < 0.45;
        p.knob(add(at, times(axis, -0.004)), axis, (if bud { 0.0065 } else { 0.0085 }, 0.006), URN, STEM, 0.2, 0.7);
        if bud {
            p.ring(add(at, times(axis, 0.002)), axis, 13, 0.003, Petal { kind: DAISY, long: 0.010, wide: 0.0040, edge: STRAP, up: 1.35, curl: -0.1, trough: 0.3, ruffled: 0.0, cells: (3, 2) }, 1.0);
            continue;
        }
        let laid = p.dice.between(-0.22, 0.30);
        let rays = grade.of(21, 17, 9);
        let ray = Petal { kind: DAISY, long: 0.0215, wide: grade.of(0.0062, 0.0076, 0.0140), edge: STRAP, up: laid, curl: -0.35, trough: -0.35, ruffled: 0.12, cells: grade.of((5, 2), (3, 1), (1, 1)) };
        p.ring(add(at, times(axis, 0.0012)), axis, rays, 0.0062, ray, 1.0);
        p.knob(at, axis, (0.0088, 0.0058), DOME, HEART, 0.1 + 0.3 * n as f32, 1.0);
    }
    if grade == Grade::Plain {
        p.rosette(4, (0.085, 0.016), POINTED);
    }
    if fine {
        p.rosette(6, (0.085, 0.022), JAGGED);
        for k in 0..4 {
            let z = 0.08 + 0.06 * k as f32;
            p.leaf([0.0, 0.0, z], 2.1 * k as f32, 0.9, 0.055, 0.013, JAGGED);
        }
    }
    p.shape
}

/// A buttercup: it branches, and each branch ends in a small cup that shines.
fn buttercup(seed: u32, grade: Grade) -> Shape {
    let mut p = Bloom::new(seed, grade);
    let fine = p.fine;
    let (turn, high) = (p.dice.roll() * TAU, p.dice.between(0.26, 0.38));
    let (fork, _) = p.stalk([0.0, 0.0, -0.02], turn, high * 0.55, 0.15, (0.0015, 0.0011), STEM);
    for k in 0..if fine { 4 } else { 3 } {
        let turn = turn + 2.2 * k as f32 + p.dice.about(0.5);
        let (tall, lean) = (high * p.dice.between(0.40, 0.75), p.dice.between(0.35, 0.95));
        let (at, axis) = p.stalk(fork, turn, tall, lean, (0.0010, 0.0008), STEM);
        let cup = Petal { kind: BUTTERCUP, long: 0.0135, wide: 0.0140, edge: ROUND, up: 0.62, curl: 0.35, trough: 0.45, ruffled: 0.05, cells: grade.of((4, 4), (3, 2), (2, 1)) };
        p.ring(at, axis, 5, 0.0010, cup, 1.0);
        p.knob(at, axis, (0.0030, 0.0040), DOME, HEART, 0.9, 1.0);
        if fine {
            p.threads(at, axis, 16, (0.0030, 0.0045), 0.6, HEART);
        }
    }
    if fine {
        for k in 0..5 {
            let (turn, up, long) = (p.dice.roll() * TAU, p.dice.between(0.7, 1.2), p.dice.between(0.05, 0.09));
            let z = 0.02 * k as f32;
            for side in [-0.75, 0.0, 0.75] {
                p.leaf([0.0, 0.0, z], turn + side, up, long, 0.022, JAGGED);
            }
        }
    }
    p.shape
}

/// A field poppy, its petals thin as paper and never quite smooth: open wide
/// or still a bowl, with buds that hang and the urns of those that are over.
fn poppy(seed: u32, grade: Grade) -> Shape {
    let mut p = Bloom::new(seed, grade);
    let fine = p.fine;
    for n in 0..if fine { 3 } else { 2 } {
        let foot = [p.dice.about(0.045), p.dice.about(0.045), -0.02];
        let (turn, high, lean) = (p.dice.roll() * TAU, p.dice.between(0.40, 0.66), p.dice.between(0.10, 0.50));
        let (at, axis) = p.stalk(foot, turn, high, lean, (0.0016, 0.0012), STEM);
        if n == 2 {
            // Its neck is bent until the day it opens.
            let side = [turn.cos(), turn.sin(), 0.0];
            let tip = add(at, [0.016 * side[0], 0.016 * side[1], -0.004]);
            p.shape.tube(&[at, add(at, [0.008 * side[0], 0.008 * side[1], 0.006]), tip], &[0.0012, 0.0012, 0.0012], 4, |_| [named(STEM, 0.6), 0.0, 1.0, 1.0]);
            p.knob(tip, unit([0.4 * side[0], 0.4 * side[1], -1.0]), (0.0072, 0.021), EGG, STEM, 0.4, 1.0);
            continue;
        }
        let wide = p.dice.between(0.25, 1.05);
        let paper = |up: f32, long: f32, cells| Petal { kind: POPPY, long, wide: long * 1.95, edge: BROAD, up, curl: 0.30 - 0.75 * wide, trough: 0.50, ruffled: 0.30, cells };
        let cells = grade.of((8, 9), (5, 6), (3, 3));
        let turn = p.dice.roll() * TAU;
        for (k, long) in [(0.0, 0.041), (PI, 0.041), (0.5 * PI, 0.037), (1.5 * PI, 0.037)] {
            let up = mix(1.15, 0.52, wide) + if long < 0.040 { 0.16 } else { 0.0 } + p.dice.about(0.12);
            let (a, one) = (turn + k + p.dice.about(0.1), paper(up, long * p.dice.between(0.92, 1.08), cells));
            p.petal(add(at, times(axis, if long < 0.040 { 0.0016 } else { 0.0 })), axis, a, 0.0008, one, 1.0);
        }
        p.knob(at, axis, (0.0058, 0.0110), URN, STEM, 0.5, 0.9);
        p.knob(add(at, times(axis, 0.0105)), axis, (0.0062, 0.0016), DOME, DARK, 0.2, 1.0);
        if fine {
            p.threads(at, axis, 46, (0.0050, 0.0100), 0.75, DARK);
        }
    }
    if fine {
        p.rosette(7, (0.13, 0.034), JAGGED);
        for k in 0..4 {
            let z = 0.10 + 0.055 * k as f32;
            p.leaf([0.0, 0.0, z], 2.3 * k as f32, 0.95, 0.075, 0.020, JAGGED);
        }
    }
    p.shape
}

/// A cornflower: ragged trumpets about a violet middle, on a scaly egg.
fn cornflower(seed: u32, grade: Grade) -> Shape {
    let mut p = Bloom::new(seed, grade);
    let fine = p.fine;
    for n in 0..if fine { 3 } else { 2 } {
        let foot = [p.dice.about(0.03), p.dice.about(0.03), -0.02];
        let (turn, high, lean) = (p.dice.roll() * TAU, p.dice.between(0.42, 0.66), p.dice.between(0.05, 0.40));
        let (at, axis) = p.stalk(foot, turn, high, lean, (0.0014, 0.0011), STEM);
        p.knob(add(at, times(axis, -0.012)), axis, (0.0060, 0.0145), URN, STEM, 0.75, 0.9);
        let outer = Petal { kind: CORNFLOWER, long: 0.0215, wide: 0.0150, edge: FLARED, up: 0.42 + 0.12 * n as f32, curl: -0.30, trough: 0.75, ruffled: 0.45, cells: grade.of((6, 4), (4, 2), (3, 1)) };
        p.ring(at, axis, grade.of(10, 9, 7), 0.0025, outer, 1.0);
        let inner = Petal { long: 0.0110, wide: 0.0046, edge: STRAP, up: 1.05, curl: -0.1, cells: if fine { (3, 2) } else { (1, 1) }, ..outer };
        p.ring(at, axis, grade.of(14, 8, 5), 0.0014, Petal { kind: SAGE, ..inner }, 0.9);
        if fine {
            p.threads(at, axis, 12, (0.0020, 0.0110), 0.35, SAGE);
        }
    }
    for k in 0..if fine { 9 } else { 2 } {
        let (z, long) = (0.03 + 0.036 * k as f32, p.dice.between(0.07, 0.12));
        p.leaf([0.0, 0.0, z], 2.4 * k as f32, 1.1, long, 0.0060, POINTED);
    }
    p.shape
}

/// Red clover: balls of small lips over leaves in three parts.
fn clover(seed: u32, grade: Grade) -> Shape {
    let mut p = Bloom::new(seed, grade);
    let fine = p.fine;
    p.canopy = 0.26;
    for _ in 0..if fine { 4 } else { 3 } {
        let foot = [p.dice.about(0.07), p.dice.about(0.07), -0.02];
        let (turn, high, lean) = (p.dice.roll() * TAU, p.dice.between(0.16, 0.32), p.dice.between(0.10, 0.60));
        let (at, axis) = p.stalk(foot, turn, high, lean, (0.0013, 0.0012), STEM);
        let mid = add(at, times(axis, 0.009));
        let many = grade.of(62, 32, 14);
        let (side, other) = across(axis);
        for k in 0..many {
            // Spread evenly over a ball, but for its foot.
            let up = 1.0 - 1.62 * (k as f32 + 0.5) / many as f32;
            let (s, c) = (2.399_96 * k as f32).sin_cos();
            let flat = (1.0 - up * up).sqrt();
            let out = add(times(axis, up), add(times(side, flat * c), times(other, flat * s)));
            let long = p.dice.between(0.0085, 0.0120);
            // They all bend upward.
            let way = unit(add(out, times(axis, 0.75)));
            let r = grade.of(0.00125, 0.0019, 0.0030);
            let flat = times(unit(cross(way, [0.3, 0.2, 0.93])), r);
            let from = add(mid, times(out, 0.0035));
            let which = p.dice.roll();
            let tint = |t: f32, v: f32| [named(CLOVER, which), v, mix(0.35, 1.0, t) * mix(0.55, 1.0, 0.5 + 0.5 * up), t];
            let end = add(from, times(way, long));
            let n = unit(add(out, times(axis, 0.3)));
            let [a, b, c, d] = [(from, -0.6), (from, 0.6), (add(from, times(way, 0.72 * long)), 1.0), (add(from, times(way, 0.72 * long)), -1.0)]
                .map(|(at, v): (V3, f32)| p.shape.point(add(at, times(flat, v)), n, tint(if v.abs() < 0.9 { 0.0 } else { 0.72 }, v)));
            p.shape.quad(a, b, c, d);
            let tip = p.shape.point(end, n, tint(1.0, 0.0));
            p.shape.face(d, c, tip);
        }
        if fine {
            trefoil(&mut p, add(at, [0.0, 0.0, -0.018]), turn + 1.0, 0.024, 0.35);
        }
    }
    trefoils(&mut p, grade.of(13, 6, 4), 0.11);
    p.shape
}

/// A leaf in three parts on its stalk.
fn trefoil(p: &mut Bloom, at: V3, turn: f32, long: f32, up: f32) {
    for k in 0..3 {
        let a = turn + TAU * k as f32 / 3.0;
        let cells = p.grade.of((4, 2), (2, 1), (1, 1));
        p.petal(at, [0.0, 0.0, 1.0], a, 0.0, Petal { kind: LEAF, long, wide: long * 0.72, edge: OVAL, up, curl: -0.35, trough: 0.45, ruffled: 0.05, cells }, 1.0);
    }
}

fn trefoils(p: &mut Bloom, count: usize, round: f32) {
    for k in 0..count {
        let (r, a) = (round * ((k as f32 + 0.5) / count as f32).sqrt(), 2.4 * k as f32);
        let foot = [r * a.cos(), r * a.sin(), -0.01];
        let (turn, high, lean) = (p.dice.roll() * TAU, p.dice.between(0.06, 0.17), p.dice.between(0.1, 0.8));
        let which = p.dice.roll();
        stalk(&mut p.shape, (foot, turn, high, lean), (0.0009, 0.0007), if p.fine { (4, 3) } else { (1, 3) }, STEM, which, p.canopy);
        let (at, _) = bow(foot, turn, high, lean, 1.0);
        let (long, up) = (p.dice.between(0.016, 0.027), p.dice.between(0.0, 0.5));
        trefoil(p, at, turn, long, up);
    }
}

/// Clover that does not flower, and other low broad leaves.
fn herbs(seed: u32, grade: Grade) -> Shape {
    let mut p = Bloom::new(seed, grade);
    let fine = p.fine;
    p.canopy = 0.24;
    if seed % 2 == 0 {
        trefoils(&mut p, grade.of(20, 9, 6), 0.15);
    } else {
        // Plantain: ribbed tongues, and its brown heads on wires.
        p.rosette(if fine { 9 } else { 5 }, (0.17, 0.028), OVAL);
        for _ in 0..if fine { 4 } else { 2 } {
            let (turn, high, lean) = (p.dice.roll() * TAU, p.dice.between(0.24, 0.42), p.dice.between(0.05, 0.4));
            let (at, axis) = p.stalk([0.0; 3], turn, high, lean, (0.0010, 0.0008), STEM);
            p.knob(at, unit([0.2 * axis[0], 0.2 * axis[1], 1.0]), (0.0042, 0.020), EGG, DARK, 0.8, 1.0);
            if fine {
                p.threads(add(at, [0.0, 0.0, 0.006]), [0.0, 0.0, 1.0], 14, (0.0035, 0.0050), 2.5, HEART);
            }
        }
    }
    p.shape
}

/// Cow parsley: white lace on spokes.
fn parsley(seed: u32, grade: Grade) -> Shape {
    let mut p = Bloom::new(seed, grade);
    let fine = p.fine;
    let (turn, high) = (p.dice.roll() * TAU, p.dice.between(0.55, 0.82));
    for n in 0..if fine { 3 } else { 2 } {
        let turn = turn + 2.3 * n as f32;
        let (tall, lean) = if n == 0 { (high, 0.12) } else { (high * p.dice.between(0.70, 0.92), p.dice.between(0.45, 0.75)) };
        let (at, axis) = p.stalk([0.0, 0.0, -0.02], turn, tall, lean, (0.0026, 0.0016), STEM);
        let axis = unit([0.4 * axis[0], 0.4 * axis[1], 1.0]);
        let (side, other) = across(axis);
        let (spokes, wide) = (grade.of(15, 12, 7), p.dice.between(0.036, 0.052));
        for k in 0..spokes {
            let r = wide * ((k as f32 + 0.6) / spokes as f32).sqrt();
            let (s, c) = (2.399_96 * k as f32).sin_cos();
            let out = add(times(side, c), times(other, s));
            let tip = add(add(at, times(out, r)), times(axis, 0.040 - 7.0 * r * r));
            let mid = add(add(at, times(out, 0.42 * r)), times(axis, 0.024));
            p.shape.tube(&[at, mid, tip], &[0.0006, 0.0005, 0.0004], 3, |t| [named(STEM, 0.3), 0.0, 0.9, t]);
            let looks = unit(add(axis, times(out, 7.0 * r)));
            // A little plate of flowers of five petals each.
            let (a, b) = across(looks);
            for m in 0..grade.of(13, 6, 3) {
                let r = grade.of(0.0026, 0.0034, 0.0) * (m as f32).sqrt() + grade.of(0.0, 0.0, 0.0042);
                let (s, c) = (2.399_96 * m as f32 + k as f32).sin_cos();
                let at = add(add(tip, add(times(a, r * c), times(b, r * s))), times(looks, 0.004 - 45.0 * r * r));
                let size = grade.of(0.0029, 0.0041, 0.0062) * p.dice.between(0.8, 1.2);
                let which = p.dice.roll();
                let turn = p.dice.roll() * TAU;
                let middle = p.shape.point(add(at, times(looks, -0.2 * size)), looks, [named(PARSLEY, which), 0.0, 0.85, 0.0]);
                let points = if fine { 10 } else { 5 };
                let rim: Vec<u32> = (0..points)
                    .map(|i| {
                        let (s, c) = (turn + TAU * i as f32 / points as f32).sin_cos();
                        let r = size * if fine && i % 2 == 1 { 0.42 } else { 1.0 };
                        p.shape.point(add(at, add(times(a, r * c), times(b, r * s))), looks, [named(PARSLEY, which), 0.5, 1.0, 1.0])
                    })
                    .collect();
                for i in 0..points {
                    p.shape.face(middle, rim[i], rim[(i + 1) % points]);
                }
            }
        }
    }
    // Fronds, cut fine.
    for k in 0..if fine { 7 } else { 2 } {
        let (turn, long, up) = (2.4 * k as f32 + p.dice.about(0.4), p.dice.between(0.11, 0.20), p.dice.between(0.5, 1.0));
        let from = [0.0, 0.0, 0.04 * k as f32];
        p.leaf(from, turn, up, long, 0.040, JAGGED);
        for side in [-0.6, 0.6] {
            p.leaf(from, turn + side, up * 0.8, long * 0.62, 0.028, JAGGED);
        }
    }
    p.shape
}

/// Meadow sage: a spike of hooded lips, those at its foot over already.
fn sage(seed: u32, grade: Grade) -> Shape {
    let mut p = Bloom::new(seed, grade);
    let fine = p.fine;
    for n in 0..if fine { 3 } else { 2 } {
        let foot = [p.dice.about(0.04), p.dice.about(0.04), -0.02];
        let (turn, high, lean) = (p.dice.roll() * TAU, p.dice.between(0.40, 0.66) * if n == 0 { 1.0 } else { 0.86 }, p.dice.between(0.05, 0.30));
        p.stalk(foot, turn, high, lean, (0.0019, 0.0010), STEM);
        let whorls = grade.of(15, 12, 7);
        for i in 0..whorls {
            let t = i as f32 / (whorls - 1) as f32;
            let (at, way) = bow(foot, turn, high, lean, mix(0.50, 0.99, t));
            let (side, other) = across(way);
            let young = ((t - 0.70) / 0.30).clamp(0.0, 1.0);
            let round = grade.of(6, 5, 4);
            for k in 0..round {
                let (s, c) = (TAU * (k as f32 + 0.5 * (i % 2) as f32) / round as f32 + p.dice.about(0.2)).sin_cos();
                let out = add(times(side, c), times(other, s));
                let size = mix(0.0165, 0.0050, young) * p.dice.between(0.8, 1.15) * if fine { 1.0 } else { 1.15 };
                let from = add(at, times(out, 0.0020));
                // The husk it comes out of.
                p.petal(from, way, c.atan2(s), 0.0, Petal { kind: STEM, long: 0.006, wide: 0.0040, edge: OVAL, up: 0.55, curl: 0.2, trough: 0.8, ruffled: 0.0, cells: (2, 1) }, 0.6);
                let axis = unit(add(out, times(way, 0.35)));
                let hood = Petal { kind: SAGE, long: size, wide: size * grade.of(0.42, 0.50, 0.62), edge: OVAL, up: 0.95, curl: -1.6, trough: -0.9, ruffled: 0.0, cells: grade.of((4, 2), (3, 1), (1, 1)) };
                let angle = |to: V3| {
                    let (a, b) = across(axis);
                    let dot = |u: V3, v: V3| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
                    dot(to, b).atan2(dot(to, a))
                };
                p.petal(from, axis, angle(way), 0.0, hood, 1.0);
                if fine {
                    p.petal(from, axis, angle(times(way, -1.0)), 0.0, Petal { long: 0.75 * size, wide: 0.55 * size, up: 0.9, curl: -1.2, edge: ROUND, trough: -0.4, cells: (3, 2), ..hood }, 0.9);
                }
            }
        }
    }
    p.rosette(if fine { 7 } else { 3 }, (0.15, 0.052), OVAL);
    p.shape
}

/// Harebells that nod on wires.
fn harebell(seed: u32, grade: Grade) -> Shape {
    let mut p = Bloom::new(seed, grade);
    let fine = p.fine;
    for _ in 0..if fine { 5 } else { 3 } {
        let foot = [p.dice.about(0.05), p.dice.about(0.05), -0.02];
        let (turn, high, lean) = (p.dice.roll() * TAU, p.dice.between(0.28, 0.50), p.dice.between(0.35, 1.05));
        let (at, _) = p.stalk(foot, turn, high, lean, (0.0008, 0.0005), STEM);
        let side = [turn.cos(), turn.sin(), 0.0];
        let from = add(at, [0.010 * side[0], 0.010 * side[1], -0.002]);
        p.shape.tube(&[at, add(at, [0.006 * side[0], 0.006 * side[1], 0.002]), from], &[0.0005; 3], 3, |_| [named(STEM, 0.6), 0.0, 1.0, 1.0]);
        let axis = unit([0.45 * side[0] + p.dice.about(0.2), 0.45 * side[1] + p.dice.about(0.2), -1.0]);
        let (a, b) = across(axis);
        let which = p.dice.roll();
        let cells = grade.of((7, 20), (4, 10), (3, 10));
        p.shape.loft(
            cells,
            |t, w| {
                // Five points turned out at its mouth.
                let lobe = (0.5 + 0.5 * (5.0 * w).cos()).powf(0.7);
                let deep = t * mix(0.72, 1.0, lobe * t * t);
                let r = 0.0098 * on(&[(0.0, 0.10), (0.10, 0.52), (0.30, 0.82), (0.60, 0.94), (0.82, 1.10), (1.0, 1.42)], t);
                add(add(from, times(axis, 0.0205 * deep)), add(times(a, r * w.cos()), times(b, r * w.sin())))
            },
            |t, w| [named(BELL, which), (5.0 * w).cos(), 1.0, t],
        );
        p.knob(add(from, times(axis, -0.001)), axis, (0.0022, 0.003), DOME, STEM, 0.4, 1.0);
        if fine {
            p.leaf(bow(foot, turn, high, lean, 0.35).0, turn + 1.9, 0.9, 0.045, 0.0022, POINTED);
            p.leaf(bow(foot, turn, high, lean, 0.55).0, turn - 1.4, 0.9, 0.035, 0.0020, POINTED);
        }
    }
    p.shape
}

/// What flowers, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Flower {
    Daisy,
    Buttercup,
    Poppy,
    Cornflower,
    Clover,
    Parsley,
    Sage,
    Harebell,
    Herbs,
}

impl Flower {
    pub(super) const ALL: [Self; 9] = [Self::Daisy, Self::Buttercup, Self::Poppy, Self::Cornflower, Self::Clover, Self::Parsley, Self::Sage, Self::Harebell, Self::Herbs];

    pub(super) fn grown(self, seed: u32, grade: Grade) -> Shape {
        let of = match self {
            Self::Daisy => daisy,
            Self::Buttercup => buttercup,
            Self::Poppy => poppy,
            Self::Cornflower => cornflower,
            Self::Clover => clover,
            Self::Parsley => parsley,
            Self::Sage => sage,
            Self::Harebell => harebell,
            Self::Herbs => herbs,
        };
        of(seed, grade)
    }

    /// What is left of one where it is a few points of the picture: its color,
    /// as high as it stands.
    pub(super) fn speck(self, seed: u32) -> Shape {
        let (count, size, high) = match self {
            Self::Daisy => (2, 0.025, 0.50),
            Self::Buttercup => (3, 0.016, 0.34),
            Self::Poppy => (2, 0.050, 0.56),
            Self::Cornflower => (2, 0.024, 0.54),
            Self::Clover => (3, 0.012, 0.24),
            Self::Parsley => (2, 0.058, 0.70),
            Self::Sage => (4, 0.022, 0.48),
            Self::Harebell | Self::Herbs => (2, 0.012, 0.36),
        };
        dabs(seed, self.petal().unwrap_or(LEAF), count, 0.06, (0.85 * size, 1.15 * size), high)
    }

    /// What its color is from afar.
    pub(super) fn petal(self) -> Option<f32> {
        match self {
            Self::Daisy => Some(DAISY),
            Self::Buttercup => Some(BUTTERCUP),
            Self::Poppy => Some(POPPY),
            Self::Cornflower => Some(CORNFLOWER),
            Self::Clover => Some(CLOVER),
            Self::Parsley => Some(PARSLEY),
            Self::Sage => Some(SAGE),
            Self::Harebell => Some(BELL),
            Self::Herbs => None,
        }
    }
}

/// How a slope in flower looks from far off: dabs of one color a little over
/// the grass, `round` meters about.
pub(super) fn dabs(seed: u32, kind: f32, count: usize, round: f32, (small, large): (f32, f32), high: f32) -> Shape {
    let (mut shape, mut dice) = (Shape::default(), Dice::new(seed));
    for _ in 0..count {
        let (r, a) = (round * dice.roll().sqrt(), dice.roll() * TAU);
        let (at, size) = ([r * a.cos(), r * a.sin(), high * dice.between(0.65, 1.1)], dice.between(small, large));
        let n = unit([dice.about(0.7) + 0.2, dice.about(0.7) - 0.35, 1.0]);
        let (side, other) = across(n);
        let which = dice.roll();
        let [a, b, c, d] = [(1.0, 0.1), (-0.1, 1.0), (-1.0, -0.1), (0.1, -1.0)]
            .map(|(x, y): (f32, f32)| shape.point(add(at, add(times(side, x * size), times(other, y * size))), n, [named(kind, which), 0.6, 1.0, 0.8]));
        shape.quad(a, b, c, d);
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::super::super::shape::POINT;
    use super::super::blades::KINDS;
    use super::*;

    #[test]
    fn every_flower_is_whole_and_simpler_far_off() {
        for flower in Flower::ALL {
            let [near, plain, far] = [Grade::Fine, Grade::Plain, Grade::Far].map(|grade| flower.grown(3, grade));
            let [a, b, c] = [&near, &plain, &far].map(|s| s.order.len());
            assert!(c * 3 < a && b * 2 < a && c <= b, "{flower:?} {a} {b} {c}");
            for shape in [near, plain, far, dabs(1, DAISY, 20, 1.0, (0.02, 0.03), 0.4)] {
                assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()), "{flower:?}");
                for p in shape.points.as_chunks::<POINT>().0 {
                    assert!(p.iter().all(|v| v.is_finite()) && (0.0..KINDS as f32).contains(&p[6]), "{flower:?}: {p:?}");
                    assert!((0.0..=1.0).contains(&p[8]) && p[2] < 1.1, "{flower:?}: {p:?}");
                }
            }
        }
    }
}
