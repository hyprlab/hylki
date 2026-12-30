//! A coral reef from within the water: walls of coral to both sides, light
//! that the waves break into beams, and whoever swims by.

use std::f32::consts::{PI, TAU};

use glow::HasContext;

use super::kept::keeps;
use super::super::gl::{Canvas, Gl, Kept, Mesh, Program, Table, Uniforms};
use super::clouds::{self, SIDE};
use super::eye::Eye;
use super::guests::{self, Guests, ROW, SHAPES};
use super::colony::{
    self, Kind, ANEMONE, BARREL, BRAIN, CLAM, CUSHION, FAN_A, FAN_B, FEATHERS, KINDS, KNOBS, LEAF_SIDE, LEATHER, PIPES, ROCKS, ROSE, STAGHORN, STAR, TABLE, TABLES, TREE, URCHIN,
};
use super::crabs::crab;
use super::garden::Taken;
use super::eels::moray;
use super::ground::{Ground, Make};
use super::morays::HOLES;
use super::octopus::{octopus, DENS};
use super::sea::{jelly, manta, squid};
use super::seahorses::seahorse;
use super::shape::{faces, mix, rough, step, unit, Dice, Shape, PARTS};
use super::sky::program;
use super::sights::{both, From, Sights, Sorted};
use super::stand::{stands, Crowd, Place, Stand};
use super::swimmers::{self, shark, turtle};
use super::{Frame, Ready, Set, POOR};

const OVER: &str = include_str!("over.glsl");
const SEA: &str = concat!(include_str!("net.glsl"), include_str!("reef.glsl"), include_str!("shade.glsl"));

const SWIMMERS: &str = include_str!("animal.glsl");
/// How all that swims or crawls moves, and what it looks like.
pub(super) const MOVES: &str = concat!(include_str!("animal.vert"), include_str!("dwellers.vert"));
pub(super) const COATS: &str = concat!(include_str!("animal.frag"), include_str!("dwellers.frag"));

const SHADED: [f32; 4] = [-14.0, 0.0, 28.0, 28.0];
const SHADE_SIDE: i32 = 1024;

/// The lane of sand between the walls.
pub(super) fn lane(y: f32) -> f32 {
    0.8 * (y * 0.27 + 0.6).sin()
}

/// Where one sees it from.
pub(super) const EYE: [f32; 3] = [0.0, 0.0, -6.9];

/// How high the bottom lies; the surface is at 0.
pub(super) fn bed(x: f32, y: f32) -> f32 {
    lies(x, y, 1.0) - 9.0 * step(20.0, 40.0, y)
}

/// The same where it does not fall away at the end of the reef: the walls run
/// out there, and the sand goes on until the water hides it.
fn plain(x: f32, y: f32) -> f32 {
    lies(x, y, 1.0 - step(19.0, 36.0, y))
}

/// With walls of so much of their height.
fn lies(x: f32, y: f32, high: f32) -> f32 {
    let off = (x - lane(y)).abs();
    let wall = high * step(1.5 + 0.10 * y, 5.0 + 0.16 * y, off);
    let lumps = rough(x * 0.42, y * 0.42, 7, 4, 0.55);
    -10.1 + wall * (4.0 + 2.2 * lumps) + 0.9 * lumps * step(1.0, 3.0, off) + 0.06 * rough(x, y, 9, 2, 0.5)
}

/// From here on the plain make of everything will do, but for a few
/// whose twigs and folds show from farther off.
const FAR: f32 = 7.5;
const FAR_FINE: f32 = 12.0;

/// Where in the list of kinds one stands that is so far off.
fn made(kind: usize, y: f32, size: f32) -> usize {
    let far = if matches!(kind, TABLE | TABLES | LEATHER) || size > 1.65 && (ROCKS..CLAM).contains(&kind) { FAR_FINE } else { FAR };
    kind + if y < far { 0 } else { KINDS }
}

/// Which way something there grows: up, and out from the slope by `part`. Two
/// numbers from -1 to 1 in one.
pub(super) fn lean(x: f32, y: f32, part: f32) -> f32 {
    let n = faces(bed, x, y, 0.35);
    let up = unit([n[0] * part, n[1] * part, mix(1.0, n[2], part)]);
    let half = |v: f32| (v * 0.5 + 0.5).clamp(0.0, 0.999);
    (half(up[0]) * 1000.0).floor() + half(up[1])
}

/// The kind, where, how large, how turned and in which of its colors.
const CHOSEN: [(usize, f32, f32, f32, f32, usize); 18] = [
    (FAN_A, -3.35, 3.9, 1.25, 0.30, 0),
    (FAN_A, 3.85, 4.5, 1.55, -0.30, 3),
    (ANEMONE, 4.75, 7.35, 1.35, 0.0, 0),
    (ANEMONE, -3.3, 6.6, 1.25, 0.0, 1),
    (STAGHORN, -2.35, 2.75, 1.05, 0.0, 0),
    (TREE, -1.85, 3.55, 0.95, 0.0, 0),
    (CUSHION, 1.62, 3.75, 0.80, 0.0, 0),
    (ROSE, 2.75, 3.6, 1.05, 2.0, 1),
    (BRAIN, -1.55, 4.55, 0.95, 0.0, 0),
    (TABLE, -4.6, 6.3, 1.5, 0.0, 0),
    (TABLES, 3.3, 5.6, 1.5, 0.0, 1),
    (KNOBS, 1.80, 4.9, 1.0, 0.0, 1),
    (PIPES, 2.55, 4.7, 1.1, 1.0, 0),
    (TREE, 5.3, 6.1, 1.2, 0.0, 1),
    (BARREL, -2.35, 5.6, 1.0, 0.0, 0),
    (FAN_A, 5.6, 7.4, 1.6, 0.2, 1),
    (FAN_B, -5.1, 6.6, 1.6, -0.1, 3),
    (CLAM, -0.95, 4.0, 0.62, 0.5, 0),
];

/// How high the reef is with all that stands on `bed`, and of what. `shape` says
/// which make of a kind is seen at a place.
pub(super) fn ground<'a>(bed: fn(f32, f32) -> f32, shape: impl Fn(usize, &Place) -> &'a Shape, all: &[(usize, Place)]) -> Ground {
    let make = |kind: usize| match kind {
        ROCKS..CLAM => Make::Stone,
        FAN_A | FAN_B | TREE | ANEMONE | FEATHERS | URCHIN => Make::Soft,
        _ => Make::Coral,
    };
    Ground::new(bed, all.iter().map(|(kind, place)| (shape(*kind, place), place, make(*kind))))
}

pub(super) fn grow() -> (Crowd, Ground) {
    let (near, far) = std::thread::scope(|s| {
        let near = s.spawn(|| colony::kinds(true));
        (near.join().expect("the corals"), colony::kinds(false))
    });
    let mut found: Vec<Vec<Place>> = (0..2 * KINDS).map(|_| Vec::new()).collect();
    let mut all = Vec::new();
    settle(&near, |kind, mut place| {
        let [x, y, ..] = place[0];
        place[0][2] += plain(x, y) - bed(x, y);
        found[made(kind, place[0][1], place[1][0])].push(place);
        all.push((kind, place));
    });
    let ground = ground(plain, |kind, _| &far[kind].shape, &all);
    let mut crowd = Crowd::default();
    for (kind, mut run) in near.into_iter().chain(far).zip(found) {
        run.sort_by(|a, b| a[0][1].total_cmp(&b[0][1]));
        crowd.add(kind.shape, run);
    }
    (crowd, ground)
}

/// Stones on the floor for the octopuses to hide behind: where, and how
/// large.
const COVER: [(f32, f32, f32); 6] = [(0.66, 9.74, 0.65), (-1.76, 9.92, 0.70), (3.0, 8.7, 1.8), (1.28, 8.94, 0.80), (1.52, 12.35, 0.90), (-1.70, 10.62, 0.75)];

/// Find each of the `near` kinds its places.
pub(super) fn settle(near: &[Kind], mut put: impl FnMut(usize, Place)) {
    // A moray's hole is a gap between three stones, open to where it looks.
    for (n, ([x, y], looks, long, _)) in HOLES.into_iter().enumerate() {
        let wide = long.sqrt();
        for (k, a) in [-1.9, PI, 1.9].into_iter().enumerate() {
            let (x, y) = (x + (looks + a).cos() * 0.45 * wide, y + (looks + a).sin() * 0.45 * wide);
            let hue = f32::from(near[ROCKS].hues[0]) + 0.3 + 0.2 * k as f32;
            put(ROCKS + (n + k) % 2, [[x, y, bed(x, y) - 0.08, 2.1 * (n + 3 * k) as f32], [0.42 * wide, hue, lean(x, y, 0.35), 0.0]]);
        }
    }
    // Nothing grows where an octopus hides.
    let dens = || DENS.iter().flat_map(|(_, dens, ledges)| dens.iter().map(|at| (at, 0.90)).chain(ledges.iter().map(|at| (at, 0.45))));
    let mut put = |kind: usize, place: Place| {
        let ([x, y, ..], size) = (place[0], place[1][0]);
        let grows = !(ROCKS..CLAM).contains(&kind);
        // And nothing at all in a moray's hole, or right before it.
        let k = &near[kind];
        let reach = size
            * match kind {
                // A leaf is wide, but there is not much before or behind it.
                FAN_A | FAN_B => 0.45 * k.reach,
                ROCKS..CLAM => 0.85 * k.reach,
                _ => 1.05 * k.reach.max(0.65 * k.high),
            };
        if HOLES.iter().any(|([a, b], looks, long, _)| {
            [0.0, 0.25, 0.5].iter().any(|far| (a + looks.cos() * far * long - x).hypot(b + looks.sin() * far * long - y) < 0.16 + reach)
        }) {
            return;
        }
        if !grows || dens().all(|([a, b], leaf)| (a - x).hypot(b - y) > 0.20 + if matches!(kind, FAN_A | FAN_B) { leaf } else { 0.90 } * size * near[kind].reach) {
            put(kind, place);
        }
    };
    let mut dice = Dice::new(63);
    let mut taken = Taken::default();
    let mut set = |dice: &mut Dice, kind: usize, (x, y): (f32, f32), size: f32, turn: f32, hue: usize| {
        let k = &near[kind];
        let hue = f32::from(k.hues[hue % k.hues.len()]) + dice.roll() * 0.98;
        // Never out of the water, nor so near to it that it would show.
        let z = bed(x, y) - 0.05;
        let size = size.min((-0.8 - z) / k.high);
        let part = match kind {
            FAN_A | FAN_B => 0.3,
            // A vessel stands up: on its side one would look into it.
            BARREL => 0.18,
            PIPES => 0.55,
            _ => 0.85,
        };
        put(kind, [[x, y, z, turn], [size, hue, lean(x, y, part), k.soft]]);
    };
    // What stands nearest is put there, not left to chance.
    for (kind, x, y, size, turn, hue) in CHOSEN {
        let room = if kind == ANEMONE { 1.3 } else { 0.8 };
        taken.take(x, y, size * near[kind].reach * room, 0.0);
        if kind == ANEMONE {
            // Nothing in front of it, nor where its clownfish swim: they are
            // to be seen, and not to swim into a rock.
            for part in [0.93, 0.86, 0.72, 0.58] {
                taken.take(x * part, y * part, 0.80, 0.0);
            }
            taken.take(x - 0.6 * x.signum(), y, 0.75, 0.0);
        }
        set(&mut dice, kind, (x, y), size, turn, hue);
    }
    let all: f32 = near[..ROCKS].iter().map(|k| k.often).sum();
    let mut lay = |count: usize, (small, large): (f32, f32), close: f32, rocks: bool| {
        for _ in 0..count {
            let y = dice.between(2.0_f32.powi(2), 25.0_f32.powi(2)).sqrt();
            let x = dice.between(-1.0, 1.0) * (y * 1.15 + 4.0);
            let off = (x - lane(y)).abs() - (1.35 + 0.08 * y);
            // Thick on the walls, a few on the sand.
            if off < 0.0 && dice.roll() > 0.03 || y < 3.0 && x.abs() < 1.6 {
                continue;
            }
            // The same kinds keep together, and so do their colors.
            let mut kind = if rocks { ROCKS + usize::from(dice.roll() > 0.5) } else { 0 };
            if !rocks {
                let keeps = 0.5 + 1.1 * rough(x * 0.37, y * 0.37, 41, 2, 0.5) + dice.about(0.30);
                let mut left = keeps.rem_euclid(1.0) * all;
                while kind + 1 < ROCKS && left > near[kind].often {
                    left -= near[kind].often;
                    kind += 1;
                }
            }
            let steep = faces(bed, x, y, 0.35)[2];
            // On a slope a barrel would show its hollow, or all of its foot.
            if kind == BARREL && steep < 0.80 {
                continue;
            }
            let k = &near[kind];
            let hue = 0.5 + 0.8 * rough(x * 0.45 + 9.0 * kind as f32, y * 0.45, 53, 2, 0.5) + dice.about(0.35);
            let hue = (hue.rem_euclid(1.0) * k.hues.len() as f32) as usize;
            let turn = if (FAN_A..=FAN_B).contains(&kind) { dice.about(0.6) } else { dice.roll() * TAU };
            let size = mix(k.sizes.0, k.sizes.1, dice.between(small, large)) * (1.0 + 0.02 * y);
            // Right before the eye a fan is but a sheet full of holes.
            if (FAN_A..=FAN_B).contains(&kind) && y < 7.5 && x.abs() < 0.3 * y {
                continue;
            }
            // A steep place has more room than it seems from above.
            if taken.take(x, y, (size * k.reach * mix(0.35, 1.0, steep)).min(0.95), close) {
                set(&mut dice, kind, (x, y), size, turn, hue);
            }
        }
    };
    lay(500, (0.3, 1.0), 0.90, true);
    lay(5000, (0.45, 1.0), 0.62, false);
    lay(22000, (0.0, 0.5), 0.42, false);
    // Those that crawl or sit about.
    for _ in 0..420 {
        let y = dice.between(2.0_f32.powi(2), 13.0_f32.powi(2)).sqrt();
        let side = if dice.roll() > 0.5 { 1.0 } else { -1.0 };
        let x = lane(y) + side * dice.between(0.5, 3.4 + 0.2 * y);
        let kind = [CLAM, STAR, STAR, URCHIN, URCHIN, FEATHERS, FEATHERS][(dice.roll() * 7.0) as usize % 7];
        // Feather stars climb to where the water moves; the others keep down.
        if (kind == FEATHERS) != (bed(x, y) > -8.6) || kind != FEATHERS && dice.roll() > 0.4 {
            continue;
        }
        let k = &near[kind];
        let size = dice.between(k.sizes.0, k.sizes.1);
        if taken.take(x, y, size * k.reach, if kind == FEATHERS { 0.2 } else { 0.7 }) {
            let (turn, hue) = (dice.roll() * TAU, (dice.roll() * 5.0) as usize);
            set(&mut dice, kind, (x, y), size, turn, hue);
        }
    }
    // And one on each ledge they go up to.
    let ledges = DENS.into_iter().flat_map(|(_, _, ledges)| ledges).map(|[x, y]| (*x, *y, 1.25));
    for (n, (x, y, size)) in COVER.into_iter().chain(ledges).enumerate() {
        let hue = f32::from(near[ROCKS].hues[0]) + 0.5;
        put(ROCKS + n % 2, [[x, y, bed(x, y) - 0.05, 1.3 * n as f32], [size, hue, lean(x, y, 0.35), 0.0]]);
    }
}

/// One of each kind, in the order of the guests' numbers for them, `grain`
/// times as fine as will do from far off.
pub(super) fn animals(grain: usize) -> [Shape; SHAPES] {
    std::array::from_fn(|kind| match kind {
        guests::CLOWN => swimmers::CLOWN.shape(grain),
        guests::TANG => swimmers::TANG.shape(grain),
        guests::SAIL => swimmers::SAIL.shape(grain),
        guests::BUTTERFLY => swimmers::BUTTERFLY.shape(grain),
        guests::IDOL => swimmers::IDOL.shape(grain),
        guests::ANGEL => swimmers::ANGEL.shape(grain),
        guests::ANTHIAS => swimmers::ANTHIAS.shape(grain),
        guests::CHROMIS => swimmers::CHROMIS.shape(grain),
        guests::FUSILIER => swimmers::FUSILIER.shape(grain),
        guests::PARROT => swimmers::PARROT.shape(grain),
        guests::GROUPER => swimmers::GROUPER.shape(grain),
        guests::GRAMMA => swimmers::GRAMMA.shape(grain),
        guests::FLAME => swimmers::FLAME.shape(grain),
        guests::QUEEN => swimmers::QUEEN.shape(grain),
        guests::POWDER => swimmers::POWDER.shape(grain),
        guests::TRIGGER => swimmers::TRIGGER.shape(grain),
        guests::COPPER => swimmers::COPPER.shape(grain),
        guests::SHARK => shark(grain),
        guests::TURTLE => turtle(grain),
        guests::MANTA => manta(grain),
        guests::SQUID => squid(grain),
        guests::OCTOPUS => octopus(grain),
        guests::MORAY => moray(grain),
        guests::SEAHORSE => seahorse(grain),
        guests::CRAB => crab(grain),
        _ => jelly(grain),
    })
}

pub(super) struct Built {
    sorted: Sorted,
    /// The same for the shade.
    rough: Crowd,
    ground: Ground,
    bed: Shape,
    animals: [Shape; SHAPES],
    block: Vec<u8>,
    leaves: Vec<u8>,
}
keeps!(Built { sorted, rough, ground, bed, animals, block, leaves });

impl Built {
    pub(super) fn new() -> Self {
        std::thread::scope(|s| {
            let block = s.spawn(clouds::block);
            let crowd = s.spawn(grow);
            let leaves = s.spawn(colony::branches);
            let sand = Shape::sheet(220, 200, |s, t| {
                let y = 0.5 + 79.5 * t.powf(1.9);
                let s = s * 2.0 - 1.0;
                let x = lane(y) + s * (0.35 + 0.65 * s * s) * (7.0 + 1.6 * y);
                ([x, y, plain(x, y)], faces(plain, x, y, 0.08), [1.0, 0.0, 0.0, 0.0])
            });
            let (crowd, ground) = crowd.join().expect("the corals");
            let from = From::new(&eye(1.0));
            let (sorted, rough) = both(&crowd, from, stands, SHADED[2] / SHADE_SIDE as f32);
            Self { sorted, rough, ground, bed: from.ground(&sand), animals: animals(1), block: block.join().expect("the block"), leaves: leaves.join().expect("the fans") }
        })
    }
}

fn eye(room: f32) -> Eye {
    Eye::new(EYE, 0.0, 0.10, 54.0_f32.to_radians(), room)
}

pub(super) struct Reef {
    block: Table,
    leaves: Table,
    sights: Sights,
    rough: Stand,
    bed: Mesh,
    animals: Vec<Mesh>,
    square: Mesh,
    blue: Program,
    coral: Program,
    /// Where it is, which is found out first.
    cover: Program,
    above: Program,
    animal: Program,
    beams: Program,
    shade: Canvas,
    guests: Guests,
    places: Table,
    fours: Vec<f32>,
    secs: Option<f32>,
    taken: u32,
}

impl Reef {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let over = |name, vertex: &str, fragment: &str| program(gl, name, &[vertex], &[OVER, SEA, fragment]);
        let (sees, grows) = (include_str!("sky.vert"), include_str!("reef.vert"));
        let mesh = |s: &Shape| gl.large_mesh(&s.points, &s.order, &PARTS);
        Ok(Self {
            block: gl.block(SIDE as i32, &built.block)?,
            leaves: gl.sheet(2 * LEAF_SIDE as i32, LEAF_SIDE as i32, &built.leaves)?,
            sights: Sights::new(gl, &built.sorted)?,
            rough: Stand::new(gl, &built.rough)?,
            bed: mesh(&built.bed)?,
            animals: built.animals.iter().map(mesh).collect::<Result<_, _>>()?,
            square: gl.grid(1)?,
            blue: over("the blue", sees, include_str!("reef.blue.frag"))?,
            coral: over("coral", grows, include_str!("reef.coral.frag"))?,
            cover: over("reef cover", grows, include_str!("reef.cover.frag"))?,
            above: over("reef shade", grows, include_str!("forest.above.frag"))?,
            animal: program(gl, "animals", &[SWIMMERS, MOVES], &[OVER, SEA, SWIMMERS, COATS])?,
            beams: over("reef beams", sees, include_str!("reef.beams.frag"))?,
            shade: gl.canvas(SHADE_SIDE, SHADE_SIDE, 1)?,
            guests: Guests::new(built.ground.clone()),
            places: gl.table(ROW as i32, 2, &vec![0.0; ROW * 8], Kept::Fours)?,
            fours: Vec::new(),
            secs: None,
            taken: 0,
        })
    }

    fn with<'a>(&self, frame: &'a Frame, program: &'a Program) -> Uniforms<'a> {
        let u = frame.gl.use_program(program);
        frame.eye.show(&u, false);
        u.table("uBlock", 0, self.block)
            .picture("uShade", 1, Some(&self.shade.picture))
            .v4("uShaded", SHADED)
            .f("uSecs", frame.secs)
            .f("uExposure", 1.0)
            .f("uFlat", 0.0)
            .v2("uSize", frame.size.0 as f32, frame.size.1 as f32);
        u
    }

    /// The bed and what stands on it, in full or as the `shade` has it.
    fn draw_reef(&self, frame: &Frame, u: &Uniforms, shade: bool) {
        u.table("uLeaves", 3, self.leaves);
        u.i("uFirst", -1);
        if shade {
            self.rough.show(u, 2);
            frame.gl.draw(&self.bed);
            self.rough.draw(frame.gl, u, frame.plenty.detail);
        } else {
            self.sights.show(u, 2);
            frame.gl.draw(&self.bed);
            self.sights.draw(frame.gl, u, frame.plenty.detail);
        }
    }
}

impl Set for Reef {
    fn eye(&self, room: f32) -> Eye {
        eye(room)
    }

    fn ready(&mut self, _: &Frame) -> Result<Ready, String> {
        Ok(Ready::Done)
    }

    fn paint(&mut self, frame: &Frame, picture: &Canvas) -> Result<(), String> {
        let gl = frame.gl;
        self.sights.look(gl, &frame.eye);
        let gone = self.secs.map_or(0.0, |was| (frame.secs - was).clamp(0.0, 0.5));
        self.secs = Some(frame.secs);
        self.guests.go_on(gone);
        let runs = self.guests.places(frame.secs, &mut self.fours);
        gl.change_table(self.places, ROW as i32, 2, &self.fours);
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.disable(glow::BLEND);
            gl.raw.enable(glow::DEPTH_TEST);
        }
        if self.taken.is_multiple_of(6) {
            gl.onto(&self.shade);
            let u = self.with(frame, &self.above);
            u.f("uFlat", 1.0);
            self.draw_reef(frame, &u, true);
            gl.settle(&self.shade);
        }
        self.taken = self.taken.wrapping_add(1);

        gl.onto(picture);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        self.with(frame, &self.blue);
        gl.draw(&self.square);
        // Where it all is first, then the light on what is seen of it.
        for (program, first) in [(&self.cover, true), (&self.coral, false)] {
            // SAFETY: as above.
            unsafe {
                gl.raw.enable(glow::DEPTH_TEST);
                gl.raw.color_mask(!first, !first, !first, !first);
                gl.raw.depth_func(if first { glow::LESS } else { glow::EQUAL });
            }
            let u = self.with(frame, program);
            self.draw_reef(frame, &u, false);
        }
        // SAFETY: as above.
        unsafe { gl.raw.depth_func(glow::LESS) };
        let u = self.with(frame, &self.animal);
        u.table("uPlaces", 2, self.places);
        for (shape, (mesh, (first, count))) in self.animals.iter().zip(runs).enumerate() {
            if count == 0 {
                continue;
            }
            if shape == guests::JELLY {
                // One sees through them.
                // SAFETY: as above.
                unsafe {
                    gl.raw.enable(glow::BLEND);
                    gl.raw.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                    gl.raw.depth_mask(false);
                }
            }
            // Without a card a few of a school have to do.
            let count = if frame.plenty.detail <= POOR.detail { count.min(16) } else { count };
            u.i("uFirst", first).i("uKind", shape as i32);
            gl.draw_many(mesh, count);
        }
        // SAFETY: as above.
        unsafe {
            gl.raw.depth_mask(true);
            gl.raw.disable(glow::DEPTH_TEST);
            gl.raw.enable(glow::BLEND);
            gl.raw.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        }
        self.with(frame, &self.beams);
        gl.draw(&self.square);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::BLEND) };
        Ok(())
    }

    fn close(self: Box<Self>, gl: &Gl) {
        for p in [self.blue, self.coral, self.cover, self.above, self.animal, self.beams] {
            gl.drop_program(p);
        }
        for m in self.animals.into_iter().chain([self.bed, self.square]) {
            gl.drop_mesh(m);
        }
        self.sights.close(gl);
        self.rough.close(gl);
        gl.drop_table(self.block);
        gl.drop_table(self.leaves);
        gl.drop_table(self.places);
        gl.drop_canvas(self.shade);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lane_is_free_and_the_reef_stays_under_water() {
        for y in [3.0, 8.0, 16.0] {
            assert!(bed(lane(y), y) < -9.0 && bed(lane(y) + 9.0, y) > -9.0, "{y}");
            assert_eq!(bed(1.0, y), plain(1.0, y));
        }
        // The sand goes on where the reef ends, and never climbs up again.
        for (x, y) in [(0.0, 30.0), (20.0, 40.0), (-50.0, 60.0), (90.0, 79.0)] {
            assert!((-10.6..-8.9).contains(&plain(x, y)), "{x} {y}: {}", plain(x, y));
        }
        let (crowd, _) = grow();
        assert_eq!(crowd.kinds.len(), crowd.places.runs.len());
        assert!(crowd.places.all.len() > 1500, "{}", crowd.places.all.len());
        assert!(crowd.places.all.iter().all(|[at, how]| at[2] + 1.2 * how[0] < -0.5));
    }

    #[test]
    fn a_clownfish_lives_by_an_anemone_and_clear_of_the_rocks() {
        let mut stands = Vec::new();
        settle(&colony::kinds(false), |kind, place| stands.push((kind, place[0], place[1][0])));
        for home in guests::HOMES.iter().filter(|h| h.shape == guests::CLOWN) {
            let [x, y, z] = home.at;
            let off = |at: &[f32; 4]| ((at[0] - x).powi(2) + (at[1] - y).powi(2) + (at[2] - z).powi(2)).sqrt();
            assert!(stands.iter().any(|(kind, at, _)| *kind == ANEMONE && off(at) < 0.9), "{:?}", home.at);
            for (kind, at, size) in stands.iter().filter(|(kind, ..)| (ROCKS..CLAM).contains(kind)) {
                assert!(off(at) > 0.62 * size + home.room[0], "{kind} at {at:?} by {:?}", home.at);
            }
            assert!(z - bed(x, y) > 2.0 * home.room[2], "{:?}", home.at);
        }
    }
}
