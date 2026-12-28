//! What the fine winter wood is planted with, for the eye and for the rays.

use super::super::bare::{beech, berried, birch, boulder, bush, fallen, pebble, straw, stump};
use super::super::boles::{BIRCH, BOULDER, FAR_PINE, MID_BIRCH, MID_PINE, PINE, STONE, STUMP, THIN_BIRCH};
use super::super::conifers::Habit;
use super::super::glade::feet::Foot;
use super::super::glade::{built, laid, Grows, BROAD, LIMBS, LITTLE, LOG, SLENDER, TALL, YOUNG};
use super::super::limbs::{limb, Both};
use super::super::stand::Crowd;
use super::spruce::{pine, spruce, Seen};

fn grown(kind: Grows) -> Both {
    use Seen::{Far, Mid, Near};
    match kind {
        Grows::Slender => spruce(1, SLENDER, Near),
        Grows::Broad => spruce(2, BROAD, Near),
        Grows::Young => spruce(3, YOUNG, Near),
        Grows::Little => spruce(4, LITTLE, Near),
        Grows::MidSlender => spruce(5, SLENDER, Mid),
        Grows::MidBroad => spruce(6, BROAD, Mid),
        Grows::MidYoung => spruce(7, YOUNG, Mid),
        Grows::FarTall => spruce(8, TALL, Far),
        Grows::FarBroad => spruce(9, Habit { whorls: 19, ..BROAD }, Far),
        Grows::RowTall => spruce(10, Habit { high: 17.0, whorls: 22, each: 5, ..TALL }, Far),
        Grows::RowSlender => spruce(27, Habit { whorls: 17, each: 5, ..SLENDER }, Far),
        Grows::Pine => pine(PINE, Near),
        Grows::MidPine => pine(MID_PINE, Mid),
        Grows::FarPine => pine(FAR_PINE, Far),
        Grows::Birch => Both::same(birch(BIRCH, (true, true))),
        Grows::ThinBirch => Both::same(birch(THIN_BIRCH, (true, true))),
        Grows::MidBirch => Both::same(birch(MID_BIRCH, (false, true))),
        Grows::Bush => Both::same(bush(17, 1.35, 13, true)),
        Grows::LowBush => Both::same(bush(18, 0.8, 9, true)),
        Grows::Berries => berried(29, 1.25, true),
        Grows::Beech => Both::same(beech(19, 1.9, true)),
        Grows::LowBeech => Both::same(beech(20, 1.3, true)),
        Grows::Straw => Both::same(straw(21, 26)),
        Grows::Tuft => Both::same(straw(22, 14)),
        Grows::Boulder => Both::same(boulder(BOULDER.seed)),
        Grows::Stone => Both::same(boulder(STONE.seed)),
        Grows::Log => Both::same(fallen(25, LOG)),
        Grows::Stump => Both::same(stump(STUMP)),
        Grows::Limb(n) => limb(n, &LIMBS[n]),
        Grows::Rock => Both::same(boulder(31)),
        Grows::Islet => Both::same(boulder(32)),
        Grows::Pebble => Both::same(pebble((12, 8))),
    }
}

/// The wood as it is planted.
pub(super) struct Planted {
    pub(super) drawn: Crowd,
    pub(super) met: Crowd,
    pub(super) crowns: Vec<(f32, f32, f32)>,
    pub(super) feet: Vec<Foot>,
}

pub(super) fn plant() -> Planted {
    let laid = laid();
    let (mut drawn, mut met) = (Crowd::default(), Crowd::default());
    for (kind, (_, run)) in built(&laid, grown).into_iter().zip(laid.runs) {
        drawn.add(kind.drawn, run.clone());
        met.add(kind.met, run);
    }
    Planted { drawn, met, crowns: laid.crowns, feet: laid.feet }
}

#[cfg(test)]
mod tests {
    use super::super::super::shape::POINT;
    use super::*;

    #[test]
    fn all_that_stands_in_the_woods_is_whole() {
        let p = plant();
        assert_eq!(p.drawn.kinds.len(), p.met.kinds.len());
        assert_eq!(p.drawn.places.runs, p.met.places.runs);
        for crowd in [&p.drawn, &p.met] {
            for (n, shape) in crowd.kinds.iter().enumerate() {
                assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()), "{n}");
                for p in shape.points.as_chunks::<POINT>().0 {
                    assert!(p.iter().all(|v| v.is_finite()), "{n}: {p:?}");
                    // What it is, and behind the point how open it lies.
                    assert!((0.0..13.0).contains(&p[6]) && p[6].fract() < 0.91, "{n}: {p:?}");
                }
            }
        }
        // What a card has to draw of it, and to trace.
        let faces = |c: &Crowd| -> usize { c.kinds.iter().zip(&c.places.runs).map(|(k, r)| k.order.len() / 3 * r.1 as usize).sum() };
        let (drawn, met) = (faces(&p.drawn), faces(&p.met));
        println!("{drawn} faces drawn, {met} met");
        assert!((2_000_000..9_000_000).contains(&drawn) && met < 5_000_000, "{drawn} {met}");
    }
}
