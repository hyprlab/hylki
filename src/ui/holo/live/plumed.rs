//! The mourning dove, the red cardinal and its brown hen, and the barred owl.
//! The body, neck and head of each are one skin with all their feathers, which
//! tools/gen-holo-dove.py, gen-holo-cardinal.py and gen-holo-owl.py built in
//! Blender after the measures of real birds, and which is bent here along the
//! neck. Wings, tail, crest and eyes are stiff. An owl has eyelids for a crest.

use std::sync::LazyLock;

use super::birds::{packed, Kind, CREST, DOWN, EYES, FOLDED, HEAD, NECK, NECKS, PARTS, TAIL, TORSO};
use super::conifers::what;
use super::joints::Stance;
use super::shape::{add, cross, dot, mix, step, sub, times, unit, Shape, V3};

/// Where the skin of each kind is.
const FILES: [(Kind, &[u8]); 4] = [
    (Kind::Cardinal, include_bytes!("../../../../data/holo/cardinal.mesh")),
    (Kind::Hen, include_bytes!("../../../../data/holo/hen.mesh")),
    (Kind::Dove, include_bytes!("../../../../data/holo/dove.mesh")),
    (Kind::Owl, include_bytes!("../../../../data/holo/owl.mesh")),
];

/// Which of them a kind has.
fn which(kind: Kind) -> usize {
    match kind {
        Kind::Cardinal => 0,
        Kind::Hen => 1,
        Kind::Dove => 2,
        Kind::Owl => 3,
    }
}

/// In how many places the skin is held along the neck, from the body to the
/// head.
pub(super) const HOLDS: usize = 11;

/// Where the neck leaves the body and which way, where it comes to the head,
/// in the head's own axes, and where the head is on the body.
#[derive(Clone, Copy, Debug)]
struct Joints {
    /// How far the back is raised as it was built, with the head level.
    leans: f32,
    /// How coarsely it was measured.
    coarse: f32,
    from: V3,
    leaves: V3,
    to: V3,
    comes: V3,
    head: V3,
}

/// The neck as it was built.
struct Rest {
    joints: Joints,
    held: [(Stance, f32); HOLDS],
}

static RESTS: LazyLock<[Rest; FILES.len()]> = LazyLock::new(|| {
    FILES.map(|(_, file)| {
        let joints = File(&file[4..]).joints().expect("a bird that was built in");
        let held = bow(&joints, &Stance::turned([0.0; 3], 0.0, 0.0, 0.0), &Stance::turned(joints.head, 0.0, -joints.leans, 0.0));
        Rest { joints, held }
    })
});

// ---- The neck ----

/// A turn as four numbers, which can be mixed.
fn turn_of(m: [V3; 3]) -> [f32; 4] {
    // m[c][r]: the columns are where the axes go.
    let (a, b, c) = (m[0][0], m[1][1], m[2][2]);
    let q = [1.0 + a + b + c, 1.0 + a - b - c, 1.0 - a + b - c, 1.0 - a - b + c];
    let most = (0..4).max_by(|x, y| q[*x].total_cmp(&q[*y])).unwrap_or(0);
    let s = 2.0 * q[most].max(1e-9).sqrt();
    let (x, y, z) = (m[1][2] - m[2][1], m[2][0] - m[0][2], m[0][1] - m[1][0]);
    let (xy, xz, yz) = (m[1][0] + m[0][1], m[2][0] + m[0][2], m[2][1] + m[1][2]);
    match most {
        0 => [0.25 * s, x / s, y / s, z / s],
        1 => [x / s, 0.25 * s, xy / s, xz / s],
        2 => [y / s, xy / s, 0.25 * s, yz / s],
        _ => [z / s, xz / s, yz / s, 0.25 * s],
    }
}

fn axes_of([w, x, y, z]: [f32; 4]) -> [V3; 3] {
    [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + w * z), 2.0 * (x * z - w * y)],
        [2.0 * (x * y - w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + w * x)],
        [2.0 * (x * z + w * y), 2.0 * (y * z - w * x), 1.0 - 2.0 * (x * x + y * y)],
    ]
}

/// `v` turned about `axis` by an angle.
fn about(v: V3, axis: V3, by: f32) -> V3 {
    let (s, c) = by.sin_cos();
    add(add(times(v, c), times(cross(axis, v), s)), times(axis, dot(axis, v) * (1.0 - c)))
}

/// The neck from the body to the head: how it is turned and where it is at
/// each place it is held, and how far it is drawn out there.
fn bow(j: &Joints, torso: &Stance, head: &Stance) -> [(Stance, f32); HOLDS] {
    let (a, b) = (torso.place(j.from), head.place(j.to));
    let (da, db) = (torso.way(j.leaves), head.way(j.comes));
    let far = sub(b, a);
    let pull = 0.9 * dot(far, far).sqrt() + 0.006;
    let (first, last) = (Stance::along(a, unit(da), torso.axes[2]), Stance::along(b, unit(db), sub(head.axes[2], times(head.axes[0], 0.8))));
    let (qa, mut qb) = (turn_of(first.axes), turn_of(last.axes));
    if qa.iter().zip(&qb).map(|(a, b)| a * b).sum::<f32>() < 0.0 {
        qb = qb.map(|v| -v);
    }
    std::array::from_fn(|n| {
        let t = n as f32 / (HOLDS - 1) as f32;
        let (t2, t3) = (t * t, t * t * t);
        let sum = |by: [f32; 4]| -> V3 { std::array::from_fn(|c| by[0] * a[c] + by[1] * pull * da[c] + by[2] * b[c] + by[3] * pull * db[c]) };
        let at = sum([2.0 * t3 - 3.0 * t2 + 1.0, t3 - 2.0 * t2 + t, 3.0 * t2 - 2.0 * t3, t3 - t2]);
        let goes = sum([6.0 * t2 - 6.0 * t, 3.0 * t2 - 4.0 * t + 1.0, 6.0 * t - 6.0 * t2, 3.0 * t2 - 2.0 * t]);
        let quick = dot(goes, goes).sqrt().max(1e-6);
        let goes = times(goes, 1.0 / quick);
        // What the head is turned further than the body is shared out.
        let q: [f32; 4] = std::array::from_fn(|c| mix(qa[c], qb[c], t));
        let long = q.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        let axes = axes_of(q.map(|v| v / long));
        // It follows the bow, but not at once: the breast is wide, and would
        // fold where it turned at its foot.
        let axis = cross(axes[0], goes);
        let sin = dot(axis, axis).sqrt();
        let by = sin.atan2(dot(axes[0], goes)) * step(0.0, 0.55, t);
        let axes = if sin > 1e-6 { axes.map(|v| about(v, times(axis, 1.0 / sin), by)) } else { axes };
        (Stance { axes, at }, quick)
    })
}

/// Where the skin goes from how it was built, at each place it is held.
pub(super) fn bent(kind: Kind, torso: &Stance, head: &Stance, fluff: f32) -> [Stance; HOLDS] {
    let rest = &RESTS[which(kind)];
    let now = bow(&rest.joints, torso, head);
    std::array::from_fn(|n| {
        let ((was, slow), (is, quick)) = (&rest.held[n], &now[n]);
        let long = (quick / slow).clamp(0.5, 2.2);
        // Thinner as it is drawn out, and wider with its feathers raised.
        let thick = long.powf(-0.35) * (1.0 + 0.08 * fluff * (1.0 - 0.6 * n as f32 / (HOLDS - 1) as f32));
        let by = [long, thick, thick];
        let axes = std::array::from_fn(|c| (0..3).fold([0.0; 3], |sum, i| add(sum, times(is.axes[i], by[i] * was.axes[i][c]))));
        let turned = Stance { axes, at: [0.0; 3] };
        Stance { at: sub(is.at, turned.way(was.at)), axes }
    })
}

/// The stiff pieces rays meet in place of the skin: which part each is, and
/// where it is held.
const PIECES: [(usize, usize); NECKS + 2] = [(TORSO, 0), (NECK, 2), (NECK + 1, 4), (NECK + 2, 6), (NECK + 3, 8), (HEAD, 10)];

/// Whether a part is only there for the rays.
pub(super) fn is_piece(part: usize) -> bool {
    PIECES.iter().any(|(p, _)| *p == part)
}

pub(super) fn pieces(held: &[Stance; HOLDS]) -> [(usize, Stance); PIECES.len()] {
    PIECES.map(|(part, n)| (part, held[n]))
}

// ---- The file ----

/// What is left of it to read.
struct File<'a>(&'a [u8]);

impl<'a> File<'a> {
    fn take<const N: usize>(&mut self) -> Option<&'a [u8; N]> {
        let (now, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(now)
    }

    fn many(&mut self) -> Option<u32> {
        self.take::<4>().map(|b| u32::from_le_bytes(*b))
    }

    fn joints(&mut self) -> Option<Joints> {
        let (leans, coarse) = (f32::from_le_bytes(*self.take::<4>()?), f32::from_le_bytes(*self.take::<4>()?));
        let all = self.take::<60>()?.as_chunks::<4>().0;
        let v = |n: usize| -> V3 { std::array::from_fn(|c| f32::from_le_bytes(all[3 * n + c])) };
        Some(Joints { leans, coarse, from: v(0), leaves: v(1), to: v(2), comes: v(3), head: v(4) })
    }
}

fn place(b: &[u8], coarse: f32) -> V3 {
    std::array::from_fn(|c| f32::from(i16::from_le_bytes([b[2 * c], b[2 * c + 1]])) / 200_000.0 * coarse)
}

fn way(b: &[u8]) -> V3 {
    unit(std::array::from_fn(|c| f32::from(b[c] as i8) / 127.0))
}

fn part(b: u8) -> f32 {
    f32::from(b) / 255.0
}

/// A point of the skin says both how far along its feather it is and how far
/// up the neck.
fn both(along: f32, bend: f32) -> f32 {
    (bend * 255.0).round() + 0.99 * along.clamp(0.0, 1.0)
}

fn color(b: &[u8]) -> V3 {
    std::array::from_fn(|c| part(b[c]) * part(b[c]))
}

/// One soft feather of the skin: of one color, or with another at its tip or
/// along its middle.
fn feather(skin: &mut Shape, b: &[u8; 25], coarse: f32) {
    const LARGE: [(f32, f32); 5] = [(0.0, 0.45), (0.35, 0.95), (0.68, 0.95), (0.90, 0.60), (1.0, 0.10)];
    const SMALL: [(f32, f32); 3] = [(0.0, 0.50), (0.60, 1.0), (1.0, 0.15)];
    let (root, ahead, out) = (place(b, coarse), way(&b[6..]), way(&b[9..]));
    let side = unit(cross(out, ahead));
    let out = cross(ahead, side);
    let tiny = 5e-5 * coarse;
    let (long, wide, lifts) = (f32::from(b[12]) * tiny, f32::from(b[13]) * tiny, part(b[14]));
    let (kind, base, other) = (what(DOWN, part(b[15])), color(&b[16..]), color(&b[21..]));
    let (bend, tip) = (part(b[19]), part(b[20]));
    let starts = f32::from(b[24]) / 100.0;
    let (tipped, streaked) = ((0.01..=1.0).contains(&starts), starts > 1.0);
    let ends = [(0.0, 0.45), (0.45, 0.95), (starts - 0.02, 0.95), (starts + 0.02, 0.95), (1.0, 0.78)];
    let (rows, across): (&[(f32, f32)], &[f32]) = if tipped {
        (&ends, &[-1.0, -0.42, 0.42, 1.0])
    } else if streaked {
        (&LARGE, &[-1.0, -0.60, -0.38, 0.38, 0.60, 1.0])
    } else {
        (if long < 0.0045 * coarse { &SMALL } else { &LARGE }, &[-1.0, 0.0, 1.0])
    };
    let (base, other) = (packed(base), packed(other));
    let (first, many) = (skin.len() as u32, across.len() as u32);
    for &(t, w) in rows {
        for &v in across {
            let high = lifts * long * t * (1.5 - 0.5 * t) - 0.30 * wide * w * v * v;
            // One that makes a bar is round at its end.
            let far = long * t - if tipped { 0.75 * wide * v * v * ((t - 0.38) / 0.5).clamp(0.0, 1.0) } else { 0.0 };
            let p = add(root, add(times(ahead, far), add(times(side, v * w * wide), times(out, high))));
            // They lie so close that they are lit almost as one.
            let n = unit(add(out, add(times(side, 0.12 * v), times(ahead, 0.05 * t))));
            let color = if tipped && t > starts || streaked && (v.abs() < 0.5 || t > 0.8) { other } else { base };
            skin.point(p, n, [kind, v, color, both(0.62 + 0.20 * t, mix(bend, tip, t))]);
        }
    }
    for j in 0..rows.len() as u32 - 1 {
        for k in 0..many - 1 {
            let a = first + j * many + k;
            skin.quad(a, a + 1, a + many + 1, a + many);
        }
    }
}

/// The skin, the folded wings, the tail, the eyes and the crest.
fn read(file: &[u8]) -> Option<[Shape; 5]> {
    let mut file = File(file.strip_prefix(b"BIRD")?);
    let joints = file.joints()?;
    let level = Stance::turned([0.0; 3], 0.0, -joints.leans, 0.0);
    let mut all: [Shape; 5] = Default::default();
    for _ in 0..file.many()? {
        let &[which, rows, across, _] = file.take::<4>()?;
        let shape = all.get_mut(which as usize)?;
        let first = shape.len() as u32;
        for _ in 0..usize::from(rows) * usize::from(across) {
            let b = file.take::<17>()?;
            let (mut p, mut n) = (place(b, joints.coarse), way(&b[6..]));
            if which >= 3 {
                // The eyes and the crest are the head's.
                let from = sub(p, joints.head);
                (p, n) = (level.axes.map(|a| dot(a, from)), level.axes.map(|a| dot(a, n)));
            }
            let along = part(b[15]);
            let along = if which == 0 { both(along, part(b[16])) } else { along };
            shape.point(p, n, [what(f32::from(b[9]), part(b[10])), f32::from(b[11] as i8) / 127.0, packed(color(&b[12..])), along]);
        }
        let wide = u32::from(across);
        for j in 0..u32::from(rows).checked_sub(1)? {
            for k in 0..wide.checked_sub(1)? {
                let a = first + j * wide + k;
                shape.quad(a, a + 1, a + wide + 1, a + wide);
            }
        }
    }
    for _ in 0..file.many()? {
        feather(&mut all[0], file.take::<25>()?, joints.coarse);
    }
    file.0.is_empty().then_some(all)
}

/// Its skin, and those of its parts that are not built for every bird alike,
/// each at its place among all the parts.
pub(super) fn build(kind: Kind, parts: &mut [Shape; PARTS]) -> Shape {
    let [skin, wings, tail, eyes, crest] = read(FILES[which(kind)].1).expect("a bird that was built in");
    (parts[FOLDED], parts[TAIL], parts[EYES], parts[CREST]) = (wings, tail, eyes, crest);
    let points = skin.points.as_chunks::<{ super::shape::POINT }>().0;
    for face in skin.order.as_chunks::<3>().0 {
        let bend = points[face[0] as usize][9].floor() / 255.0 * (HOLDS - 1) as f32;
        let near = PIECES.iter().min_by(|a, b| (a.1 as f32 - bend).abs().total_cmp(&(b.1 as f32 - bend).abs())).map_or(TORSO, |p| p.0);
        let [a, b, c] = face.map(|i| {
            let p = &points[i as usize];
            parts[near].point([p[0], p[1], p[2]], [p[3], p[4], p[5]], [p[6], p[7], p[8], p[9].fract() / 0.99])
        });
        parts[near].face(a, b, c);
    }
    skin
}

#[cfg(test)]
mod tests {
    use super::super::birds::{frame, EYE, HORN};
    use super::super::shape::POINT;
    use super::*;

    #[test]
    fn each_is_joined_where_it_was_built() {
        for ((kind, _), rest) in FILES.iter().zip(RESTS.iter()) {
            let off = sub(frame(*kind).neck, rest.joints.head);
            assert!(dot(off, off).sqrt() < 5e-4, "{kind:?} {off:?}");
        }
    }

    #[test]
    fn at_rest_the_skin_stays_as_it_was_built() {
        for ((kind, _), rest) in FILES.iter().zip(RESTS.iter()) {
            let head = Stance::turned(rest.joints.head, 0.0, -rest.joints.leans, 0.0);
            for held in bent(*kind, &Stance::turned([0.0; 3], 0.0, 0.0, 0.0), &head, 0.0) {
                for p in [[0.05, 0.02, 0.01], [0.10, -0.01, 0.06]] {
                    let off = sub(held.place(p), p);
                    assert!(dot(off, off).sqrt() < 1e-5, "{kind:?} {off:?}");
                }
            }
        }
    }

    #[test]
    fn a_turn_comes_out_as_it_went_in() {
        for (yaw, pitch, roll) in [(0.0, 0.0, 0.0), (1.9, -0.6, 0.3), (-2.9, 0.4, 1.2), (3.1, 1.4, -2.8)] {
            let axes = Stance::turned([0.0; 3], yaw, pitch, roll).axes;
            let back = axes_of(turn_of(axes));
            assert!((0..9).all(|n| (axes[n / 3][n % 3] - back[n / 3][n % 3]).abs() < 1e-5), "{axes:?} {back:?}");
        }
    }

    #[test]
    fn the_skin_does_not_tear_or_fold_over() {
        // Up and about, over its shoulder, and down at a seed.
        for (kind, _) in FILES {
            let f = frame(kind);
            let size = f.neck[0] / 0.096;
            // An owl's neck is as wide as its head, and bends in a wide bow.
            let most = if kind == Kind::Owl { 0.055 } else { 0.030 };
            let small = [(0.45, [-0.01, 0.0, 0.02], [0.4, 0.0, 0.0]), (0.5, [-0.03, 0.03, -0.01], [1.75, -0.6, 0.25]), (-0.30, [0.0, 0.0, -0.075], [0.0, -1.1, 0.0])];
            // An owl looks right behind it, and at its breast, and flies.
            let owl = [(1.1, [-0.01, 0.0, 0.0], [2.25, 0.1, 0.1]), (1.1, [0.01, 0.01, -0.03], [0.42, -1.02, 0.1]), (0.15, [0.007, 0.0, -0.021], [0.0, 0.2, 0.0])];
            for (pitch, off, looks) in if kind == Kind::Owl { owl } else { small } {
                let torso = Stance::turned([0.0; 3], 0.0, pitch, 0.0);
                let head = Stance::turned(add(torso.place(f.neck), times(off, size)), looks[0], looks[1], looks[2]);
                let held = bent(kind, &torso, &head, 0.0);
                for two in held.windows(2) {
                    assert!(two[0].is_upright());
                    // Two that are next to each other hold a point nearly alike.
                    for p in [f.neck, [0.05 * size, 0.0, 0.0], [0.06 * size, 0.02 * size, 0.02 * size]] {
                        let off = sub(two[0].place(p), two[1].place(p));
                        assert!(dot(off, off).sqrt() < most, "{kind:?} {pitch}: {off:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_files_are_whole() {
        for (kind, file) in FILES {
            let [skin, wings, tail, eyes, crest] = read(file).unwrap();
            for (shape, least) in [(&skin, 30_000), (&wings, 6_000), (&tail, 1000), (&eyes, 400), (&crest, match kind { Kind::Dove => 0, Kind::Owl => 200, _ => 3000 })] {
                assert!(shape.len() >= least && shape.points.as_chunks::<POINT>().0.iter().all(|p| p.iter().all(|v| v.is_finite())), "{kind:?} {}", shape.len());
            }
            for what in [HORN, EYE] {
                assert!(eyes.points.as_chunks::<POINT>().0.iter().any(|p| p[6].floor() == what), "{kind:?}");
            }
            assert!(read(&file[..file.len() - 1]).is_none());
        }
    }
}
