//! The lagoon of the Vacation theme: a beach under palms, a reef beneath the
//! water, headlands across it and the sun going down.

use std::f32::consts::TAU;

use glow::HasContext;

use super::super::gl::{Canvas, Gl, Kept, Mesh, Program, Table, Uniforms};
use super::beach::{litter, palm, screw, shrub, thicket, FAR, NEAR};
use super::eye::Eye;
use super::leaves;
use super::plants::{corals, Kind, ROCK};
use super::shape::{faces, ridged, rough, step, Dice, Shape, PARTS, V3};
use super::sky::{program, Air, Sky, COMMON};
use super::stand::{Place, Places};
use super::{clouds, Frame, Ready, Set, POOR};

const DUSK: &str = include_str!("dusk.glsl");
const LAGOON: &str = include_str!("lagoon.glsl");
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
fn shore(y: f32) -> f32 {
    1.2 - 0.40 * y + 3.4 * (y * 0.052 + 0.2).sin() - 6.0 * bell((y - 62.0) / 16.0) + 16.0 * bell((y - 118.0) / 22.0)
}

/// How high the sand lies, on land and under water.
fn bed(x: f32, y: f32) -> f32 {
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
fn eye(room: f32) -> Eye {
    let aside = 0.23 * ((1.3 - room) / 0.6).clamp(0.0, 1.0);
    Eye::new([0.5, 0.0, 5.2], -aside, -0.082, 37.4_f32.to_radians(), room)
}

/// The part of the bed the table tells of: from here, this far.
const FROM: (f32, f32) = (-130.0, -20.0);
const FIELD: f32 = 360.0;
const CELLS: usize = 640;

/// The part of the beach that shadows are kept for: corner and size.
const SHADED: [f32; 4] = [-85.0, -6.0, 105.0, 200.0];

pub(super) struct Built {
    sand: Shape,
    water: Shape,
    heads: Shape,
    plants: Vec<Shape>,
    planted: Places,
    corals: Vec<Shape>,
    reef: Places,
    heights: Vec<f32>,
    block: Vec<u8>,
}

/// The palms, the thicket behind them and what lies before it.
fn plant() -> (Vec<Shape>, Places) {
    let mut dice = Dice::new(77);
    let (mut shapes, mut places) = (Vec::new(), Places::default());
    let mut set = |shape: Shape, run: Vec<Place>| {
        shapes.push(shape);
        places.add(run);
    };
    let stand = |x: f32, y: f32, turn: f32, size: f32, time: f32| [[x, y, bed(x, y) - 0.03, turn], [size, time, 1.0, 0.0]];
    set(palm(1, 7.6, 0.44, NEAR), vec![stand(-10.6, 17.5, 0.22, 1.0, 0.0), stand(-27.0, 47.0, 0.15, 1.05, 2.0)]);
    set(palm(2, 10.0, 0.20, NEAR), vec![stand(-14.6, 21.5, 0.55, 1.0, 1.1), stand(-25.5, 38.0, -0.3, 1.08, 4.0)]);
    set(palm(3, 9.2, 0.42, NEAR), vec![stand(-17.4, 29.5, 0.05, 1.0, 2.7), stand(-33.0, 58.0, 0.35, 1.1, 3.3)]);
    for (n, seed) in [4, 5, 9].into_iter().enumerate() {
        let run = (0..9)
            .map(|i| {
                let y = 60.0 + (i * 3 + n) as f32 * 5.6 + dice.about(4.0);
                // They grow in groups, not in a row.
                let group = (y * 0.11).sin() * 4.0;
                stand(shore(y) - dice.between(6.5, 23.0) + group, y, dice.about(1.3), dice.between(0.78, 1.28), dice.roll() * 6.0)
            })
            .collect();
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
    let all = litter(bed, shore);
    set(all, vec![[[0.0; 4], [1.0, 0.0, 0.35, 1.0]]]);
    (shapes, places)
}

/// The reef: in patches with lanes of sand between, none near the beach.
fn grow(kinds: &[Kind]) -> Places {
    let mut dice = Dice::new(31);
    let mut found: Vec<Vec<Place>> = kinds.iter().map(|_| Vec::new()).collect();
    let rocks = kinds.iter().position(|k| k.hues == [ROCK]).unwrap_or(0);
    let mut lay = |count: usize, (from, to): (f32, f32), level: f32, sizes: (f32, f32), pick: &dyn Fn(&mut Dice) -> usize| {
        for _ in 0..count {
            let y = dice.between(from * from, to * to).sqrt();
            let x = dice.between(-0.85, 0.85) * (y + 9.0);
            let out = (x - shore(y)) * 0.86;
            let mut lie = 1.5 * rough(x * 0.075, y * 0.075, 8, 4, 0.55);
            // Where the water is nearest, and seen into the deepest.
            lie += 0.75 * bell((x - 11.0) / 5.0) * bell((y - 22.0) / 3.6) + 0.55 * bell((x - 3.5) / 4.0) * bell((y - 27.0) / 3.0);
            let kind = pick(&mut dice);
            let hues = kinds[kind].hues;
            let hue = f32::from(hues[(dice.roll() * hues.len() as f32) as usize % hues.len()]);
            let (turn, tone, size) = (dice.roll() * TAU, dice.roll() * 0.98, dice.between(sizes.0, sizes.1));
            if lie < level || out < 5.0 {
                continue;
            }
            let size = size * ((lie - level) * 2.4).clamp(0.35, 1.0);
            found[kind].push([[x, y, bed(x, y) - 0.03, turn], [size, hue + tone, 0.0, kinds[kind].soft]]);
        }
    };
    let rock = move |d: &mut Dice| rocks + usize::from(d.roll() > 0.5);
    lay(1500, (10.0, 62.0), 0.02, (0.6, 1.5), &rock);
    lay(12500, (10.0, 55.0), 0.05, (0.50, 1.25), &|d| (d.roll() * rocks as f32) as usize % rocks);
    // Farther off only the broad ones tell.
    lay(6500, (50.0, 150.0), 0.08, (1.2, 2.8), &|d| 3 + (d.roll() * 7.0) as usize % 7);
    let mut places = Places::default();
    for run in &mut found {
        run.sort_by(|a, b| a[0][1].total_cmp(&b[0][1]));
        places.add(run.drain(..));
    }
    places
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
            let heads = s.spawn(headlands);
            let plants = s.spawn(plant);
            let heights = s.spawn(|| {
                let part = |c: usize| (c as f32 + 0.5) / CELLS as f32 * FIELD;
                (0..CELLS * CELLS).map(|n| bed(FROM.0 + part(n % CELLS), FROM.1 + part(n / CELLS))).collect()
            });
            let kinds = corals();
            let reef = grow(&kinds);
            // Closer meshed the nearer it is, and where the water ends.
            let sand = Shape::sheet(340, 300, |s, t| {
                let y = -8.0 + 330.0 * t * (0.12 + 0.88 * t);
                let s = s * 2.0 - 1.0;
                let x = shore(y) + s * (0.10 + 0.90 * s * s) * (190.0 + 0.4 * y);
                ([x, y, bed(x, y)], faces(bed, x, y, 0.25), [shore(y) - x, 0.0, 0.0, 0.0])
            });
            let water = Shape::sheet(150, 260, |s, t| {
                let y = -6.0 + 130.0 * t + 9000.0 * t.powi(7);
                let x = (s * 2.0 - 1.0) * (60.0 + 1.7 * y.max(0.0));
                let runs = (shore(y + 0.5) - shore(y - 0.5)).clamp(-3.0, 3.0);
                ([x, y, 0.0], [0.0, 0.0, 1.0], [(x - shore(y)) * 0.86, runs, 0.0, 0.0])
            });
            let (plants, planted) = plants.join().expect("the palms");
            Self {
                sand,
                water,
                heads: heads.join().expect("the headlands"),
                plants,
                planted,
                corals: kinds.into_iter().map(|k| k.shape).collect(),
                reef,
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
    meshes: [Mesh; 3],
    plants: Vec<Mesh>,
    planted: (Table, Vec<(i32, i32)>),
    corals: Vec<Mesh>,
    reef: (Table, Vec<(i32, i32)>),
    heights: Table,
    /// What lies under the water, what stands mirrored in it, and the
    /// shadows on the sand.
    under: Option<Canvas>,
    mirror: Option<Canvas>,
    shade: Canvas,
    taken: u32,
}

/// The first unit that is the place's own, after the sky's.
const OWN: u32 = 3;

impl Lagoon {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let air = Air { sun: sun(), span: (1.15, 0.72), size: (2048, 768), colors: DUSK, exposure: 0.52 };
        let (dome, solid) = (include_str!("sky.vert"), include_str!("solid.vert"));
        let mesh = |s: &Shape| gl.large_mesh(&s.points, &s.order, &PARTS);
        let all = |shapes: &[Shape]| shapes.iter().map(mesh).collect::<Result<Vec<_>, _>>();
        Ok(Self {
            sky: Sky::new(gl, air, &built.block)?,
            dome: program(gl, "sky", &[dome], &[COMMON, DUSK, include_str!("sky.frag")])?,
            bottom: program(gl, "bottom", &[COMMON, include_str!("bottom.vert")], &[COMMON, include_str!("net.glsl"), include_str!("bottom.frag")])?,
            sand: program(gl, "sand", &[solid], &[COMMON, DUSK, LAGOON, include_str!("sand.frag")])?,
            leaf: program(gl, "leaf", &[COMMON, KINDS, include_str!("leaf.vert")], &[COMMON, DUSK, LAGOON, KINDS, include_str!("leaf.frag")])?,
            head: program(gl, "headland", &[solid], &[COMMON, DUSK, LAGOON, include_str!("headland.frag")])?,
            water: program(gl, "water", &[COMMON, DUSK, LAGOON, include_str!("water.vert")], &[COMMON, DUSK, LAGOON, include_str!("water.frag")])?,
            beams: program(gl, "beams", &[dome], &[COMMON, DUSK, include_str!("beams.frag")])?,
            meshes: [mesh(&built.sand)?, mesh(&built.heads)?, mesh(&built.water)?],
            plants: all(&built.plants)?,
            planted: (built.planted.table(gl)?, built.planted.runs.clone()),
            corals: all(&built.corals)?,
            reef: (built.reef.table(gl)?, built.reef.runs.clone()),
            heights: gl.table(CELLS as i32, CELLS as i32, &built.heights, Kept::Smooth)?,
            under: None,
            mirror: None,
            shade: gl.canvas(1024, 1536, 1)?,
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
        u.table("uPlaces", OWN + 1, self.planted.0).f("uFlat", f32::from(u8::from(flat)));
        for (mesh, (first, count)) in self.plants.iter().zip(&self.planted.1) {
            u.i("uFirst", *first);
            // Among so many bushes a third is not missed.
            let some = if *count > 100 { frame.plenty.detail.max(0.35) } else { 1.0 };
            frame.gl.draw_many(mesh, (*count as f32 * some) as i32);
        }
    }

    fn draw_land(&self, frame: &Frame, mirrored: bool) {
        self.with(frame, &self.head, mirrored);
        frame.gl.draw(&self.meshes[1]);
        let u = self.with(frame, &self.sand, mirrored);
        u.picture("uShade", OWN + 1, Some(&self.shade.picture));
        frame.gl.draw(&self.meshes[0]);
        self.draw_plants(frame, mirrored, false);
    }

    /// Draw what the water shows of the bottom, and what it mirrors.
    fn draw_seen_in_water(&mut self, frame: &Frame) -> Result<(), String> {
        let gl = frame.gl;
        let (w, h) = frame.size;
        super::fit(gl, &mut self.under, w, h, 1)?;
        super::fit(gl, &mut self.mirror, (w / 2).max(4), (h / 2).max(4), 1)?;
        let (Some(under), Some(mirror)) = (&self.under, &self.mirror) else { return Ok(()) };
        if self.taken.is_multiple_of(4) {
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
        u.table("uPlaces", OWN + 1, self.reef.0).i("uFirst", -1);
        gl.draw(&self.meshes[0]);
        for (mesh, (first, count)) in self.corals.iter().zip(&self.reef.1) {
            u.i("uFirst", *first);
            // The nearest come first, and are the last to be left out.
            gl.draw_many(mesh, (*count as f32 * frame.plenty.detail) as i32);
        }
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
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        self.draw_seen_in_water(frame)?;
        self.taken = self.taken.wrapping_add(1);

        gl.onto(picture);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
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
        self.with(frame, &self.beams, false);
        gl.draw(&self.sky.square);
        Ok(())
    }

    fn close(self: Box<Self>, gl: &Gl) {
        self.sky.close(gl);
        for p in [self.dome, self.bottom, self.sand, self.leaf, self.head, self.water, self.beams] {
            gl.drop_program(p);
        }
        for m in self.meshes.into_iter().chain(self.plants).chain(self.corals) {
            gl.drop_mesh(m);
        }
        for t in [self.planted.0, self.reef.0, self.heights] {
            gl.drop_table(t);
        }
        for c in [self.under, self.mirror, Some(self.shade)].into_iter().flatten() {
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
    fn palms_stand_on_land_and_corals_under_water() {
        let (shapes, planted) = plant();
        assert_eq!(shapes.len(), planted.runs.len());
        assert!(planted.all.iter().all(|[at, how]| at[2] > 0.2 || how[3] == 1.0));
        let kinds = corals();
        let reef = grow(&kinds);
        assert_eq!(kinds.len(), reef.runs.len());
        assert_eq!(reef.runs.iter().map(|(_, n)| *n as usize).sum::<usize>(), reef.all.len());
        // None reaches out of the water: the tallest are 1.2 of their size.
        assert!(reef.all.len() > 2000 && reef.all.iter().all(|[at, _]| at[2] < -0.3));
    }

    #[test]
    fn no_palm_stands_before_the_eye() {
        let (_, planted) = plant();
        let [x, y, _] = eye(1.6).at;
        assert!(planted.all.iter().all(|[at, how]| how[3] == 1.0 || (at[0] - x).hypot(at[1] - y) > 6.0));
    }
}
