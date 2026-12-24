//! The two arrows beside the stack: solid, bevelled, lying on the room's
//! floor, one pointing into the depth and one back out of it.

/// Half the arrow's thickness, and the width of its bevel, where the arrow
/// is two units long.
const THICK: f32 = 0.17;
const BEVEL: f32 = 0.09;
/// How far the arrows lie back, at rest and under the pointer, in radians.
const LYING: f32 = -0.98;
const RAISED: f32 = -0.60;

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

/// The outline drawn in by `by` on every side.
fn drawn_in(by: f32) -> Vec<(f32, f32)> {
    let n = OUTLINE.len();
    // Each side's inward normal; the outline runs clockwise.
    let inward = |i: usize| {
        let (a, b) = (OUTLINE[i], OUTLINE[(i + 1) % n]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy);
        (dy / len, -dx / len)
    };
    (0..n)
        .map(|i| {
            let (p, q) = (inward((i + n - 1) % n), inward(i));
            let scale = by / (1.0 + p.0 * q.0 + p.1 * q.1);
            // `inward` points right of the direction of travel, which is
            // inside for a clockwise outline.
            (
                OUTLINE[i].0 + (p.0 + q.0) * scale,
                OUTLINE[i].1 + (p.1 + q.1) * scale,
            )
        })
        .collect()
}

/// The arrow's vertices (position, normal) and the order to draw them in.
pub(super) fn solid() -> (Vec<f32>, Vec<u16>) {
    let inner = drawn_in(BEVEL);
    let mut points: Vec<f32> = Vec::new();
    let mut order: Vec<u16> = Vec::new();
    // The face: a head, and a shaft under it.
    for (x, y) in &inner {
        points.extend([*x, *y, THICK, 0.0, 0.0, 1.0]);
    }
    order.extend([0, 6, 5, 0, 5, 2, 0, 2, 1, 5, 4, 3, 5, 3, 2]);
    let n = OUTLINE.len();
    for i in 0..n {
        let j = (i + 1) % n;
        let (a, b) = (OUTLINE[i], OUTLINE[j]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy);
        let out = (-dy / len, dx / len);
        let shoulder = THICK - BEVEL;
        let slope = std::f32::consts::FRAC_1_SQRT_2;
        // The bevel, then the side below it.
        for (top, z_top, bottom, z_bottom, normal) in [
            ([inner[i], inner[j]], THICK, [a, b], shoulder, [out.0 * slope, out.1 * slope, slope]),
            ([a, b], shoulder, [a, b], -THICK, [out.0, out.1, 0.0]),
        ] {
            let first = (points.len() / 6) as u16;
            for ((x, y), z) in [
                (top[0], z_top),
                (top[1], z_top),
                (bottom[0], z_bottom),
                (bottom[1], z_bottom),
            ] {
                points.extend([x, y, z, normal[0], normal[1], normal[2]]);
            }
            order.extend([first, first + 1, first + 2, first + 2, first + 1, first + 3]);
        }
    }
    (points, order)
}

type Matrix = [f32; 16];

/// `a` after `b`, both column by column as OpenGL keeps them.
fn after(a: &Matrix, b: &Matrix) -> Matrix {
    let mut m = [0.0; 16];
    for col in 0..4 {
        for row in 0..4 {
            m[col * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[col * 4 + k]).sum();
        }
    }
    m
}

/// The turn an arrow has, and the whole way from its own space to its
/// square picture. `level` is how far the pointer has raised it, `pressed`
/// how far it is pushed down.
pub(super) fn stance(nearer: bool, level: f32, pressed: f32) -> (Matrix, Matrix) {
    let round = if nearer { -1.0 } else { 1.0 };
    let half_turn = [
        round, 0.0, 0.0, 0.0, 0.0, round, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    let angle = LYING + (RAISED - LYING) * level - 0.10 * pressed;
    let (s, c) = angle.sin_cos();
    let tilt = [
        1.0, 0.0, 0.0, 0.0, 0.0, c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    let turn = after(&tilt, &half_turn);
    let eye = 5.0;
    let size = 1.0 + 0.06 * level - 0.07 * pressed;
    let zoom = eye * 0.80 * size;
    let (near, far) = (1.0_f32, 12.0_f32);
    // Back from the eye, then the usual perspective.
    let away = [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -eye, 1.0,
    ];
    let view = [
        zoom, 0.0, 0.0, 0.0, 0.0, zoom, 0.0, 0.0,
        0.0, 0.0, -(far + near) / (far - near), -1.0,
        0.0, 0.0, -2.0 * far * near / (far - near), 0.0,
    ];
    (turn, after(&view, &after(&away, &turn)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bevel_draws_in_and_never_out() {
        let inner = drawn_in(BEVEL);
        assert!(inner[0].1 < 1.0 && inner[0].0.abs() < 1e-5);
        assert!(inner[3].0 < 0.42 && inner[3].1 > -0.92);
        assert!(inner[4].0 > -0.42);
        // The notches under the head move in with the shaft.
        assert!(inner[2].0 < 0.42 && inner[5].0 > -0.42);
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

    /// Every corner lands inside its picture, however it is held.
    #[test]
    fn the_arrow_fits_its_picture() {
        let (points, _) = solid();
        for nearer in [false, true] {
            for (level, pressed) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)] {
                let (_, m) = stance(nearer, level, pressed);
                for v in points.chunks(6) {
                    let at = |row: usize| m[row] * v[0] + m[4 + row] * v[1] + m[8 + row] * v[2] + m[12 + row];
                    let w = at(3);
                    assert!(w > 0.0);
                    assert!((at(0) / w).abs() < 1.0 && (at(1) / w).abs() < 1.0);
                }
            }
        }
    }
}
