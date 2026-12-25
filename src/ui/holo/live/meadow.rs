//! The Meadow theme: hills under grass that grows blade by blade around the
//! eye, flowers in it, trees on the hills and mountains far off.

use glow::HasContext;

use super::super::gl::{Canvas, Gl, Kept, Mesh, Program, Table, Uniforms};
use super::eye::Eye;
use super::mountains::{foothills, mountains};
use super::shape::{dot, faces, mix, step, sub, times, Shape, PARTS, V3};
use super::sky::{program, Air, Sky, COMMON};
use super::stand::{Crowd, Stand};
use super::trees::{wood, Crown};
use super::wildflowers::{flowers, KINDS};
use super::{clouds, Frame, Ready, Set};

const DAY: &str = include_str!("day.glsl");
const MEADOW: &str = include_str!("meadow.glsl");

/// How far up the sun is, and to the right of the way it looks.
const SUN: (f32, f32) = (22.0, 21.0);

fn sun() -> V3 {
    let (up, around) = (SUN.0.to_radians(), SUN.1.to_radians());
    [around.sin() * up.cos(), around.cos() * up.cos(), up.sin()]
}

/// A hill at `at`, `size` to its flanks, turned by `turn`.
fn hill(x: f32, y: f32, at: (f32, f32), size: (f32, f32), high: f32, turn: f32) -> f32 {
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
    z += hill(x, y, (-128.0, 200.0), (104.0, 60.0), 34.0, -0.20);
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

/// How much of the track a place is on, 1 in the middle of it. It comes in
/// from the left and winds down into the hollow; meadow.glsl has it too.
pub(super) fn on_track(x: f32, y: f32) -> f32 {
    let bend = (y - 62.0) / 38.0;
    let off = x + 3.0 + 15.0 * (-bend * bend).exp();
    (-(off / 1.6).powi(2)).exp()
}

/// The eye stands still on the near slope: only what is in the wind moves.
fn eye(room: f32) -> Eye {
    Eye::new([0.0, 0.0, land(0.0, 0.0) + 1.75], 0.0, 0.105, 37.4_f32.to_radians(), room)
}

/// The part of the land the tables tell of: from here, this far.
const FROM: (f32, f32) = (-170.0, -30.0);
const FAR: f32 = 340.0;
const CELLS: usize = 512;
/// The table of the light is finer, for the shadows of the trees.
const LIT: usize = 1024;

pub(super) struct Built {
    ground: Shape,
    far: [Shape; 2],
    wood: Crowd,
    flowers: [[Shape; KINDS]; 2],
    heights: Vec<f32>,
    lit: Vec<f32>,
    block: Vec<u8>,
}

/// A table of the land, read in between its cells.
struct Grid<'a>(&'a [f32]);

impl Grid<'_> {
    fn at(&self, x: f32, y: f32) -> f32 {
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

fn spot(n: usize, side: usize) -> (f32, f32) {
    let part = |c: usize| (c as f32 + 0.5) / side as f32 * FAR;
    (FROM.0 + part(n % side), FROM.1 + part(n / side))
}

/// How much of the sun gets past the hills to every cell: they throw long
/// shadows, soft at their edges.
fn sunlit(heights: &[f32]) -> Vec<f32> {
    let grid = Grid(heights);
    let toward = sun();
    (0..CELLS * CELLS)
        .map(|n| {
            let (x, y) = spot(n, CELLS);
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

/// The same, finer, with what the crowns of the trees take of it.
fn shaded(heights: &[f32], crowns: &[Crown]) -> Vec<f32> {
    let hills = sunlit(heights);
    let (hills, grid, toward) = (Grid(&hills), Grid(heights), sun());
    let mut lit: Vec<f32> = (0..LIT * LIT).map(|n| spot(n, LIT)).map(|(x, y)| hills.at(x, y)).collect();
    let cell = FAR / LIT as f32;
    for (mid, wide, high) in crowns {
        // Its shadow falls down the hill, away from the sun.
        let over = mid[2] - grid.at(mid[0], mid[1]);
        let far = (over + high + 14.0) / toward[2];
        let ends = [mid[0], mid[0] - toward[0] * far].map(|x| (x - FROM.0) / cell);
        let rows = [mid[1], mid[1] - toward[1] * far].map(|y| (y - FROM.1) / cell);
        let r = wide / cell + 2.0;
        let cells = |a: f32, b: f32| ((a.min(b) - r).max(0.0) as usize)..((a.max(b) + r).clamp(0.0, LIT as f32) as usize);
        for j in cells(rows[0], rows[1]) {
            for i in cells(ends[0], ends[1]) {
                let (x, y) = spot(j * LIT + i, LIT);
                // How close the way to the sun comes to its middle, with the
                // crown squeezed into a ball.
                let squeeze = |v: V3| [v[0] / wide, v[1] / wide, v[2] / high];
                let (to, way) = (squeeze(sub(*mid, [x, y, grid.at(x, y)])), squeeze(toward));
                let along = dot(to, way) / dot(way, way);
                if along < 0.0 {
                    continue;
                }
                let miss = sub(to, times(way, along));
                let through = (1.12 - dot(miss, miss).sqrt()).max(0.0);
                lit[j * LIT + i] *= 0.10 + 0.90 * (-5.5 * through).exp();
            }
        }
    }
    lit
}

impl Built {
    pub(super) fn new() -> Self {
        std::thread::scope(|s| {
            let block = s.spawn(clouds::block);
            let (back, near, wood) = (s.spawn(mountains), s.spawn(foothills), s.spawn(wood));
            let ground = s.spawn(Self::ground);
            let heights: Vec<f32> = (0..CELLS * CELLS).map(|n| spot(n, CELLS)).map(|(x, y)| land(x, y)).collect();
            let (wood, crowns) = wood.join().expect("the trees");
            let lit = shaded(&heights, &crowns);
            Self {
                ground: ground.join().expect("the ground"),
                far: [back.join().expect("the mountains"), near.join().expect("the foothills")],
                wood,
                flowers: [flowers(true), flowers(false)],
                heights,
                lit,
                block: block.join().expect("the clouds"),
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
struct Band {
    /// The side of the squares it grows in, and how many blades in each.
    side: f32,
    blades: f32,
    near: f32,
    far: f32,
    high: f32,
    wide: f32,
    /// The points of one blade.
    points: i32,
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
    Bed { side: 2.0, near: 0.0, far: 15.0, each: [80, 90, 24, 26, 30, 9, 30, 46, 30, 5] },
    Bed { side: 6.0, near: 13.0, far: 78.0, each: [330, 360, 90, 70, 0, 34, 100, 110, 80, 0] },
];

/// How many squares the shader takes at once.
const SQUARES: usize = 120;

/// The first unit that is free, after the sky's and the two tables.
const OWN: u32 = 5;

pub(super) struct Meadow {
    sky: Sky,
    dome: Program,
    soil: Program,
    range: Program,
    grass: Program,
    bloom: Program,
    tree: Program,
    beams: Program,
    ground: Mesh,
    far: Vec<Mesh>,
    wood: Stand,
    flowers: [Vec<Mesh>; 2],
    heights: Table,
    lit: Table,
}

impl Meadow {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let air = Air { sun: sun(), span: (1.15, 0.62), size: (2304, 768), colors: DAY, exposure: 1.0 };
        let dome = include_str!("sky.vert");
        let solid = include_str!("solid.vert");
        let mesh = |s: &Shape| gl.large_mesh(&s.points, &s.order, &PARTS);
        let all = |shapes: &[Shape]| shapes.iter().map(mesh).collect::<Result<Vec<_>, _>>();
        let table = |side: usize, values: &[f32]| gl.table(side as i32, side as i32, values, Kept::Smooth);
        Ok(Self {
            sky: Sky::new(gl, air, &built.block)?,
            dome: program(gl, "sky", &[dome], &[COMMON, DAY, include_str!("sky.frag")])?,
            soil: program(gl, "soil", &[solid], &[COMMON, DAY, MEADOW, include_str!("soil.frag")])?,
            range: program(gl, "range", &[solid], &[COMMON, DAY, MEADOW, include_str!("range.frag")])?,
            grass: program(gl, "grass", &[COMMON, DAY, MEADOW, include_str!("grass.vert")], &[include_str!("plain.frag")])?,
            bloom: program(gl, "bloom", &[COMMON, DAY, MEADOW, include_str!("bloom.vert")], &[include_str!("plain.frag")])?,
            tree: program(gl, "tree", &[COMMON, DAY, MEADOW, include_str!("tree.vert")], &[COMMON, DAY, MEADOW, include_str!("tree.frag")])?,
            beams: program(gl, "beams", &[dome], &[COMMON, DAY, include_str!("beams.frag")])?,
            ground: mesh(&built.ground)?,
            far: all(&built.far)?,
            wood: Stand::new(gl, &built.wood)?,
            flowers: [all(&built.flowers[0])?, all(&built.flowers[1])?],
            heights: table(CELLS, &built.heights)?,
            lit: table(LIT, &built.lit)?,
        })
    }

    fn with<'a>(&self, frame: &'a Frame, program: &'a Program) -> Uniforms<'a> {
        let u = frame.gl.use_program(program);
        self.sky.show(&u, frame.secs);
        frame.eye.show(&u, false);
        u.table("uHeights", 3, self.heights)
            .table("uLit", 4, self.lit)
            .v3("uField", [FROM.0, FROM.1, FAR])
            // How large a pixel is at a distance of 1.
            .f("uPixel", 2.0 * frame.eye.half.1 / frame.size.1 as f32);
        u
    }

    /// The squares something grows in, two to a vector.
    fn squares(u: &Uniforms, squares: &[[f32; 2]]) {
        let mut pairs = vec![[0.0; 4]; squares.len().div_ceil(2)];
        for (i, s) in squares.iter().enumerate() {
            pairs[i / 2][i % 2 * 2..i % 2 * 2 + 2].copy_from_slice(s);
        }
        u.v4s("uSquares", &pairs);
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
        let u = self.with(frame, &self.tree);
        self.wood.show(&u, OWN);
        self.wood.draw(gl, &u, frame.plenty.detail.max(0.4));

        let detail = frame.plenty.detail;
        let u = self.with(frame, &self.grass);
        for (n, band) in BANDS.iter().enumerate() {
            let squares = frame.eye.squares(band.side, band.near, band.far, SQUARES);
            if squares.is_empty() {
                continue;
            }
            let each = (band.blades * detail) as i32;
            Self::squares(&u, &squares);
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
            Self::squares(&u, &squares);
            u.f("uSide", bed.side).v2("uFrom", bed.near, bed.far);
            for (kind, (mesh, each)) in meshes.iter().zip(bed.each).enumerate() {
                let each = (each as f32 * detail) as i32;
                if each > 0 {
                    u.i("uEach", each).i("uKind", kind as i32);
                    gl.draw_many(mesh, each * squares.len() as i32);
                }
            }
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
        for p in [self.dome, self.soil, self.range, self.grass, self.bloom, self.tree, self.beams] {
            gl.drop_program(p);
        }
        self.wood.close(gl);
        for m in self.far.into_iter().chain([self.ground]).chain(self.flowers.into_iter().flatten()) {
            gl.drop_mesh(m);
        }
        gl.drop_table(self.heights);
        gl.drop_table(self.lit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sheet_and_the_table_agree_on_the_land() {
        let heights: Vec<f32> = (0..CELLS * CELLS).map(|n| spot(n, CELLS)).map(|(x, y)| land(x, y)).collect();
        let grid = Grid(&heights);
        for (x, y) in [(0.0, 0.0), (17.3, 34.1), (-61.0, 90.5), (120.0, 200.0)] {
            assert!((grid.at(x, y) - land(x, y)).abs() < 0.03, "{x} {y}");
        }
        let lit = sunlit(&heights);
        assert!(lit.iter().all(|l| (0.0..=1.0).contains(l)));
        // There is sun and there is shade.
        assert!(lit.iter().any(|l| *l < 0.1) && lit.iter().any(|l| *l > 0.9));
    }

    #[test]
    fn a_tree_throws_its_shadow_away_from_the_sun() {
        let flat = vec![0.0; CELLS * CELLS];
        let lit = shaded(&flat, &[([20.0, 90.0, 8.0], 6.0, 5.0)]);
        let at = |x: f32, y: f32| lit[((y - FROM.1) / FAR * LIT as f32) as usize * LIT + ((x - FROM.0) / FAR * LIT as f32) as usize];
        let far = 8.0 / sun()[2];
        assert!(at(20.0 - sun()[0] * far, 90.0 - sun()[1] * far) < 0.2);
        assert!(at(20.0 + sun()[0] * far, 90.0 + sun()[1] * far) > 0.99);
    }

    /// The shader has the track too.
    #[test]
    fn the_track_is_where_the_shader_has_it() {
        let shader = MEADOW.split_once("float track_at(float y)").expect("the track").1;
        assert!(shader.contains("(y - 62.0) / 38.0") && shader.contains("-3.0 - 15.0 * exp(-bend * bend)"));
        assert!(on_track(-18.0, 62.0) > 0.99 && on_track(-10.0, 62.0) < 0.01);
    }
}
