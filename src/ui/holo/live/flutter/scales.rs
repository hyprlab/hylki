//! What butterflies look like: the outlines of their wings, spread as in a
//! case, what is painted on them scale by scale above and below, and their
//! bodies.

use std::f32::consts::{PI, TAU};

use super::super::shape::{add, mix, step, Shape, V3};
use super::super::ultra::skins::noise;

/// What a point is of, as pasture/kinds.glsl numbers it.
const WING: f32 = 18.0;
const BODY: f32 = 19.0;

/// Points of a sheet, a side, and how much of a forewing's length it shows.
pub(in super::super) const SIDE: usize = 256;
const SHOWN: f32 = 1.10;

/// How many steps the edge of a wing has.
const EDGE: usize = 72;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum Sort {
    Swallowtail,
    Tortoiseshell,
    Peacock,
    Blue,
    Brimstone,
    White,
}

/// A place on an outline, and how sharp the corner is there: 0 is round.
type Knot = (f32, f32);

/// Half of a wing: its root, the way round it from there and back, and which
/// part of that is its outer edge.
struct Outline {
    root: Knot,
    knots: &'static [Knot],
    /// Between which knots the outer edge lies.
    outer: (f32, f32),
}

impl Sort {
    pub(in super::super) const ALL: [Self; 6] = [Self::Swallowtail, Self::Tortoiseshell, Self::Peacock, Self::Blue, Self::Brimstone, Self::White];

    /// How long a forewing is, and how often it beats in a second. All are
    /// larger than they would be, and slower, for eyes at a desk.
    pub(in super::super) fn size(self) -> (f32, f32) {
        match self {
            Self::Swallowtail => (0.086, 4.2),
            Self::Tortoiseshell => (0.060, 6.0),
            Self::Peacock => (0.068, 5.2),
            Self::Blue => (0.044, 7.0),
            Self::Brimstone => (0.064, 5.4),
            Self::White => (0.070, 4.8),
        }
    }

    fn fore(self) -> Outline {
        let knots: &'static [Knot] = match self {
            Self::Swallowtail => &[(0.18, 0.24), (0.42, 0.51), (0.68, 0.74), (0.86, 0.87), (0.95, 0.89), (0.97, 0.82), (0.93, 0.66), (0.87, 0.47), (0.81, 0.29), (0.75, 0.14), (0.71, 0.08), (0.55, 0.04), (0.30, 0.0), (0.10, -0.02)],
            Self::Tortoiseshell | Self::Peacock => &[(0.20, 0.26), (0.44, 0.47), (0.66, 0.62), (0.82, 0.70), (0.90, 0.68), (0.93, 0.60), (0.89, 0.52), (0.84, 0.42), (0.81, 0.30), (0.79, 0.18), (0.76, 0.06), (0.70, 0.01), (0.45, -0.01), (0.15, -0.02)],
            Self::Blue => &[(0.20, 0.24), (0.44, 0.46), (0.68, 0.62), (0.84, 0.69), (0.92, 0.66), (0.93, 0.56), (0.91, 0.43), (0.87, 0.30), (0.81, 0.17), (0.73, 0.06), (0.66, 0.01), (0.45, 0.0), (0.25, -0.01), (0.10, -0.02)],
            Self::Brimstone => &[(0.18, 0.27), (0.38, 0.49), (0.60, 0.65), (0.80, 0.75), (0.95, 0.80), (0.93, 0.70), (0.88, 0.57), (0.85, 0.42), (0.83, 0.28), (0.79, 0.14), (0.73, 0.06), (0.50, 0.02), (0.28, 0.0), (0.10, -0.02)],
            Self::White => &[(0.18, 0.25), (0.42, 0.49), (0.66, 0.67), (0.84, 0.76), (0.94, 0.76), (0.98, 0.68), (0.95, 0.53), (0.90, 0.38), (0.84, 0.23), (0.76, 0.10), (0.68, 0.04), (0.48, 0.01), (0.26, -0.01), (0.10, -0.02)],
        };
        Outline { root: (0.035, 0.045), knots, outer: (4.0, 11.0) }
    }

    fn hind(self) -> Outline {
        let knots: &'static [Knot] = match self {
            Self::Swallowtail => &[(0.22, 0.07), (0.42, 0.04), (0.56, -0.06), (0.63, -0.20), (0.64, -0.34), (0.60, -0.47), (0.55, -0.58), (0.53, -0.70), (0.52, -0.85), (0.485, -0.94), (0.445, -0.90), (0.445, -0.76), (0.42, -0.66), (0.33, -0.67), (0.24, -0.64), (0.16, -0.52), (0.09, -0.30), (0.05, -0.10)],
            Self::Tortoiseshell | Self::Peacock => &[(0.24, 0.05), (0.44, 0.03), (0.60, -0.05), (0.69, -0.16), (0.71, -0.29), (0.68, -0.41), (0.655, -0.49), (0.62, -0.54), (0.53, -0.61), (0.43, -0.655), (0.32, -0.68), (0.22, -0.66), (0.14, -0.56), (0.09, -0.38), (0.06, -0.20), (0.045, -0.08)],
            Self::Blue => &[(0.24, 0.05), (0.44, 0.03), (0.59, -0.05), (0.68, -0.17), (0.71, -0.31), (0.68, -0.45), (0.60, -0.56), (0.50, -0.64), (0.39, -0.68), (0.28, -0.68), (0.19, -0.62), (0.13, -0.48), (0.09, -0.32), (0.06, -0.18), (0.045, -0.08)],
            Self::Brimstone => &[(0.24, 0.07), (0.46, 0.05), (0.62, -0.02), (0.70, -0.13), (0.71, -0.26), (0.68, -0.37), (0.665, -0.46), (0.60, -0.51), (0.50, -0.59), (0.39, -0.64), (0.28, -0.65), (0.18, -0.59), (0.12, -0.44), (0.08, -0.28), (0.05, -0.10)],
            Self::White => &[(0.24, 0.06), (0.46, 0.04), (0.62, -0.04), (0.71, -0.16), (0.74, -0.30), (0.71, -0.45), (0.63, -0.57), (0.52, -0.65), (0.40, -0.69), (0.28, -0.68), (0.18, -0.60), (0.12, -0.44), (0.08, -0.28), (0.05, -0.10)],
        };
        let last = match self {
            Self::Swallowtail => 14.0,
            Self::Tortoiseshell | Self::Peacock => 11.0,
            _ => 9.6,
        };
        Outline { root: (0.035, 0.0), knots, outer: (3.0, last) }
    }

    fn wing(self, hind: bool) -> Edge {
        let of = if hind { self.hind() } else { self.fore() };
        Edge::new(&of)
    }

    /// Which sheet shows this side of this wing.
    fn sheet(self, hind: bool, under: bool) -> usize {
        self as usize * 4 + 2 * usize::from(hind) + usize::from(under)
    }
}

/// An outline drawn out, and how far along it each point is, by its knots.
struct Edge {
    root: Knot,
    points: Vec<(Knot, f32)>,
    outer: (f32, f32),
}

impl Edge {
    fn new(of: &Outline) -> Self {
        let n = of.knots.len();
        let at = |i: i32| match i {
            i if i < 0 => of.root,
            i if i >= n as i32 => of.root,
            i => of.knots[i as usize],
        };
        let points = (0..=EDGE)
            .map(|k| {
                let s = k as f32 / EDGE as f32 * (n - 1) as f32;
                let (i, t) = (s.floor() as i32, s.fract());
                let [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
                // Through all of them, and round between.
                let through = |a: f32, b: f32, c: f32, d: f32| b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
                ((through(a.0, b.0, c.0, d.0), through(a.1, b.1, c.1, d.1)), s)
            })
            .collect();
        Self { root: of.root, points, outer: of.outer }
    }

    /// Where a place on the wing is: how far out from its root, 1 at the
    /// edge; how far down its outer edge, below 0 toward the front and over 1
    /// toward the body; and how far from that edge.
    fn on(&self, p: Knot) -> On {
        let (x, y) = (p.0 - self.root.0, p.1 - self.root.1);
        let mut best = (9.0_f32, 0.0_f32);
        let mut rim = 9.0_f32;
        for two in self.points.windows(2) {
            let ((a, s), (b, e)) = (two[0], two[1]);
            let (a, b) = ((a.0 - self.root.0, a.1 - self.root.1), (b.0 - self.root.0, b.1 - self.root.1));
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            // Where the way out from the root meets this bit of the edge.
            let det = x * dy - y * dx;
            if det.abs() > 1e-9 {
                let (out, along) = ((a.0 * dy - a.1 * dx) / det, (a.0 * y - a.1 * x) / det);
                if out > 0.0 && (-0.001..=1.001).contains(&along) && 1.0 / out < best.0 {
                    best = (1.0 / out, mix(s, e, along));
                }
            }
            let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
            let s = mix(s, e, t);
            if s > self.outer.0 - 0.6 && s < self.outer.1 + 0.6 {
                rim = rim.min((x - a.0 - t * dx).hypot(y - a.1 - t * dy));
            }
        }
        let far = x.hypot(y);
        if best.0 > 8.0 {
            // Behind the root.
            best = (far, if y > 0.0 { 0.0 } else { self.points[EDGE].1 });
        }
        if best.0 > 1.0 {
            rim = 0.0;
        }
        On { t: best.0, a: (best.1 - self.outer.0) / (self.outer.1 - self.outer.0), rim, far, x: p.0, y: p.1 }
    }
}

#[derive(Clone, Copy)]
struct On {
    t: f32,
    a: f32,
    rim: f32,
    far: f32,
    x: f32,
    y: f32,
}

type Rgb = [f32; 3];

fn over(base: Rgb, on: Rgb, much: f32) -> Rgb {
    let m = much.clamp(0.0, 1.0);
    std::array::from_fn(|c| mix(base[c], on[c], m))
}

/// 1 within `r` of a place, soft at its edge.
fn spot(p: &On, x: f32, y: f32, r: f32) -> f32 {
    1.0 - step(r * 0.80, r * 1.15, (p.x - x).hypot(p.y - y))
}

/// The veins that run out from the end of the cell amid the wing: `many` of
/// them, `wide`.
fn veins(p: &On, many: f32, wide: f32) -> f32 {
    let a = p.a * many;
    let off = (a - a.round()).abs() / many * 0.85 * p.t;
    let ray = (1.0 - step(wide * 0.5, wide * 1.3, off)) * step(0.44, 0.50, p.t);
    let cell = 1.0 - step(wide * 0.5, wide * 1.3, (p.t - 0.50 + 0.06 * (p.a * PI).cos()).abs() * 0.75);
    let front = 1.0 - step(wide * 0.6, wide * 1.6, (p.a + 0.06).abs() * 0.7 * p.t);
    ray.max(cell * step(-0.1, 0.05, p.a) * step(0.92, 0.80, p.a)).max(front)
}

/// Marks one between each two veins, at `rim` from the edge, so large: moons
/// lying along it.
fn moons(p: &On, many: f32, rim: f32, (wide, deep): (f32, f32)) -> f32 {
    let u = (p.a * many).rem_euclid(1.0) - 0.5;
    let bow = p.rim - rim + 1.1 * deep * (2.0 * u).powi(2);
    (1.0 - step(wide * 0.38, wide * 0.5, u.abs())) * (1.0 - step(deep * 0.32, deep * 0.55, bow.abs())) * step(-0.02, 0.02, p.a) * step(1.02, 0.98, p.a)
}

/// Dust of another color.
fn dust(p: &On, seed: u32) -> f32 {
    noise(p.x + 0.3, p.y + 1.3, (90, 90), seed)
}

const INK: Rgb = [0.13, 0.10, 0.09];

fn swallowtail(p: &On, hind: bool, under: bool) -> Rgb {
    let pale: Rgb = if under { [0.95, 0.90, 0.66] } else { [0.96, 0.87, 0.48] };
    let vein = if under { 0.010 } else { 0.015 };
    let mut c = over(pale, INK, veins(p, 8.0, vein));
    if hind {
        // A band with blue dust in it, and by the tail a red eye.
        let band = step(0.225, 0.205, p.rim) * step(0.075, 0.095, p.rim);
        c = over(c, INK, band * 0.97);
        c = over(c, [0.30, 0.50, 0.86], band * step(0.46, 0.76, dust(p, 3)) * step(0.050, 0.030, (p.rim - 0.150).abs()) * 0.75);
        c = over(c, INK, step(0.030, 0.018, p.rim));
        c = over(c, INK, step(0.80, 0.90, p.y.abs()) * 0.95);
        let eye = (0.20, -0.52);
        c = over(c, INK, spot(p, eye.0, eye.1 + 0.055, 0.075));
        c = over(c, [0.34, 0.50, 0.84], spot(p, eye.0, eye.1 + 0.050, 0.048));
        c = over(c, [0.86, 0.22, 0.12], spot(p, eye.0, eye.1, 0.056));
        return over(c, INK, step(0.24, 0.10, p.far + 0.4 * (p.x - 0.03).max(0.0)) * 0.8);
    }
    let root = step(0.34, 0.24, p.far) * if under { 0.35 } else { 0.90 };
    c = over(c, over(INK, pale, step(0.66, 0.90, dust(p, 5)) * 0.8), root);
    // Three bars across the cell.
    for (at, wide) in [(0.40, 0.055), (0.56, 0.050), (0.70, 0.030)] {
        c = over(c, INK, (1.0 - step(wide * 0.45, wide * 0.65, (p.far - at).abs())) * step(-0.06, 0.0, p.a) * step(if at > 0.6 { 0.30 } else { 0.50 }, if at > 0.6 { 0.22 } else { 0.42 }, p.a));
    }
    let band = step(0.205, 0.185, p.rim);
    c = over(c, INK, band * if under { 0.80 } else { 0.97 });
    c = over(c, pale, step(0.55, 0.85, dust(p, 9)) * band * step(0.12, 0.17, p.rim) * 0.75);
    over(c, pale, moons(p, 8.0, 0.062, (0.74, 0.050)))
}

fn tortoiseshell(p: &On, hind: bool, under: bool) -> Rgb {
    let bark = 0.5 * dust(p, 21) + 0.5 * noise(p.x + 0.5, p.y + 1.5, (22, 60), 23);
    if under {
        // Shut, it is a dead leaf.
        let dark: Rgb = [0.25, 0.19, 0.15];
        let light: Rgb = if hind { [0.44, 0.35, 0.27] } else { [0.74, 0.60, 0.42] };
        let c = over(dark, light, step(0.50, 0.56, p.t + 0.05 * (p.a * 21.0).sin()) * step(0.85, 0.78, p.t));
        return over(over(c, [0.13, 0.10, 0.09], bark * 0.55), INK, veins(p, 8.0, 0.006) * 0.4);
    }
    let orange: Rgb = [0.93, 0.44, 0.13];
    let mut c = over(orange, [0.80, 0.31, 0.10], bark * 0.7);
    c = over(c, INK, veins(p, 8.0, 0.006) * 0.35);
    if hind {
        c = over(c, [0.28, 0.17, 0.11], step(0.56, 0.44, p.t + 0.04 * (p.a * 17.0).sin()));
        c = over(c, [0.95, 0.66, 0.25], step(0.06, 0.0, (p.t - 0.58).abs()) * step(0.4, 0.0, p.a) * 0.6);
    } else {
        // Black and yellow by turns along the front, and three spots.
        let front = step(0.33, 0.22, p.a) * step(0.0, 0.10, p.far);
        let turns = [(0.40, 0.080), (0.63, 0.075), (0.86, 0.060)];
        c = over(c, [0.97, 0.80, 0.36], front * step(0.26, 0.34, p.far) * step(0.86, 0.80, p.far) * 0.95);
        for (at, wide) in turns {
            c = over(c, INK, (1.0 - step(wide * 0.75, wide, (p.far - at).abs())) * step(0.36, 0.26, p.a + 0.6 * (p.far - at).abs()));
        }
        c = over(c, [0.97, 0.96, 0.92], spot(p, 0.765, 0.560, 0.036));
        c = over(c, INK, spot(p, 0.600, 0.260, 0.036).max(spot(p, 0.615, 0.150, 0.034)).max(spot(p, 0.400, 0.080, 0.062)));
        c = over(c, [0.40, 0.24, 0.13], step(0.24, 0.08, p.far));
    }
    c = over(c, INK, step(0.108, 0.088, p.rim) * 0.96);
    c = over(c, [0.36, 0.58, 0.90], moons(p, 8.0, 0.064, (0.72, 0.038)));
    c = over(c, [0.52, 0.38, 0.25], step(0.026, 0.016, p.rim));
    over(c, INK, step(0.010, 0.004, p.rim) * 0.7)
}

fn peacock(p: &On, hind: bool, under: bool) -> Rgb {
    let bark = 0.4 * dust(p, 31) + 0.6 * noise(p.x + 0.5, p.y + 1.5, (18, 74), 33);
    if under {
        return over([0.42, 0.35, 0.29], [0.21, 0.17, 0.15], 0.2 + bark * 0.8 + 0.5 * step(0.05, 0.0, (p.t - 0.62).abs()));
    }
    let rust: Rgb = [0.66, 0.22, 0.12];
    let mut c = over(rust, [0.50, 0.14, 0.08], bark * 0.8);
    c = over(c, INK, veins(p, 8.0, 0.006) * 0.35);
    let gray: Rgb = [0.40, 0.34, 0.30];
    c = over(c, over(gray, INK, bark * 0.6), step(0.080, 0.055, p.rim));
    if hind {
        c = over(c, [0.36, 0.22, 0.17], step(0.34, 0.16, p.far) * 0.9);
        let at = (0.52, -0.17);
        c = over(c, [0.76, 0.70, 0.60], spot(p, at.0, at.1, 0.155));
        c = over(c, INK, spot(p, at.0, at.1, 0.128));
        let blue = [(0.525, -0.150, 0.052), (0.490, -0.205, 0.040), (0.560, -0.205, 0.034)].iter().fold(0.0_f32, |s, (x, y, r)| s.max(spot(p, *x, *y, *r)));
        return over(c, [0.36, 0.50, 0.92], blue * 0.95);
    }
    for (at, wide) in [(0.42, 0.070), (0.64, 0.060)] {
        c = over(c, INK, (1.0 - step(wide * 0.75, wide, (p.far - at).abs())) * step(0.34, 0.22, p.a));
        c = over(c, [0.95, 0.78, 0.40], (1.0 - step(0.030, 0.046, (p.far - at - 0.105).abs())) * step(0.26, 0.14, p.a));
    }
    let at = (0.735, 0.515);
    c = over(c, [0.95, 0.80, 0.42], spot(p, at.0, at.1, 0.150));
    c = over(c, INK, spot(p, at.0 - 0.020, at.1, 0.118));
    c = over(c, [0.62, 0.16, 0.12], spot(p, at.0 - 0.030, at.1 - 0.010, 0.082));
    c = over(c, [0.42, 0.54, 0.92], spot(p, at.0 + 0.055, at.1 - 0.035, 0.052));
    [(0.775, 0.365), (0.750, 0.270), (0.725, 0.180)].iter().fold(c, |c, (x, y)| over(c, [0.90, 0.90, 0.96], spot(p, *x, *y, 0.018)))
}

fn blue(p: &On, hind: bool, under: bool) -> Rgb {
    let mut c: Rgb;
    if under {
        c = over([0.74, 0.69, 0.62], [0.62, 0.56, 0.49], dust(p, 41) * 0.8);
        c = over(c, [0.52, 0.66, 0.84], step(0.30, 0.08, p.far) * 0.8);
        // Black spots with white rings, and a row of orange ones.
        let ring = |c: Rgb, many: f32, t: f32, r: f32, shift: f32| {
            let u = ((p.a * many + shift).rem_euclid(1.0) - 0.5) / many * 0.72;
            let d = u.hypot((p.t - t - 0.05 * (p.a * 9.0).sin()) * 0.75);
            let there = step(0.0, 0.05, p.a) * step(1.0, 0.94, p.a);
            over(over(c, [0.95, 0.94, 0.92], (1.0 - step(r * 1.5, r * 1.9, d)) * there), INK, (1.0 - step(r * 0.8, r * 1.1, d)) * there)
        };
        c = ring(c, 7.0, 0.68, 0.021, 0.0);
        c = ring(c, 2.0, if hind { 0.36 } else { 0.44 }, 0.019, 0.3);
        c = over(c, [0.95, 0.94, 0.92], step(0.14, 0.12, p.rim) * 0.5);
        c = over(c, [0.95, 0.52, 0.16], moons(p, 7.0, 0.085, (0.72, 0.050)));
        c = over(c, INK, moons(p, 7.0, 0.050, (0.45, 0.026)));
    } else {
        c = over([0.40, 0.53, 0.95], [0.52, 0.58, 0.96], dust(p, 43));
        c = over(c, [0.66, 0.74, 0.96], step(0.30, 0.05, p.far) * 0.6);
        c = over(c, [0.22, 0.27, 0.62], veins(p, 8.0, 0.007) * 0.55);
        c = over(c, [0.12, 0.12, 0.26], step(0.045, 0.026, p.rim));
    }
    over(c, [0.95, 0.95, 0.96], step(0.020, 0.012, p.rim))
}

fn brimstone(p: &On, hind: bool, under: bool) -> Rgb {
    let mut c: Rgb = if under { [0.86, 0.91, 0.62] } else if hind { [0.93, 0.93, 0.44] } else { [0.96, 0.94, 0.30] };
    c = over(c, times(c, 0.90), dust(p, 51) * 0.7);
    c = over(c, times(c, if under { 0.80 } else { 0.88 }), veins(p, 8.0, 0.011));
    let at = if hind { (0.42, -0.24) } else { (0.52, 0.38) };
    c = over(c, if under { [0.55, 0.36, 0.22] } else { [0.95, 0.52, 0.12] }, spot(p, at.0, at.1, 0.022));
    over(c, [0.62, 0.38, 0.20], step(0.012, 0.004, p.rim) * 0.7)
}

fn white(p: &On, hind: bool, under: bool) -> Rgb {
    let mut c: Rgb = [0.955, 0.950, 0.915];
    if under && hind {
        c = over([0.92, 0.91, 0.70], [0.76, 0.76, 0.58], dust(p, 61) * 0.7);
    }
    c = over(c, times(c, 0.86), veins(p, 8.0, 0.007) * 0.9);
    c = over(c, [0.62, 0.62, 0.62], step(0.26, 0.06, p.far) * (0.35 + 0.5 * dust(p, 63)));
    let ink = if under { 0.45 } else { 0.94 };
    if !hind {
        // The tip is dipped in black, and there are two spots.
        let tip = step(0.52, 0.10, p.a + 1.9 * (p.rim - 0.03).max(0.0) + 0.10 * (dust(p, 65) - 0.5)) * step(0.70, 0.80, p.t);
        c = over(c, if under { [0.86, 0.85, 0.62] } else { INK }, tip * 0.95);
        c = over(c, INK, spot(p, 0.63, 0.325, 0.052).max(spot(p, 0.60, 0.120, 0.050)) * ink);
        return c;
    }
    over(c, INK, spot(p, 0.46, 0.0, 0.046) * ink * 0.9)
}

fn times(c: Rgb, by: f32) -> Rgb {
    c.map(|v| v * by)
}

fn painted(sort: Sort, p: &On, hind: bool, under: bool) -> Rgb {
    match sort {
        Sort::Swallowtail => swallowtail(p, hind, under),
        Sort::Tortoiseshell => tortoiseshell(p, hind, under),
        Sort::Peacock => peacock(p, hind, under),
        Sort::Blue => blue(p, hind, under),
        Sort::Brimstone => brimstone(p, hind, under),
        Sort::White => white(p, hind, under),
    }
}

/// Where on its sheet a place on a wing is.
fn sheeted(p: Knot, hind: bool) -> Knot {
    (p.0 / SHOWN + 0.02, if hind { (p.1 + 0.98) / SHOWN } else { (p.1 + 0.08) / SHOWN })
}

/// All the sheets, for `Sort::sheet`.
pub(in super::super) fn sheets() -> Vec<u8> {
    std::thread::scope(|s| {
        let jobs: Vec<_> = Sort::ALL
            .into_iter()
            .flat_map(|sort| [false, true].map(|hind| (sort, hind)))
            .map(|(sort, hind)| {
                s.spawn(move || {
                    let edge = sort.wing(hind);
                    let mut both = [Vec::with_capacity(SIDE * SIDE * 4), Vec::with_capacity(SIDE * SIDE * 4)];
                    for n in 0..SIDE * SIDE {
                        let at = |k: usize| (k as f32 + 0.5) / SIDE as f32;
                        let (u, v) = (at(n % SIDE), at(n / SIDE));
                        let p = edge.on(((u - 0.02) * SHOWN, v * SHOWN - if hind { 0.98 } else { 0.08 }));
                        let grain = 0.95 + 0.10 * noise(u, v, (128, 128), 77);
                        for (under, sheet) in both.iter_mut().enumerate() {
                            let c = painted(sort, &p, hind, under == 1);
                            sheet.extend(c.map(|v| (v * grain * 255.0).clamp(0.0, 255.0) as u8));
                            sheet.push(255);
                        }
                    }
                    both
                })
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().expect("a wing").concat()).collect()
    })
}

/// A butterfly with its wings spread flat, its head toward y: `aTint` says
/// which sheet and where on it, and at last which of its wings it is, 0 for
/// one in front, 1 behind, 2 for the body.
pub(in super::super) fn shape(sort: Sort) -> Shape {
    let mut shape = Shape::default();
    for hind in [false, true] {
        let edge = sort.wing(hind);
        let layer = sort.sheet(hind, false) as f32;
        let named = WING + 0.02 + 0.94 * layer / 31.0;
        const RINGS: usize = 7;
        for side in [-1.0, 1.0] {
            let first = shape.len() as u32;
            for (p, _) in &edge.points {
                for r in 0..=RINGS {
                    let t = r as f32 / RINGS as f32;
                    let (x, y) = (mix(edge.root.0, p.0, t), mix(edge.root.1, p.1, t));
                    let (u, v) = sheeted((x, y), hind);
                    // The front of a wing is held stiff, behind that it is
                    // a little hollow; the hind wings lie under the others.
                    let z = -0.030 * (t * PI).sin() - if hind { 0.012 } else { 0.0 } + 0.012 * (y * 23.0).sin() * t * t;
                    shape.point([side * x, y, z], [0.0, 0.0, 1.0], [named, u, v, f32::from(hind)]);
                }
            }
            let n = RINGS as u32 + 1;
            for k in 0..EDGE as u32 {
                for r in 0..RINGS as u32 {
                    let a = first + k * n + r;
                    shape.quad(a, a + 1, a + n + 1, a + n);
                }
            }
        }
    }
    body(&mut shape, sort);
    shape
}

fn body(shape: &mut Shape, sort: Sort) {
    let which = 0.02 + 0.94 * sort as usize as f32 / 6.0;
    let tone = move |pale: f32| [BODY + which, pale, 0.0, 2.0];
    let fur = match sort {
        Sort::Swallowtail => 0.9,
        Sort::Brimstone | Sort::White | Sort::Blue => 1.0,
        _ => 0.55,
    };
    // Head, chest and belly, each round for itself.
    let slim = |t: f32| {
        let part = |from: f32, to: f32, r: f32| {
            let u = ((t - from) / (to - from)).clamp(0.0, 1.0);
            r * (4.0 * u * (1.0 - u)).max(0.0).powf(0.6)
        };
        part(0.0, 0.15, 0.036).max(part(0.12, 0.45, 0.058)).max(part(0.40, 1.0, 0.043)).max(0.002)
    };
    shape.loft(
        (26, 10),
        |t, a| {
            let r = slim(t);
            [r * a.cos(), 0.205 - 0.66 * t, r * a.sin() * 1.05 - 0.05 * step(0.45, 1.0, t) - 0.012]
        },
        move |t, a| {
            let rings = if t > 0.45 { 0.75 + 0.25 * (t * 70.0).sin() } else { 1.0 };
            tone((fur * rings * (0.35 + 0.35 * step(0.40, 0.10, (t - 0.28).abs())) * (0.8 + 0.2 * a.sin())).clamp(0.0, 1.0))
        },
    );
    for side in [-1.0_f32, 1.0] {
        let eye: V3 = [side * 0.026, 0.178, 0.0];
        shape.loft((5, 7), |t, a| add(eye, [0.018 * (t * PI).sin() * a.cos(), 0.018 * (t * PI).cos(), 0.018 * (t * PI).sin() * a.sin()]), move |_, _| tone(0.0));
        // Antennae with a knob at their tips.
        let path: [V3; 6] = std::array::from_fn(|k| {
            let t = k as f32 / 5.0;
            [side * (0.012 + 0.20 * t + 0.03 * t * t), 0.195 + 0.36 * t, 0.012 + 0.10 * t - 0.03 * t * t]
        });
        shape.tube(&path, &[0.0045, 0.004, 0.004, 0.004, 0.0075, 0.0095], 4, move |t| tone(if t > 0.95 { 0.55 } else { 0.05 }));
        for (k, y) in [0.10, 0.045, -0.02].into_iter().enumerate() {
            let out = 0.075 + 0.02 * k as f32;
            let foot = y + [0.05, 0.0, -0.07][k];
            let leg: [V3; 4] = [[side * 0.02, y, -0.05], [side * out, mix(y, foot, 0.4), -0.055], [side * (out + 0.014), mix(y, foot, 0.8), -0.145], [side * (out + 0.035), foot, -0.205]];
            shape.tube(&leg, &[0.0050, 0.0040, 0.0032, 0.0025], 3, move |_| tone(0.12));
        }
    }
    // What it drinks with, rolled up under its head.
    let coil: [V3; 9] = std::array::from_fn(|k| {
        let (a, r) = (TAU * k as f32 / 7.0, 0.018 - 0.0014 * k as f32);
        [0.0, 0.200 + r * a.cos(), -0.030 + r * a.sin()]
    });
    shape.tube(&coil, &[0.003; 9], 3, move |_| tone(0.1));
}

#[cfg(test)]
mod tests {
    use super::super::super::shape::POINT;
    use super::*;

    #[test]
    fn every_wing_is_on_its_sheet() {
        for sort in Sort::ALL {
            let shape = shape(sort);
            assert!(shape.order.iter().all(|i| (*i as usize) < shape.len()));
            for p in shape.points.as_chunks::<POINT>().0 {
                assert!(p.iter().all(|v| v.is_finite()) && p[0].hypot(p[1]) < 1.35, "{sort:?} {p:?}");
                if p[9] < 1.5 {
                    assert!((0.0..=1.0).contains(&p[7]) && (0.0..=1.0).contains(&p[8]), "{sort:?} {p:?}");
                    let which = ((p[6].fract() - 0.02) / 0.94 * 31.0).round() as usize;
                    assert_eq!(which, sort.sheet(p[9] > 0.5, false));
                }
            }
        }
        assert_eq!(sheets().len(), SIDE * SIDE * 4 * Sort::ALL.len() * 4);
    }

    #[test]
    fn no_two_sorts_look_alike_and_none_is_plain() {
        let all = sheets();
        let mean = |n: usize| {
            let sheet = &all[n * SIDE * SIDE * 4..(n + 1) * SIDE * SIDE * 4];
            let mid = |c: usize| sheet.iter().skip(c).step_by(4).map(|v| f32::from(*v)).sum::<f32>() / (SIDE * SIDE) as f32;
            [mid(0), mid(1), mid(2)]
        };
        for a in Sort::ALL {
            for b in Sort::ALL.into_iter().filter(|b| *b as usize > a as usize) {
                let off: f32 = mean(a.sheet(false, false)).iter().zip(mean(b.sheet(false, false))).map(|(x, y)| (x - y).abs()).sum();
                assert!(off > 12.0, "{a:?} {b:?} {off}");
            }
        }
    }
}
