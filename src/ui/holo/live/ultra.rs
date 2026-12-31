//! The reef for a card that has power to spare: every polyp there, and light
//! that is followed on its way. What stands is drawn once for what it is, the
//! light is traced or guessed for each point of that, gathered over the
//! pictures that follow each other, and only then made into one.

pub(super) mod bake;
pub(super) mod card;
mod growth;
pub(super) mod rays;
pub(super) mod settle;
pub(super) mod skins;
pub(super) mod targets;
pub(super) mod tracer;

use std::sync::Arc;

use glow::HasContext;

pub(in crate::ui) use card::able;
use card::{Ids, Shares};

use super::kept::keeps;
use super::super::gl::{Canvas, Gl, Kept, Mesh, Picture, Program, Table, Uniforms};
use super::clouds::{self, SIDE};
use super::colony::{self, FAN_A, FAN_B, KINDS, LEAF_SIDE, ROCKS};
use super::eye::Eye;
use super::ground::Ground;
use super::guests::{self, Guests, ROW, SHAPES};
use super::octopus::stand_ins;
use super::reef::{animals, bed, EYE, ground, lane, lean, settle, COATS, MOVES};
use super::shape::{cross, dot, faces, step, unit, Dice, Shape, PARTS, POINT, V3};
use super::sky::program;
use super::stand::{stands, Crowd, Place, Stand};
use super::{Frame, Ready, Set, Site};
use rays::{Follows, Rays, Scene, Stands, Thing, BEAST, BEASTLY, HUES, LIVES, SAND};
use settle::{Film, Settle, Shade, Sheets, Shot};
use targets::{sheet, soften, Of, Target};
use tracer::Tracer;

const TAU: &str = "const float TAU = 6.2831853;\n";
const WATER: &str = include_str!("ultra/water.glsl");
const SEA: &str = include_str!("ultra/sea.glsl");
const MADE: &str = include_str!("ultra/made.glsl");
const TURNED: &str = include_str!("ultra/stand.glsl");
const SKIN: &str = include_str!("ultra/skin.glsl");

/// Toward the sun, as in water.glsl.
const SUN: V3 = [0.235, 0.355, 0.9048];
/// The points of the net of light, a side, and of the picture from the sun.
const NET: i32 = 1024;
const SHADE: i32 = 2048;
/// How deep the net is laid out: about where the reef is.
const DEEP: f32 = 6.5;

/// What the colors are, as colony.rs numbers them: where a thing is old, over
/// most of it, and where it still grows. Taken from the living ones, which
/// are browner than one remembers.
const LIVING: [[V3; 3]; 11] = [
    [[0.060, 0.032, 0.014], [0.300, 0.170, 0.070], [0.780, 0.610, 0.360]],
    [[0.018, 0.038, 0.014], [0.130, 0.190, 0.050], [0.480, 0.620, 0.220]],
    [[0.040, 0.018, 0.075], [0.250, 0.125, 0.400], [0.700, 0.540, 0.860]],
    [[0.110, 0.022, 0.040], [0.560, 0.180, 0.240], [0.920, 0.620, 0.620]],
    [[0.014, 0.028, 0.090], [0.070, 0.170, 0.470], [0.400, 0.640, 0.920]],
    [[0.130, 0.032, 0.008], [0.640, 0.200, 0.030], [0.920, 0.560, 0.200]],
    [[0.090, 0.068, 0.040], [0.460, 0.370, 0.230], [0.880, 0.800, 0.630]],
    [[0.030, 0.026, 0.026], [0.170, 0.135, 0.110], [0.380, 0.330, 0.270]],
    [[0.095, 0.006, 0.020], [0.430, 0.026, 0.055], [0.820, 0.260, 0.240]],
    [[0.110, 0.055, 0.008], [0.600, 0.390, 0.040], [0.930, 0.780, 0.300]],
    [[0.004, 0.004, 0.007], [0.018, 0.014, 0.026], [0.095, 0.075, 0.120]],
];

/// What the animals are of when they are seen in something else.
const BEASTS: [V3; SHAPES] = [
    [0.75, 0.25, 0.05],
    [0.02, 0.09, 0.55],
    [0.90, 0.65, 0.02],
    [0.80, 0.50, 0.05],
    [0.50, 0.48, 0.38],
    [0.40, 0.33, 0.20],
    [0.85, 0.32, 0.20],
    [0.12, 0.50, 0.50],
    [0.35, 0.50, 0.65],
    [0.20, 0.50, 0.42],
    [0.65, 0.12, 0.06],
    [0.55, 0.20, 0.35],
    [0.85, 0.12, 0.02],
    [0.35, 0.50, 0.25],
    [0.10, 0.35, 0.70],
    [0.18, 0.16, 0.10],
    [0.80, 0.55, 0.35],
    [0.35, 0.38, 0.38],
    [0.25, 0.17, 0.07],
    [0.08, 0.10, 0.13],
    [0.70, 0.62, 0.55],
    [0.45, 0.16, 0.08],
    [0.24, 0.24, 0.08],
    [0.70, 0.62, 0.48],
    [0.50, 0.10, 0.04],
    [0.85, 0.60, 0.68],
];

/// How near a kind has to be for every polyp of it to be there, and how near
/// for the make that High has of it. Past the first of these a polyp is
/// smaller than a point of the picture.
fn reach(kind: usize) -> (f32, f32) {
    match kind {
        FAN_A | FAN_B => (7.2, 9.5),
        colony::TABLE | colony::TABLES => (6.6, 12.0),
        colony::LEATHER | colony::BRAIN => (5.0, 14.0),
        colony::TREE => (6.0, 11.0),
        11 | colony::ANEMONE => (8.5, 11.0),
        0 | 1 => (6.0, 10.0),
        colony::BARREL | colony::PIPES => (9.0, 14.0),
        ROCKS | 18 => (8.0, 13.0),
        _ => (6.4, 11.0),
    }
}

/// Whether a thing so large there is in the picture, in a window up to two
/// and a half times as wide as it is high. The eye stays where it is.
fn in_sight([x, y, z, _]: [f32; 4], size: f32) -> bool {
    let (up, reach) = (z - EYE[2], 2.1 * size);
    x.abs() < 1.28 * y + reach && up < 0.62 * y + reach && up > -0.42 * y - reach
}

/// How high the bottom lies, with the ripples in its sand.
fn floor(x: f32, y: f32) -> f32 {
    let off = (x - lane(y)).abs();
    let sandy = step(3.2 + 0.10 * y, 1.4 + 0.08 * y, off) * step(16.0, 9.0, y);
    let a = y * 23.0 + 2.6 * (x * 1.3).sin() + 5.0 * super::shape::rough(x * 0.35, y * 0.35, 19, 2, 0.5);
    // Steep on one side and flat on the other, and gone in places.
    let wave = a.sin() + 0.28 * (2.0 * a + 0.9).sin();
    let some = step(-0.45, 0.35, super::shape::rough(x * 0.5, y * 0.5, 29, 2, 0.5));
    bed(x, y) + sandy * (0.016 * wave * some + 0.012 * super::shape::rough(x * 3.1, y * 3.1, 31, 3, 0.5))
}

/// Which sides of a shape can be seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sides {
    /// It is closed, or as good as that.
    Outer,
    /// It is as thin as a leaf.
    Both,
    /// It is flat, and a picture says where there is something.
    Picture,
}

pub(super) struct Built {
    ground: Ground,
    /// The kinds near by, then as High has them, then as they are far off.
    crowd: Crowd,
    bed: Shape,
    animals: [Shape; SHAPES],
    block: Vec<u8>,
    leaves: Vec<u8>,
    skins: Vec<u8>,
}
keeps!(Built { ground, crowd, bed, animals, block, leaves, skins });

impl Built {
    pub(super) fn new() -> Self {
        std::thread::scope(|s| {
            // What takes longest goes first.
            s.spawn(skins::Furrows::get);
            let block = s.spawn(clouds::block);
            let crowd = s.spawn(grow);
            let leaves = s.spawn(colony::branches);
            let skins = s.spawn(skins::sheets);
            let beasts = s.spawn(|| animals(3));
            let sand = Shape::sheet(560, 520, |s, t| {
                let y = 0.5 + 45.0 * (0.30 * t + 0.70 * t.powf(3.0));
                let s = s * 2.0 - 1.0;
                let x = lane(y) + s * (0.42 + 0.58 * s * s) * (6.0 + 1.6 * y);
                ([x, y, floor(x, y)], faces(floor, x, y, 0.012 + 0.002 * y), [1.0, 0.0, 0.0, 0.0])
            });
            let done = "part of the reef";
            let (crowd, ground) = crowd.join().expect(done);
            Self {
                ground,
                crowd,
                bed: sand,
                animals: beasts.join().expect(done),
                block: block.join().expect(done),
                leaves: leaves.join().expect(done),
                skins: skins.join().expect(done),
            }
        })
    }

    /// Which of the shapes rays meet for one that is drawn as shape `n`: far
    /// off a fan is a picture, which would stop them all.
    fn solid(n: usize) -> usize {
        if Self::sides(n) == Sides::Picture { (n - growth::ALL) % KINDS } else { n }
    }

    /// How shape `n` is to be drawn.
    fn sides(n: usize) -> Sides {
        match n.checked_sub(growth::ALL).map_or(n, |n| n % KINDS) {
            FAN_A | FAN_B if n >= growth::ALL => Sides::Picture,
            colony::ROSE | colony::LEATHER => Sides::Both,
            _ => Sides::Outer,
        }
    }

    /// The reef as rays meet it: its shapes, the bed and the animals after
    /// them, and all that stands still.
    fn rays(&self, on: (Shares, Ids)) -> Result<Rays, String> {
        // An octopus has no shape of its own, nor has a moray: rays meet pipes
        // and balls.
        let [pipe, ball] = stand_ins();
        let shapes: Vec<(&Shape, u32)> = self
            .crowd
            .kinds
            .iter()
            .map(|s| (s, LIVES))
            .chain([(&self.bed, SAND)])
            .chain(self.animals.iter().enumerate().map(|(n, s)| (if matches!(n, guests::OCTOPUS | guests::MORAY) { &pipe } else { s }, BEAST + n as u32)))
            .chain([(&ball, BEAST + guests::OCTOPUS as u32)])
            .collect();
        let mut things = vec![Thing { shape: self.crowd.kinds.len(), hue: 0, stands: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0] }];
        for (n, (first, count)) in self.crowd.places.runs.iter().enumerate() {
            let run = &self.crowd.places.all[*first as usize..(first + count) as usize];
            things.extend(run.iter().map(|p| Thing { shape: Self::solid(n), hue: p[1][1] as u32, stands: stands(p) }));
        }
        let how = Follows { code: rays::compiled(), told: size_of::<Scene>(), tint: |[open, how, out, young]| [open, how / 16.0, out, young], list: Vec::new() };
        Rays::new(on, &shapes, &things, ROW, &how)
    }
}

/// Where an animal is, with its body straight, as animal.vert has it.
fn swims(at: [f32; 4], how: [f32; 4]) -> Stands {
    let ((s, c), (sin, cos)) = (at[3].sin_cos(), how[2].sin_cos());
    let z = how[0];
    [c * cos * z, -s * z, -c * sin * z, at[0], s * cos * z, c * z, -s * sin * z, at[1], sin * z, 0.0, cos * z, at[2]]
}

fn grow() -> (Crowd, Ground) {
    let (near, plain, far) = std::thread::scope(|s| {
        let (near, plain, brains) = (s.spawn(growth::kinds), s.spawn(|| colony::kinds(true)), s.spawn(growth::brains_off));
        let mut far = colony::kinds(false);
        let (mut plain, [some, less]) = (plain.join().expect("the corals"), brains.join().expect("the corals"));
        plain[colony::BRAIN].shape = some;
        far[colony::BRAIN].shape = less;
        (near.join().expect("the corals"), plain, far)
    });
    let mut found: Vec<Vec<Place>> = (0..growth::ALL + 2 * KINDS).map(|_| Vec::new()).collect();
    let mut all = Vec::new();
    settle(&near[..KINDS], |kind, place| {
        all.push((kind, place));
        let (y, (all, some)) = (place[0][1], reach(kind));
        // What nobody sees still throws its shadow, and is mirrored.
        let seen = in_sight(place[0], place[1][0]);
        found[if y < all && seen { kind } else if y < some && seen { growth::ALL + kind } else { growth::ALL + KINDS + kind }].push(place);
    });
    let ground = ground(
        bed,
        |kind, place| {
            let (y, (all, some)) = (place[0][1], reach(kind));
            let kinds = if y < all { &near } else if y < some { &plain } else { &far };
            &kinds[kind].shape
        },
        &all,
    );
    let mut dice = Dice::new(88);
    // Weed on the rocks, where they face up.
    for rock in [ROCKS, ROCKS + 1] {
        let points = near[rock].shape.points.as_chunks::<POINT>().0;
        for place in found[rock].clone() {
            let m = stands(&place);
            let turned = |v: V3| -> V3 { std::array::from_fn(|r| dot([m[4 * r], m[4 * r + 1], m[4 * r + 2]], v)) };
            for _ in 0..34 {
                let p = points[(dice.roll() * points.len() as f32) as usize % points.len()];
                let n = unit(turned([p[3], p[4], p[5]]));
                if n[2] < 0.25 || p[6] < 0.35 {
                    continue;
                }
                let off = turned([p[0], p[1], p[2]]);
                let kind = if dice.roll() > 0.16 { growth::TUFT } else { growth::BLADES };
                let k = &near[kind];
                let size = dice.between(k.sizes.0, k.sizes.1);
                let half = |v: f32| (v * 0.5 + 0.5).clamp(0.0, 0.999);
                let up = unit([n[0], n[1], n[2] + 0.5]);
                let hue = f32::from(k.hues[(dice.roll() * k.hues.len() as f32) as usize % k.hues.len()]) + 0.98 * dice.roll();
                found[kind].push([[m[3] + off[0], m[7] + off[1], m[11] + off[2], dice.roll() * 6.28], [size, hue, (half(up[0]) * 1000.0).floor() + half(up[1]), k.soft]]);
            }
        }
    }
    // And what has broken off lies in the sand below.
    for _ in 0..420 {
        let y = dice.between(2.2_f32.powi(2), 13.0_f32.powi(2)).sqrt();
        let off = dice.about(1.0);
        let x = lane(y) + (off + 0.75 * off.signum()) * (0.9 + 0.09 * y);
        let k = &near[growth::RUBBLE];
        let size = dice.between(k.sizes.0, k.sizes.1);
        found[growth::RUBBLE].push([[x, y, floor(x, y) - 0.02, dice.roll() * 6.28], [size, f32::from(colony::STONE) + 0.98 * dice.roll(), lean(x, y, 0.9), 0.0]]);
    }
    let mut crowd = Crowd::default();
    for (kind, mut run) in near.into_iter().chain(plain).chain(far).zip(found) {
        run.sort_by(|a, b| a[0][1].total_cmp(&b[0][1]));
        crowd.add(kind.shape, run);
    }
    (crowd, ground)
}

/// The ground as Medium has it, and as High and Ultra do: what lives there has
/// to get about on both.
#[cfg(test)]
pub(super) fn grounds() -> &'static [Ground; 2] {
    static BOTH: std::sync::OnceLock<[Ground; 2]> = std::sync::OnceLock::new();
    BOTH.get_or_init(|| [super::reef::grow().1, grow().1])
}

/// The programs, by what they do.
struct Programs {
    net: Program,
    above: Program,
    beasts_above: Program,
    open: Program,
    stand: Program,
    fans: Program,
    coat: Program,
    animal: Program,
    clear: Program,
    guess: Program,
    light: Program,
    beams: Program,
    motes: Program,
}

impl Programs {
    fn new(gl: &Gl) -> Result<Self, String> {
        let page = include_str!("ultra/page.vert");
        let over = |name, parts: &[&str]| program(gl, name, &[page], &[&[TAU, WATER], parts].concat());
        let (stand, swims) = ([TURNED, include_str!("ultra/stand.vert")], [include_str!("animal.glsl"), MOVES]);
        let beast = |name, define: &str, parts: &[&str]| program(gl, name, &["#define MADE\n", swims[0], swims[1]], &[&["#define MADE\n", define, TAU, WATER], parts].concat());
        let coats = [include_str!("ultra/animal.glsl"), swims[0], COATS];
        Ok(Self {
            net: program(gl, "the net", &[TAU, WATER, SEA, include_str!("ultra/gathered.vert")], &[include_str!("ultra/gathered.frag")])?,
            above: program(gl, "from the sun", &stand, &[include_str!("ultra/above.frag")])?,
            beasts_above: beast("animals from the sun", "", &["in vec3 vRest;\nout vec4 oColor;\nvoid main() {\n    oColor = vec4(vRest.z, 0.0, 0.0, 1.0);\n}\n"])?,
            open: over("open water", &[SEA, MADE, include_str!("ultra/open.frag")])?,
            stand: program(gl, "corals", &stand, &[MADE, include_str!("ultra/stand.frag")])?,
            fans: program(gl, "fans", &stand, &["#define FANS\n", MADE, include_str!("ultra/stand.frag")])?,
            coat: over("coats", &[TURNED, SKIN, include_str!("ultra/coat.frag")])?,
            animal: beast("animals", "", &[&[MADE], &coats[..]].concat())?,
            clear: beast("jellyfish", "#define CLEAR\nout vec4 oColor;\n", &coats)?,
            guess: over("guessed light", &[include_str!("ultra/guess.frag")])?,
            light: over("light", &["const float TILE = 14.0;\nconst float SHINY = 2.0;\n", include_str!("ultra/light.frag")])?,
            beams: over("beams", &["const float TILE = 14.0;\n", include_str!("ultra/beams.frag")])?,
            motes: program(gl, "motes", &[include_str!("ultra/motes.vert")], &[TAU, WATER, include_str!("ultra/motes.frag")])?,
        })
    }

    fn close(self, gl: &Gl) {
        let Self { net, above, beasts_above, open, stand, fans, coat, animal, clear, guess, light, beams, motes } = self;
        for p in [net, above, beasts_above, open, stand, fans, coat, animal, clear, guess, light, beams, motes] {
            gl.drop_program(p);
        }
    }
}

/// From the world to the picture the sun has of the reef.
fn from_sun() -> [f32; 16] {
    let side = unit(cross(SUN, [0.0, 1.0, 0.0]));
    let other = cross(side, SUN);
    let mid = [0.0, 10.5, -8.0];
    let (wide, high, deep) = (13.0, 13.0, 30.0);
    let row = |v: V3, by: f32| [v[0] / by, v[1] / by, v[2] / by, -dot(v, mid) / by];
    // What is nearest to the sun is in front.
    let rows = [row(side, wide), row(other, high), row(SUN.map(|c| -c), deep), [0.0, 0.0, 0.0, 1.0]];
    std::array::from_fn(|n| rows[n % 4][n / 4])
}

pub(super) struct Reef {
    /// As High has it: no rays, and less looked up for the light.
    lean: bool,
    built: Arc<Built>,
    block: Table,
    leaves: Table,
    skins: Table,
    stand: Stand,
    bed: Mesh,
    animals: Vec<Mesh>,
    square: Mesh,
    waves: Mesh,
    programs: Programs,
    net: Picture,
    nets: Target,
    shade: Shade,
    beasts: Shade,
    sheets: Option<Sheets>,
    settle: Settle,
    tracer: Tracer,
    guests: Guests,
    /// Where the animals are, and where they were in the last picture.
    places: [Table; 2],
    /// Which of the places then were which shape's.
    runs: Option<[(i32, i32); SHAPES]>,
    fours: Vec<f32>,
    secs: Option<f32>,
    taken: u32,
    /// How many pictures the gathered light and the edges go back.
    since: u32,
}

impl Reef {
    pub(super) fn new(gl: &Gl, built: &Arc<Built>, lean: bool) -> Result<Self, String> {
        if gl.software {
            return Err("there is no card".into());
        }
        let version = gl.raw.version();
        if (version.major, version.minor) < (3, 2) {
            return Err("this OpenGL draws on no floats".into());
        }
        let mesh = |s: &Shape| gl.large_mesh(&s.points, &s.order, &PARTS);
        let table = || gl.table(ROW as i32, 2, &vec![0.0; ROW * 8], Kept::Fours);
        let net = sheet(gl, (NET, NET), Of::Tile)?;
        Ok(Self {
            lean,
            block: gl.block(SIDE as i32, &built.block)?,
            leaves: gl.sheet(2 * LEAF_SIDE as i32, LEAF_SIDE as i32, &built.leaves)?,
            skins: gl.sheets(skins::SIDE as i32, &built.skins)?,
            stand: Stand::new(gl, &built.crowd)?,
            bed: mesh(&built.bed)?,
            animals: built.animals.iter().map(mesh).collect::<Result<_, _>>()?,
            square: gl.grid(1)?,
            waves: gl.grid(250)?,
            programs: Programs::new(gl)?,
            net,
            nets: Target::new(gl, &[net], None)?,
            shade: Shade::new(gl, SHADE)?,
            beasts: Shade::new(gl, SHADE / 2)?,
            sheets: None,
            settle: Settle::new(gl, &Film { vivid: 1.12, bright: 1.85, crisp: 0.55, flows: false, grows: false })?,
            tracer: Tracer::default(),
            guests: Guests::new(built.ground.clone()),
            places: [table()?, table()?],
            runs: None,
            fours: Vec::new(),
            secs: None,
            taken: 0,
            since: 0,
            built: built.clone(),
        })
    }

    /// Trace rays or do without, as the settings have it and the card can.
    fn choose(&mut self, gl: &Gl, wanted: bool) {
        let built = &self.built;
        let build = || {
            let built = built.clone();
            move |on| built.rays(on)
        };
        self.tracer.choose(gl, &mut self.sheets, wanted, build);
    }

    fn fit(&mut self, gl: &Gl, size: (i32, i32)) -> Result<(), String> {
        if self.tracer.fit(gl, &mut self.sheets, size)? {
            self.since = 0;
        }
        Ok(())
    }

    /// The net of light the waves make just now.
    fn draw_net(&self, frame: &Frame) {
        let gl = frame.gl;
        self.nets.onto(gl, 0.0);
        // Each color is bent by a little more than the one before.
        for (n, off) in [0.965, 1.0, 1.035].into_iter().enumerate() {
            let u = gl.use_program(&self.programs.net);
            u.f("uSecs", frame.secs).f("uDeep", DEEP * off);
            // SAFETY: plain state on the current context.
            unsafe {
                gl.raw.enable(glow::BLEND);
                gl.raw.blend_func(glow::ONE, glow::ONE);
                gl.raw.color_mask(n == 0, n == 1, n == 2, false);
            }
            gl.draw(&self.waves);
        }
        // SAFETY: as above.
        unsafe {
            gl.raw.color_mask(true, true, true, true);
            gl.raw.disable(glow::BLEND);
        }
        soften(gl, self.net);
    }

    fn draw_animals(&self, frame: &Frame, u: &Uniforms, runs: &[(i32, i32); SHAPES], which: impl Fn(usize) -> bool) {
        let now = (self.taken % 2) as usize;
        u.table("uPlaces", 0, self.places[now]).table("uPlacesWas", 1, self.places[1 - now]).table("uBlock", 2, self.block).f("uGlow", 0.52);
        for (shape, (mesh, (first, count))) in self.animals.iter().zip(runs).enumerate() {
            if *count > 0 && which(shape) {
                let (was, many) = self.runs.map_or((*first, *count), |runs| runs[shape]);
                u.i("uFirst", *first).i("uKind", shape as i32).i("uFirstWas", was).i("uManyWas", many);
                frame.gl.draw_many(mesh, *count);
            }
        }
    }

    /// What is where: the first pass.
    fn draw_first(&self, shot: &Shot, sheets: &Sheets, runs: &[(i32, i32); SHAPES]) {
        let (frame, gl) = (shot.frame, shot.frame.gl);
        sheets.first.onto(gl, 0.0);
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        shot.with(&self.programs.open);
        gl.draw(&self.square);
        // SAFETY: as above.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        let u = shot.with(&self.programs.animal);
        self.draw_animals(frame, &u, runs, |shape| shape != guests::JELLY);
        let u = shot.with(&self.programs.stand);
        self.stand.show(&u, 0);
        // SAFETY: as above. The faces are laid outward, so the far side of
        // what is closed can be left out.
        unsafe { gl.raw.enable(glow::CULL_FACE) };
        self.stand.draw_some(gl, &u, 1.0, |n| Built::sides(n) == Sides::Outer);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::CULL_FACE) };
        self.stand.draw_some(gl, &u, 1.0, |n| Built::sides(n) == Sides::Both);
        u.i("uFirst", -1);
        gl.draw(&self.bed);
        let u = shot.with(&self.programs.fans);
        self.stand.show(&u, 0);
        u.table("uLeaves", 1, self.leaves);
        self.stand.draw_some(gl, &u, 1.0, |n| Built::sides(n) == Sides::Picture);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        let u = shot.with(&self.programs.coat);
        for (unit, (name, picture)) in [("uBase", sheets.which[0]), ("uFaces", sheets.which[1]), ("uFolded", sheets.glow), ("uPlace", sheets.place)].into_iter().enumerate() {
            u.picture(name, unit as u32, Some(&picture));
        }
        self.stand.show(&u, 4);
        u.table("uBlock", 5, self.block).table("uSkins", 6, self.skins).v3s("uLiving", &living());
        sheets.coat.fill(gl, &self.square);
    }

    /// What of the sun and of all that is around gets to each point.
    fn find_light(&mut self, shot: &Shot, runs: &[(i32, i32); SHAPES], sun: &[f32; 16]) -> Result<(), String> {
        let (frame, gl) = (shot.frame, shot.frame.gl);
        let (w, h) = frame.size;
        if let Some(rays) = &mut self.tracer.rays {
            let mut scene = Scene { eye: [0.0; 4], size: [w, h, (self.taken % 65_536) as i32, 1], living: [[0.0; 4]; 3 * HUES], beasts: [[0.0; 4]; BEASTLY] };
            scene.eye[..3].copy_from_slice(&frame.eye.at);
            for (to, from) in scene.living.iter_mut().zip(living()) {
                to[..3].copy_from_slice(&from);
            }
            for (to, from) in scene.beasts.iter_mut().zip(BEASTS) {
                to[..3].copy_from_slice(&from);
            }
            let first = self.built.crowd.kinds.len() + 1;
            let fours = &self.fours;
            let four = |n: usize| [fours[4 * n], fours[4 * n + 1], fours[4 * n + 2], fours[4 * n + 3]];
            let moving = runs.iter().enumerate().filter(|(shape, _)| !matches!(*shape, guests::JELLY | guests::OCTOPUS | guests::MORAY)).flat_map(|(shape, (from, count))| {
                (*from as usize..(from + count) as usize).map(move |n| Thing { shape: first + shape, hue: 0, stands: swims(four(n), four(ROW + n)) })
            });
            let mut soft = Vec::new();
            self.guests.stand_ins(|shape, stands| soft.push(Thing { shape: first + shape, hue: 0, stands }));
            return rays.trace(gl, &scene, moving.chain(soft));
        }
        let Some(sheets) = &self.sheets else { return Ok(()) };
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        self.beasts.target.onto(gl, -1000.0);
        let u = shot.flat(&self.programs.beasts_above);
        u.matrix("uSee", sun);
        self.draw_animals(frame, &u, runs, |shape| shape != guests::JELLY);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        if let Some(guess) = &sheets.guess {
            let u = shot.flat(&self.programs.guess);
            u.picture("uPlace", 0, Some(&sheets.place))
                .picture("uFaces", 1, Some(&sheets.glow))
                .picture("uBase", 2, Some(&sheets.base))
                .picture("uShade", 3, Some(&self.shade.picture))
                .picture("uShadeToo", 4, Some(&self.beasts.picture))
                .table("uBlock", 5, self.block)
                .matrix("uFromSun", sun)
                .i("uMany", if self.lean { 2 } else { 4 });
            guess.fill(gl, &self.square);
        }
        Ok(())
    }
}

fn living() -> Vec<V3> {
    let mut all: Vec<V3> = LIVING.iter().flatten().copied().collect();
    all.resize(3 * HUES, [0.2; 3]);
    all
}

impl Set for Reef {
    fn eye(&self, room: f32) -> Eye {
        Eye::new(EYE, 0.0, 0.10, 54.0_f32.to_radians(), room)
    }

    fn ready(&mut self, frame: &Frame) -> Result<Ready, String> {
        // It does not wait for the rays: that would leave the room black for
        // a second. They join in when they are there.
        self.choose(frame.gl, frame.rays && !self.lean);
        Ok(Ready::Done)
    }

    fn heavier(&self) -> f32 {
        // With the rays, by what cards take that trace them.
        self.tracer.heavier()
    }

    fn paint(&mut self, frame: &Frame, picture: &Canvas) -> Result<(), String> {
        let gl = frame.gl;
        self.choose(gl, frame.rays && !self.lean);
        self.fit(gl, frame.size)?;
        let gone = self.secs.map_or(0.0, |was| (frame.secs - was).clamp(0.0, 0.5));
        self.guests.go_on(gone);
        let mut fours = std::mem::take(&mut self.fours);
        let runs = self.guests.places(frame.secs, &mut fours);
        let now = (self.taken % 2) as usize;
        gl.change_table(self.places[now], ROW as i32, 2, &fours);
        if self.secs.is_none() {
            gl.change_table(self.places[1 - now], ROW as i32, 2, &fours);
        }
        self.fours = fours;
        let shot = Shot::new(frame, self.secs, self.taken, self.since);
        let sun = from_sun();
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.disable(glow::BLEND);
            gl.raw.disable(glow::DEPTH_TEST);
        }
        self.draw_net(frame);
        if self.taken.is_multiple_of(900) {
            // What stands there only sways: its shadow in the water does not
            // need to be drawn each time.
            // SAFETY: as above.
            unsafe { gl.raw.enable(glow::DEPTH_TEST) };
            self.shade.target.onto(gl, -1000.0);
            let u = shot.flat(&self.programs.above);
            u.matrix("uSee", &sun);
            self.stand.show(&u, 0);
            u.table("uLeaves", 1, self.leaves);
            self.stand.draw(gl, &u, 1.0);
            u.i("uFirst", -1);
            gl.draw(&self.bed);
            // SAFETY: as above.
            unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        }
        if let Some(sheets) = &self.sheets {
            self.draw_first(&shot, sheets, &runs);
        }
        self.find_light(&shot, &runs, &sun)?;
        let Some(s) = &self.sheets else { return Ok(()) };
        let on = self.settle.gather(&shot, s, &self.square, self.lean);

        let u = shot.with(&self.programs.light);
        for (unit, (name, picture)) in [("uBase", s.base), ("uFaces", s.faces), ("uPlace", s.place), ("uSunNow", s.soft[on][0]), ("uLightNow", s.soft[on][1]), ("uNet", self.net)].into_iter().enumerate() {
            u.picture(name, unit as u32, Some(&picture));
        }
        s.lights.fill(gl, &self.square);
        // One sees through the jellyfish.
        // SAFETY: as above.
        unsafe {
            gl.raw.enable(glow::DEPTH_TEST);
            gl.raw.depth_mask(false);
            gl.raw.enable(glow::BLEND);
            gl.raw.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        }
        let u = shot.with(&self.programs.clear);
        self.draw_animals(frame, &u, &runs, |shape| shape == guests::JELLY);
        // SAFETY: as above.
        unsafe {
            gl.raw.depth_mask(true);
            gl.raw.disable(glow::DEPTH_TEST);
            gl.raw.disable(glow::BLEND);
        }
        let u = shot.with(&self.programs.beams);
        u.picture("uPlace", 0, Some(&s.place)).picture("uNet", 1, Some(&self.net)).picture("uShade", 2, Some(&self.shade.picture)).matrix("uFromSun", &sun);
        s.beam.fill(gl, &self.square);
        self.settle.add(&shot, s, &self.square, &s.beams);
        self.settle.resolve(&shot, s, &self.square);
        // SAFETY: as above.
        unsafe {
            gl.raw.enable(glow::BLEND);
            gl.raw.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        }
        shot.flat(&self.programs.motes).picture("uPlace", 0, Some(&s.place));
        gl.draw_strips(&self.square, 4, 1020);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::BLEND) };
        self.settle.finish(&shot, s, &self.square, picture);
        self.secs = Some(frame.secs);
        self.runs = Some(runs);
        self.taken = self.taken.wrapping_add(1);
        self.since += 1;
        Ok(())
    }

    fn is_fine(&self) -> bool {
        true
    }

    fn lighter(&self) -> Option<Site> {
        self.lean.then_some(Site::Reef)
    }

    fn close(self: Box<Self>, gl: &Gl) {
        if let Some(sheets) = self.sheets {
            sheets.close(gl);
        }
        self.tracer.close(gl);
        self.settle.close(gl);
        self.programs.close(gl);
        self.nets.close(gl);
        gl.drop_picture(self.net);
        self.shade.close(gl);
        self.beasts.close(gl);
        self.stand.close(gl);
        for m in self.animals.into_iter().chain([self.bed, self.square, self.waves]) {
            gl.drop_mesh(m);
        }
        for t in [self.block, self.leaves, self.skins].into_iter().chain(self.places) {
            gl.drop_table(t);
        }
    }
}
