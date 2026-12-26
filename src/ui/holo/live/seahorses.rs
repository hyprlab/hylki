//! The sea horses. Each has hold of a coral or a fan with its tail, sways
//! there in the water, and now and then lets go, stands up in the water with
//! its back fin whirring, and drifts over to another place close by.

use std::f32::consts::{PI, TAU};

use super::chain::Track;
use super::ground::{Ground, V2};
use super::shape::{add, mix, on, step, sub, times, unit, Curve, Dice, Shape, V3};
use super::swimmers::{BODY, EYE, FIN, LIMB};

/// About where they are, how far they go from there, and how many: at the
/// sides, where an open message does not hide them.
const HOMES: [(V2, f32, usize); 3] = [([-3.35, 4.2], 1.1, 2), ([3.85, 4.6], 1.2, 2), ([5.2, 6.6], 1.2, 1)];

const STEP: f32 = 1.0 / 60.0;

struct Horse {
    dice: Dice,
    size: f32,
    own: f32,
    perch: usize,
    /// Its way to that, and how far along it is, if it is on its way.
    way: Option<Track>,
    on: f32,
    pace: f32,
    left: f32,
    at: V3,
    turn: f32,
    looks: f32,
    /// How far it leans forward.
    leans: f32,
}

pub(super) struct Herd {
    /// The places one can hold on to about a home, and who lives there.
    homes: Vec<(Vec<V3>, Vec<Horse>)>,
    secs: f32,
    owed: f32,
}

/// What sticks out about there, with room above it and to be seen from `eye`.
fn perches(ground: &Ground, eye: V3, [x, y]: V2, reach: f32) -> Vec<V3> {
    let mut all: Vec<(f32, V3)> = Vec::new();
    let steps = (reach / 0.11) as i32;
    for (i, j) in (-steps..=steps).flat_map(|i| (-steps..=steps).map(move |j| (i, j))) {
        let at = [x + i as f32 * 0.11, y + j as f32 * 0.11];
        let (high, aside) = (ground.crown(at, 0.03), (at[0] / at[1]).abs());
        if ground.is_bare(at, 0.0) || at[1] < 3.0 || !(0.50..0.84).contains(&aside) || ground.crown(at, 0.16) > high + 0.05 {
            continue;
        }
        let sees = (4..40).all(|n| {
            let t = n as f32 / 40.0;
            let p: V3 = std::array::from_fn(|c| mix(eye[c], [at[0], at[1], high + 0.15][c], t));
            ground.crown([p[0], p[1]], 0.03) < p[2]
        });
        if sees {
            let around = (0..6).map(|n| (n as f32 * TAU / 6.0).sin_cos()).map(|(s, c)| ground.crown([at[0] + 0.3 * c, at[1] + 0.3 * s], 0.03)).sum::<f32>() / 6.0;
            all.push(((high - around).min(0.6), [at[0], at[1], high]));
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut found: Vec<V3> = Vec::new();
    for (_, at) in all {
        if found.len() < 6 && found.iter().all(|p| (p[0] - at[0]).hypot(p[1] - at[1]) > 0.42) {
            found.push(at);
        }
    }
    found
}

impl Herd {
    pub(super) fn new(ground: &Ground, eye: V3) -> Self {
        let mut dice = Dice::new(411);
        let mut coat = 0;
        let homes = HOMES
            .iter()
            .map(|(home, reach, many)| {
                let places = perches(ground, eye, *home, *reach);
                let horses = (0..(*many).min(places.len()))
                    .map(|n| {
                        // One facing left and one right, and each with a coat
                        // of its own: dwellers.frag has four.
                        let turn = PI * (n % 2) as f32 + dice.about(0.6);
                        coat += 1;
                        Horse {
                            size: dice.between(0.40, 0.52),
                            own: (coat % 4) as f32 * 0.25 + dice.between(0.02, 0.22),
                            perch: n,
                            way: None,
                            on: 0.0,
                            pace: 0.0,
                            left: dice.between(12.0, 50.0),
                            at: places[n],
                            turn,
                            looks: turn,
                            leans: 0.0,
                            dice: Dice::new((dice.roll() * 1e6) as u32),
                        }
                    })
                    .collect();
                (places, horses)
            })
            .collect();
        Self { homes, secs: 0.0, owed: 0.0 }
    }

    pub(super) fn go_on(&mut self, ground: &Ground, secs: f32) {
        self.owed += secs;
        while self.owed >= STEP {
            self.owed -= STEP;
            self.secs += STEP;
            for (places, horses) in &mut self.homes {
                for n in 0..horses.len() {
                    let taken: Vec<usize> = horses.iter().map(|h| h.perch).collect();
                    horses[n].go_on(ground, places, &taken);
                }
            }
        }
    }

    /// Where each of them is, as guests.rs has it for all.
    pub(super) fn places(&self, mut put: impl FnMut(V3, f32, f32, f32, f32, f32)) {
        for one in self.homes.iter().flat_map(|(_, horses)| horses) {
            let (t, own) = (self.secs + self.owed, TAU * one.own);
            // Holding on it goes to and fro with the water, about its tail.
            let sways = 0.13 * (0.62 * t + own).sin() + 0.05 * (1.37 * t + 2.0 * own).sin();
            put(one.at, one.turn + 0.10 * (0.41 * t + own).sin(), one.size, own + 9.0 * one.own, -one.leans - sways, one.own);
        }
    }
}

impl Horse {
    fn go_on(&mut self, ground: &Ground, places: &[V3], taken: &[usize]) {
        let by = STEP;
        let mut leans = 0.0;
        if let Some(way) = &self.way {
            let left = way.long() - self.on;
            let wish = 0.15 * step(-0.05, 0.25, self.on) * (0.15 + 0.85 * step(0.0, 0.30, left));
            self.pace += (wish - self.pace) * by * 1.5;
            self.on += self.pace * by;
            self.at = way.at(self.on);
            let goes = way.way(self.on);
            if goes[0].hypot(goes[1]) > 0.5 {
                self.looks = goes[1].atan2(goes[0]);
            }
            leans = 0.30 * step(0.02, 0.12, self.pace);
            if left < 0.004 {
                (self.way, self.pace) = (None, 0.0);
                self.left = self.dice.between(22.0, 70.0);
            }
        } else {
            self.left -= by;
            // It turns to look at something else.
            if self.dice.roll() < by * 0.06 {
                self.looks = self.turn + self.dice.about(1.3);
            }
            if self.left <= 0.0 {
                self.left = 8.0;
                let free: Vec<usize> = (0..places.len()).filter(|n| !taken.contains(n)).collect();
                if !free.is_empty() {
                    let to = free[(self.dice.roll() * free.len() as f32) as usize % free.len()];
                    // Up, over what is between them, and down on it.
                    let (a, b) = (self.at, places[to]);
                    let over = |t: f32| {
                        let at = [mix(a[0], b[0], t), mix(a[1], b[1], t)];
                        [at[0], at[1], ground.crown(at, 0.20).max(mix(a[2], b[2], t)) + 0.14]
                    };
                    let up = |p: V3| add(p, [0.0, 0.0, 0.10]);
                    let mut way = vec![a, up(a)];
                    way.extend((1..8).map(|n| over(n as f32 / 8.0)));
                    way.extend([up(b), b]);
                    self.way = Some(Track::new(&way, |p| p));
                    (self.perch, self.on) = (to, 0.0);
                }
            }
        }
        self.leans += (leans - self.leans) * by * 1.2;
        let off = (self.looks - self.turn + PI).rem_euclid(TAU) - PI;
        self.turn += (0.9 * off).clamp(-0.55, 0.55) * by;
    }
}

/// Down its back from the neck to the end of its tail: how far forward, how
/// high, and how thick it is there.
const SPINE: [[f32; 3]; 22] = [
    [-0.030, 0.925, 0.030], [-0.072, 0.880, 0.043], [-0.088, 0.815, 0.050], [-0.075, 0.740, 0.063], [-0.045, 0.660, 0.080], [-0.020, 0.585, 0.086],
    [-0.012, 0.515, 0.076], [-0.022, 0.450, 0.056], [-0.045, 0.385, 0.041], [-0.068, 0.315, 0.034], [-0.080, 0.240, 0.029], [-0.074, 0.165, 0.025],
    [-0.048, 0.098, 0.022], [-0.002, 0.056, 0.0195], [0.055, 0.050, 0.0175], [0.100, 0.082, 0.0155], [0.108, 0.130, 0.0135], [0.078, 0.160, 0.0115],
    [0.040, 0.150, 0.0095], [0.026, 0.118, 0.0080], [0.046, 0.096, 0.0062], [0.066, 0.108, 0.0035],
];

/// The middle of the roll of its tail, where it holds on.
const HOLD: [f32; 2] = [0.050, 0.098];

/// So many bony rings it has.
const RINGS: f32 = 46.0;

/// A sea horse that looks toward +x, 1 high, with the place it holds on by in
/// the middle of all.
pub(super) fn seahorse(grain: usize) -> Shape {
    let mut shape = Shape::default();
    let last = (SPINE.len() - 1) as f32;
    let spine = |t: f32| -> [f32; 3] {
        let u = (t.clamp(0.0, 1.0) * last).min(last - 1e-3);
        let (i, t) = (u as usize, u.fract());
        let p = |k: isize| SPINE[(i as isize + k).clamp(0, SPINE.len() as isize - 1) as usize];
        std::array::from_fn(|c| {
            let (a, b, d, e) = (p(-1)[c], p(0)[c], p(1)[c], p(2)[c]);
            b + 0.5 * t * (d - a + t * (2.0 * a - 5.0 * b + 4.0 * d - e + t * (3.0 * (b - d) + e - a)))
        })
    };
    let place = |x: f32, y: f32, z: f32| -> V3 { [x - HOLD[0], y, z - HOLD[1]] };
    // Forward and up, across the way the spine runs there.
    let front = |t: f32| {
        let (a, b) = (spine(t - 0.004), spine(t + 0.004));
        let way = unit([b[0] - a[0], 0.0, b[1] - a[1]]);
        [-way[2], way[0]]
    };
    shape.loft(
        (150 * grain, 16 * grain),
        |t, a| {
            let ([x, z, r], [fx, fz], (sin, cos)) = (spine(t), front(t), a.sin_cos());
            // Rings of bone, with a knob where a ridge runs over each.
            let ring = (0.5 + 0.5 * (TAU * RINGS * t).cos()).powi(2);
            let ridge = (0.5 + 0.5 * (4.0 * a).cos()).powi(3);
            let r = r * (0.95 + 0.07 * ring + 0.13 * ring * ridge) * step(0.0, 0.006, t.min(1.0 - t)).max(0.02);
            place(x + fx * r * cos, 0.80 * r * sin, z + fz * r * cos)
        },
        |t, a| [BODY, t, 0.5 + 0.5 * (TAU * RINGS * t).cos(), a.cos()],
    );
    // Its head, like a horse's, with a long pipe of a mouth.
    const HEAD: &Curve = &[(0.0, 0.004), (0.06, 0.034), (0.18, 0.055), (0.32, 0.055), (0.44, 0.040), (0.53, 0.025), (0.62, 0.0195), (0.84, 0.0180), (0.95, 0.0225), (1.0, 0.012)];
    let (from, way) = ([-0.062, 0.946], [0.968_f32, -0.250_f32]);
    let head = |s: f32, up: f32, y: f32| place(from[0] + 0.285 * s * way[0] - way[1] * up, y, from[1] + 0.285 * s * way[1] + way[0] * up);
    shape.loft(
        (34 * grain, 14 * grain),
        |s, a| {
            let (r, (sin, cos)) = (on(HEAD, s), a.sin_cos());
            head(s, r * cos * (1.0 - 0.10 * step(0.2, 0.5, s)), 0.78 * r * sin)
        },
        |s, a| [LIMB, s, 0.5, a.cos()],
    );
    // Its crown, and a thorn over each eye.
    for (s, out, y, high, r) in [(0.10, -0.020, 0.0, 0.050, 0.010), (0.16, 0.004, 0.013, 0.044, 0.008), (0.16, 0.004, -0.013, 0.044, 0.008), (0.22, 0.022, 0.0, 0.034, 0.008), (0.30, 0.012, 0.030, 0.020, 0.006), (0.30, 0.012, -0.030, 0.020, 0.006)] {
        let foot = head(s, on(HEAD, s) * 0.75, y);
        let tip = add(foot, times(unit([out, 1.6 * y, 0.05]), high));
        let path: Vec<V3> = (0..=4 * grain).map(|k| add(foot, times(sub(tip, foot), k as f32 / (4 * grain) as f32))).collect();
        let radii: Vec<f32> = (0..=4 * grain).map(|k| r * mix(1.0, 0.35, k as f32 / (4 * grain) as f32)).collect();
        shape.tube(&path, &radii, 6 * grain, |t| [LIMB, 0.10, t, 1.0]);
    }
    for side in [1.0_f32, -1.0] {
        let (middle, r) = (head(0.30, 0.008, side * 0.036), 0.0175);
        let ball = Shape::sheet(10 * grain + 1, 6 * grain + 1, |s, k| {
            let ((sin, cos), (deep, wide)) = ((TAU * s).sin_cos(), (k * PI * 0.5).sin_cos());
            let n = [cos * deep, side * wide, sin * deep];
            (add(middle, times(n, r)), n, [EYE, 0.0, side, deep])
        });
        shape.put(&ball, [0.0; 3], 0.0, 1.0);
        // The small fin behind its cheek.
        let fin = Shape::sheet(3 * grain + 1, 8 * grain + 1, |out, s| {
            let a = mix(-0.9, 0.9, s);
            let far = out * (0.050 - 0.012 * a * a);
            (place(-0.060 - far * a.cos() * 0.86, side * (0.036 + 0.45 * far), 0.876 + far * a.sin()), [0.4 * side, side, 0.0], [FIN, s, side, out])
        });
        shape.put(&fin, [0.0; 3], 0.0, 1.0);
    }
    // The one on its back, which drives it.
    let fin = Shape::sheet(4 * grain + 1, 22 * grain + 1, |out, s| {
        let t = mix(0.235, 0.345, s);
        let ([x, z, r], [fx, fz]) = (spine(t), front(t));
        let far = 0.9 * r + 0.082 * out * (PI * mix(0.12, 0.95, s)).sin().max(0.0).sqrt();
        (place(x - fx * far, 0.0, z - fz * far - 0.012 * out), [0.0, 1.0, 0.0], [FIN, s, 0.0, out])
    });
    shape.put(&fin, [0.0; 3], 0.0, 1.0);
    shape
}

#[cfg(test)]
mod tests {
    use super::super::shape::{dot, POINT};
    use super::super::ultra::grounds;
    use super::*;

    #[test]
    fn a_sea_horse_is_whole_and_stands_over_its_tail() {
        let shape = seahorse(1);
        assert!(shape.order.iter().all(|i| (*i as usize) < shape.len()) && shape.points.iter().all(|v| v.is_finite()));
        let points = shape.points.as_chunks::<POINT>().0;
        assert!(points.iter().all(|p| (dot([p[3], p[4], p[5]], [p[3], p[4], p[5]]) - 1.0).abs() < 0.3), "a face");
        let (low, high) = points.iter().fold((9.0_f32, -9.0_f32), |(l, h), p| (l.min(p[2]), h.max(p[2])));
        assert!((-0.12..-0.03).contains(&low) && (0.85..1.0).contains(&high), "{low} {high}");
    }

    #[test]
    fn they_hold_on_and_drift_from_coral_to_coral() {
        for ground in grounds() {
            let mut herd = Herd::new(ground, [0.0, 0.0, -6.9]);
            for ((places, horses), (_, _, many)) in herd.homes.iter().zip(HOMES) {
                assert!(horses.len() == many && places.len() > many, "{places:?}");
            }
            let mut went = 0;
            for _ in 0..60 * 300 {
                let was: Vec<_> = herd.homes.iter().flat_map(|h| h.1.iter().map(|h| (h.at, h.turn, h.way.is_some()))).collect();
                herd.go_on(ground, STEP);
                for (one, (at, turn, on)) in herd.homes.iter().flat_map(|h| &h.1).zip(was) {
                    let d = sub(one.at, at);
                    assert!(dot(d, d).sqrt() / STEP < 0.25 && (one.turn - turn).abs() / STEP < 0.6, "{d:?}");
                    // Never down into a coral.
                    assert!(one.at[2] > ground.crown([one.at[0], one.at[1]], 0.0) - 0.06, "{:?}", one.at);
                    went += usize::from(on && one.way.is_none());
                }
            }
            assert!(went > 5, "{went}");
        }
    }
}
