//! The small island in the lagoon: where it lies and what grows where on it.
//! Each quality plants it with what it has.

use super::lagoon::bed;
use super::shape::{faces, rough, step, Dice, Shape};

/// Where it is, and how far it reaches.
pub(super) const AT: [f32; 2] = [128.0, 262.0];
pub(super) const REACH: [f32; 2] = [30.0, 15.0];

/// How high the land and the bed lie, with the small island.
pub(super) fn land(x: f32, y: f32) -> f32 {
    let (u, v) = ((x - AT[0]) / REACH[0], (y - AT[1]) / REACH[1]);
    let off = (u * u + v * v).sqrt() + 0.16 * rough(x * 0.045, y * 0.045, 71, 3, 0.5);
    let sea = bed(x, y);
    sea + (1.7 - sea) * step(1.75, 0.35, off)
}

/// Its sand. The shader is told by `tint` how far inland a point is.
pub(super) fn sand(tint: fn(f32) -> [f32; 4]) -> Shape {
    Shape::sheet(130, 80, |s, t| {
        let (x, y) = (AT[0] + (s * 2.0 - 1.0) * 1.9 * REACH[0], AT[1] + (t * 2.0 - 1.0) * 1.9 * REACH[1]);
        // As far inland as it is high.
        let z = land(x, y);
        ([x, y, z], faces(land, x, y, 0.8), tint(7.0 * z))
    })
}

/// Where a plant stands there, how it is turned, how large it is and when
/// the wind gets to it.
pub(super) type Spot = (f32, f32, f32, f32, f32);

/// The palms of one of three kinds, leaning out over the water all round.
pub(super) fn palms(dice: &mut Dice, kind: usize) -> Vec<Spot> {
    (0..6)
        .map(|i| {
            let a = (i * 3 + kind) as f32 * 2.4;
            let r = dice.between(0.15, 0.85);
            // Most of them stand together at one end of it.
            let (x, y) = (AT[0] - 5.0 + 0.62 * REACH[0] * r * a.cos() * (0.75 - 0.25 * a.cos()), AT[1] + 0.62 * REACH[1] * r * a.sin());
            (x, y, a + dice.about(0.9), dice.between(0.55, 1.35), dice.roll() * 6.0)
        })
        .collect()
}

/// The bushes under them.
pub(super) fn bushes() -> Vec<Spot> {
    (0..34)
        .map(|i| {
            let (a, r) = (i as f32 * 2.399_96, (i as f32 / 34.0).sqrt());
            (AT[0] + 0.66 * REACH[0] * r * a.cos(), AT[1] + 0.60 * REACH[1] * r * a.sin(), a, 0.9 + 0.6 * (1.0 - r), a % 8.0)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::lagoon::{shore, FIELD, FROM};
    use super::*;

    #[test]
    fn it_is_in_the_lagoon() {
        let [x, y] = AT;
        assert!(land(x, y) > 1.2 && land(x + 80.0, y) < -0.5);
        assert!(x + 2.0 * REACH[0] < FROM.0 + FIELD && y + 2.0 * REACH[1] < FROM.1 + FIELD);
        // The beach knows nothing of it.
        for y in [12.0, 40.0, 90.0] {
            assert_eq!(land(shore(y) - 3.0, y), bed(shore(y) - 3.0, y));
        }
    }

    #[test]
    fn what_grows_there_stands_on_land() {
        let mut dice = Dice::new(5);
        for (x, y, _, size, _) in (0..3).flat_map(|n| palms(&mut dice, n)).chain(bushes()) {
            assert!(land(x, y) > 0.3 && size > 0.5, "{x} {y}");
        }
    }
}
