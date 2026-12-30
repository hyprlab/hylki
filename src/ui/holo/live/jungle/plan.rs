//! Where all of it stands: a brook between two banks, tall leaves to either
//! side, trees behind each other into the mist, and moss on whatever has
//! lain still for long enough.

use std::f32::consts::TAU;

use super::super::kept::keeps;
use super::super::forest::{brook, ground, in_log, FALLEN, FALLEN_SIZE};
use super::super::leaves::{self, Fine};
use super::super::shape::{dot, faces, rough, step, times, unit, Dice, Shape, POINT, V3};
use super::super::stand::{stands, Crowd, Place};
use super::super::woods;
use super::flora;
use super::leaf::known;
use super::wood;

/// The eye, as Medium has it too.
pub(super) const EYE: V3 = [0.1, 0.0, 1.55];

/// How high the ground lies, with what is too small for Medium.
pub(super) fn floor(x: f32, y: f32) -> f32 {
    let off = (x - brook(y)).abs();
    let bank = step(0.7, 2.0, off);
    ground(x, y) + bank * (0.055 * rough(x * 2.6, y * 2.6, 61, 4, 0.55) + 0.03 * rough(x * 7.0, y * 7.0, 67, 2, 0.5)) + (1.0 - bank) * 0.022 * rough(x * 5.0, y * 5.0, 71, 3, 0.5)
}

/// Straight up, as a place has it.
const UP: f32 = 500.5;

/// A way in the one number a place has for it.
fn leaned(n: V3) -> f32 {
    let half = |v: f32| (v * 0.5 + 0.5).clamp(0.0, 0.999);
    (half(n[0]) * 1000.0).floor() + half(n[1])
}

/// One kind of thing: close by, and farther off than `reach`.
struct Kind {
    near: Shape,
    far: Option<Shape>,
    reach: f32,
    /// How much it gives way to the wind: not at all, as what stands does, or
    /// as what hangs does.
    soft: f32,
    /// Whether rays stop at it. What is small only makes them slow.
    solid: bool,
}

/// Where something stands: x, y, how it is turned and how large it is.
type Spot = (f32, f32, f32, f32);

/// The same with a height: x, y, z, turn, size.
type High = (f32, f32, f32, f32, f32);

/// How many of a kind there are besides, and where: from so far to so far
/// off, between so far and so far from the brook, and of which sizes.
struct Many(usize, (f32, f32), (f32, f32), (f32, f32));

const NONE: Many = Many(0, (0.0, 1.0), (0.0, 1.0), (1.0, 1.0));

struct Planter {
    dice: Dice,
    planted: Vec<(Kind, Vec<Place>)>,
}

impl Planter {
    fn some(&mut self, kind: Kind, near: &[Spot], Many(count, (from, to), (least, most), (small, large)): Many) {
        let dice = &mut self.dice;
        let soft = kind.soft;
        let mut all: Vec<Place> = near.iter().map(|&(x, y, turn, size)| [[x, y, floor(x, y) - 0.03, turn], [size, dice.roll() * 9.0, UP, soft]]).collect();
        for n in 0..count {
            let y = from + (to - from) * ((n as f32 + dice.roll()) / count as f32).powf(1.25);
            let side = if dice.roll() > 0.5 { 1.0 } else { -1.0 };
            let x = brook(y) + side * (dice.between(least, most) + 0.10 * y * dice.roll());
            // Nothing stands right before the eye.
            if y < 5.0 && x.abs() < 0.62 * y + 0.35 && small > 0.3 {
                continue;
            }
            all.push([[x, y, floor(x, y) - 0.03, dice.roll() * TAU], [dice.between(small, large), dice.roll() * 9.0, UP, soft]]);
        }
        self.planted.push((kind, all));
    }

    /// Branches of the trees farther off: those that would keep the sun from
    /// all that is before them, and those behind.
    fn crowns(&mut self) -> (Vec<High>, Vec<High>) {
        let dice = &mut self.dice;
        let mut one = |y: f32, (least, most): (f32, f32), size: f32| {
            let side = if dice.roll() > 0.5 { 1.0 } else { -1.0 };
            let x = brook(y) + side * dice.between(least, most);
            // They reach out over the brook, where the light is.
            let turn = if side > 0.0 { 0.5 * TAU } else { 0.0 } + dice.about(1.1);
            (x, y, EYE[2] + y * dice.between(0.16, 0.62), turn, size * dice.between(0.75, 1.3))
        };
        let near = (0..58).map(|n| 11.0 + 9.0 * n as f32 / 58.0).map(|y| one(y, (1.6, 0.85 * y), 1.05)).collect();
        let far = (0..120).map(|n| 21.0 + 17.0 * n as f32 / 120.0).map(|y| one(y, (0.0, 0.9 * y), 0.075 * y)).collect();
        (near, far)
    }

    /// What sits on a tree or hangs from one.
    fn high(&mut self, kind: Kind, spots: &[High]) {
        let (dice, soft) = (&mut self.dice, kind.soft);
        let all = spots.iter().map(|&(x, y, z, turn, size)| [[x, y, z, turn], [size, dice.roll() * 9.0, UP, soft]]).collect();
        self.planted.push((kind, all));
    }
}

fn plant(near: Shape) -> Kind {
    Kind { near, far: None, reach: f32::MAX, soft: 1.0, solid: true }
}

fn hung(near: Shape) -> Kind {
    Kind { soft: 2.0, ..plant(near) }
}

fn firm(near: Shape) -> Kind {
    Kind { soft: 0.0, ..plant(near) }
}

impl Kind {
    /// What it is farther off.
    fn or(mut self, reach: f32, far: Shape) -> Self {
        (self.reach, self.far) = (reach, Some(far));
        self
    }

    fn small(mut self) -> Self {
        self.solid = false;
        self
    }
}

/// All of it, by its kinds.
pub(super) struct Planted {
    pub(super) crowd: Crowd,
    /// Which of the kinds stop a ray.
    pub(super) solid: Vec<bool>,
}
keeps!(Planted { crowd, solid });

/// The large trees near by: where, how they are turned, and which trunk.
const TREES: [(f32, f32, f32, usize); 3] = [(-3.9, 8.2, 0.0, 0), (4.9, 9.6, 1.0, 0), (2.9, 7.9, 0.0, 1)];
/// How thick the trunks are, how many roots like walls, and how high.
const TRUNKS: [(u32, (f32, f32, f32)); 3] = [(12, (0.42, 2.5, 12.0)), (13, (0.26, 2.0, 12.0)), (14, (0.62, 3.0, 15.0))];

/// Those whose roots come down to the brook in sight of the eye: where, and
/// how thick. Each is made for the ground it stands on.
const GIANTS: [(f32, f32, f32); 3] = [(3.8, 15.0, 0.68), (-5.85, 12.5, 0.71), (-3.0, 21.0, 0.74)];

fn giant(n: usize) -> Shape {
    let (x, y, r) = GIANTS[n];
    wood::giant(14 + 9 * n as u32, (r, 3.0, 16.0), (420, 300), |off, on| floor(x + off, y + on) - floor(x, y))
}

/// The shapes take the longest: each is made on its own.
macro_rules! made {
    ($s:expr, $($name:ident = $shape:expr;)*) => {
        $(let $name = $s.spawn(move || $shape);)*
        $(let $name = $name.join().expect("a plant");)*
    };
}

pub(super) fn grow() -> Planted {
    let mut p = Planter { dice: Dice::new(41), planted: Vec::new() };
    let (long, thick) = FALLEN_SIZE;
    let ((lx, ly, lz), (_, _, end)) = (in_log(0.0), in_log(long));
    let slope = (end - lz) / long;
    std::thread::scope(|s| {
        made! { s,
            banana = flora::banana(4, 10);
            banana_off = known(leaves::banana(5, 9, Fine(false)));
            fern_tree = flora::tree_fern(21, 2.6);
            fern_tree_too = flora::tree_fern(22, 1.7);
            fern_tree_off = known(leaves::tree_fern(22, 1.7));
            palm = known(leaves::palm(23, 3));
            heliconia = known(leaves::heliconia(24, Fine(true)));
            heliconia_off = known(leaves::heliconia(25, Fine(false)));
            ginger = known(leaves::ginger(26, 10));
            ear_a = flora::ear(1, 9, 1.35);
            ear_b = flora::ear(2, 8, 1.05);
            ear_off = known(leaves::ear(3, 9, 1.5, Fine(false)));
            slit = flora::slit(6, 11);
            slit_off = known(leaves::slit(7, 11, Fine(true)));
            fan = known(leaves::fan(27, 9));
            nest = known(leaves::nest(28, 22));
            fern = flora::fern(8, 16, (34, 15));
            fern_mid = flora::fern(9, 14, (22, 7));
            fern_off = known(leaves::fern(9, 13, Fine(false)));
            striped = flora::tuft(29, 18, false);
            striped_off = known(leaves::tuft(30, 15, false, Fine(false)));
            painted = flora::tuft(31, 16, true);
            painted_off = known(leaves::tuft(32, 14, true, Fine(false)));
            strap = known(leaves::strap(11, 26));
            shrub = flora::shrub(10, false);
            shrub_off = known(leaves::shrub(10, false));
            shrub_long = flora::shrub(33, true);
            shrub_long_off = known(leaves::shrub(33, true));
            grass = known(leaves::grass(34, 46));
            creeper = flora::creeper(35, 90, 0.052);
            creeper_wide = flora::creeper(36, 60, 0.085);
            trunk_a = wood::trunk(TRUNKS[0].0, TRUNKS[0].1, 0.050, (320, 420));
            trunk_b = wood::trunk(TRUNKS[1].0, TRUNKS[1].1, 0.036, (280, 420));
            trunk_c = wood::trunk(TRUNKS[2].0, TRUNKS[2].1, 0.060, (180, 200));
            giant_a = giant(0);
            giant_b = giant(1);
            giant_c = giant(2);
            trunk_mid = known(woods::trunk(42, 0.42, 2.5, Fine(false)));
            trunk_mid_slim = known(woods::trunk(46, 0.26, 2.0, Fine(false)));
            trunk_slim = known(woods::trunk(43, 0.26, 2.0, Fine(false)));
            climber_a = wood::climbers(TRUNKS[0].0, TRUNKS[0].1.0, 4, 7.5);
            climber_b = wood::climbers(TRUNKS[1].0, TRUNKS[1].1.0, 3, 7.0);
            roots = wood::roots(91, &TREES.map(|(x, y, _, n)| (x, y, TRUNKS[n].1.0, 7)), floor);
            vine_a = flora::vine(15, 5.5, 0.85);
            vine_b = flora::vine(16, 4.0, 0.45);
            vine_c = flora::vine(17, 4.6, 0.0);
            liana_a = wood::liana(18, &[[-3.7, 8.0, 5.0], [-2.5, 7.9, 4.05], [-1.0, 7.8, 3.75], [0.9, 7.8, 4.25], [2.9, 7.8, 6.3]], 46.0, 0.030);
            liana_b = wood::liana(19, &[[-3.4, 11.4, 9.9], [-1.8, 11.0, 7.7], [0.2, 10.6, 6.1], [2.4, 10.1, 4.7], [4.9, 9.6, 3.9]], 31.0, 0.024);
            bough = flora::bough(37);
            crown_a = flora::crown(44);
            crown_b = flora::crown(45);
            climber_c = wood::climbers(TRUNKS[2].0, TRUNKS[2].1.0, 5, 13.0);
            log = wood::log(20, long, thick, slope);
            shelf = wood::shelves(20, 17, long * 0.85, move |x, a: f32| [x, thick * 0.97 * a.cos(), thick * a.sin() + slope * x]);
            toadstools = wood::toadstools(52, 23);
            garden = flora::fern(38, 11, (28, 10));
            orchid = known(leaves::orchid(41));
            rock_a = wood::rock(17, (200, 115));
            rock_b = wood::rock(18, (200, 115));
            rock_c = wood::rock(24, (200, 115));
            seedlings = wood::seedlings(77);
        }
        // The tall ones that frame it all.
        p.some(plant(banana), &[(-3.45, 4.7, -0.3, 1.0), (3.55, 4.4, 3.0, 0.92)], NONE);
        p.some(plant(banana_off), &[(4.6, 7.4, 2.7, 1.2), (-4.9, 8.2, 0.2, 1.25)], Many(12, (9.0, 26.0), (3.4, 9.0), (0.9, 1.5)));
        p.some(plant(fern_tree), &[(-2.75, 7.6, 0.6, 1.0), (5.4, 10.5, 2.0, 1.2)], NONE);
        p.some(plant(fern_tree_too).or(10.0, fern_tree_off), &[(2.75, 6.9, 1.0, 1.0)], Many(12, (9.0, 25.0), (2.6, 8.0), (0.9, 1.6)));
        p.some(plant(palm), &[(-4.3, 6.1, 0.8, 1.15), (4.35, 5.7, 0.0, 1.1)], Many(12, (7.5, 24.0), (2.8, 8.0), (0.8, 1.5)));
        p.some(plant(heliconia).or(9.0, heliconia_off), &[(2.95, 5.2, 2.6, 1.05), (-3.35, 6.4, 5.4, 1.1)], Many(8, (8.0, 18.0), (2.2, 5.5), (0.8, 1.25)));
        p.some(plant(ginger), &[(-2.95, 4.0, 0.2, 0.95), (3.9, 6.6, 1.2, 1.15)], Many(14, (6.5, 18.0), (2.2, 6.0), (0.8, 1.3)));
        // Broad leaves at the height of the eye and below.
        p.some(plant(ear_a), &[(-2.45, 3.15, 0.4, 0.92)], NONE);
        p.some(plant(ear_b).or(7.0, ear_off), &[(2.05, 2.75, 2.0, 0.90), (-1.95, 4.7, 1.0, 0.85), (3.6, 6.1, 3.3, 1.3)], Many(32, (6.0, 23.0), (1.9, 7.0), (0.8, 1.6)));
        p.some(plant(slit).or(6.5, slit_off), &[(-1.80, 2.55, 0.6, 0.80), (2.55, 3.6, 1.8, 1.0), (-3.0, 5.2, 0.0, 1.1)], Many(22, (5.5, 16.0), (1.7, 5.0), (0.8, 1.3)));
        p.some(plant(fan), &[(-2.25, 5.6, 0.3, 0.95), (2.45, 5.9, 2.0, 0.85)], Many(14, (7.0, 20.0), (1.8, 5.5), (0.8, 1.4)));
        p.some(plant(nest), &[(2.35, 4.25, 0.0, 0.62), (-1.62, 5.4, 1.0, 0.7), (-2.7, 3.55, 0.6, 0.66)], Many(6, (6.0, 13.0), (1.7, 4.0), (0.6, 0.9)));
        // Ferns and what stays low.
        p.some(plant(fern).or(5.2, fern_mid), &[(-1.62, 3.35, 0.0, 0.66), (1.62, 3.5, 1.0, 0.62), (-2.2, 2.55, 2.0, 0.55)], Many(16, (4.6, 8.5), (1.35, 4.2), (0.5, 1.1)));
        p.some(plant(fern_off), &[], Many(52, (8.0, 24.0), (1.30, 7.0), (0.7, 1.5)));
        p.some(plant(striped).or(6.0, striped_off), &[(-1.48, 2.75, 0.0, 0.72), (1.85, 3.9, 1.4, 0.80)], Many(18, (4.6, 13.0), (1.35, 3.6), (0.7, 1.3)));
        p.some(plant(painted).or(6.0, painted_off), &[(1.50, 2.75, 0.9, 0.70), (-1.72, 4.05, 0.0, 0.85)], Many(15, (4.6, 12.0), (1.35, 3.2), (0.7, 1.2)));
        p.some(plant(strap), &[(-1.50, 4.5, 0.0, 0.72), (2.02, 4.75, 1.0, 0.80), (1.36, 3.12, 0.4, 0.46)], Many(9, (5.0, 12.0), (1.4, 3.0), (0.55, 0.95)));
        p.some(plant(shrub).or(9.0, shrub_off), &[], Many(46, (6.0, 30.0), (2.4, 10.0), (0.7, 1.9)));
        p.some(plant(shrub_long).or(9.0, shrub_long_off), &[(-3.9, 5.3, 0.0, 1.0), (3.2, 7.6, 0.0, 1.1)], Many(40, (6.5, 30.0), (2.2, 10.0), (0.7, 2.0)));
        p.some(plant(grass), &[(-1.20, 2.9, 0.0, 0.6), (1.22, 3.35, 0.0, 0.6), (-0.98, 4.6, 0.0, 0.7), (1.28, 4.5, 0.0, 0.7)], Many(80, (3.4, 14.0), (0.85, 3.2), (0.28, 0.95)));
        p.some(plant(creeper).small(), &[(-1.25, 3.2, 0.0, 0.9), (1.28, 2.95, 0.0, 0.9), (-1.35, 3.8, 1.0, 1.0), (1.42, 3.7, 1.0, 1.0)], Many(80, (3.2, 13.0), (0.95, 3.4), (0.29, 1.4)));
        p.some(plant(creeper_wide).small(), &[(-1.75, 3.0, 0.0, 0.8)], Many(56, (3.6, 14.0), (1.2, 4.0), (0.29, 1.4)));
        p.some(plant(seedlings).small(), &[], Many(150, (2.6, 11.0), (0.85, 3.4), (0.25, 0.9)));
        // Trees, one behind the other as far as one sees.
        let trunks = |n: usize| -> Vec<Spot> { TREES.iter().filter(|t| t.3 == n).map(|&(x, y, turn, _)| (x, y, turn, 1.0)).collect() };
        p.some(firm(trunk_a), &trunks(0), NONE);
        p.some(firm(trunk_b), &trunks(1), NONE);
        let large = [(5.9, 23.0, 1.0, 1.3), (-8.5, 24.0, 3.0, 1.3), (1.9, 33.0, 0.6, 1.5), (10.5, 10.8, 1.0, 1.1), (-10.9, 11.2, 2.0, 1.1)];
        p.some(firm(trunk_c), &large, NONE);
        for (shape, (x, y, _)) in [giant_a, giant_b, giant_c].into_iter().zip(GIANTS) {
            p.some(firm(shape), &[(x, y, 0.0, 1.0)], NONE);
        }
        let climbed: Vec<Spot> = GIANTS.iter().map(|&(x, y, r)| (x, y, 0.0, r / TRUNKS[2].1.0)).chain(large).collect();
        p.some(plant(climber_c).small(), &climbed, NONE);
        // The sun comes over these: they leave it to those near by.
        p.some(firm(trunk_mid).small(), &[], Many(22, (12.0, 21.0), (2.6, 12.0), (0.7, 1.3)));
        p.some(firm(trunk_mid_slim).small(), &[(-2.7, 11.8, 2.0, 1.1)], Many(14, (12.0, 21.0), (1.9, 9.0), (0.6, 1.4)));
        // The last of them close the view, where the brook turns aside.
        p.some(firm(trunk_slim), &[(0.6, 27.0, 0.4, 1.5), (-1.7, 30.0, 2.4, 1.7), (3.4, 28.0, 4.0, 1.6), (-0.3, 36.0, 1.0, 1.9)], Many(22, (21.0, 34.0), (1.9, 13.0), (0.8, 1.6)));
        let (near, far) = p.crowns();
        p.high(plant(crown_a).small(), &near);
        p.high(plant(crown_b), &far);
        p.some(plant(climber_a), &trunks(0), NONE);
        p.some(plant(climber_b), &trunks(1), NONE);
        p.high(firm(roots), &[(0.0, 0.0, 0.0, 0.0, 1.0)]);
        // And what hangs between them.
        p.high(hung(vine_a), &[(-2.9, 5.4, 6.6, 0.0, 1.0), (3.5, 6.4, 7.0, 1.0, 1.0), (-1.5, 8.6, 7.6, 2.0, 1.0), (5.7, 8.7, 7.7, 3.0, 1.0), (0.6, 13.0, 9.6, 4.0, 1.0), (-5.2, 10.0, 8.4, 1.0, 1.0), (2.4, 16.0, 10.4, 2.0, 1.1)]);
        p.high(hung(vine_b), &[(2.75, 4.9, 5.4, 0.0, 1.0), (-3.5, 6.3, 6.6, 1.0, 1.0), (1.2, 7.2, 7.2, 2.0, 1.0), (-0.7, 10.6, 8.2, 3.0, 1.0), (4.3, 7.6, 6.9, 4.0, 1.0), (-2.4, 14.0, 9.4, 2.0, 1.1)]);
        p.high(hung(vine_c), &[(-2.1, 7.0, 7.0, 0.0, 1.0), (2.2, 9.4, 8.0, 2.0, 1.0), (-4.4, 7.4, 6.6, 1.0, 1.0), (1.75, 6.0, 6.3, 0.5, 1.0)]);
        p.high(firm(liana_a), &[(0.0, 0.0, 0.0, 0.0, 1.0)]);
        p.high(firm(liana_b), &[(0.0, 0.0, 0.0, 0.0, 1.0)]);
        p.high(hung(bough), &[(-4.1, 4.4, 3.95, -0.25, 1.0), (4.2, 4.6, 4.05, 3.45, 1.0), (-4.3, 7.0, 5.0, 0.15, 1.2), (4.6, 7.5, 5.3, 2.85, 1.25)]);
        // The fallen tree and its garden, then those on the trunks.
        p.high(firm(log), &[(lx, ly, lz, FALLEN.2, 1.0)]);
        p.high(firm(shelf), &[(lx, ly, lz, FALLEN.2, 1.0)]);
        let garden_at = |along: f32, size: f32, turn: f32| {
            let (x, y, z) = in_log(along);
            (x, y, z + thick * 0.88, turn, size)
        };
        p.high(plant(garden), &[(1.46, 3.72, floor(1.46, 3.72), 0.6, 0.44), (1.86, 3.62, floor(1.86, 3.62), 2.2, 0.40), garden_at(0.75, 0.36, 0.0), garden_at(1.9, 0.5, 2.0), garden_at(2.6, 0.42, 1.0)]);
        p.high(plant(known(leaves::strap(39, 24))), &[garden_at(1.3, 0.62, 0.0), (-3.62, 7.72, 2.5, 0.0, 0.9), (2.72, 7.55, 3.1, 1.0, 0.8), (4.65, 9.0, 3.4, 0.0, 1.0)]);
        p.high(plant(known(leaves::nest(40, 20))), &[(-3.58, 7.70, 3.55, 0.4, 0.95), (3.05, 7.55, 2.35, 2.0, 0.75), (4.55, 9.05, 4.6, 1.0, 1.1)]);
        p.high(plant(orchid), &[garden_at(0.42, 0.85, 0.3), (-3.55, 7.68, 1.85, 0.2, 1.15), (2.75, 7.50, 1.75, -0.2, 1.1)]);
        let low = |x: f32, y: f32, turn: f32, size: f32| (x, y, floor(x, y) - 0.005, turn, size);
        p.high(firm(toadstools).small(), &[garden_at(0.55, 1.0, 0.4), garden_at(1.05, 0.8, 2.0), low(1.32, 3.72, 0.0, 1.15), low(1.20, 3.95, 1.0, 0.9), low(-1.30, 3.05, 2.0, 1.1), low(-1.42, 3.55, 1.0, 1.0), low(1.45, 3.28, 3.0, 0.9)]);
        let stones = |list: &[Spot]| -> Vec<High> { list.iter().map(|&(x, y, turn, size)| (x, y, floor(x, y).max(-0.12), turn, size)).collect() };
        p.high(firm(rock_a), &stones(&[(-0.95, 4.1, 0.4, 0.62), (1.35, 5.3, 1.9, 0.85), (-0.5, 7.4, 2.7, 0.7), (1.5, 9.2, 0.0, 1.1), (0.72, 4.6, 0.9, 0.24), (-2.3, 6.2, 1.0, 0.9)]));
        p.high(firm(rock_b), &stones(&[(1.02, 3.6, 0.9, 0.45), (-1.05, 6.5, 0.2, 0.7), (0.75, 6.6, 1.4, 0.5), (-1.0, 9.4, 2.2, 0.9), (0.2, 11.6, 1.0, 0.8), (-0.62, 3.45, 2.2, 0.20)]));
        p.high(firm(rock_c), &stones(&[(-1.15, 2.95, 0.0, 0.5), (0.88, 3.05, 1.3, 0.17), (-0.70, 4.75, 0.3, 0.26), (0.55, 8.6, 2.0, 0.55), (-0.35, 5.6, 1.1, 0.3), (1.9, 7.3, 0.5, 0.9)]));
    });
    let Planter { mut dice, mut planted } = p;
    scatter(&mut dice, &mut planted);
    // Before the giant, on the bank its roots go into. They come last, for all
    // else to stand where it stood.
    let few: Vec<Spot> = vec![(1.22, 12.3, 0.5, 0.42), (1.62, 12.7, 2.6, 0.58), (1.10, 13.3, 4.1, 0.40), (2.05, 13.2, 1.2, 0.66), (1.42, 11.6, 5.2, 0.36)];
    let place = |&(x, y, turn, size): &Spot| [[x, y, floor(x, y) - 0.02, turn], [size, x * 3.0, UP, 1.0]];
    planted.push((plant(known(leaves::fern(39, 12, Fine(true)))), few.iter().map(place).collect()));
    settled(planted)
}

/// What lies about on the ground, and moss.
fn scatter(dice: &mut Dice, planted: &mut Vec<(Kind, Vec<Place>)>) {
    let lies = |dice: &mut Dice, x: f32, y: f32, up: f32, size: f32| -> Place {
        let n = faces(floor, x, y, 0.06);
        let n = unit([n[0] + dice.about(0.25), n[1] + dice.about(0.25), n[2]]);
        [[x, y, floor(x, y) + up, dice.roll() * TAU], [size, dice.roll() * 9.0, leaned(n), 0.0]]
    };
    // Even over the picture, so more of it near by.
    let far = |dice: &mut Dice, from: f32, to: f32| from * (to / from).powf(dice.roll());
    for n in 0..5 {
        let mut all = Vec::new();
        for _ in 0..440 {
            let y = far(dice, 2.2, 17.0);
            let off = dice.between(0.55, 1.6 + 0.42 * y);
            let x = brook(y) + if dice.roll() > 0.5 { off } else { -off };
            let size = dice.between(0.05, 0.17);
            all.push(lies(dice, x, y, 0.004, size));
        }
        planted.push((firm(wood::fallen(60 + n)).small(), all));
    }
    for n in 0..2 {
        let all = (0..70)
            .map(|_| {
                let y = far(dice, 2.4, 14.0);
                let off = dice.between(0.5, 1.4 + 0.4 * y) * if dice.roll() > 0.5 { 1.0 } else { -1.0 };
                let size = dice.between(0.16, 0.55);
                lies(dice, brook(y) + off, y, 0.0, size)
            })
            .collect();
        planted.push((firm(wood::twig(80 + n)).small(), all));
    }
    for n in 0..4 {
        let all = (0..620)
            .map(|_| {
                let y = far(dice, 2.0, 17.0);
                let x = brook(y) + dice.about(0.95);
                let size = 0.018 + 0.10 * dice.roll().powi(4);
                lies(dice, x, y, 0.10 * size, size)
            })
            .collect();
        planted.push((firm(wood::pebble(100 + n)).small(), all));
    }
    let mut cushions: [Vec<Place>; 3] = Default::default();
    let mut grown = |dice: &mut Dice, at: V3, n: V3, size: f32| {
        if in_sight(at, size) && at[2] > 0.015 {
            let hue = 4.5 + 4.0 * rough(at[0] * 1.3, at[1] * 1.3 + at[2], 47, 2, 0.5) + dice.about(0.8);
            let sinks = times(n, -0.10 * size);
            let place = [[at[0] + sinks[0], at[1] + sinks[1], at[2] + sinks[2], dice.roll() * TAU], [size, hue.clamp(0.0, 8.9), leaned(unit([n[0], n[1], n[2] + 0.25])), 0.0]];
            cushions[usize::from(at[1] > 3.9) + usize::from(at[1] > 6.2)].push(place);
        }
    };
    // On what is firm, where it faces up and water stays.
    for (kind, places) in planted.iter().filter(|(k, _)| k.soft == 0.0 && k.solid) {
        let points = kind.near.points.as_chunks::<POINT>().0;
        let across = points.iter().map(|p| p[0].hypot(p[1])).fold(0.0, f32::max);
        for place in places.iter().filter(|p| p[0][1] <= GIANTS[0].1) {
            let m = stands(place);
            let turned = |v: V3| -> V3 { std::array::from_fn(|r| dot([m[4 * r], m[4 * r + 1], m[4 * r + 2]], v)) };
            let many = (900.0 * (across * place[1][0]).min(4.0)) as usize;
            for _ in 0..many {
                let p = points[(dice.roll() * points.len() as f32) as usize % points.len()];
                let n = unit(turned([p[3], p[4], p[5]]));
                let off = turned([p[0], p[1], p[2]]);
                let at = [m[3] + off[0], m[7] + off[1], m[11] + off[2]];
                let likes = 0.55 * rough(at[0] * 2.1 + at[2], at[1] * 2.1 - at[2], 53, 3, 0.5) + 0.9 * n[2] - 0.05 * at[2];
                // It thins out toward its edge.
                if likes > 0.24 + 0.22 * dice.roll() && p[7] > 0.3 && p[6].fract() > 0.14 {
                    let size = dice.between(0.032, 0.072) * (0.8 + 0.05 * at[1]);
                    grown(dice, at, n, size);
                }
            }
        }
    }
    // And on the banks.
    for _ in 0..7000 {
        let y = far(dice, 2.0, 12.0);
        let off = dice.between(0.85, 1.7 + 0.25 * y);
        let x = brook(y) + if dice.roll() > 0.5 { off } else { -off };
        let likes = rough(x * 1.1, y * 1.1, 57, 3, 0.55);
        if likes > 0.02 {
            let size = dice.between(0.05, 0.12) * (0.75 + 0.06 * y) * step(-0.05, 0.25, likes).max(0.5);
            grown(dice, [x, y, floor(x, y)], faces(floor, x, y, 0.05), size);
        }
    }
    for (all, (seed, much)) in cushions.into_iter().zip([(3, (62, 4, 6)), (5, (46, 3, 5)), (4, (27, 2, 4))]) {
        planted.push((firm(wood::moss(seed, much)).small(), all));
    }
}

/// Whether a thing so large there is in the picture, in a window up to two
/// and a half times as wide as it is high. The eye stays where it is.
fn in_sight([x, y, z]: V3, size: f32) -> bool {
    let (up, reach) = (z - EYE[2], 1.8 * size);
    (x - EYE[0]).abs() < 1.24 * y + reach && up < 0.60 * y + reach && up > -0.44 * y - reach
}

/// How far a shape reaches from its foot.
fn reach(shape: &Shape) -> f32 {
    shape.points.as_chunks::<POINT>().0.iter().map(|p| p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).fold(0.0, f32::max).sqrt()
}

/// Sorted into what is near and what is far, the nearest first.
fn settled(planted: Vec<(Kind, Vec<Place>)>) -> Planted {
    let mut all = Planted { crowd: Crowd::default(), solid: Vec::new() };
    for (kind, mut places) in planted {
        let wide = reach(&kind.near);
        // What stands beside the picture may still throw a shadow into it.
        places.retain(|[at, how]| in_sight([at[0], at[1], at[2]], how[0] * wide * if kind.solid { 1.0 } else { 0.6 } + if kind.solid { 2.0 } else { 0.0 }));
        places.sort_by(|a, b| a[0][1].total_cmp(&b[0][1]));
        let (near, far): (Vec<Place>, Vec<Place>) = places.into_iter().partition(|p| kind.far.is_none() || p[0][1] < kind.reach);
        all.crowd.add(kind.near, near);
        all.solid.push(kind.solid);
        if let Some(shape) = kind.far {
            all.crowd.add(shape, far);
            all.solid.push(kind.solid);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_that_grows_is_whole() {
        let Planted { crowd, solid } = grow();
        assert!(crowd.kinds.len() <= 128 && solid.len() == crowd.kinds.len());
        for (n, shape) in crowd.kinds.iter().enumerate() {
            assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()), "{n}");
            for p in shape.points.as_chunks::<POINT>().0 {
                assert!(p.iter().all(|v| v.is_finite()), "{n}: {p:?}");
                assert!((0.0..super::super::leaf::KINDS as f32).contains(&p[6]) && (-1.01..=1.01).contains(&p[7]) && (-0.01..=1.01).contains(&p[9]), "{n}: {p:?}");
            }
        }
        // None of it is right before the eye.
        for (n, (kind, (first, count))) in crowd.kinds.iter().zip(&crowd.places.runs).enumerate() {
            for place in &crowd.places.all[*first as usize..(first + count) as usize] {
                let m = stands(place);
                for p in kind.points.as_chunks::<POINT>().0 {
                    let [x, y, z]: V3 = std::array::from_fn(|r| dot([m[4 * r], m[4 * r + 1], m[4 * r + 2]], [p[0], p[1], p[2]]) + m[4 * r + 3]);
                    assert!(!(0.0..2.2).contains(&y) || (x - EYE[0]).abs() > 0.45 || !(0.9..2.2).contains(&z), "{n}: {x} {y} {z}");
                }
            }
        }
    }

    #[test]
    fn a_way_goes_into_one_number() {
        for n in [[0.0, 0.0, 1.0], [0.6, 0.0, 0.8], [-0.3, 0.5, 0.81]] {
            let m = stands(&[[0.0; 4], [1.0, 0.0, leaned(unit(n)), 0.0]]);
            assert!((m[2] - unit(n)[0]).abs() < 0.01 && (m[6] - unit(n)[1]).abs() < 0.01);
        }
    }
}
