//! The Meadow theme: hills under grass that grows blade by blade around the
//! eye, flowers in it and mountains far off.

use glow::HasContext;

use super::super::gl::{Canvas, Gl, Kept, Mesh, Program, Table, Uniforms};
use super::eye::Eye;
use super::flutter::{Drawn, Flutter, Made, Seat, WINGED};
use super::mountains::{foothills, mountains};
use super::shape::{faces, mix, step, Dice, Shape, PARTS, POINT, V3};
use super::sky::{program, Air, Sky, COMMON};
use super::wildflowers::{flowers, KINDS};
use super::{clouds, Frame, Ready, Set};

const DAY: &str = include_str!("day.glsl");
const MEADOW: &str = include_str!("meadow.glsl");

/// How far up the sun is, and to the right of the way it looks.
const SUN: (f32, f32) = (31.0, 46.0);

pub(super) fn sun() -> V3 {
    let (up, around) = (SUN.0.to_radians(), SUN.1.to_radians());
    [around.sin() * up.cos(), around.cos() * up.cos(), up.sin()]
}

/// A hill at `at`, `size` to its flanks, turned by `turn`.
pub(super) fn hill(x: f32, y: f32, at: (f32, f32), size: (f32, f32), high: f32, turn: f32) -> f32 {
    let (s, c) = turn.sin_cos();
    let (dx, dy) = (x - at.0, y - at.1);
    let (u, v) = ((dx * c + dy * s) / size.0, (dy * c - dx * s) / size.1);
    high * (-u * u - v * v).exp()
}

/// How high the ground lies.
pub(super) fn land(x: f32, y: f32) -> f32 {
    // The long swell that climbs to the right, the one behind it to the
    // left, and the hollow between.
    let mut z = hill(x, y, (74.0, 112.0), (84.0, 50.0), 27.0, 0.30);
    z += hill(x, y, (-136.0, 200.0), (104.0, 60.0), 26.0, -0.20);
    z += hill(x, y, (-40.0, 58.0), (34.0, 20.0), 5.0, 0.35);
    z += hill(x, y, (40.0, 420.0), (260.0, 120.0), 32.0, 0.05);
    z -= hill(x, y, (-14.0, 128.0), (52.0, 60.0), 10.0, 0.0);
    // Folds in the near slope, for the low light to draw.
    z += hill(x, y, (17.0, 34.0), (20.0, 8.0), 2.1, 0.30) + hill(x, y, (-16.0, 25.0), (15.0, 6.0), 1.5, -0.35);
    z += hill(x, y, (52.0, 64.0), (40.0, 11.0), 4.2, 0.42) - hill(x, y, (2.0, 44.0), (30.0, 9.0), 2.6, 0.12);
    z += 0.55 * (x * 0.061 + 1.0).sin() * (y * 0.047).cos() + 0.16 * (x * 0.21 + y * 0.13).sin();
    // Far out the land falls off to the plain.
    z - 22.0 * step(500.0, 1500.0, y)
}

/// The eye stands still on the near slope: only what is in the wind moves.
pub(super) fn eye(room: f32) -> Eye {
    Eye::new([0.0, 0.0, land(0.0, 0.0) + 1.12], 0.0, 0.075, 37.4_f32.to_radians(), room)
}

/// The part of the land the tables tell of: from here, this far.
pub(super) const FROM: (f32, f32) = (-170.0, -30.0);
pub(super) const FAR: f32 = 340.0;
pub(super) const CELLS: usize = 512;

pub(super) struct Built {
    ground: Shape,
    far: [Shape; 2],
    flowers: [[Shape; KINDS]; 2],
    heights: Vec<f32>,
    lit: Vec<f32>,
    block: Vec<u8>,
    flies: Made,
}

/// A table of the land, read in between its cells.
pub(super) struct Grid<'a>(pub(super) &'a [f32]);

impl Grid<'_> {
    pub(super) fn at(&self, x: f32, y: f32) -> f32 {
        let part = |v: f32| (v / FAR * CELLS as f32 - 0.5).clamp(0.0, CELLS as f32 - 1.001);
        let (u, v) = (part(x - FROM.0), part(y - FROM.1));
        let (i, j) = (u as usize, v as usize);
        let get = |i: usize, j: usize| self.0[j * CELLS + i];
        mix(
            mix(get(i, j), get(i + 1, j), u.fract()),
            mix(get(i, j + 1), get(i + 1, j + 1), u.fract()),
            v.fract(),
        )
    }
}

/// Where the middle of a cell is.
pub(super) fn spot(n: usize) -> (f32, f32) {
    let part = |c: usize| (c as f32 + 0.5) / CELLS as f32 * FAR;
    (FROM.0 + part(n % CELLS), FROM.1 + part(n / CELLS))
}

/// How much of the sun gets past the hills to every cell: they throw long
/// shadows, soft at their edges.
pub(super) fn sunlit(heights: &[f32], toward: V3) -> Vec<f32> {
    let grid = Grid(heights);
    (0..CELLS * CELLS)
        .map(|n| {
            let (x, y) = spot(n);
            let foot = heights[n] + 0.25;
            let (mut open, mut way) = (1.0_f32, 1.5);
            while way < 120.0 && open > 0.0 {
                let over = foot + toward[2] * way - grid.at(x + toward[0] * way, y + toward[1] * way);
                open = open.min(0.5 + over / way * 14.0);
                way *= 1.22;
            }
            let open = open.clamp(0.0, 1.0);
            open * open * (3.0 - 2.0 * open)
        })
        .collect()
}

impl Built {
    pub(super) fn new() -> Self {
        std::thread::scope(|s| {
            let block = s.spawn(clouds::block);
            let flies = s.spawn(Made::new);
            let (back, near) = (s.spawn(mountains), s.spawn(foothills));
            let ground = s.spawn(Self::ground);
            let heights: Vec<f32> = (0..CELLS * CELLS).map(spot).map(|(x, y)| land(x, y)).collect();
            let lit = sunlit(&heights, sun());
            Self {
                ground: ground.join().expect("the ground"),
                far: [back.join().expect("the mountains"), near.join().expect("the foothills")],
                flowers: [flowers(true), flowers(false)],
                heights,
                lit,
                block: block.join().expect("the clouds"),
                flies: flies.join().expect("the butterflies"),
            }
        })
    }

    /// The ground as a sheet, closer meshed the nearer it is.
    fn ground() -> Shape {
        Shape::sheet(320, 340, |s, t| {
            let y = -20.0 + 1600.0 * t * (0.045 + 0.955 * t * t);
            let s = s * 2.0 - 1.0;
            let x = 420.0 * s * (0.14 + 0.86 * s * s) * (0.55 + y.max(0.0) / 330.0);
            ([x, y, land(x, y)], faces(land, x, y, 0.4), [0.0; 4])
        })
    }
}

/// Grass between two distances: the farther off, the fewer blades stand for
/// the many.
pub(super) struct Band {
    /// The side of the squares it grows in, and how many blades in each.
    pub(super) side: f32,
    pub(super) blades: f32,
    pub(super) near: f32,
    pub(super) far: f32,
    pub(super) high: f32,
    pub(super) wide: f32,
    /// The points of one blade.
    pub(super) points: i32,
}

const BANDS: [Band; 4] = [
    Band { side: 2.0, blades: 1700.0, near: 0.0, far: 14.0, high: 0.24, wide: 0.0044, points: 9 },
    Band { side: 4.0, blades: 1500.0, near: 11.0, far: 34.0, high: 0.27, wide: 0.0078, points: 7 },
    Band { side: 11.0, blades: 4400.0, near: 28.0, far: 92.0, high: 0.32, wide: 0.018, points: 5 },
    Band { side: 32.0, blades: 6500.0, near: 78.0, far: 270.0, high: 0.46, wide: 0.05, points: 5 },
];
/// Flowers between two distances: the side of the squares they grow in, and
/// how many of each kind there may be in one. Drifts leave most of them out.
struct Bed {
    side: f32,
    near: f32,
    far: f32,
    each: [i32; KINDS],
}

/// Near by as they are, farther off only what one sees of them there.
const BEDS: [Bed; 2] = [
    Bed { side: 2.0, near: 0.0, far: 15.0, each: [96, 90, 30, 30, 30, 11, 34, 24, 14, 5] },
    Bed { side: 6.0, near: 13.0, far: 78.0, each: [330, 360, 90, 70, 0, 34, 100, 110, 80, 0] },
];

/// The flowers butterflies go to, by their kind in wildflowers.rs: daisies,
/// cornflowers, clover and parsley.
const LIKED: [usize; 4] = [0, 3, 4, 5];
/// So many of each.
const PLACED: usize = 14;
/// How many butterflies there are.
const FLIES: usize = 10;
/// As large as bloom.vert makes these.
const SIZE: f32 = 1.08;

/// Where those stand, two of their own that they sway by, and where on them
/// one can sit.
fn placed(shapes: &[Shape; KINDS]) -> (Vec<[f32; 4]>, Vec<Seat>) {
    let mut dice = Dice::new(515);
    let (mut all, mut seats) = (Vec::new(), Vec::new());
    for kind in LIKED {
        let points = shapes[kind].points.as_chunks::<POINT>().0;
        let high = |part: f32| points.iter().filter(move |p| p[6] == part).max_by(|a, b| a[2].total_cmp(&b[2]));
        let top = high(2.0).or_else(|| high(1.0)).map_or([0.0; 3], |p| [p[0], p[1], p[2]]);
        for _ in 0..PLACED {
            let y = 2.0 + 8.0 * dice.roll().powf(1.5);
            let x = dice.between(-0.68, 0.68) * y;
            let (own, turn) = (dice.roll(), dice.roll());
            all.push([x, y, own, turn]);
            let (s, c) = (std::f32::consts::TAU * turn * 7.0).sin_cos();
            let at = [x + SIZE * (top[0] * c - top[1] * s), y + SIZE * (top[0] * s + top[1] * c), land(x, y) + SIZE * top[2]];
            // How far it sways goes by how high it was built.
            seats.push(Seat { at, foot: [x, y, at[2] - top[2]], own, gives: turn });
        }
    }
    (all, seats)
}

/// How many squares the shader takes at once.
pub(super) const SQUARES: usize = 120;

pub(super) struct Meadow {
    sky: Sky,
    dome: Program,
    soil: Program,
    range: Program,
    grass: Program,
    bloom: Program,
    beams: Program,
    ground: Mesh,
    far: Vec<Mesh>,
    flowers: [Vec<Mesh>; 2],
    heights: Table,
    lit: Table,
    wings: Program,
    flies: Drawn,
    flutter: Flutter,
    placed: Vec<[f32; 4]>,
}

/// The squares something grows in, two to a vector.
pub(super) fn grows_in(u: &Uniforms, squares: &[[f32; 2]]) {
    let mut pairs = vec![[0.0; 4]; squares.len().div_ceil(2)];
    for (i, s) in squares.iter().enumerate() {
        pairs[i / 2][i % 2 * 2..i % 2 * 2 + 2].copy_from_slice(s);
    }
    u.v4s("uSquares", &pairs);
}

impl Meadow {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let air = Air { sun: sun(), span: (1.15, 0.62), size: (2304, 768), colors: DAY, exposure: 1.0 };
        let dome = include_str!("sky.vert");
        let solid = include_str!("solid.vert");
        let mesh = |s: &Shape| gl.large_mesh(&s.points, &s.order, &PARTS);
        let all = |shapes: &[Shape]| shapes.iter().map(mesh).collect::<Result<Vec<_>, _>>();
        let table = |values: &[f32]| gl.table(CELLS as i32, CELLS as i32, values, Kept::Smooth);
        let (placed, seats) = placed(&built.flowers[0]);
        Ok(Self {
            sky: Sky::new(gl, air, &built.block)?,
            dome: program(gl, "sky", &[dome], &[COMMON, DAY, include_str!("sky.frag")])?,
            soil: program(gl, "soil", &[solid], &[COMMON, DAY, MEADOW, include_str!("soil.frag")])?,
            range: program(gl, "range", &[solid], &[COMMON, DAY, MEADOW, include_str!("range.frag")])?,
            grass: program(gl, "grass", &[COMMON, DAY, MEADOW, include_str!("grass.vert")], &[include_str!("plain.frag")])?,
            bloom: program(gl, "bloom", &[COMMON, DAY, MEADOW, include_str!("bloom.vert")], &[include_str!("plain.frag")])?,
            beams: program(gl, "beams", &[dome], &[COMMON, DAY, include_str!("beams.frag")])?,
            ground: mesh(&built.ground)?,
            far: all(&built.far)?,
            flowers: [all(&built.flowers[0])?, all(&built.flowers[1])?],
            heights: table(&built.heights)?,
            lit: table(&built.lit)?,
            wings: program(gl, "butterflies", &[COMMON, DAY, MEADOW, WINGED, include_str!("flutter/plain.vert")], &[COMMON, DAY, MEADOW, include_str!("flutter/plain.frag")])?,
            flies: Drawn::new(gl, &built.flies)?,
            flutter: Flutter::new(FLIES, seats, land, eye(1.6).at),
            placed,
        })
    }

    fn with<'a>(&self, frame: &'a Frame, program: &'a Program) -> Uniforms<'a> {
        let u = frame.gl.use_program(program);
        self.sky.show(&u, frame.secs);
        frame.eye.show(&u, false);
        u.table("uHeights", 3, self.heights)
            .table("uLit", 4, self.lit)
            .v3("uField", [FROM.0, FROM.1, FAR])
            .v4s("uFlies", &self.flutter.shadows())
            // How large a pixel is at a distance of 1.
            .f("uPixel", 2.0 * frame.eye.half.1 / frame.size.1 as f32);
        u
    }
}

impl Set for Meadow {
    fn eye(&self, room: f32) -> Eye {
        eye(room)
    }

    fn ready(&mut self, frame: &Frame) -> Result<Ready, String> {
        self.sky.ready(frame.gl, frame.secs)
    }

    fn paint(&mut self, frame: &Frame, picture: &Canvas) -> Result<(), String> {
        let gl = frame.gl;
        self.sky.go_on(frame);
        self.flutter.go_on(frame.secs);
        gl.onto(picture);
        self.with(frame, &self.dome);
        gl.draw(&self.sky.square);
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        self.with(frame, &self.range);
        for mesh in &self.far {
            gl.draw(mesh);
        }
        self.with(frame, &self.soil);
        gl.draw(&self.ground);

        let detail = frame.plenty.detail;
        let u = self.with(frame, &self.grass);
        for (n, band) in BANDS.iter().enumerate() {
            let squares = frame.eye.squares(band.side, band.near, band.far, SQUARES);
            if squares.is_empty() {
                continue;
            }
            let each = (band.blades * detail) as i32;
            grows_in(&u, &squares);
            u.i("uEach", each)
                .i("uPoints", band.points)
                .f("uBand", n as f32)
                .f("uSide", band.side)
                .v4("uBlade", [band.high, band.wide / detail.sqrt(), band.near, band.far]);
            gl.draw_strips(&self.sky.square, band.points, each * squares.len() as i32);
        }
        let u = self.with(frame, &self.bloom);
        for (bed, meshes) in BEDS.iter().zip(&self.flowers) {
            let squares = frame.eye.squares(bed.side, bed.near, bed.far, SQUARES);
            grows_in(&u, &squares);
            u.f("uSide", bed.side).v2("uFrom", bed.near, bed.far);
            for (kind, (mesh, each)) in meshes.iter().zip(bed.each).enumerate() {
                let each = (each as f32 * detail) as i32;
                if each > 0 {
                    u.i("uEach", each).i("uKind", kind as i32);
                    gl.draw_many(mesh, each * squares.len() as i32);
                }
            }
        }
        u.i("uIsPlaced", 1).i("uEach", 1);
        for (kind, places) in LIKED.into_iter().zip(self.placed.chunks(PLACED)) {
            u.i("uKind", kind as i32).v4s("uPlaced", places);
            gl.draw_many(&self.flowers[0][kind], places.len() as i32);
        }
        u.i("uIsPlaced", 0);
        let u = self.with(frame, &self.wings);
        u.table("uWings", 5, self.flies.sheets);
        for (one, held) in self.flutter.all.iter().zip(&self.flutter.held) {
            self.flies.put(gl, &u, one, held);
        }
        // The light in the air lies over it all.
        // SAFETY: as above.
        unsafe {
            gl.raw.disable(glow::DEPTH_TEST);
            gl.raw.enable(glow::BLEND);
            gl.raw.blend_func(glow::ONE, glow::ONE_MINUS_SRC_COLOR);
        }
        self.with(frame, &self.beams);
        gl.draw(&self.sky.square);
        Ok(())
    }

    fn close(self: Box<Self>, gl: &Gl) {
        self.sky.close(gl);
        for p in [self.dome, self.soil, self.range, self.grass, self.bloom, self.beams, self.wings] {
            gl.drop_program(p);
        }
        for m in self.far.into_iter().chain([self.ground]).chain(self.flowers.into_iter().flatten()) {
            gl.drop_mesh(m);
        }
        self.flies.close(gl);
        gl.drop_table(self.heights);
        gl.drop_table(self.lit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sheet_and_the_table_agree_on_the_land() {
        let heights: Vec<f32> = (0..CELLS * CELLS).map(spot).map(|(x, y)| land(x, y)).collect();
        let grid = Grid(&heights);
        for (x, y) in [(0.0, 0.0), (17.3, 34.1), (-61.0, 90.5), (120.0, 200.0)] {
            assert!((grid.at(x, y) - land(x, y)).abs() < 0.03, "{x} {y}");
        }
        // A sun low enough for the hills to throw shadows.
        let lit = sunlit(&heights, [0.33, 0.87, 0.37]);
        assert!(lit.iter().all(|l| (0.0..=1.0).contains(l)));
        // There is sun and there is shade.
        assert!(lit.iter().any(|l| *l < 0.1) && lit.iter().any(|l| *l > 0.9));
    }
}
