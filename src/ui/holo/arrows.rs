//! The two arrows beside the stack: solid, with rounded edges, lying on the room's
//! floor, one pointing into the depth and one back out of it.

/// Half the arrow's thickness, and how round its edge is, where the arrow is
/// two units long.
const THICK: f32 = 0.18;
const BEVEL: f32 = 0.12;
/// How round its corners are: those pointing out, which the edge must fit
/// in, and the two that point in.
const OUTER: f32 = 0.15;
const INNER: f32 = 0.09;
/// Steps round a corner and over the edge.
const CORNER: usize = 7;
const EDGE: usize = 6;
/// The longest step along a straight side, and the rings its face is made
/// of: enough points for the body to swell smoothly.
const STRIDE: f32 = 0.09;
const RINGS: usize = 9;
/// The point inside that sees all of the outline.
const HEART: (f32, f32) = (0.0, 0.25);
/// How far off the eye is, and how large it sees things.
const EYE: f32 = 5.0;
const ZOOM: f32 = EYE * 0.80;

/// The outline from the tip round to the left, counter-clockwise turned
/// clockwise: x right, y up.
const OUTLINE: [(f32, f32); 7] = [
    (0.0, 1.0),
    (0.96, 0.02),
    (0.42, 0.02),
    (0.42, -0.92),
    (-0.42, -0.92),
    (-0.42, 0.02),
    (-0.96, 0.02),
];

/// A point of the rounded outline and the way out from it.
struct Rim {
    at: (f32, f32),
    out: (f32, f32),
}

/// The outline with its corners rounded.
fn rounded() -> Vec<Rim> {
    let n = OUTLINE.len();
    let way = |i: usize| {
        let (a, b) = (OUTLINE[i % n], OUTLINE[(i + 1) % n]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy);
        (dx / len, dy / len)
    };
    let mut rim = Vec::new();
    for (i, corner) in OUTLINE.iter().enumerate() {
        let (from, to) = (way(i + n - 1), way(i));
        // The outline runs clockwise: out is to the left of the way, and a
        // corner that points out turns right.
        let turn = (from.0 * to.1 - from.1 * to.0).atan2(from.0 * to.0 + from.1 * to.1);
        let out = (-from.1, from.0);
        let (radius, side) = if turn < 0.0 { (OUTER, 1.0) } else { (INNER, -1.0) };
        let back = radius * (turn.abs() / 2.0).tan();
        let start = (corner.0 - from.0 * back, corner.1 - from.1 * back);
        let middle = (start.0 - out.0 * radius * side, start.1 - out.1 * radius * side);
        for step in 0..=CORNER {
            let (s, c) = (turn * step as f32 / CORNER as f32).sin_cos();
            let out = (out.0 * c - out.1 * s, out.0 * s + out.1 * c);
            rim.push(Rim {
                at: (middle.0 + out.0 * radius * side, middle.1 + out.1 * radius * side),
                out,
            });
        }
    }
    // The straight sides between them in short steps.
    let mut fine: Vec<Rim> = Vec::new();
    for (i, r) in rim.iter().enumerate() {
        let next = &rim[(i + 1) % rim.len()];
        let (dx, dy) = (next.at.0 - r.at.0, next.at.1 - r.at.1);
        let steps = if (i + 1) % (CORNER + 1) == 0 { (dx.hypot(dy) / STRIDE).ceil().max(1.0) as usize } else { 1 };
        fine.extend((0..steps).map(|k| {
            let t = k as f32 / steps as f32;
            Rim { at: (r.at.0 + dx * t, r.at.1 + dy * t), out: r.out }
        }));
    }
    fine
}

/// The arrow's vertices (position, normal) and the order to draw them in.
pub(super) fn solid() -> (Vec<f32>, Vec<u16>) {
    let rim = rounded();
    let n = rim.len();
    // Each ring round the arrow: how far in from the outline, how high, and
    // how far its normal leans out. Over the edge, then down the side.
    let mut rings: Vec<(f32, f32, f32)> = (0..=EDGE)
        .map(|i| {
            let lean = std::f32::consts::FRAC_PI_2 * i as f32 / EDGE as f32;
            (BEVEL * (1.0 - lean.sin()), THICK - BEVEL * (1.0 - lean.cos()), lean)
        })
        .collect();
    rings.push((0.0, -THICK, std::f32::consts::FRAC_PI_2));
    // The face, from a point inside that sees all of its outline.
    let mut points: Vec<f32> = vec![HEART.0, HEART.1, THICK, 0.0, 0.0, 1.0];
    let mut order: Vec<u16> = Vec::new();
    for (inset, z, lean) in &rings {
        let (s, c) = lean.sin_cos();
        for r in &rim {
            points.extend([r.at.0 - r.out.0 * inset, r.at.1 - r.out.1 * inset, *z, r.out.0 * s, r.out.1 * s, c]);
        }
    }
    // The rings of the face, from its edge in.
    for ring in 1..RINGS {
        let t = ring as f32 / RINGS as f32;
        for i in 0..n {
            let edge = (points[6 * (1 + i)], points[6 * (1 + i) + 1]);
            points.extend([edge.0 + (HEART.0 - edge.0) * t, edge.1 + (HEART.1 - edge.1) * t, THICK, 0.0, 0.0, 1.0]);
        }
    }
    let at = |ring: usize, i: usize| (1 + ring * n + i % n) as u16;
    for i in 0..n {
        let inner = |ring: usize| if ring == 0 { 0 } else { rings.len() + ring - 1 };
        for ring in 1..RINGS {
            let (a, b) = (at(inner(ring), i), at(inner(ring), i + 1));
            let (c, d) = (at(inner(ring - 1), i), at(inner(ring - 1), i + 1));
            order.extend([a, b, c, c, b, d]);
        }
        order.extend([0, at(inner(RINGS - 1), i), at(inner(RINGS - 1), i + 1)]);
        for ring in 1..rings.len() {
            let (a, b) = (at(ring - 1, i), at(ring - 1, i + 1));
            let (c, d) = (at(ring, i), at(ring, i + 1));
            order.extend([a, b, c, c, b, d]);
        }
    }
    (points, order)
}

pub(super) type Matrix = [f32; 16];

/// `a` after `b`, both column by column as OpenGL keeps them.
pub(super) fn after(a: &Matrix, b: &Matrix) -> Matrix {
    let mut m = [0.0; 16];
    for col in 0..4 {
        for row in 0..4 {
            m[col * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[col * 4 + k]).sum();
        }
    }
    m
}

pub(super) fn turn_x(angle: f32) -> Matrix {
    let (s, c) = angle.sin_cos();
    [1.0, 0.0, 0.0, 0.0, 0.0, c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0]
}

pub(super) fn turn_y(angle: f32) -> Matrix {
    let (s, c) = angle.sin_cos();
    [c, 0.0, -s, 0.0, 0.0, 1.0, 0.0, 0.0, s, 0.0, c, 0.0, 0.0, 0.0, 0.0, 1.0]
}

/// The place on the face of an arrow turned so that shows at `at` in its
/// picture.
pub(super) fn on_face(turn: &Matrix, at: (f32, f32)) -> (f32, f32) {
    // The way the eye looks, as the arrow sees it.
    let own = |v: [f32; 3]| -> [f32; 3] { std::array::from_fn(|col| (0..3).map(|row| turn[col * 4 + row] * v[row]).sum()) };
    let (eye, way) = (own([0.0, 0.0, EYE]), own([at.0 / ZOOM, at.1 / ZOOM, -1.0]));
    let far = (THICK - eye[2]) / way[2];
    (eye[0] + far * way[0], eye[1] + far * way[1])
}

/// What stands as `model` says, as its square picture shows it.
pub(super) fn seen(model: &Matrix, size: f32) -> Matrix {
    let zoom = ZOOM * size;
    let (near, far) = (1.0_f32, 12.0_f32);
    // Back from the eye, then the usual perspective.
    let away = [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -EYE, 1.0,
    ];
    let view = [
        zoom, 0.0, 0.0, 0.0, 0.0, zoom, 0.0, 0.0,
        0.0, 0.0, -(far + near) / (far - near), -1.0,
        0.0, 0.0, -2.0 * far * near / (far - near), 0.0,
    ];
    after(&view, &after(&away, model))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rounding only takes from the arrow at its points, and its edge, drawn
    /// in from there, never folds over itself.
    #[test]
    fn the_rounded_outline_stays_an_arrow() {
        let rim = rounded();
        assert!(rim.len() > OUTLINE.len() * (CORNER + 1));
        for (i, r) in rim.iter().enumerate() {
            assert!(r.at.0.abs() < 0.96 && r.at.1 < 1.0 && r.at.1 > -0.93);
            assert!((r.out.0.hypot(r.out.1) - 1.0).abs() < 1e-4);
            let next = &rim[(i + 1) % rim.len()];
            let (dx, dy) = (next.at.0 - r.at.0, next.at.1 - r.at.1);
            let drawn = |r: &Rim| (r.at.0 - r.out.0 * BEVEL, r.at.1 - r.out.1 * BEVEL);
            let (a, b) = (drawn(r), drawn(next));
            assert!(dx * (b.0 - a.0) + dy * (b.1 - a.1) > -1e-6, "at {i}");
        }
        // The point still points up, and the two sides match.
        let top = rim.iter().map(|r| r.at.1).fold(0.0, f32::max);
        assert!(top > 0.85);
        let sum: f32 = rim.iter().map(|r| r.at.0).sum();
        assert!(sum.abs() < 1e-3);
    }

    /// The face is drawn from one point, which must see the whole outline.
    #[test]
    fn the_face_does_not_cross_itself() {
        let (points, _) = solid();
        let n = rounded().len();
        let at = |i: usize| (points[6 * (1 + i % n)], points[6 * (1 + i % n) + 1] - 0.25);
        for i in 0..n {
            let (a, b) = (at(i), at(i + 1));
            assert!(a.0 * b.1 - a.1 * b.0 <= 1e-5, "at {i}");
        }
    }

    #[test]
    fn the_solid_is_whole() {
        let (points, order) = solid();
        let n = (points.len() / 6) as u16;
        assert!(order.iter().all(|i| *i < n));
        assert_eq!(order.len() % 3, 0);
        for v in points.chunks(6) {
            let len = (v[3] * v[3] + v[4] * v[4] + v[5] * v[5]).sqrt();
            assert!((len - 1.0).abs() < 1e-4);
        }
    }
}
