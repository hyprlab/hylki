//! Twigs with all their needles, drawn once from above on sheets that the
//! boughs are then cut out of.

use super::super::shape::{mix, Dice};

/// Points of a sheet, a side.
pub(super) const SIDE: usize = 1024;
/// How long the twig on it is, and half of how wide, in meters.
pub(super) const LONG: f32 = 0.52;
pub(super) const HALF: f32 = 0.21;
/// The sheet with a pine's tuft, after two of a spruce.
pub(super) const TUFT: f32 = 2.0;

/// How far the side twigs reach at `t` along it, of `HALF`.
pub(super) fn reaches(t: f32) -> f32 {
    (0.96 * (1.0 - t).max(0.0).powf(0.62) * ((t + 0.10) / 0.22).min(1.0) + 0.09).min(1.0)
}

/// A sheet being drawn on: how light, how it leans both ways, and how much
/// of each point is covered.
struct Sheet {
    light: Vec<f32>,
    lean: Vec<[f32; 2]>,
    high: Vec<f32>,
    there: Vec<f32>,
}

impl Sheet {
    fn new() -> Self {
        let n = SIDE * SIDE;
        Self { light: vec![0.0; n], lean: vec![[0.0; 2]; n], high: vec![-1.0; n], there: vec![0.0; n] }
    }

    /// A round stroke from `a` to `b`, in meters across and along, as thick
    /// as `r` says at both ends; `up` is how high it lies and climbs.
    fn stroke(&mut self, a: [f32; 2], b: [f32; 2], r: [f32; 2], up: [f32; 2], light: f32) {
        const M: f32 = 3.0;
        let (px, py) = (SIDE as f32 / (2.0 * HALF), SIDE as f32 / LONG);
        let to = |p: [f32; 2]| [(p[0] + HALF) * px, p[1] * py];
        let (s, e) = (to(a), to(b));
        let wide = r[0].max(r[1]);
        let low = [s[0].min(e[0]) - wide * px - 2.0, s[1].min(e[1]) - wide * py - 2.0];
        let high = [s[0].max(e[0]) + wide * px + 2.0, s[1].max(e[1]) + wide * py + 2.0];
        let way = [b[0] - a[0], b[1] - a[1]];
        let long = way[0].hypot(way[1]).max(1e-6);
        let (from, last) = (|v: f32| v.max(M) as usize, |v: f32| (v.max(0.0) as usize).min(SIDE - 1 - M as usize));
        for y in from(low[1])..=last(high[1]) {
            for x in from(low[0])..=last(high[0]) {
                let p = [(x as f32 + 0.5) / px - HALF, (y as f32 + 0.5) / py];
                let d = [p[0] - a[0], p[1] - a[1]];
                let t = ((d[0] * way[0] + d[1] * way[1]) / (long * long)).clamp(0.0, 1.0);
                let off = [d[0] - way[0] * t, d[1] - way[1] * t];
                let far = off[0].hypot(off[1]);
                let r = mix(r[0], r[1], t);
                let cover = ((r - far) * px + 0.5).clamp(0.0, 1.0);
                if cover <= 0.0 {
                    continue;
                }
                let n = y * SIDE + x;
                self.there[n] = self.there[n].max(cover);
                let z = mix(up[0], up[1], t) + (r * r - far * far).max(0.0).sqrt();
                if z > self.high[n] && cover > 0.35 {
                    self.high[n] = z;
                    self.lean[n] = off.map(|c| (c / r.max(1e-5)).clamp(-1.0, 1.0));
                    self.light[n] = light * mix(0.72, 1.12, t);
                }
            }
        }
    }

    fn bytes(mut self) -> Vec<u8> {
        // What is not covered has the color of what is next to it, or the
        // smaller copies would have dark rims.
        for _ in 0..7 {
            let was: Vec<(f32, [f32; 2])> = self.light.iter().copied().zip(self.lean.iter().copied()).collect();
            for y in 1..SIDE - 1 {
                for x in 1..SIDE - 1 {
                    let n = y * SIDE + x;
                    if was[n].0 <= 0.0 {
                        if let Some(q) = [n - 1, n + 1, n - SIDE, n + SIDE].into_iter().find(|q| was[*q].0 > 0.0) {
                            (self.light[n], self.lean[n]) = was[q];
                        }
                    }
                }
            }
        }
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let mut out = Vec::with_capacity(4 * SIDE * SIDE);
        for n in 0..SIDE * SIDE {
            let light = if self.light[n] > 0.0 { self.light[n] } else { 0.40 };
            out.extend([byte(light), byte(0.5 + 0.5 * self.lean[n][0]), byte(0.5 + 0.5 * self.lean[n][1]), byte(self.there[n])]);
        }
        out
    }
}

/// Needles about a piece of twig from `a` to `b`, `long` each.
fn needles(sheet: &mut Sheet, dice: &mut Dice, a: [f32; 2], b: [f32; 2], up: f32, long: f32, apart: f32) {
    let way = [b[0] - a[0], b[1] - a[1]];
    let all = way[0].hypot(way[1]);
    let turn = way[0].atan2(way[1]);
    let many = (all / apart) as usize;
    for n in 0..many {
        let t = (n as f32 + dice.roll()) / many as f32;
        let from = [a[0] + way[0] * t, a[1] + way[1] * t];
        // All around the twig: those that point at the eye or away look short.
        let round = dice.roll() * std::f32::consts::TAU;
        let out = round.sin();
        let lean = turn + out * dice.between(0.70, 1.15);
        let l = long * dice.between(0.70, 1.10) * (0.45 + 0.55 * out.abs()) * (1.0 - 0.35 * t.powi(6));
        let to = [from[0] + l * lean.sin(), from[1] + l * lean.cos()];
        let rises = up + round.cos() * 0.006;
        // Few are as light as the others.
        let light = 0.42 + 0.20 * round.cos() + dice.about(0.13);
        sheet.stroke(from, to, [0.00085, 0.00045], [up, rises], light.clamp(0.24, 0.95));
    }
}

/// A spruce's twig: side twigs by turns, each a brush.
fn spruce(seed: u32) -> Vec<u8> {
    let (mut sheet, mut dice) = (Sheet::new(), Dice::new(seed));
    let mid = |t: f32| 0.010 * (t * 5.0 + seed as f32).sin() * t;
    let end = LONG * 0.955;
    let mut pieces: Vec<([f32; 2], [f32; 2], f32)> = Vec::new();
    let steps = 12;
    for i in 0..steps {
        let (t, u) = (i as f32 / steps as f32, (i + 1) as f32 / steps as f32);
        pieces.push(([mid(t), end * t], [mid(u), end * u], 0.010));
    }
    let many = 21;
    for n in 0..many {
        let t = 0.02 + 0.93 * (n as f32 + dice.roll() * 0.7) / many as f32;
        let side = if n % 2 == 0 { 1.0 } else { -1.0 };
        let l = (reaches(t) * HALF * 1.28 - 0.026).max(0.012) * dice.between(0.72, 1.04);
        let lean = side * dice.between(0.72, 0.98);
        let (from, up) = ([mid(t), end * t], dice.between(0.0, 0.008));
        let half = [from[0] + 0.55 * l * lean.sin(), from[1] + 0.55 * l * lean.cos()];
        let lean = lean * 0.84;
        let to = [half[0] + 0.45 * l * lean.sin(), half[1] + 0.45 * l * lean.cos()];
        pieces.push((from, half, up));
        pieces.push((half, to, up * 0.6));
        if l > 0.075 {
            for (s, side) in [(0.45, 1.0), (0.62, -1.0)] {
                let from = [from[0] + s * (to[0] - from[0]), from[1] + s * (to[1] - from[1])];
                let (l, lean) = (l * 0.36, lean + side * 0.75);
                pieces.push((from, [from[0] + l * lean.sin(), from[1] + l * lean.cos()], up * 0.5));
            }
        }
    }
    for (a, b, up) in &pieces {
        sheet.stroke(*a, *b, [0.0016, 0.0011], [*up; 2], 0.12);
    }
    for (a, b, up) in &pieces {
        needles(&mut sheet, &mut dice, *a, *b, *up, 0.0165, 0.00062);
    }
    sheet.bytes()
}

/// A pine's: long needles in a brush at the end of a bare twig.
fn tuft(seed: u32) -> Vec<u8> {
    let (mut sheet, mut dice) = (Sheet::new(), Dice::new(seed));
    let ends = [([0.0, 0.02], [0.004, 0.34], 0.0), ([0.0, 0.16], [0.085, 0.28], 0.002), ([0.0, 0.12], [-0.090, 0.25], 0.001), ([0.002, 0.24], [-0.045, 0.36], 0.003), ([0.002, 0.25], [0.055, 0.37], 0.004)];
    for (a, b, up) in ends {
        sheet.stroke(a, b, [0.0034, 0.0024], [up; 2], 0.12);
    }
    for (a, b, up) in ends {
        let from = [a[0] + 0.40 * (b[0] - a[0]), a[1] + 0.40 * (b[1] - a[1])];
        needles(&mut sheet, &mut dice, from, b, up, 0.088, 0.00090);
        needles(&mut sheet, &mut dice, [b[0] + 0.12 * (a[0] - b[0]), b[1] + 0.12 * (a[1] - b[1])], b, up + 0.004, 0.098, 0.00052);
    }
    sheet.bytes()
}

/// All of them, one after the other.
pub(super) fn sheets() -> Vec<u8> {
    std::thread::scope(|s| {
        let jobs = [s.spawn(|| spruce(3)), s.spawn(|| spruce(8)), s.spawn(|| tuft(5))];
        jobs.map(|j| j.join().expect("a sheet of twigs")).concat()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_needles_and_there_is_air() {
        let all = sheets();
        assert_eq!(all.len(), 3 * 4 * SIDE * SIDE);
        for one in all.chunks(4 * SIDE * SIDE) {
            let part = one.iter().skip(3).step_by(4).filter(|a| **a > 127).count() as f32 / (SIDE * SIDE) as f32;
            assert!((0.12..0.75).contains(&part), "{part}");
            // Nothing runs over the edge, where the sheet starts again.
            assert!((0..SIDE).all(|n| one[4 * n + 3] == 0 && one[4 * (n * SIDE) + 3] == 0));
        }
    }
}
