//! The meadow of the Bliss theme: hills under grass that grows blade by
//! blade around the eye, flowers in it, and mountains far off.

use glow::HasContext;

use super::super::gl::{Canvas, Gl, Kept, Mesh, Program, Table, Uniforms};
use super::eye::Eye;
use super::shape::{faces, mix, noise, ridged, step, unit, Shape, PARTS, V3};
use super::sky::{program, Air, Sky, COMMON};
use super::{clouds, Frame};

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

/// The eye goes over the near slope as messages are walked past: a way that
/// comes back on itself, never far from where the hills are at their best.
pub(super) fn eye(secs: f32, travel: f32, room: f32) -> Eye {
    let x = 8.0 * (travel * 0.36).sin() + 0.45 * (secs * 0.071).sin();
    let y = 5.0 - 5.0 * (travel * 0.23).cos() + 0.35 * (secs * 0.053).sin();
    let high = land(x, y) + 1.75 + 0.05 * (secs * 0.11).sin();
    let yaw = 0.016 * (secs * 0.043).sin() - 0.045 * (travel * 0.36).sin();
    let pitch = 0.105 + 0.004 * (secs * 0.061).sin();
    Eye::new([x, y, high], yaw, pitch, 37.4_f32.to_radians(), room)
}

/// The part of the land the tables tell of: from here, this far.
const FROM: (f32, f32) = (-170.0, -30.0);
const FAR: f32 = 340.0;
const CELLS: usize = 512;

pub(super) struct Built {
    ground: Shape,
    far: Shape,
    flowers: [Shape; 2],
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

fn spot(n: usize) -> (f32, f32) {
    let part = |c: usize| (c as f32 + 0.5) / CELLS as f32 * FAR;
    (FROM.0 + part(n % CELLS), FROM.1 + part(n / CELLS))
}

/// How much of the sun gets to every cell: the hills throw long shadows,
/// soft at their edges.
fn sunlit(heights: &[f32]) -> Vec<f32> {
    let grid = Grid(heights);
    let toward = sun();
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

/// A flower on its stem: petals round a heart. The tint says what is which.
fn flower(petals: usize, reach: f32, cup: f32) -> Shape {
    let mut shape = Shape::default();
    let head = 0.24;
    shape.tube(&[[0.0, 0.0, 0.0], [0.004, 0.0, head * 0.5], [0.0, 0.0, head]], &[0.003; 3], 3, |_| [0.0; 4]);
    for i in 0..petals {
        let turn = std::f32::consts::TAU * i as f32 / petals as f32;
        let half = std::f32::consts::PI / petals as f32 * 0.94;
        let at = |r: f32, side: f32, z: f32| {
            let a = turn + side * half;
            [reach * r * a.cos(), reach * r * a.sin(), head + reach * z]
        };
        let out = unit([-turn.cos() * cup, -turn.sin() * cup, 1.0]);
        let ring = [(0.22, 0.55, 0.0), (0.72, 1.0, 0.55 * cup), (1.0, 0.42, cup)];
        let points = ring.map(|(r, s, z)| [-1.0, 1.0].map(|side| shape.point(at(r, side * s, z), out, [1.0, r, 0.0, 0.0])));
        shape.quad(points[0][0], points[0][1], points[1][1], points[1][0]);
        shape.quad(points[1][0], points[1][1], points[2][1], points[2][0]);
    }
    let top = shape.point([0.0, 0.0, head + reach * 0.28], [0.0, 0.0, 1.0], [2.0, 0.0, 0.0, 0.0]);
    let rim: Vec<u32> = (0..7)
        .map(|k| {
            let (s, c) = (std::f32::consts::TAU * k as f32 / 7.0).sin_cos();
            shape.point([reach * 0.30 * c, reach * 0.30 * s, head + reach * 0.06], [c * 0.8, s * 0.8, 0.6], [2.0, 1.0, 0.0, 0.0])
        })
        .collect();
    for k in 0..7 {
        shape.face(top, rim[k], rim[(k + 1) % 7]);
    }
    shape
}

/// One range of mountains, `deep` meters through from `from` on.
fn range(from: f32, to: f32, high: f32, ragged: f32, seed: u32) -> Shape {
    let rise = |x: f32, y: f32| {
        let across = ((y - from) / (to - from)).clamp(0.0, 1.0);
        let across = (across * std::f32::consts::PI).sin().powf(0.75);
        // One peak stands over the rest, left of the middle.
        let lower = 0.40 + 0.25 * noise(x / ragged * 0.4 + 7.0, 0.5, seed + 40) + 0.75 * hill(x, 0.0, (-0.10 * to, 0.0), (0.19 * to, 1.0), 1.0, 0.0);
        let crests = 0.75 * ridged(x / ragged, y / ragged, seed, 8) + 0.25 * noise(x / ragged * 0.7, y / ragged * 0.7, seed + 20);
        high * across * lower * (0.35 + 1.1 * crests) - 40.0
    };
    let (across, along) = (640, 130);
    Shape::sheet(across, along, |s, t| {
        let (x, y) = ((s * 2.0 - 1.0) * to * 1.5, mix(from, to, t));
        let by = 0.0016 * to;
        ([x, y, rise(x, y)], faces(rise, x, y, by), [ridged(x / ragged * 2.7, y / ragged * 2.7, seed + 9, 4), 0.0, 0.0, 0.0])
    })
}

impl Built {
    pub(super) fn new() -> Self {
        std::thread::scope(|s| {
            let block = s.spawn(clouds::block);
            let near = s.spawn(|| range(2600.0, 4300.0, 250.0, 620.0, 5));
            let back = s.spawn(|| range(5200.0, 8600.0, 1050.0, 1500.0, 11));
            let heights: Vec<f32> = (0..CELLS * CELLS).map(spot).map(|(x, y)| land(x, y)).collect();
            let lit = sunlit(&heights);
            let ground = Self::ground(&lit);
            let mut far = near.join().expect("the near range");
            far.put(&back.join().expect("the far range"), [0.0; 3], 0.0, 1.0);
            Self {
                ground,
                far,
                flowers: [flower(13, 0.030, 0.12), flower(5, 0.024, 0.55)],
                heights,
                lit,
                block: block.join().expect("the clouds"),
            }
        })
    }

    /// The ground as a sheet, closer meshed the nearer it is.
    fn ground(lit: &[f32]) -> Shape {
        let lit = Grid(lit);
        Shape::sheet(320, 340, |s, t| {
            let y = -20.0 + 1600.0 * t * (0.045 + 0.955 * t * t);
            let s = s * 2.0 - 1.0;
            let x = 420.0 * s * (0.14 + 0.86 * s * s) * (0.55 + y.max(0.0) / 330.0);
            let inside = (x - FROM.0) > 1.0 && x < FROM.0 + FAR - 1.0 && y > FROM.1 && y < FROM.1 + FAR - 1.0;
            let sun = if inside { lit.at(x, y) } else { 1.0 };
            ([x, y, land(x, y)], faces(land, x, y, 0.4), [sun, 0.0, 0.0, 0.0])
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
    Band { side: 2.0, blades: 1700.0, near: 0.0, far: 14.0, high: 0.21, wide: 0.0042, points: 9 },
    Band { side: 4.0, blades: 1500.0, near: 11.0, far: 34.0, high: 0.25, wide: 0.0075, points: 7 },
    Band { side: 11.0, blades: 4400.0, near: 28.0, far: 92.0, high: 0.32, wide: 0.018, points: 5 },
    Band { side: 32.0, blades: 6500.0, near: 78.0, far: 270.0, high: 0.46, wide: 0.05, points: 5 },
];
/// How many squares the shader takes at once.
const SQUARES: usize = 120;

pub(super) struct Meadow {
    sky: Sky,
    dome: Program,
    soil: Program,
    range: Program,
    grass: Program,
    bloom: Program,
    beams: Program,
    ground: Mesh,
    far: Mesh,
    flowers: [Mesh; 2],
    heights: Table,
    lit: Table,
}

impl Meadow {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let air = Air { sun: sun(), span: (1.15, 0.62), size: (2304, 768), colors: DAY, exposure: 1.0 };
        let dome = include_str!("sky.vert");
        let solid = include_str!("solid.vert");
        let mesh = |s: &Shape| gl.large_mesh(&s.points, &s.order, &PARTS);
        let table = |values: &[f32]| gl.table(CELLS as i32, CELLS as i32, values, Kept::Smooth);
        Ok(Self {
            sky: Sky::new(gl, air, &built.block)?,
            dome: program(gl, "sky", &[dome], &[COMMON, DAY, include_str!("sky.frag")])?,
            soil: program(gl, "soil", &[solid], &[COMMON, DAY, MEADOW, include_str!("soil.frag")])?,
            range: program(gl, "range", &[solid], &[COMMON, DAY, include_str!("range.frag")])?,
            grass: program(gl, "grass", &[COMMON, DAY, MEADOW, include_str!("grass.vert")], &[include_str!("plain.frag")])?,
            bloom: program(gl, "bloom", &[COMMON, DAY, MEADOW, include_str!("bloom.vert")], &[include_str!("plain.frag")])?,
            beams: program(gl, "beams", &[dome], &[COMMON, DAY, include_str!("beams.frag")])?,
            ground: mesh(&built.ground)?,
            far: mesh(&built.far)?,
            flowers: [mesh(&built.flowers[0])?, mesh(&built.flowers[1])?],
            heights: table(&built.heights)?,
            lit: table(&built.lit)?,
        })
    }

    pub(super) fn sky(&mut self) -> &mut Sky {
        &mut self.sky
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

    pub(super) fn paint(&mut self, frame: &Frame, picture: &Canvas) -> Result<(), String> {
        let gl = frame.gl;
        self.sky.go_on(frame);
        gl.onto(picture);
        self.with(frame, &self.dome);
        gl.draw(&self.sky.square);
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        self.with(frame, &self.range);
        gl.draw(&self.far);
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
            Self::squares(&u, &squares);
            u.i("uEach", each)
                .i("uPoints", band.points)
                .f("uBand", n as f32)
                .f("uSide", band.side)
                .v4("uBlade", [band.high, band.wide / detail.sqrt(), band.near, band.far]);
            gl.draw_strips(&self.sky.square, band.points, each * squares.len() as i32);
        }
        let u = self.with(frame, &self.bloom);
        let squares = frame.eye.squares(3.0, 0.0, 40.0, SQUARES);
        Self::squares(&u, &squares);
        for (kind, mesh) in self.flowers.iter().enumerate() {
            let each = 26;
            u.i("uEach", each).f("uSide", 3.0).f("uKind", kind as f32);
            gl.draw_many(mesh, each * squares.len() as i32);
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

    pub(super) fn close(self, gl: &Gl) {
        self.sky.close(gl);
        for p in [self.dome, self.soil, self.range, self.grass, self.bloom, self.beams] {
            gl.drop_program(p);
        }
        for m in [self.ground, self.far].into_iter().chain(self.flowers) {
            gl.drop_mesh(m);
        }
        gl.drop_table(self.heights);
        gl.drop_table(self.lit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// However far one walks, the eye stays over the ground the tables tell
    /// of, a grown person's height above it, and looks at the hills.
    #[test]
    fn the_eye_stays_on_the_near_slope() {
        for n in 0..400 {
            let at = eye(n as f32 * 13.7, n as f32 * 0.77 - 90.0, 1.6);
            let [x, y, z] = at.at;
            assert!((-9.0..9.0).contains(&x) && (-1.0..11.0).contains(&y));
            assert!((1.6..1.9).contains(&(z - land(x, y))));
            assert!(at.ahead[1] > 0.98);
        }
    }

    #[test]
    fn the_sheet_and_the_table_agree_on_the_land() {
        let heights: Vec<f32> = (0..CELLS * CELLS).map(spot).map(|(x, y)| land(x, y)).collect();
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
    fn walking_shows_the_hills_from_another_side() {
        let (here, there) = (eye(0.0, 0.0, 1.6).at, eye(0.0, 1.0, 1.6).at);
        assert!((there[0] - here[0]).hypot(there[1] - here[1]) > 1.5);
    }
}
