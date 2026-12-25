//! A coral reef from within the water: walls of coral to both sides, light
//! that the waves break into beams, and whoever swims by.

use std::f32::consts::TAU;

use glow::HasContext;

use super::super::gl::{Canvas, Gl, Kept, Mesh, Program, Table, Uniforms};
use super::clouds::{self, SIDE};
use super::eye::Eye;
use super::guests::{self, Guests, ROW, SHAPES};
use super::plants::{corals, ROCK};
use super::sea::{anemone, fan, jelly, manta, pipes};
use super::shape::{faces, rough, step, Dice, Shape, PARTS};
use super::sky::program;
use super::stand::{Crowd, Place, Stand};
use super::swimmers::{self, shark, turtle};
use super::{Frame, Ready, Set, POOR};

const OVER: &str = include_str!("over.glsl");
const SEA: &str = concat!(include_str!("net.glsl"), include_str!("reef.glsl"), include_str!("shade.glsl"));

const KINDS: &str = include_str!("animal.glsl");

const SHADED: [f32; 4] = [-14.0, 0.0, 28.0, 28.0];
const SHADE_SIDE: i32 = 1024;

/// The lane of sand between the walls.
fn lane(y: f32) -> f32 {
    0.8 * (y * 0.27 + 0.6).sin()
}

/// How high the bottom lies; the surface is at 0.
fn bed(x: f32, y: f32) -> f32 {
    let off = (x - lane(y)).abs();
    let wall = step(1.5 + 0.10 * y, 5.0 + 0.16 * y, off);
    let lumps = rough(x * 0.42, y * 0.42, 7, 4, 0.55);
    -10.1 + wall * (4.0 + 2.2 * lumps) + 0.9 * lumps * step(1.0, 3.0, off) + 0.06 * rough(x, y, 9, 2, 0.5) - 9.0 * step(20.0, 40.0, y)
}

fn grow() -> Crowd {
    let mut dice = Dice::new(63);
    let mut kinds = corals();
    // How large they are, the hues they come in, and how often there is one.
    let more = [
        (fan(31), 0.25, &[7, 0, 1][..]),
        (fan(32), 0.25, &[2, 7, 4][..]),
        (pipes(33, 9), 0.0, &[2, 1, 4][..]),
        (pipes(34, 6), 0.0, &[7, 3, 0][..]),
        (anemone(35), 1.0, &[6, 4, 1][..]),
    ];
    let first = kinds.len();
    kinds.extend(more.into_iter().map(|(shape, soft, hues)| super::plants::Kind { shape, soft, hues }));
    let mut found: Vec<Vec<Place>> = kinds.iter().map(|_| Vec::new()).collect();
    let mut set = |dice: &mut Dice, kind: usize, x: f32, y: f32, size: f32, turn: f32| {
        let hues = kinds[kind].hues;
        let hue = f32::from(hues[(dice.roll() * hues.len() as f32) as usize % hues.len()]);
        found[kind].push([[x, y, bed(x, y) - 0.05, turn], [size, hue + dice.roll() * 0.98, 0.0, kinds[kind].soft]]);
    };
    // What stands nearest is put there, not left to chance.
    for (kind, x, y, size, turn) in [
        (first, -3.15, 3.5, 1.45, 0.35),
        (first + 1, 3.6, 4.1, 1.95, -0.30),
        (first + 2, -2.25, 3.3, 1.05, 0.0),
        (first + 3, 2.55, 3.4, 0.95, 1.0),
        (first + 4, 2.05, 3.0, 0.95, 0.0),
        (first + 4, -2.9, 4.6, 1.1, 0.0),
        (0, -2.4, 2.65, 1.25, 0.0),
        (1, 2.75, 2.85, 1.3, 2.0),
        (5, -3.5, 4.4, 1.5, 0.0),
        (6, 3.2, 5.2, 1.6, 0.0),
        (3, 1.75, 4.2, 1.0, 0.0),
        (4, -1.75, 4.4, 1.05, 0.0),
        (first, 4.7, 6.3, 1.7, 0.2),
        (first + 1, -4.9, 6.4, 1.6, -0.1),
        (first + 2, 4.0, 7.2, 1.5, 0.0),
    ] {
        set(&mut dice, kind, x, y, size, turn);
    }
    let rocks = kinds.iter().position(|k| k.hues == [ROCK]).unwrap_or(0);
    for _ in 0..5200 {
        let y = dice.between(2.0_f32.powi(2), 25.0_f32.powi(2)).sqrt();
        let x = dice.between(-1.0, 1.0) * (y * 1.15 + 4.0);
        let off = (x - lane(y)).abs() - (1.35 + 0.08 * y);
        // Thick on the walls, a few on the sand.
        let lies = rough(x * 0.35, y * 0.35, 17, 3, 0.5);
        if off < 0.0 && dice.roll() > 0.035 || lies < -0.32 || y < 3.0 && x.abs() < 1.6 {
            continue;
        }
        let kind = match dice.roll() {
            r if r < 0.10 => rocks + usize::from(r < 0.05),
            r if r < 0.17 => first + usize::from(r < 0.135),
            r if r < 0.27 => first + 2 + usize::from(r < 0.22),
            r if r < 0.35 => first + 4,
            r => ((r - 0.35) / 0.65 * rocks as f32) as usize % rocks,
        };
        let fans = kind == first || kind == first + 1;
        let turn = if fans { dice.about(0.6) } else { dice.roll() * TAU };
        let size = dice.between(0.55, 1.35) * (1.0 + 0.03 * y);
        set(&mut dice, kind, x, y, size, turn);
    }
    let mut crowd = Crowd::default();
    for (kind, mut run) in kinds.into_iter().zip(found) {
        run.sort_by(|a, b| a[0][1].total_cmp(&b[0][1]));
        crowd.add(kind.shape, run);
    }
    crowd
}

/// One of each kind, in the order of the guests' numbers for them.
fn animals() -> [Shape; SHAPES] {
    std::array::from_fn(|kind| match kind {
        guests::CLOWN => swimmers::CLOWN.shape(),
        guests::TANG => swimmers::TANG.shape(),
        guests::SAIL => swimmers::SAIL.shape(),
        guests::BUTTERFLY => swimmers::BUTTERFLY.shape(),
        guests::IDOL => swimmers::IDOL.shape(),
        guests::ANGEL => swimmers::ANGEL.shape(),
        guests::ANTHIAS => swimmers::ANTHIAS.shape(),
        guests::CHROMIS => swimmers::CHROMIS.shape(),
        guests::FUSILIER => swimmers::FUSILIER.shape(),
        guests::PARROT => swimmers::PARROT.shape(),
        guests::GROUPER => swimmers::GROUPER.shape(),
        guests::SHARK => shark(),
        guests::TURTLE => turtle(),
        guests::MANTA => manta(),
        _ => jelly(),
    })
}

pub(super) struct Built {
    crowd: Crowd,
    bed: Shape,
    animals: [Shape; SHAPES],
    block: Vec<u8>,
}

impl Built {
    pub(super) fn new() -> Self {
        std::thread::scope(|s| {
            let block = s.spawn(clouds::block);
            let crowd = s.spawn(grow);
            let sand = Shape::sheet(220, 200, |s, t| {
                let y = 0.5 + 45.0 * t.powf(1.6);
                let s = s * 2.0 - 1.0;
                let x = lane(y) + s * (0.35 + 0.65 * s * s) * (7.0 + 1.6 * y);
                ([x, y, bed(x, y)], faces(bed, x, y, 0.08), [1.0, 0.0, 0.0, 0.0])
            });
            Self { crowd: crowd.join().expect("the corals"), bed: sand, animals: animals(), block: block.join().expect("the block") }
        })
    }
}

pub(super) struct Reef {
    block: Table,
    stand: Stand,
    bed: Mesh,
    animals: Vec<Mesh>,
    square: Mesh,
    blue: Program,
    coral: Program,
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
            stand: Stand::new(gl, &built.crowd)?,
            bed: mesh(&built.bed)?,
            animals: built.animals.iter().map(mesh).collect::<Result<_, _>>()?,
            square: gl.grid(1)?,
            blue: over("the blue", sees, include_str!("reef.blue.frag"))?,
            coral: over("coral", grows, include_str!("reef.coral.frag"))?,
            above: over("reef shade", grows, include_str!("forest.above.frag"))?,
            animal: program(gl, "animals", &[KINDS, include_str!("animal.vert")], &[OVER, SEA, KINDS, include_str!("animal.frag")])?,
            beams: over("reef beams", sees, include_str!("reef.beams.frag"))?,
            shade: gl.canvas(SHADE_SIDE, SHADE_SIDE, 1)?,
            guests: Guests::new(),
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

    fn draw_reef(&self, frame: &Frame, u: &Uniforms) {
        self.stand.show(u, 2);
        u.i("uFirst", -1);
        frame.gl.draw(&self.bed);
        self.stand.draw(frame.gl, u, frame.plenty.detail);
    }
}

impl Set for Reef {
    fn eye(&self, room: f32) -> Eye {
        Eye::new([0.0, 0.0, -6.9], 0.0, 0.10, 54.0_f32.to_radians(), room)
    }

    fn ready(&mut self, _: &Frame) -> Result<Ready, String> {
        Ok(Ready::Done)
    }

    fn paint(&mut self, frame: &Frame, picture: &Canvas) -> Result<(), String> {
        let gl = frame.gl;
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
            self.draw_reef(frame, &u);
            gl.settle(&self.shade);
        }
        self.taken = self.taken.wrapping_add(1);

        gl.onto(picture);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        self.with(frame, &self.blue);
        gl.draw(&self.square);
        // SAFETY: as above.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        let u = self.with(frame, &self.coral);
        self.draw_reef(frame, &u);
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
        for p in [self.blue, self.coral, self.above, self.animal, self.beams] {
            gl.drop_program(p);
        }
        for m in self.animals.into_iter().chain([self.bed, self.square]) {
            gl.drop_mesh(m);
        }
        self.stand.close(gl);
        gl.drop_table(self.block);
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
        }
        let crowd = grow();
        assert_eq!(crowd.kinds.len(), crowd.places.runs.len());
        assert!(crowd.places.all.len() > 1500, "{}", crowd.places.all.len());
        assert!(crowd.places.all.iter().all(|[at, how]| at[2] + 1.2 * how[0] < -0.5));
    }
}
