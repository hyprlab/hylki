//! A bird's wings when they are not shut: an upper arm, a forearm and a hand,
//! and on them each long feather by itself with the small ones over its root.
//! The three bones fold like a Z, as they do in life, and the feathers close
//! over one another as a fan does. In flight the hand gives way on the way up
//! and trails, and every feather is a little later than the one within it.

use super::birds::{frame, mirrored, packed, paint, Kind, Tract, DOWN, VANE};
use super::conifers::what;
use super::joints::Stance;
use super::shape::{add, cross, mix, on, step, times, unit, Dice, Shape, V3};

/// How many bones a wing has, how many long feathers its arm and its hand
/// carry, and how many pieces that makes.
const BONES: usize = 3;
const ARMS: usize = 10;
const HANDS: usize = 10;
pub(super) const PIECES: usize = BONES + ARMS + HANDS;

/// How a wing is held: how far the arm is raised, how much further the hand,
/// how far that is swept back, how far the feathers' ends stand up behind,
/// how unlike the two wings are, and how far they are shut.
pub(super) const NUMBERS: usize = 6;
pub(super) const SHUT: [f32; NUMBERS] = [0.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// How long the bones are, and the feathers: those of the arm, the hand's
/// first and its longest; and half as wide as those of the arm and the hand
/// are.
struct Size {
    bones: [f32; BONES],
    arm: f32,
    hand: [f32; 2],
    wide: [f32; 2],
}

fn size(kind: Kind) -> Size {
    match kind {
        Kind::Cardinal | Kind::Hen => Size { bones: [0.019, 0.024, 0.019], arm: 0.053, hand: [0.057, 0.071], wide: [0.0072, 0.0064] },
        Kind::Dove => Size { bones: [0.031, 0.042, 0.030], arm: 0.066, hand: [0.074, 0.112], wide: [0.0096, 0.0082] },
        Kind::Owl => Size { bones: [0.078, 0.100, 0.066], arm: 0.170, hand: [0.185, 0.240], wide: [0.0270, 0.0240] },
    }
}

/// How far out along the wing a long feather is rooted: up to 1 on the upper
/// arm, to 2 on the forearm, to 3 on the hand.
fn root(n: usize) -> f32 {
    if n < 3 { 0.35 + 0.30 * n as f32 } else if n < ARMS { 1.02 + 0.93 * (n - 3) as f32 / (ARMS - 4) as f32 } else { 2.0 + (n - ARMS) as f32 / (HANDS - 1) as f32 }
}

fn long(s: &Size, n: usize) -> f32 {
    if n < ARMS {
        return s.arm * mix(0.86, 1.0, step(0.0, 3.0, n as f32));
    }
    let f = (n - ARMS) as f32 / (HANDS - 1) as f32;
    // The outermost is not the longest, or the wing would end in a point.
    mix(s.hand[0], s.hand[1], step(0.0, 0.85, f)) * mix(1.0, 0.90, step(0.80, 1.0, f))
}

// ---- What it is made of ----

/// A feather along x, its upper side toward z. It is bowed down and, by
/// `back`, to one side.
struct Plume {
    from: V3,
    long: f32,
    wide: f32,
    /// How far it points aside, and how far it is bowed.
    aside: f32,
    back: f32,
    droops: f32,
    kind: f32,
    color: V3,
    /// Another color it has: in bars this far apart, and at its end.
    other: V3,
    apart: f32,
}

fn plume(shape: &mut Shape, p: &Plume) {
    const LONG: [(f32, f32); 8] = [(0.0, 0.35), (0.15, 0.80), (0.35, 1.0), (0.55, 1.0), (0.74, 0.88), (0.88, 0.62), (0.96, 0.34), (1.0, 0.06)];
    const SOFT: [(f32, f32); 5] = [(0.0, 0.45), (0.35, 0.95), (0.68, 0.95), (0.90, 0.58), (1.0, 0.10)];
    let mut rows: Vec<(f32, f32, f32)> = if p.kind == VANE { &LONG[..] } else { &SOFT }.iter().map(|&(t, w)| (t, w, 0.0)).collect();
    if p.kind == VANE && p.apart > 0.0 {
        // Their ends are round, and there are two rows at each edge of a bar.
        const ROUND: [(f32, f32); 8] = [(0.0, 0.35), (0.15, 0.80), (0.35, 1.0), (0.55, 1.0), (0.74, 0.95), (0.88, 0.82), (0.96, 0.60), (1.0, 0.28)];
        rows = ROUND.map(|(t, w)| (t, w, 0.0)).into();
        let wide = |t: f32| on(&ROUND, t);
        let (apart, soft) = (p.apart / p.long, 0.0014 / p.long);
        for n in 0..7 {
            let (from, to) = ((n as f32 + 0.75) * apart, (n as f32 + 1.08) * apart);
            if to < 0.98 {
                rows.retain(|(t, ..)| *t < from - soft || *t > to + soft);
                rows.extend([(from - soft, 0.0), (from + soft, 1.0), (to - soft, 1.0), (to + soft, 0.0)].map(|(t, much)| (t, wide(t), much)));
            }
        }
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    let first = shape.len() as u32;
    for &(t, w, much) in &rows {
        let much = if p.apart > 0.0 { much.max(0.8 * step(0.80, 1.0, t)) } else { 0.0 };
        for v in [-1.0_f32, -0.15, 1.0] {
            // A spot at the end of a small one is on its outer side.
            let much = if p.kind == VANE || v < 0.0 { much } else { 0.15 * much };
            let color = packed([0, 1, 2].map(|c| mix(p.color[c], p.other[c], much)));
            // Narrower on the side that meets the air.
            let across = v * w * p.wide * if p.kind == VANE && v < 0.0 { 0.72 } else { 1.0 };
            let arch = 0.22 * p.wide * w * v * v;
            let at = [p.long * t, p.aside * p.long * t + p.back * p.long * t * t + across, -p.droops * p.long * t * t - arch];
            let n = unit([0.25 * t * p.droops, 0.45 * v, 1.0]);
            shape.point(add(p.from, at), n, [what(p.kind, 0.95 * mix(0.55, 1.0, t)), v, color, t]);
        }
    }
    for j in 0..rows.len() as u32 - 1 {
        for k in 0..2 {
            let a = first + j * 3 + k;
            shape.quad(a, a + 1, a + 4, a + 3);
        }
    }
}

/// The colors of one of the small feathers, above or below, and whether its
/// end has the second one, as `many` of an owl's do.
fn cover(kind: Kind, luck: f32, over: f32, many: f32) -> (V3, V3, f32) {
    let color = paint(kind, Tract::Cover, luck);
    match (kind, over > 0.0) {
        (Kind::Owl, true) => (color, [0.620, 0.560, 0.470], f32::from(luck < many)),
        (Kind::Owl, false) => (paint(kind, Tract::Body, luck), color, 0.0),
        (_, true) => (color, color, 0.0),
        _ => (times(color, 1.18), color, 0.0),
    }
}

/// A bone in its flesh and its feathers, along x: how thick it is at both
/// ends, from front to back and from above to below.
fn bone(kind: Kind, dice: &mut Dice, long: f32, (from, to): (f32, f32)) -> Shape {
    let mut shape = Shape::default();
    let skin = packed(times(paint(kind, Tract::Cover, 0.5), 0.8));
    let at = |t: f32, a: f32| {
        let r = mix(from, to, t) * (1.0 - (2.0 * t - 1.0).abs().powi(6)).max(0.0).sqrt();
        [long * mix(-0.10, 1.10, t), r * a.cos(), 0.42 * r * a.sin()]
    };
    shape.loft((8, 10), at, |t, _| [what(DOWN, 0.9), 0.5, skin, t]);
    // Small feathers over it, from its front edge back.
    let many = 9;
    for n in 0..many {
        for (over, at_) in [(1.0_f32, 0.75_f32), (1.0, 0.15), (-1.0, 0.75), (-1.0, 0.15)] {
            let r = mix(from, to, n as f32 / many as f32);
            let from = [long * (n as f32 + 0.5) / many as f32, -at_ * r, over * (0.42 * r * (1.0 - at_ * at_).sqrt() + 0.0004)];
            let (color, other, apart) = cover(kind, dice.roll(), over, 0.45);
            // They point back across it.
            let first = shape.len();
            plume(&mut shape, &Plume { from: [0.0; 3], long: r * 1.9, wide: long / many as f32 * 1.15, aside: 0.0, back: 0.0, droops: 0.10 * over, kind: DOWN, color, other, apart });
            for p in shape.points.as_chunks_mut::<{ super::shape::POINT }>().0.iter_mut().skip(first) {
                let (x, y) = (p[0], p[1]);
                (p[0], p[1], p[2]) = (from[0] + 0.25 * x - y, from[1] + x, from[2] + p[2]);
                let (x, y) = (p[3], p[4]);
                (p[3], p[4], p[5]) = (-y, x, p[5] * over);
            }
        }
    }
    shape
}

/// The left wing's pieces and then the right one's: the bones, and then each
/// long feather with those over its root, from the body out.
pub(super) fn build(kind: Kind, dice: &mut Dice) -> Vec<Shape> {
    let s = size(kind);
    let thick = s.wide[0];
    let mut left = vec![bone(kind, dice, s.bones[0], (1.05 * thick, 0.95 * thick)), bone(kind, dice, s.bones[1], (0.95 * thick, 0.74 * thick)), bone(kind, dice, s.bones[2], (0.72 * thick, 0.34 * thick))];
    for n in 0..ARMS + HANDS {
        let mut shape = Shape::default();
        let (long, hand) = (long(&s, n), n >= ARMS);
        let f = if hand { (n - ARMS) as f32 / (HANDS - 1) as f32 } else { 0.0 };
        let wide = if hand { s.wide[1] * mix(1.08, 0.86, f) } else { s.wide[0] };
        let color = paint(kind, Tract::Flight, 0.35 + 0.3 * dice.roll());
        let droops = if hand { mix(0.05, 0.03, f) } else { 0.09 };
        // An owl's are barred across.
        let (other, apart) = if kind == Kind::Owl { ([0.440, 0.345, 0.235], 0.031) } else { (color, 0.0) };
        plume(&mut shape, &Plume { from: [0.0; 3], long, wide, aside: 0.0, back: if hand { mix(0.02, 0.09, f) } else { 0.03 }, droops, kind: VANE, color, other, apart });
        // The rows over its root, above and below, bent as it is, or they
        // would come through it.
        for (row, much) in [0.50_f32, 0.34, 0.23].into_iter().enumerate() {
            let much = much * if hand { mix(1.0, 0.62, f) } else { 1.0 };
            for over in [1.0_f32, -1.0] {
                let (color, other, apart) = cover(kind, dice.roll(), over, 0.55);
                let from = [-0.03 * long, wide * dice.about(0.10), over * thick * (0.05 + 0.055 * row as f32)];
                plume(&mut shape, &Plume { from, long: long * much, wide: wide * 1.04, aside: dice.about(0.03), back: 0.03, droops: droops * much, kind: DOWN, color, other, apart });
            }
        }
        left.push(shape);
    }
    let right: Vec<Shape> = left.iter().map(mirrored).collect();
    left.extend(right);
    left
}

// ---- How it is held ----

/// Where each piece of the left wing is, from the shoulder: ahead, to the
/// left and up.
fn left(kind: Kind, [lift, hand, sweep, twist, folds]: [f32; 5]) -> [Stance; PIECES] {
    let s = size(kind);
    let k = folds.clamp(0.0, 1.0);
    // It is drawn in first and then laid down along the side.
    let (draws, lies) = (mix(k, step(0.0, 1.0, k), 0.35), step(0.32, 1.0, k));
    // Which way each bone goes, from straight out toward the back.
    let ways = [mix(0.24, 1.60, draws), mix(-0.16, -1.28, draws) + 0.25 * sweep, mix(0.08, 1.50, draws) + sweep * (1.0 - draws)];
    // How far up it goes there: the further out, the more it has of the hand.
    let raised = |s: f32| mix(lift + hand * (0.18 * step(0.0, 2.0, s) + 0.82 * step(1.4, 2.9, s)), -1.12, lies);
    // It lies closer to the body behind.
    let toe = Stance::turned([0.0; 3], 0.20 * lies, 0.0, 0.0);
    // Out along the wing and off its upper side at some place.
    let frame = |s: f32| {
        let (sin, cos) = raised(s).sin_cos();
        ([0.0, cos, sin], [0.0, -sin, cos])
    };
    let along = |s: f32, way: f32, tilt: f32| {
        let (out, up) = frame(s);
        let (st, ct) = tilt.sin_cos();
        let back = add([-ct, 0.0, 0.0], times(up, st));
        let (sw, cw) = way.sin_cos();
        (unit(add(times(out, cw), times(back, sw))), unit(cross(out, back)))
    };
    // From the shoulder out in small steps, so that it is bowed and has no
    // corner where the hand starts.
    const FINE: usize = 6;
    let mut line = [[0.0_f32; 3]; BONES * FINE + 1];
    for n in 0..BONES * FINE {
        let b = n / FINE;
        let (way, _) = along((n as f32 + 0.5) / FINE as f32, ways[b], 0.0);
        line[n + 1] = add(line[n], times(way, s.bones[b] / FINE as f32));
    }
    let on = |s: f32| {
        let n = (s * FINE as f32).clamp(0.0, (BONES * FINE) as f32 - 0.001);
        let f = n.fract();
        let (a, b) = (line[n as usize], line[n as usize + 1]);
        [0, 1, 2].map(|c| mix(a[c], b[c], f))
    };
    std::array::from_fn(|n| {
        let one = if n < BONES {
            let (a, b) = (on(n as f32), on(n as f32 + 1.0));
            let (_, up) = frame(n as f32 + 0.5);
            Stance::along(a, unit([b[0] - a[0], b[1] - a[1], b[2] - a[2]]), up)
        } else {
            let n = n - BONES;
            let s_ = root(n);
            // Spread, they go from a little inward round to nearly straight
            // out; shut, they lie side by side.
            let open = if n < ARMS { mix(1.80, 1.42, n as f32 / (ARMS - 1) as f32) } else { mix(1.33, 0.16, ((n - ARMS) as f32 / (HANDS - 1) as f32).powf(0.9)) + 0.9 * sweep };
            let shut = mix(1.70, 1.50, n as f32 / (ARMS + HANDS - 1) as f32);
            // The hand's fan closes sooner than the arm is drawn in.
            let closes = if n < ARMS { draws } else { step(0.0, 0.80, k) };
            let tilt = twist * mix(0.5, 1.0, s_ / 3.0) * (1.0 - lies);
            let (way, up) = along(s_, mix(open, shut, closes), tilt);
            // Each lies over the next one out.
            let over = (ARMS + HANDS - n) as f32 * s.wide[0] * mix(0.012, 0.018, draws);
            Stance::along(add(on(s_), times(up, over)), way, up)
        };
        toe.then(one)
    })
}

/// Where each piece of both wings is, on a body that is turned as `torso` is.
/// How far that is raised is `pitch`.
pub(super) fn held(kind: Kind, torso: &Stance, pitch: f32, [lift, hand, sweep, twist, uneven, folds]: [f32; NUMBERS]) -> Vec<Stance> {
    let f = frame(kind);
    let shoulder = f.shoulder;
    // They lie along the way it flies and not along its back. When it stands
    // up to brake they beat forward and back.
    let lies = step(0.30, 1.0, folds);
    let level = -pitch * mix(0.75, 0.42, step(0.35, 1.05, pitch)) * (1.0 - lies);
    [1.0_f32, -1.0]
        .into_iter()
        .flat_map(|side| {
            let own = side * uneven;
            let folds = (folds + own * 2.0 * folds * (1.0 - folds)).clamp(0.0, 1.0);
            // Shut, its wrist goes in under the feathers of the breast.
            let tucks = step(0.55, 0.97, folds);
            let at = [shoulder[0] - 0.09 * f.span * tucks, side * shoulder[1] * (1.0 - 0.34 * tucks), shoulder[2]];
            let base = torso.then(Stance::turned(at, 0.0, level, 0.0));
            left(kind, [lift + 0.6 * own, hand, sweep, twist, folds]).map(|one| {
                // The right one is the left one's mirror image, and so are its
                // shapes.
                let m = |v: V3| [v[0], side * v[1], v[2]];
                base.then(Stance { axes: [m(one.axes[0]), times(m(one.axes[1]), side), m(one.axes[2])], at: m(one.at) })
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::shape::{dot, sub};
    use super::*;

    fn far(a: V3, b: V3) -> f32 {
        dot(sub(a, b), sub(a, b)).sqrt()
    }

    #[test]
    fn a_wing_is_drawn_in_and_not_torn() {
        for kind in Kind::ALL {
            let s = size(kind);
            let all: f32 = s.bones.iter().sum::<f32>() + s.hand[1];
            let mut last: Option<[Stance; PIECES]> = None;
            for n in 0..=100 {
                let now = left(kind, [0.6 - 0.8 * n as f32 / 100.0, -0.4, 0.1, 0.2, n as f32 / 100.0]);
                // Neighbours stay together, and nothing leaps.
                for two in now[BONES..].windows(2) {
                    assert!(two[0].is_upright() && far(two[0].at, two[1].at) < 0.6 * s.bones[0].max(s.wide[0]), "{kind:?} {n}");
                }
                if let Some(was) = last {
                    for (a, b) in was.iter().zip(&now) {
                        assert!(far(a.place([0.1 * all, 0.0, 0.0]), b.place([0.1 * all, 0.0, 0.0])) < 0.05 * all, "{kind:?} {n}");
                    }
                }
                last = Some(now);
            }
            let tip = |folds: f32| left(kind, [0.0, 0.0, 0.0, 0.0, folds])[PIECES - 3].place([s.hand[1], 0.0, 0.0]);
            // Out to the side when it is spread, and back along it when shut.
            assert!(tip(0.0)[1] > 0.75 * all && tip(1.0)[1].abs() < 0.25 * all && tip(1.0)[0] < -0.4 * all, "{kind:?} {:?} {:?}", tip(0.0), tip(1.0));
        }
    }

    #[test]
    fn the_right_wing_is_the_left_ones_mirror() {
        let torso = Stance::turned([0.0; 3], 0.0, 0.4, 0.0);
        let both = held(Kind::Dove, &torso, 0.4, [0.5, -0.3, 0.1, 0.2, 0.0, 0.3]);
        for (a, b) in both[..PIECES].iter().zip(&both[PIECES..]) {
            assert!(b.is_upright());
            let (p, q) = (a.place([0.03, 0.01, 0.005]), b.place([0.03, -0.01, 0.005]));
            assert!(far([p[0], -p[1], p[2]], q) < 1e-6, "{p:?} {q:?}");
        }
    }
}
