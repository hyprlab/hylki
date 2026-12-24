//! A harbor city: towers of many plans, a peak behind them and boats that
//! cross before them. No building is one that stands anywhere.

use std::f32::consts::TAU;

use super::shape::{add, cross, faces, ridged, rough, step, sub, unit, Dice, Shape, V3};

/// What a wall is, for the shader. What is after the point is the
/// building's own.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Wall {
    Flats = 0,
    Offices = 1,
    /// Lights that run down the whole front.
    Curtain = 2,
    Braced = 3,
    /// Its edges are drawn in light.
    Edged = 4,
    Screen = 5,
    Ribbed = 6,
    Roof = 7,
    /// Lamps on a quay.
    Quay = 8,
    Sign = 9,
    Mast = 10,
    Hill = 11,
    Hull = 12,
    Sail = 13,
    Deck = 14,
}

type Plan = Vec<[f32; 2]>;

fn rect(w: f32, d: f32) -> Plan {
    vec![[-w, -d], [w, -d], [w, d], [-w, d]]
}

/// A rectangle with its corners cut off.
fn cut(w: f32, d: f32, by: f32) -> Plan {
    vec![[-w + by, -d], [w - by, -d], [w, -d + by], [w, d - by], [w - by, d], [-w + by, d], [-w, d - by], [-w, -d + by]]
}

fn round(w: f32, d: f32, sides: usize) -> Plan {
    (0..sides).map(|i| (TAU * (i as f32 + 0.5) / sides as f32 - TAU / 4.0).sin_cos()).map(|(s, c)| [w * c, d * s]).collect()
}

/// A cross, as blocks of flats are built for the light.
fn arms(w: f32, d: f32) -> Plan {
    let (a, b) = (w * 0.42, d * 0.42);
    vec![[-a, -d], [a, -d], [a, -b], [w, -b], [w, b], [a, b], [a, d], [-a, d], [-a, b], [-w, b], [-w, -b], [-a, -b]]
}

struct Builder<'a> {
    shape: &'a mut Shape,
    at: V3,
    turn: f32,
    own: f32,
}

impl Builder<'_> {
    fn place(&self, [x, y]: [f32; 2], z: f32) -> V3 {
        let (s, c) = self.turn.sin_cos();
        add(self.at, [x * c - y * s, x * s + y * c, z])
    }

    /// Walls over `plan`, through heights at each of which it is so large.
    fn rise(&mut self, plan: &Plan, levels: &[(f32, f32)], wall: Wall) {
        let top = levels.iter().map(|l| l.0).fold(0.0, f32::max);
        let kind = wall as u8 as f32 + 0.02 + 0.96 * self.own;
        for pair in levels.windows(2) {
            let [(z0, k0), (z1, k1)] = [pair[0], pair[1]];
            for (n, a) in plan.iter().enumerate() {
                let b = plan[(n + 1) % plan.len()];
                let wide = (b[0] - a[0]).hypot(b[1] - a[1]) / 2.0;
                let corner = |p: [f32; 2], z: f32, k: f32| self.place([p[0] * k, p[1] * k], z);
                let four = [corner(*a, z0, k0), corner(b, z0, k0), corner(b, z1, k1), corner(*a, z1, k1)];
                let out = unit(cross(sub(four[1], four[0]), sub(four[3], four[0])));
                let first = self.shape.len() as u32;
                for (at, u) in four.into_iter().zip([-wide * k0, wide * k0, wide * k1, -wide * k1]) {
                    self.shape.point(at, out, [kind, u, wide * k0.max(k1), top]);
                }
                self.shape.quad(first, first + 1, first + 2, first + 3);
            }
        }
        let Some((z, k)) = levels.last().copied().filter(|(_, k)| *k > 0.02) else { return };
        let first = self.shape.len() as u32;
        for p in plan {
            let at = self.place([p[0] * k, p[1] * k], z);
            self.shape.point(at, [0.0, 0.0, 1.0], [Wall::Roof as u8 as f32 + 0.5, 0.0, 0.0, top]);
        }
        for n in 1..plan.len() as u32 - 1 {
            self.shape.face(first, first + n, first + n + 1);
        }
    }

    fn mast(&mut self, x: f32, from: f32, long: f32) {
        self.at[0] += x;
        self.rise(&rect(0.9, 0.9), &[(from, 1.0), (from + long, 0.35)], Wall::Mast);
        self.at[0] -= x;
    }
}

/// A tower of one of the kinds, `high` meters and about `wide` across.
fn tower(shape: &mut Shape, dice: &mut Dice, (x, y): (f32, f32), wide: f32, high: f32, kind: usize) {
    let own = dice.roll();
    let turn = dice.about(0.22);
    let mut b = Builder { shape, at: [x, y, 0.0], turn, own };
    let (w, d) = (wide / 2.0, wide / 2.0 * (0.8 + 0.3 * own));
    match kind {
        0 => {
            b.rise(&rect(w * 1.25, d * 1.25), &[(0.0, 1.0), (14.0, 1.0)], Wall::Offices);
            b.rise(&arms(w, d), &[(14.0, 1.0), (high, 1.0)], Wall::Flats);
            b.rise(&rect(w * 0.3, d * 0.3), &[(high, 1.0), (high + 7.0, 1.0)], Wall::Roof);
        }
        1 => {
            b.rise(&rect(w * 1.3, d * 1.2), &[(0.0, 1.0), (20.0, 1.0)], Wall::Offices);
            b.rise(&cut(w, d, w * 0.22), &[(20.0, 1.0), (high * 0.72, 1.0)], Wall::Offices);
            b.rise(&cut(w * 0.80, d * 0.80, w * 0.2), &[(high * 0.72, 1.0), (high * 0.92, 1.0)], Wall::Offices);
            b.rise(&cut(w * 0.58, d * 0.58, w * 0.16), &[(high * 0.92, 1.0), (high, 0.94)], Wall::Edged);
            b.mast(0.0, high, high * 0.13);
        }
        2 => b.rise(&round(w, d, 20), &[(0.0, 1.08), (high * 0.2, 1.0), (high * 0.8, 0.94), (high * 0.94, 0.82), (high, 0.62)], Wall::Curtain),
        3 => {
            // Four corners, of which one after the other stops.
            b.rise(&rect(w, d), &[(0.0, 1.0), (high * 0.58, 1.0)], Wall::Braced);
            b.rise(&vec![[-w, -d], [w, -d], [w * 0.1, d], [-w, d]], &[(high * 0.58, 1.0), (high * 0.80, 1.0)], Wall::Braced);
            b.rise(&vec![[-w, -d], [w * 0.15, -d], [-w * 0.2, d], [-w, d]], &[(high * 0.80, 1.0), (high, 0.86)], Wall::Braced);
            b.mast(-w * 0.55, high, high * 0.16);
            b.mast(-w * 0.28, high, high * 0.12);
        }
        4 => {
            b.rise(&rect(w, d), &[(0.0, 1.0), (high * 0.86, 1.0)], Wall::Edged);
            b.rise(&rect(w, d), &[(high * 0.86, 0.86), (high, 0.0)], Wall::Edged);
            b.mast(0.0, high - 4.0, high * 0.10);
        }
        5 => {
            b.rise(&rect(w * 1.1, d), &[(0.0, 1.0), (high, 1.0)], Wall::Screen);
            b.rise(&rect(w * 0.5, d * 0.5), &[(high, 1.0), (high + 9.0, 1.0)], Wall::Roof);
        }
        _ => {
            // Fins that stand up over the roof like a crown.
            b.rise(&round(w, d, 12), &[(0.0, 1.0), (high * 0.9, 0.93), (high, 1.05)], Wall::Ribbed);
            b.mast(0.0, high * 0.96, high * 0.12);
        }
    }
}

/// How high the peak stands behind the city.
fn peak(x: f32, y: f32) -> f32 {
    let far = step(1150.0, 2100.0, y) * (1.0 - step(2500.0, 3300.0, y));
    let long = 330.0 + 170.0 * (-((x + 520.0) / 520.0).powi(2)).exp() + 210.0 * (-((x - 640.0) / 430.0).powi(2)).exp();
    far * long * (0.55 + 0.75 * ridged(x / 720.0 + 3.0, y / 720.0, 5, 6)) + 5.0 * rough(x / 25.0, y / 25.0, 8, 3, 0.6)
}

pub(super) fn city() -> Shape {
    let mut dice = Dice::new(97);
    let mut all = Shape::default();
    // The rows behind the quay, higher the farther back.
    for (y, deep, low, high, wide) in [(652.0, 26.0, 52.0, 135.0, 40.0), (735.0, 40.0, 95.0, 215.0, 46.0), (850.0, 55.0, 130.0, 285.0, 50.0), (1010.0, 70.0, 150.0, 330.0, 56.0)] {
        let edge: f32 = y * 1.5;
        let mut x: f32 = -edge;
        while x < edge {
            let w = wide * dice.between(0.62, 1.15);
            let tall: f32 = dice.roll() * dice.roll();
            // Offices in the middle, flats farther out.
            let out = (x / 620.0).abs();
            let kind = match dice.roll() + 0.28 * out {
                r if r > 0.72 => 0,
                r if r > 0.42 => 1,
                r if r > 0.40 => 6,
                r if r > 0.27 => 4,
                r if r > 0.15 => 5,
                r if r > 0.07 => 2,
                _ => 3,
            };
            tower(&mut all, &mut dice, (x, y + dice_off(x, deep)), w, low + (high - low) * tall.sqrt(), kind);
            x += w + dice.between(3.0, 24.0);
        }
    }
    // Those that are known by their tops.
    for (x, y, wide, high, kind) in [
        (-392.0, 800.0, 62.0, 372.0, 6),
        (-296.0, 742.0, 50.0, 292.0, 3),
        (-168.0, 905.0, 56.0, 405.0, 1),
        (-20.0, 960.0, 60.0, 455.0, 4),
        (128.0, 900.0, 58.0, 392.0, 2),
        (262.0, 760.0, 52.0, 318.0, 2),
        (352.0, 815.0, 64.0, 428.0, 1),
        (436.0, 745.0, 54.0, 262.0, 5),
        (-470.0, 730.0, 56.0, 226.0, 5),
    ] {
        tower(&mut all, &mut dice, (x, y), wide, high, kind);
    }
    // On this side, where the shore comes round.
    for (x, y, wide, high, kind) in [
        (-262.0, 432.0, 34.0, 148.0, 0),
        (-300.0, 392.0, 34.0, 172.0, 0),
        (-248.0, 380.0, 26.0, 74.0, 5),
        (-318.0, 455.0, 36.0, 196.0, 1),
        (286.0, 446.0, 36.0, 186.0, 2),
        (262.0, 398.0, 28.0, 92.0, 1),
        (312.0, 402.0, 34.0, 158.0, 0),
        (350.0, 462.0, 36.0, 212.0, 0),
    ] {
        tower(&mut all, &mut dice, (x, y), wide, high, kind);
    }
    for (x, y, high, own) in [(-229.0, 396.0, 40.0, 0.1), (-243.0, 412.0, 30.0, 0.55), (242.0, 404.0, 38.0, 0.8), (-270.0, 368.0, 34.0, 0.33), (276.0, 380.0, 28.0, 0.62)] {
        let mut b = Builder { shape: &mut all, at: [x, y, 18.0], turn: 0.0, own };
        b.rise(&rect(3.4, 0.5), &[(0.0, 1.0), (high, 1.0)], Wall::Sign);
    }
    // The quays.
    for (x, y, wide, deep) in [(0.0, 660.0, 1500.0, 46.0), (-420.0, 470.0, 205.0, 125.0), (420.0, 480.0, 198.0, 125.0)] {
        let mut b = Builder { shape: &mut all, at: [x, y, 0.0], turn: 0.0, own: 0.4 };
        b.rise(&rect(wide, deep), &[(-1.0, 1.0), (4.5, 1.0)], Wall::Quay);
    }
    let hills = Shape::sheet(300, 90, |s, t| {
        let (x, y) = ((s * 2.0 - 1.0) * 2600.0, 1150.0 + 1500.0 * t);
        ([x, y, peak(x, y)], faces(peak, x, y, 6.0), [Wall::Hill as u8 as f32 + 0.5, x, y, 0.0])
    });
    all.put(&hills, [0.0; 3], 0.0, 1.0);
    all
}

fn dice_off(x: f32, deep: f32) -> f32 {
    deep * (x * 0.37).sin()
}

/// A hull from bow, at +x, to stern.
fn hull(shape: &mut Shape, long: f32, wide: f32, high: impl Fn(f32) -> f32, own: f32) {
    let sheet = Shape::sheet(25, 9, |s, t| {
        let x = (s * 2.0 - 1.0) * long / 2.0;
        let round = (1.0 - (s * 2.0 - 1.0).abs().powf(2.6)).max(0.0).powf(0.6);
        let a = (t * 2.0 - 1.0) * TAU / 4.0;
        let top = high(s);
        ([x * (0.86 + 0.14 * a.sin().abs()), a.sin() * wide / 2.0 * round.max(0.12), top - (top + 0.8) * a.cos().max(0.0).powf(0.6)], [0.0, 0.0, 1.0], [Wall::Hull as u8 as f32 + own, x, 0.0, top])
    });
    let (first, from) = (shape.len(), shape.order.len());
    shape.put(&sheet, [0.0; 3], 0.0, 1.0);
    shape.smooth_from(first, from);
    // The deck closes it.
    let deck = Shape::sheet(25, 2, |s, t| {
        let x = (s * 2.0 - 1.0) * long / 2.0;
        let round = (1.0 - (s * 2.0 - 1.0).abs().powf(2.6)).max(0.0).powf(0.6).max(0.12);
        ([x, (t - 0.5) * wide * round, high(s) - 0.25], [0.0, 0.0, 1.0], [Wall::Roof as u8 as f32 + 0.5, 0.0, 0.0, 0.0])
    });
    shape.put(&deck, [0.0; 3], 0.0, 1.0);
}

/// An old junk under three ribbed sails.
pub(super) fn junk() -> Shape {
    let mut all = Shape::default();
    hull(&mut all, 27.0, 6.6, |s| 1.9 + 3.4 * (1.0 - s).powi(4) + 1.5 * s.powi(5), 0.3);
    let mut b = Builder { shape: &mut all, at: [-8.6, 0.0, 3.2], turn: 0.0, own: 0.5 };
    b.rise(&rect(3.0, 2.2), &[(0.0, 1.0), (2.3, 1.0)], Wall::Deck);
    for (at, size, own) in [(8.6, 0.62, 0.2), (0.6, 1.0, 0.5), (-9.4, 0.5, 0.8)] {
        let foot = if at < -5.0 { 5.4 } else { 2.9 };
        let sail = Shape::sheet(9, 22, |s, t| {
            // Narrow at its foot, spread like a fan above.
            let back = 6.2 * (0.72 + 0.35 * t - 0.75 * (t - 0.45).max(0.0).powi(2) * 2.0);
            let x = 1.7 - (1.7 + back) * s;
            let z = t * 13.2 + (3.4 * s - 1.0) * t * 0.9;
            let belly = 1.1 * (s * (1.0 - s) * 4.0) * (0.35 + 0.65 * t) + 0.16 * (t * TAU * 7.0).cos().abs();
            ([x * size, belly * size, z * size], [0.0, -1.0, 0.0], [Wall::Sail as u8 as f32 + own, s, t, 0.0])
        });
        let (first, from) = (all.len(), all.order.len());
        all.put(&sail, [at, 0.0, foot], 0.0, 1.0);
        all.smooth_from(first, from);
        all.tube(&[[at, 0.1, 1.0], [at, 0.1, foot + 14.6 * size]], &[0.20, 0.10], 6, |_| [Wall::Mast as u8 as f32 + 0.01, 0.0, 0.0, 1e3]);
    }
    all
}

/// A ferry with two lit decks.
pub(super) fn ferry() -> Shape {
    let mut all = Shape::default();
    hull(&mut all, 32.0, 8.4, |s| 2.5 + 0.9 * (s * 2.0 - 1.0).powi(4), 0.8);
    let mut b = Builder { shape: &mut all, at: [0.0; 3], turn: 0.0, own: 0.5 };
    b.rise(&cut(12.6, 3.7, 1.6), &[(2.4, 1.0), (5.2, 1.0)], Wall::Deck);
    b.rise(&cut(13.2, 4.1, 1.6), &[(5.2, 1.0), (5.5, 1.0)], Wall::Roof);
    b.rise(&cut(11.0, 3.4, 1.6), &[(5.5, 1.0), (8.1, 1.0)], Wall::Deck);
    b.rise(&cut(11.9, 4.0, 1.6), &[(8.1, 1.0), (8.4, 1.0)], Wall::Roof);
    b.rise(&round(1.1, 1.1, 10), &[(8.4, 1.0), (11.6, 0.9)], Wall::Roof);
    all
}

#[cfg(test)]
mod tests {
    use super::super::shape::POINT;
    use super::*;

    #[test]
    fn the_city_is_whole_and_leaves_the_water_free() {
        for shape in [city(), junk(), ferry()] {
            assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()));
            for p in shape.points.as_chunks::<POINT>().0 {
                assert!(p.iter().all(|v| v.is_finite()), "{p:?}");
                assert!((0.0..15.0).contains(&p[6]));
            }
        }
        for p in city().points.as_chunks::<POINT>().0 {
            assert!(p[1] > 600.0 || p[0].abs() > 200.0, "{p:?}");
        }
    }
}
