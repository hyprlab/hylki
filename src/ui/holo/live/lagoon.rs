//! The Lagoon theme on Medium: a beach under palms, a reef
//! beneath the water, a small island out in it, headlands across it and the
//! sun going down.

use std::f32::consts::TAU;

use glow::HasContext;

use super::kept::keeps;
use super::super::gl::{Canvas, Gl, Kept, Mesh, Program, Table, Uniforms};
use super::beach::{litter, palm, screw, shrub, thicket, FAR, NEAR};
use super::eye::Eye;
use super::garden::{self, Garden};
use super::islet::{self, land};
use super::leaves;
use super::shape::{faces, ridged, rough, step, Dice, Shape, PARTS, V3};
use super::sky::{program, Air, Sky, COMMON};
use super::sights::{both, upright, From, Sights, Sorted};
use super::stand::{Crowd, Place, Stand};
use super::{clouds, Frame, Ready, Set, POOR};

const DUSK: &str = include_str!("dusk.glsl");
const LAGOON: &str = concat!(include_str!("shore.glsl"), include_str!("lagoon.glsl"));
const KINDS: &str = include_str!("forest.kinds.glsl");

/// How far up the sun is, and to the right of the way it looks.
const SUN: (f32, f32) = (6.2, 17.0);

fn sun() -> V3 {
    let (up, around) = (SUN.0.to_radians(), SUN.1.to_radians());
    [around.sin() * up.cos(), around.cos() * up.cos(), up.sin()]
}

fn bell(x: f32) -> f32 {
    (-x * x).exp()
}

/// How far to the left the sand reaches at a distance.
pub(super) fn shore(y: f32) -> f32 {
    1.2 - 0.40 * y + 3.4 * (y * 0.052 + 0.2).sin() - 6.0 * bell((y - 62.0) / 16.0) + 16.0 * bell((y - 118.0) / 22.0)
}

/// How high the sand lies, on land and under water.
pub(super) fn bed(x: f32, y: f32) -> f32 {
    // Out from the shore: a gentle beach, a shelf, then the edge.
    let out = (x - shore(y)) * 0.86;
    // Nearly level where the waves run up, so that they come far.
    let mut z = if out < 0.0 {
        1.6 * (1.0 - (-(out / 13.0).powi(2)).exp()) + 0.052 * (-out).min(60.0)
    } else {
        -2.1 * (1.0 - (-(out / 10.5).powf(1.7)).exp()) - 0.052 * out.min(16.0) - 0.020 * (out - 16.0).clamp(0.0, 80.0)
    };
    z += 0.10 * rough(x * 0.16, y * 0.16, 4, 4, 0.5) * (out.abs() / 4.0).min(1.0);
    // Far out the bottom falls off, and the land does not.
    z - 4.0 * step(105.0, 265.0, y) * step(0.0, 12.0, out)
}

/// The eye stands still over the beach: only the water and the leaves move.
/// In a window higher than wide it looks more to the left, or the beach would
/// be out of it.
pub(super) fn eye(room: f32) -> Eye {
    let aside = 0.23 * ((1.3 - room) / 0.6).clamp(0.0, 1.0);
    Eye::new([0.5, 0.0, 5.2], -aside, -0.082, 37.4_f32.to_radians(), room)
}

/// The part of the bed the table tells of: from here, this far.
pub(super) const FROM: (f32, f32) = (-130.0, -20.0);
pub(super) const FIELD: f32 = 360.0;
const CELLS: usize = 640;

/// The part of the beach that shadows are kept for: corner and size.
const SHADED: [f32; 4] = [-85.0, -6.0, 105.0, 200.0];
const SHADE_SIZE: (i32, i32) = (1024, 1536);
/// How many pictures they are good for: palms are slow.
const RENEWED: u32 = 8;

pub(super) struct Built {
    sand: Shape,
    islet: Shape,
    water: Shape,
    heads: Shape,
    plants: Sorted,
    /// The same for their shadows and what the water mirrors.
    rough: Crowd,
    rock: Shape,
    corals: Sorted,
    dark: Vec<f32>,
    heights: Vec<f32>,
    block: Vec<u8>,
}
keeps!(Built { sand, islet, water, heads, plants, rough, rock, corals, dark, heights, block });

/// The palms, the thicket behind them and what lies before it.
fn plant() -> Crowd {
    let mut dice = Dice::new(77);
    let mut crowd = Crowd::default();
    let mut set = |shape: Shape, run: Vec<Place>| crowd.add(shape, run);
    let stand = |x: f32, y: f32, turn: f32, size: f32, time: f32| [[x, y, land(x, y) - 0.03, turn], [size, time, 1.0, 0.0]];
    set(palm(1, 7.6, 0.44, NEAR), vec![stand(-10.6, 17.5, 0.22, 1.0, 0.0), stand(-27.0, 47.0, 0.15, 1.05, 2.0)]);
    set(palm(2, 10.0, 0.20, NEAR), vec![stand(-14.6, 21.5, 0.55, 1.0, 1.1), stand(-25.5, 38.0, -0.3, 1.08, 4.0)]);
    set(palm(3, 9.2, 0.42, NEAR), vec![stand(-17.4, 29.5, 0.05, 1.0, 2.7), stand(-33.0, 58.0, 0.35, 1.1, 3.3)]);
    // The small island has its own, or those on the beach would all move.
    let mut out = Dice::new(5);
    for (n, seed) in [4, 5, 9].into_iter().enumerate() {
        let mut run: Vec<Place> = (0..9)
            .map(|i| {
                let y = 60.0 + (i * 3 + n) as f32 * 5.6 + dice.about(4.0);
                // They grow in groups, not in a row.
                let group = (y * 0.11).sin() * 4.0;
                stand(shore(y) - dice.between(6.5, 23.0) + group, y, dice.about(1.3), dice.between(0.78, 1.28), dice.roll() * 6.0)
            })
            .collect();
        run.extend(islet::palms(&mut out, n).into_iter().map(|(x, y, turn, size, time)| stand(x, y, turn, size, time)));
        set(palm(seed, 8.4 + 1.1 * n as f32, [0.36, 0.17, 0.27][n], FAR), run);
    }
    // Too low for the wind that bends a palm.
    let low = |x: f32, y: f32, turn: f32, size: f32, time: f32| {
        let mut place = stand(x, y, turn, size, time);
        place[1][2] = 0.35;
        place
    };
    let mut some = |count: usize, (from, to): (f32, f32), (front, deep): (f32, f32), (small, large): (f32, f32)| -> Vec<Place> {
        (0..count)
            .map(|_| {
                let y = dice.between(from, to);
                // Its edge winds in and out.
                let back = front + 0.02 * y + 1.6 * (y * 0.31).sin() - deep * dice.roll().max(1e-3).ln();
                low(shore(y) - back, y, dice.roll() * TAU, dice.between(small, large), 1.0 + dice.roll() * 8.0)
            })
            .collect()
    };
    let near = leaves::Fine(true);
    // Some stand in front, where a message leaves the most to see.
    let with = |spots: &[(f32, f32, f32, f32)], rest: Vec<Place>| -> Vec<Place> { spots.iter().map(|&(x, y, turn, size)| low(x, y, turn, size, 2.0 + x.abs())).chain(rest).collect() };
    set(shrub(6, 0), with(&[(-8.0, 14.7, 0.0, 0.80), (-9.6, 19.0, 1.0, 0.95), (-11.6, 23.6, 2.0, 1.1), (-14.4, 29.5, 0.6, 1.2)], some(15, (21.0, 46.0), (7.8, 1.8), (0.65, 1.15))));
    set(shrub(7, 26), with(&[(-8.9, 16.7, 0.5, 0.80), (-10.7, 21.4, 2.2, 0.95), (-13.1, 26.6, 0.0, 1.1)], some(9, (22.0, 46.0), (8.0, 1.5), (0.75, 1.15))));
    set(screw(8), some(6, (25.0, 52.0), (9.0, 2.0), (0.85, 1.3)));
    set(leaves::fan(27, 11), with(&[(-9.9, 18.0, 0.3, 0.95), (-12.3, 24.6, 1.0, 1.2)], some(9, (22.0, 50.0), (8.8, 2.5), (0.8, 1.3))));
    set(leaves::banana(4, 9, near), some(4, (27.0, 50.0), (12.0, 3.0), (1.0, 1.4)));
    set(leaves::palm(23, 3), some(9, (23.0, 52.0), (9.5, 3.5), (0.9, 1.4)));
    set(thicket(10, 1500, (1.5, 1.7), 0.19), some(24, (22.0, 62.0), (10.0, 4.0), (0.8, 1.5)));
    set(thicket(11, 1300, (1.7, 2.6), 0.22), some(20, (24.0, 66.0), (12.5, 5.0), (0.8, 1.5)));
    // Farther off, low in front and trees behind.
    set(thicket(12, 330, (1.7, 1.5), 0.36), some(170, (58.0, 240.0), (8.5, 4.5), (0.8, 2.0)));
    set(thicket(13, 380, (2.8, 4.2), 0.62), some(120, (60.0, 240.0), (15.0, 9.0), (0.8, 1.8)));
    set(thicket(14, 330, (1.6, 1.3), 0.34), islet::bushes().into_iter().map(|(x, y, turn, size, time)| low(x, y, turn, size, time)).collect());
    let all = litter(bed, shore);
    set(all, vec![[[0.0; 4], [1.0, 0.0, 0.35, 1.0]]]);
    crowd
}

/// The hills across the water.
fn headlands() -> Shape {
    let mut all = Shape::default();
    for (n, (at, size, high)) in
        [((-640.0, 1300.0), (430.0, 210.0), 118.0), ((-430.0, 2400.0), (640.0, 280.0), 205.0), ((1950.0, 3100.0), (560.0, 260.0), 165.0)].into_iter().enumerate()
    {
        let seed = 60 + 20 * n as u32;
        let rise = |x: f32, y: f32| {
            let (u, v) = ((x - at.0) / size.0, (y - at.1) / size.1);
            let body = (1.0 - u * u - v * v).max(-0.25);
            let crests = ridged(x / 330.0, y / 330.0, seed, 6);
            high * body * (0.45 + 1.0 * crests) + 7.0 * rough(x / 30.0, y / 30.0, seed + 9, 3, 0.6) * body.max(0.0) - 6.0
        };
        let sheet = Shape::sheet(320, 90, |s, t| {
            let (x, y) = (at.0 + (s * 2.0 - 1.0) * 1.12 * size.0, at.1 + (t * 2.0 - 1.0) * 1.12 * size.1);
            ([x, y, rise(x, y)], faces(rise, x, y, 3.0), [0.0; 4])
        });
        all.put(&sheet, [0.0; 3], 0.0, 1.0);
    }
    all
}

impl Built {
    pub(super) fn new() -> Self {
        std::thread::scope(|s| {
            let block = s.spawn(clouds::block);
            let from = From::new(&eye(1.0));
            let heads = s.spawn(move || from.ground(&headlands()));
            let plants = s.spawn(plant);
            let heights = s.spawn(|| {
                let part = |c: usize| (c as f32 + 0.5) / CELLS as f32 * FIELD;
                (0..CELLS * CELLS).map(|n| land(FROM.0 + part(n % CELLS), FROM.1 + part(n / CELLS))).collect()
            });
            let garden = s.spawn(Garden::new);
            // Closer meshed the nearer it is, and where the water ends.
            let islet = s.spawn(move || from.ground(&islet::sand(|inland| [inland, 0.0, 0.0, 0.0])));
            let sand = s.spawn(move || from.ground(&Shape::sheet(340, 300, |s, t| {
                let y = -8.0 + 330.0 * t * (0.12 + 0.88 * t);
                let s = s * 2.0 - 1.0;
                let x = shore(y) + s * (0.10 + 0.90 * s * s) * (190.0 + 0.4 * y);
                ([x, y, bed(x, y)], faces(bed, x, y, 0.25), [shore(y) - x, 0.0, 0.0, 0.0])
            })));
            let water = Shape::sheet(150, 260, |s, t| {
                let y = -6.0 + 130.0 * t + 9000.0 * t.powi(7);
                let x = (s * 2.0 - 1.0) * (60.0 + 1.7 * y.max(0.0));
                let runs = (shore(y + 0.5) - shore(y - 0.5)).clamp(-3.0, 3.0);
                ([x, y, 0.0], [0.0, 0.0, 1.0], [(x - shore(y)) * 0.86, runs, 0.0, 0.0])
            });
            let plants = plants.join().expect("the palms");
            let garden = garden.join().expect("the reef");
            let stones = garden.rock;
            let rock = s.spawn(move || from.ground(&stones));
            let (plants, rough) = both(&plants, from, upright, 0.6 * SHADED[2] / SHADE_SIZE.0 as f32);
            let corals = Crowd { kinds: garden.shapes, places: garden.places };
            Self {
                sand: sand.join().expect("the sand"),
                islet: islet.join().expect("the small island"),
                water,
                heads: heads.join().expect("the headlands"),
                plants,
                rough,
                rock: rock.join().expect("the rocks"),
                corals: Sorted::new(&corals, from, upright),
                dark: garden.dark,
                heights: heights.join().expect("the bed"),
                block: block.join().expect("the clouds"),
            }
        })
    }
}

pub(super) struct Lagoon {
    sky: Sky,
    dome: Program,
    bottom: Program,
    sand: Program,
    leaf: Program,
    head: Program,
    water: Program,
    beams: Program,
    /// Puts them over the picture.
    over: Program,
    meshes: [Mesh; 5],
    plants: Sights,
    rough: Stand,
    corals: Sights,
    heights: Table,
    /// Below which height the reef's own shadow lies.
    dark: Table,
    /// What lies under the water, what stands mirrored in it, and the
    /// shadows on the sand.
    under: Option<Canvas>,
    mirror: Option<Canvas>,
    shade: Canvas,
    /// The light in the air, which is as soft as a small picture is.
    haze: Option<Canvas>,
    taken: u32,
}

/// The first unit that is the place's own, after the sky's.
const OWN: u32 = 3;

impl Lagoon {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let air = Air { sun: sun(), span: (1.15, 0.72), size: (2048, 768), march: &[COMMON, DUSK, include_str!("clouds.frag")], lasts: 3.0, exposure: 0.52 };
        let (dome, solid) = (include_str!("sky.vert"), include_str!("solid.vert"));
        let mesh = |s: &Shape| gl.large_mesh(&s.points, &s.order, &PARTS);
        Ok(Self {
            sky: Sky::new(gl, air, &built.block)?,
            dome: program(gl, "sky", &[dome], &[COMMON, DUSK, include_str!("sky.frag")])?,
            bottom: program(gl, "bottom", &[COMMON, include_str!("bottom.vert")], &[COMMON, include_str!("net.glsl"), include_str!("bottom.frag")])?,
            sand: program(gl, "sand", &[solid], &[COMMON, DUSK, LAGOON, include_str!("sand.frag")])?,
            leaf: program(gl, "leaf", &[COMMON, KINDS, include_str!("leaf.vert")], &[COMMON, DUSK, LAGOON, KINDS, include_str!("leaf.frag")])?,
            head: program(gl, "headland", &[solid], &[COMMON, DUSK, LAGOON, include_str!("headland.frag")])?,
            water: program(gl, "water", &[COMMON, DUSK, LAGOON, include_str!("water.vert")], &[COMMON, DUSK, LAGOON, include_str!("water.frag")])?,
            beams: program(gl, "beams", &[dome], &[COMMON, DUSK, include_str!("beams.frag")])?,
            over: program(gl, "over", &[include_str!("../full.vert")], &[include_str!("copy.frag")])?,
            meshes: [mesh(&built.sand)?, mesh(&built.heads)?, mesh(&built.water)?, mesh(&built.rock)?, mesh(&built.islet)?],
            plants: Sights::new(gl, &built.plants)?,
            rough: Stand::new(gl, &built.rough)?,
            corals: Sights::new(gl, &built.corals)?,
            dark: gl.table(garden::CAST.0 as i32, garden::CAST.1 as i32, &built.dark, Kept::Smooth)?,
            heights: gl.table(CELLS as i32, CELLS as i32, &built.heights, Kept::Smooth)?,
            under: None,
            mirror: None,
            shade: gl.canvas(SHADE_SIZE.0, SHADE_SIZE.1, 1)?,
            haze: None,
            taken: 0,
        })
    }

    fn with<'a>(&self, frame: &'a Frame, program: &'a Program, mirrored: bool) -> Uniforms<'a> {
        let u = frame.gl.use_program(program);
        self.sky.show(&u, frame.secs);
        frame.eye.show(&u, mirrored);
        u.table("uBed", OWN, self.heights)
            .v3("uField", [FROM.0, FROM.1, FIELD])
            .v4("uShaded", SHADED)
            .f("uPixel", 2.0 * frame.eye.half.1 / frame.size.1 as f32);
        u
    }

    /// The palms and bushes, as they stand or `flat` on the sand.
    fn draw_plants(&self, frame: &Frame, mirrored: bool, flat: bool) {
        let u = self.with(frame, &self.leaf, mirrored);
        u.f("uFlat", f32::from(u8::from(flat)));
        // Among so many bushes a third is not missed.
        let some = frame.plenty.detail.max(0.35);
        if mirrored || flat {
            self.rough.show(&u, OWN + 1);
            self.rough.draw(frame.gl, &u, some);
        } else {
            self.plants.show(&u, OWN + 1);
            self.plants.draw(frame.gl, &u, some);
        }
    }

    fn draw_land(&self, frame: &Frame, mirrored: bool) {
        // What is in front first, so that the rest is only lit where it shows.
        self.draw_plants(frame, mirrored, false);
        let u = self.with(frame, &self.sand, mirrored);
        u.picture("uShade", OWN + 1, Some(&self.shade.picture));
        frame.gl.draw(&self.meshes[0]);
        frame.gl.draw(&self.meshes[4]);
        self.with(frame, &self.head, mirrored);
        frame.gl.draw(&self.meshes[1]);
    }

    /// Draw what the water shows of the bottom, and what it mirrors.
    fn draw_seen_in_water(&mut self, frame: &Frame) -> Result<(), String> {
        let gl = frame.gl;
        let (w, h) = frame.size;
        // The water bends and blurs it, so it can do with fewer points.
        let less = |side: i32| (side as f32 * 0.7) as i32;
        super::fit(gl, &mut self.under, less(w).max(8), less(h).max(8), 1)?;
        super::fit(gl, &mut self.mirror, (w / 2).max(4), (h / 2).max(4), 1)?;
        let (Some(under), Some(mirror)) = (&self.under, &self.mirror) else { return Ok(()) };
        if self.taken.is_multiple_of(RENEWED) {
            gl.onto(&self.shade);
            // SAFETY: plain state on the current context.
            unsafe { gl.raw.disable(glow::DEPTH_TEST) };
            self.draw_plants(frame, false, true);
            gl.settle(&self.shade);
            // SAFETY: as above.
            unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        }
        gl.onto(under);
        let u = self.with(frame, &self.bottom, false);
        self.corals.show(&u, OWN + 1);
        u.table("uDark", OWN + 2, self.dark).v4("uWedge", garden::WEDGE).v3("uDown", garden::DOWN);
        // The nearest come first, and are the last to be left out.
        self.corals.draw(gl, &u, frame.plenty.detail);
        u.i("uFirst", -1);
        gl.draw(&self.meshes[3]);
        // Not the small island's foot: from so low the water shows none of it.
        gl.draw(&self.meshes[0]);
        gl.settle(under);
        gl.onto(mirror);
        // The dearest part of it all, and the least missed.
        if frame.plenty.detail > POOR.detail {
            self.draw_land(frame, true);
        }
        gl.settle(mirror);
        Ok(())
    }
}

impl Set for Lagoon {
    fn eye(&self, room: f32) -> Eye {
        eye(room)
    }

    fn ready(&mut self, frame: &Frame) -> Result<Ready, String> {
        self.sky.ready(frame.gl, frame.secs)
    }

    fn paint(&mut self, frame: &Frame, picture: &Canvas) -> Result<(), String> {
        let gl = frame.gl;
        self.sky.go_on(frame);
        self.plants.look(gl, &frame.eye);
        self.corals.look(gl, &frame.eye);
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        self.draw_seen_in_water(frame)?;
        self.taken = self.taken.wrapping_add(1);

        super::fit(gl, &mut self.haze, (frame.size.0 / 3).max(4), (frame.size.1 / 3).max(4), 0)?;
        let Some(haze) = &self.haze else { return Ok(()) };
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        gl.onto(haze);
        self.with(frame, &self.beams, false);
        gl.draw(&self.sky.square);

        gl.onto(picture);
        self.with(frame, &self.dome, false);
        gl.draw(&self.sky.square);
        // SAFETY: as above.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        self.draw_land(frame, false);
        // SAFETY: as above.
        unsafe {
            gl.raw.enable(glow::BLEND);
            gl.raw.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        }
        let u = self.with(frame, &self.water, false);
        u.picture("uBottom", OWN + 1, self.under.as_ref().map(|c| &c.picture))
            .picture("uMirror", OWN + 2, self.mirror.as_ref().map(|c| &c.picture));
        gl.draw(&self.meshes[2]);
        // The light in the air lies over it all.
        // SAFETY: as above.
        unsafe {
            gl.raw.disable(glow::DEPTH_TEST);
            gl.raw.blend_func(glow::ONE, glow::ONE_MINUS_SRC_COLOR);
        }
        gl.use_program(&self.over).v4("uPart", [0.0, 0.0, 1.0, 1.0]).picture("uFrom", 0, Some(&haze.picture));
        gl.draw(&self.sky.square);
        Ok(())
    }

    fn close(self: Box<Self>, gl: &Gl) {
        self.sky.close(gl);
        for p in [self.dome, self.bottom, self.sand, self.leaf, self.head, self.water, self.beams, self.over] {
            gl.drop_program(p);
        }
        for m in self.meshes {
            gl.drop_mesh(m);
        }
        self.plants.close(gl);
        self.rough.close(gl);
        self.corals.close(gl);
        for t in [self.heights, self.dark] {
            gl.drop_table(t);
        }
        for c in [self.under, self.mirror, self.haze, Some(self.shade)].into_iter().flatten() {
            gl.drop_canvas(c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sand_meets_the_water_at_the_shore() {
        for y in [5.0, 30.0, 62.0, 95.0] {
            assert!(bed(shore(y) - 4.5, y) > 0.25 && bed(shore(y) + 4.5, y) < -0.25, "{y}");
            assert!(bed(shore(y), y).abs() < 0.1, "{y}");
        }
    }

    #[test]
    fn palms_stand_on_land() {
        let Crowd { kinds, places } = plant();
        assert_eq!(kinds.len(), places.runs.len());
        assert!(places.all.iter().all(|[at, how]| at[2] > 0.2 || how[3] == 1.0));
    }

    #[test]
    fn no_palm_stands_before_the_eye() {
        let planted = plant().places;
        let [x, y, _] = eye(1.6).at;
        assert!(planted.all.iter().all(|[at, how]| how[3] == 1.0 || (at[0] - x).hypot(at[1] - y) > 6.0));
    }
}
