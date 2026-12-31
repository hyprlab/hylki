//! Woods in deep snow on a short bright day: laden spruces, tall pines and
//! birches, a trail someone has walked, and snow still drifting down.

mod haunts;

use glow::HasContext;

use super::kept::keeps;
use super::super::gl::{Canvas, Gl, Mesh, Program, Table, Uniforms};
use super::bare::{beech, berried, birch, boulder, bush, fallen, pebble, straw, stump};
use super::boles::{BIRCH, BOULDER, FAR_PINE, MID_BIRCH, MID_PINE, PINE, STONE, STUMP, THIN_BIRCH};
use super::casts::Casts;
use super::clouds::{self, SIDE};
use super::conifers::{pine, spruce, Habit, Seen};
use super::eye::Eye;
use super::flock::{any, Bird};
use super::glade::feet::{banks, Foot};
use super::glade::land::{self, ground, trail, trod, Snow, SUN};
use super::glade::{self, built, laid, Grows, BROAD, LIMBS, LITTLE, LOG, SLENDER, TALL, YOUNG};
use super::joints::Pose;
use super::lawn::Lawn;
use super::limbs::limb;
use super::perches::Wood;
use super::shape::{step, Dice, Shape, PARTS, POINT, V3};
use super::sky::program;
use super::sights::{both, upright, From, Sights, Sorted};
use super::stand::{Crowd, Stand};
use super::treads::{Treads, TREADS};
use super::{Frame, Ready, Set};

const OVER: &str = include_str!("over.glsl");
/// The light is that of the fine wood.
const LIGHT: &str = concat!(include_str!("firs/air.glsl"), include_str!("winter.glsl"));
const KINDS: &str = include_str!("winter.kinds.glsl");
const AIR: &str = concat!(include_str!("firs/air.glsl"), include_str!("winter.glsl"), include_str!("casts.glsl"), include_str!("winter.air.glsl"));

const DEEP: &str = include_str!("winter.deep.glsl");

/// What the sun is made to see of it all: corner and size.
const SHADED: [f32; 4] = [-36.0, -17.0, 66.0, 36.0];
const SHADE_SIDE: i32 = 2048;
/// How many pictures the shadows are good for.
const RENEWED: u32 = 16;
/// And how many what the creek shows of the wood is: neither that nor the eye
/// moves.
const MIRRORED: u32 = 96;

/// What it is planted with: the same trees as the fine wood, of fewer boughs.
fn grown(kind: Grows) -> Shape {
    use Seen::{Far, Mid, Near, Row};
    match kind {
        Grows::Slender => spruce(1, Habit { whorls: 27, ..SLENDER }, Near),
        Grows::Broad => spruce(2, Habit { whorls: 19, ..BROAD }, Near),
        Grows::Young => spruce(3, Habit { whorls: 12, ..YOUNG }, Near),
        Grows::Little => spruce(4, Habit { whorls: 7, ..LITTLE }, Near),
        Grows::MidSlender => spruce(5, Habit { whorls: 23, ..SLENDER }, Mid),
        Grows::MidBroad => spruce(6, Habit { whorls: 19, ..BROAD }, Mid),
        Grows::MidYoung => spruce(7, Habit { whorls: 12, ..YOUNG }, Mid),
        Grows::FarTall => spruce(8, Habit { whorls: 20, ..TALL }, Far),
        Grows::FarBroad => spruce(9, Habit { whorls: 15, ..BROAD }, Far),
        Grows::RowTall => spruce(10, Habit { high: 17.0, whorls: 17, each: 5, ..TALL }, Row),
        Grows::RowSlender => spruce(27, Habit { whorls: 13, each: 5, ..SLENDER }, Row),
        Grows::Pine => pine(PINE, Near),
        Grows::MidPine => pine(MID_PINE, Mid),
        Grows::FarPine => pine(FAR_PINE, Far),
        Grows::Birch => birch(BIRCH, (true, false)),
        Grows::ThinBirch => birch(THIN_BIRCH, (true, false)),
        Grows::MidBirch => birch(MID_BIRCH, (false, false)),
        Grows::Bush => bush(17, 1.35, 13, false),
        Grows::LowBush => bush(18, 0.8, 9, false),
        Grows::Berries => berried(29, 1.25, false).met,
        Grows::Beech => beech(19, 1.9, false),
        Grows::LowBeech => beech(20, 1.3, false),
        Grows::Straw => straw(21, 26),
        Grows::Tuft => straw(22, 14),
        Grows::Boulder => boulder(BOULDER.seed),
        Grows::Stone => boulder(STONE.seed),
        Grows::Log => fallen(25, LOG),
        Grows::Stump => stump(STUMP),
        Grows::Limb(n) => limb(n, &LIMBS[n]).drawn,
        Grows::Rock => boulder(31),
        Grows::Islet => boulder(32),
        Grows::Pebble => pebble((7, 4)),
    }
}

/// The wood as it is planted, and what the light has to get past there.
fn plant() -> (Crowd, Vec<(f32, f32, f32)>, Vec<Foot>) {
    let (laid, mut crowd) = (laid(), Crowd::default());
    for (shape, (_, run)) in built(&laid, grown).into_iter().zip(laid.runs) {
        // Nothing is tilted here: that number says how white the frost is.
        crowd.add(shape, run.into_iter().map(|[at, how]| [at, [how[0], how[1], (how[1] * 3.7).fract(), how[3]]]));
    }
    (crowd, laid.crowns, laid.feet)
}

/// How much of the sun gets to a place on the snow past the snow itself: past
/// the rim of a tread, and past the banks of the creek.
fn sunned(x: f32, y: f32, to: f32) -> f32 {
    let trodden = (x - trail(y)).abs() < 0.6 && y < 24.0;
    let banks = to < 2.0 && y < 34.0;
    let lies = |x: f32, y: f32| ground(x, y) + if trodden { trod(x, y) } else { 0.0 };
    let mut sun = 1.0_f32;
    if !trodden && !banks {
        return sun;
    }
    let here = lies(x, y);
    let ways = (1..=7).filter(|_| trodden).map(|k| 0.045 * k as f32).chain([0.5, 0.8, 1.2, 1.7, 2.3, 3.0, 3.8].into_iter().filter(|_| banks));
    for way in ways {
        let above = lies(x + SUN[0] * way, y + SUN[1] * way) - (here + SUN[2] * way);
        // The softer the farther off the rim is.
        sun = sun.min(1.0 - step(-0.006 - 0.02 * way, 0.022 + 0.02 * way, above));
    }
    sun
}

/// The snow the birds go about on, as `snow` lays it down.
fn lawn_of(wood: &Wood, crowns: &[(f32, f32, f32)], feet: &[Foot]) -> Lawn {
    let lies = Snow::new(crowns, feet, false);
    Lawn::new(wood, |x, y| lies.lies(x, y))
}

/// The snow on the ground with the ice on the creek, as winter.ground.frag
/// wants it.
fn snow(crowns: &[(f32, f32, f32)], feet: &[Foot]) -> Shape {
    let snow = Snow::new(crowns, feet, false);
    let mut all = snow.sheet((360, 660));
    all.put(&banks(&snow, 2), [0.0; 3], 0.0, 1.0);
    let workers = std::thread::available_parallelism().map_or(2, usize::from).clamp(1, 12);
    let part = (all.len() / workers + 1) * POINT;
    std::thread::scope(|s| {
        for some in all.points.chunks_mut(part) {
            s.spawn(|| {
                for p in some.as_chunks_mut::<POINT>().0 {
                    let (open, tread, to) = (p[6].fract() / 0.9, p[7], p[8]);
                    (p[6], p[7], p[8], p[9]) = (tread, sunned(p[0], p[1], to), open, 0.0);
                }
            });
        }
    });
    let mut ice = land::ice();
    for p in ice.points.as_chunks_mut::<POINT>().0 {
        let edge = p[7];
        (p[6], p[7], p[8], p[9]) = (0.0, sunned(p[0], p[1], 0.0), 0.8, 1.0 + edge);
    }
    all.put(&ice, [0.0; 3], 0.0, 1.0);
    all
}

/// The skin of the creek, told how deep it is.
fn creek() -> Shape {
    Shape::sheet(25, 260, |s, t| {
        let y = 1.5 + 68.0 * t.powf(1.7);
        let x = land::creek(y) + (s * 2.0 - 1.0) * (land::half(y) + 0.5);
        ([x, y, 0.0], [0.0, 0.0, 1.0], [(-ground(x, y)).max(0.0), 0.0, 0.0, 0.0])
    })
}

pub(super) struct Built {
    /// All that stands there as it was planted, which the birds go by.
    crowd: Crowd,
    banks: Vec<glade::Bank>,
    lawn: Lawn,
    sorted: Sorted,
    /// The same for the sun, for the creek and for how far off all is.
    rough: Crowd,
    ground: Shape,
    creek: Shape,
    /// Boughs that now and then let go of their snow.
    laden: Vec<V3>,
    birds: haunts::Built,
    block: Vec<u8>,
}
keeps!(Built { crowd, banks, lawn, sorted, rough, ground, creek, laden, birds, block });

impl Built {
    pub(super) fn new() -> Self {
        std::thread::scope(|s| {
            let block = s.spawn(clouds::block);
            let (crowd, crowns, feet) = plant();
            let banks = glade::banked(&feet);
            let wood = glade::wood(&crowd, banks.clone(), upright);
            let (laden, lawn) = (glade::laden(&wood), lawn_of(&wood, &crowns, &feet));
            let birds = s.spawn(|| haunts::Built::new(From::new(&glade::eye(1.0)).off(1.0)));
            let from = From::new(&glade::eye(1.0));
            let (land, creek) = (s.spawn(move || from.ground(&snow(&crowns, &feet))), creek());
            let (sorted, rough) = both(&crowd, from, upright, 0.6 * SHADED[2] / SHADE_SIDE as f32);
            let done = "part of the wood";
            let mut all = Self { sorted, rough, ground: land.join().expect(done), creek, laden, birds: birds.join().expect(done), block: block.join().expect(done), crowd, banks, lawn };
            all.let_birds_in();
            all
        })
    }

    /// Another way every time.
    pub(super) fn let_birds_in(&mut self) {
        self.birds.let_in(&glade::wood(&self.crowd, self.banks.clone(), upright), &self.lawn, any());
    }
}

pub(super) struct Winter {
    block: Table,
    sights: Sights,
    rough: Stand,
    ground: Mesh,
    creek: Mesh,
    laden: Vec<V3>,
    square: Mesh,
    dome: Program,
    tree: Program,
    snow: Program,
    water: Program,
    /// The same without light: how far off all is, from the sun or the eye.
    far: Program,
    level: Program,
    cover: Program,
    /// The light between the trees, on a small picture, and all that is in
    /// the air.
    glow: Program,
    air: Program,
    flock: Vec<Bird>,
    birds: haunts::Drawn,
    casts: Casts,
    treads: Treads,
    shade: Canvas,
    depth: Option<Canvas>,
    haze: Option<Canvas>,
    /// The wood on its head, as the creek shows it.
    mirror: Option<Canvas>,
    taken: u32,
}

/// Which of the laden boughs lets go of its snow, and since when; one after
/// another, with a while between them.
fn sheds(laden: &[V3], secs: f32) -> [f32; 4] {
    const EVERY: f32 = 13.0;
    let turn = (secs / EVERY).floor();
    let mut dice = Dice::new(turn as u32 + 31);
    let [x, y, z] = laden[(dice.roll() * laden.len() as f32) as usize % laden.len()];
    [x + dice.about(0.3), y, z + dice.about(0.4), (secs - turn * EVERY - 6.0 * dice.roll()).rem_euclid(EVERY)]
}

impl Winter {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let (sees, stands) = (include_str!("sky.vert"), include_str!("solid.vert"));
        let mesh = |s: &Shape| gl.large_mesh(&s.points, &s.order, &PARTS);
        let far = include_str!("winter.far.frag");
        Ok(Self {
            block: gl.block(SIDE as i32, &built.block)?,
            sights: Sights::new(gl, &built.sorted)?,
            rough: Stand::new(gl, &built.rough)?,
            ground: mesh(&built.ground)?,
            creek: mesh(&built.creek)?,
            laden: built.laden.clone(),
            square: gl.grid(1)?,
            dome: program(gl, "winter sky", &[sees], &[OVER, AIR, include_str!("winter.dome.frag")])?,
            tree: program(gl, "winter trees", &[LIGHT, include_str!("winter.vert")], &[OVER, AIR, KINDS, include_str!("winter.tree.frag")])?,
            snow: program(gl, "winter snow", &[stands], &[OVER, AIR, TREADS, include_str!("winter.ground.frag")])?,
            water: program(gl, "winter creek", &[stands], &[OVER, AIR, include_str!("winter.creek.frag")])?,
            far: program(gl, "winter shade", &[LIGHT, include_str!("winter.vert")], &[OVER, LIGHT, KINDS, far])?,
            level: program(gl, "winter ground", &[stands], &[OVER, LIGHT, "#define GROUND\n", far])?,
            cover: program(gl, "winter cover", &[LIGHT, include_str!("winter.vert")], &[OVER, KINDS, include_str!("winter.cover.frag")])?,
            glow: program(gl, "winter light", &[sees], &[OVER, AIR, DEEP, include_str!("winter.glow.frag")])?,
            air: program(gl, "winter air", &[sees], &[OVER, AIR, DEEP, include_str!("winter.air.frag")])?,
            flock: built.birds.flock.clone(),
            birds: haunts::Drawn::new(gl, &built.birds)?,
            casts: Casts::new(gl, LIGHT)?,
            treads: Treads::new(gl, &built.birds.flock)?,
            shade: gl.canvas(SHADE_SIDE, SHADE_SIDE, 1)?,
            depth: None,
            haze: None,
            mirror: None,
            taken: 0,
        })
    }

    fn with<'a>(&self, frame: &'a Frame, program: &'a Program, size: (i32, i32)) -> Uniforms<'a> {
        self.seen(frame, program, size, false)
    }

    /// The same, or `mirrored` in the creek.
    fn seen<'a>(&self, frame: &'a Frame, program: &'a Program, size: (i32, i32), mirrored: bool) -> Uniforms<'a> {
        let u = frame.gl.use_program(program);
        frame.eye.show(&u, mirrored);
        u.table("uBlock", 0, self.block)
            .picture("uShade", 1, Some(&self.shade.picture))
            .v4("uShaded", SHADED)
            .f("uSecs", frame.secs)
            .f("uBright", super::firs::bright(frame.secs))
            .f("uDown", if mirrored { -1.0 } else { 1.0 })
            .f("uFlat", 0.0)
            .v2("uSize", size.0 as f32, size.1 as f32);
        // What the creek shows is kept too long for them.
        self.casts.show(&u, 4, !mirrored);
        u
    }

    /// All that stands there, with the program `u` is of.
    fn draw_wood(&self, frame: &Frame, u: &Uniforms, mirrored: bool) {
        if mirrored {
            self.rough.show(u, 2);
            self.rough.draw(frame.gl, u, frame.plenty.detail);
        } else {
            self.sights.show(u, 2);
            self.sights.draw(frame.gl, u, frame.plenty.detail);
        }
    }

    /// The sky, all that stands there and the snow.
    fn draw_woods(&self, frame: &Frame, size: (i32, i32), mirrored: bool) {
        let gl = frame.gl;
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        self.seen(frame, &self.dome, size, mirrored);
        gl.draw(&self.square);
        // Their depth first, so that light is reckoned only for what is seen.
        // SAFETY: as above. How much a needle covers of a point says how many
        // of its samples it gets, so its edges are as smooth as a mesh's.
        unsafe {
            gl.raw.enable(glow::DEPTH_TEST);
            gl.raw.enable(glow::SAMPLE_ALPHA_TO_COVERAGE);
            gl.raw.color_mask(false, false, false, false);
        }
        let u = self.seen(frame, &self.cover, size, mirrored);
        self.draw_wood(frame, &u, mirrored);
        // SAFETY: as above.
        unsafe {
            gl.raw.color_mask(true, true, true, true);
            gl.raw.disable(glow::SAMPLE_ALPHA_TO_COVERAGE);
            // Needles were cut out just now, and what is hidden is not even
            // looked at.
            gl.raw.depth_func(glow::EQUAL);
        }
        let u = self.seen(frame, &self.tree, size, mirrored);
        self.draw_wood(frame, &u, mirrored);
        // SAFETY: as above.
        unsafe { gl.raw.depth_func(glow::LESS) };
        let u = self.seen(frame, &self.snow, size, mirrored);
        self.treads.show(&u, 5, frame.secs);
        gl.draw(&self.ground);
    }
}

impl Set for Winter {
    fn eye(&self, room: f32) -> Eye {
        glade::eye(room)
    }

    fn ready(&mut self, _: &Frame) -> Result<Ready, String> {
        Ok(Ready::Done)
    }

    fn paint(&mut self, frame: &Frame, picture: &Canvas) -> Result<(), String> {
        let gl = frame.gl;
        self.sights.look(gl, &frame.eye);
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.disable(glow::BLEND);
            gl.raw.enable(glow::DEPTH_TEST);
        }
        let detail = frame.plenty.detail;
        let poses: Vec<Pose> = self.flock.iter().map(|b| b.pose(frame.secs)).collect();
        self.casts.draw(gl, &self.birds.bodies, &self.flock, &poses);
        // SAFETY: as above.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        // Of the wood nothing but the boughs moves, and they hardly do.
        if self.taken.is_multiple_of(RENEWED) {
            gl.onto(&self.shade);
            let u = self.with(frame, &self.far, (SHADE_SIDE, SHADE_SIDE));
            u.f("uFlat", 1.0);
            self.rough.show(&u, 2);
            self.rough.draw(gl, &u, detail);
            gl.settle(&self.shade);
        }
        let half = ((frame.size.0 / 2).max(4), (frame.size.1 / 2).max(4));
        let fits = self.depth.as_ref().is_some_and(|c| (c.picture.width, c.picture.height) == half);
        super::fit(gl, &mut self.depth, half.0, half.1, 1)?;
        let Some(depth) = &self.depth else { return Ok(()) };
        if !fits || self.taken % RENEWED == RENEWED / 2 {
            gl.onto(depth);
            let u = self.with(frame, &self.far, half);
            self.rough.show(&u, 2);
            self.rough.draw(gl, &u, detail);
            self.with(frame, &self.level, half);
            gl.draw(&self.ground);
            gl.settle(depth);
        }
        let fits = self.mirror.as_ref().is_some_and(|c| (c.picture.width, c.picture.height) == half);
        super::fit(gl, &mut self.mirror, half.0, half.1, 1)?;
        let Some(mirror) = &self.mirror else { return Ok(()) };
        if !fits || self.taken % MIRRORED == RENEWED / 4 {
            gl.onto(mirror);
            self.draw_woods(frame, half, true);
            gl.settle(mirror);
        }
        let third = ((frame.size.0 / 3).max(4), (frame.size.1 / 3).max(4));
        super::fit(gl, &mut self.haze, third.0, third.1, 0)?;
        let Some(haze) = &self.haze else { return Ok(()) };
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        gl.onto(haze);
        self.with(frame, &self.glow, third).picture("uFar", 3, Some(&depth.picture));
        gl.draw(&self.square);

        gl.onto(picture);
        self.draw_woods(frame, frame.size, false);
        let u = self.with(frame, &self.birds.seen, frame.size);
        self.birds.draw(gl, &u, &self.flock, &poses);
        // SAFETY: as above.
        unsafe {
            gl.raw.enable(glow::BLEND);
            gl.raw.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        }
        self.with(frame, &self.water, frame.size).picture("uMirror", 3, Some(&mirror.picture));
        gl.draw(&self.creek);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        self.with(frame, &self.air, frame.size).picture("uFar", 3, Some(&depth.picture)).picture("uGlow", 6, Some(&haze.picture)).v4("uSheds", sheds(&self.laden, frame.secs));
        gl.draw(&self.square);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::BLEND) };
        self.taken = self.taken.wrapping_add(1);
        Ok(())
    }

    fn close(self: Box<Self>, gl: &Gl) {
        for p in [self.dome, self.tree, self.snow, self.water, self.far, self.level, self.cover, self.glow, self.air] {
            gl.drop_program(p);
        }
        for m in [self.ground, self.creek, self.square] {
            gl.drop_mesh(m);
        }
        self.sights.close(gl);
        self.rough.close(gl);
        self.birds.close(gl);
        self.casts.close(gl);
        self.treads.close(gl);
        gl.drop_table(self.block);
        for c in [Some(self.shade), self.depth, self.haze, self.mirror].into_iter().flatten() {
            gl.drop_canvas(c);
        }
    }
}

/// The snow they go about on.
#[cfg(test)]
pub(super) fn lawn() -> Lawn {
    let (crowd, crowns, feet) = plant();
    lawn_of(&glade::wood(&crowd, glade::banked(&feet), upright), &crowns, &feet)
}

/// The birds here.
#[cfg(test)]
pub(super) fn flock(seed: u32) -> Vec<Bird> {
    let (crowd, _, feet) = plant();
    super::flock::gather(&glade::wood(&crowd, glade::banked(&feet), upright), &lawn(), seed)
}

#[cfg(test)]
mod tests {
    use super::super::shape::dot;
    use super::*;

    #[test]
    fn all_that_stands_in_the_woods_is_whole() {
        let (crowd, ..) = plant();
        assert_eq!(crowd.kinds.len(), crowd.places.runs.len());
        for (n, shape) in crowd.kinds.iter().enumerate() {
            assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()), "{n}");
            for p in shape.points.as_chunks::<POINT>().0 {
                assert!(p.iter().all(|v| v.is_finite()), "{n}: {p:?}");
                // What it is, and behind the point how open it lies.
                assert!((0.0..13.0).contains(&p[6]) && p[6].fract() < 0.91, "{n}: {p:?}");
            }
        }
        // What a card has to draw of it, in faces, were all of it in the picture.
        let faces = Sorted::new(&crowd, From::new(&glade::eye(1.0)), upright).faces();
        assert!((700_000..1_600_000).contains(&faces), "{faces}");
    }

    #[test]
    fn the_snow_and_the_creek_are_whole() {
        for shape in [snow(&[(3.0, 9.0, 1.5)], &laid().feet), creek()] {
            for p in shape.points.as_chunks::<POINT>().0 {
                assert!(p.iter().all(|v| v.is_finite()) && (0.0..=1.0).contains(&p[6]) && (0.0..=1.0).contains(&p[7]), "{p:?}");
            }
        }
    }

    #[test]
    fn the_shaders_have_the_same_sun() {
        assert!((dot(SUN, SUN) - 1.0).abs() < 1e-3);
        assert!(AIR.contains("SUN = vec3(0.4080, 0.8790, 0.2470)"));
    }

    #[test]
    fn one_bough_after_another_lets_go() {
        let laden: Vec<V3> = (0..5).map(|n| [0.0, n as f32, 1.0]).collect();
        let all: Vec<[f32; 4]> = (0..600).map(|s| sheds(&laden, s as f32 * 0.5)).collect();
        assert!(all.iter().all(|s| (0.0..13.0).contains(&s[3])));
        let from: std::collections::HashSet<i32> = all.iter().map(|s| (s[1] * 10.0) as i32).collect();
        assert!(from.len() >= 4, "{from:?}");
    }
}
