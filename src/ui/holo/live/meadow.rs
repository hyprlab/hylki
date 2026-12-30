//! The meadow as Medium has it. It is the one in pasture.rs, sown by the same
//! plan, under the same sky and in the same colors, but with a tenth of the
//! blades and petals, and drawn in one go: the light is reckoned for the
//! points of the meshes and not for those of the picture.

use glow::HasContext;

use super::kept::keeps;
use super::super::gl::{Canvas, Gl, Kept, Mesh, Program, Table, Uniforms};
use super::eye::Eye;
use super::flutter::{Drawn, Flutter, Made, WINGED};
use super::pasture::{plan, AIR, KINDS, LIES, WIND};
use super::shape::{mix, step, Shape, PARTS, V3};
use super::sky::{program, Air, Sky};
use super::stand::Stand;
use super::{clouds, Frame, Ready, Set};

const LIGHT: &str = include_str!("meadow/light.glsl");
const GUST: &str = include_str!("meadow/gust.glsl");
const TURNED: &str = include_str!("ultra/stand.glsl");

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
    field: plan::Field,
    /// The ground, the mountains and the hills before them.
    land: [Shape; 3],
    lit: Vec<f32>,
    block: Vec<u8>,
    flies: Made,
}
keeps!(Built { field, land, lit, block, flies });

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
            let field = s.spawn(|| plan::sow(true));
            let far = s.spawn(|| plan::range(3));
            let heights: Vec<f32> = (0..CELLS * CELLS).map(spot).map(|(x, y)| land(x, y)).collect();
            let lit = sunlit(&heights, sun());
            let ground = plan::soil((150, 200), |x, y| {
                let [hue, dry] = plan::grown(x, y);
                // Past the table there is nothing to throw a shadow.
                let inside = x > FROM.0 && x < FROM.0 + FAR && y > FROM.1 && y < FROM.1 + FAR;
                [hue, dry, if inside { Grid(&lit).at(x, y) } else { 1.0 }]
            });
            let done = "part of the meadow";
            let [back, near] = far.join().expect(done);
            Self { field: field.join().expect(done), land: [ground, back, near], lit, block: block.join().expect(done), flies: flies.join().expect(done) }
        })
    }
}

/// How many butterflies there are.
const FLIES: usize = 10;

/// How much of what is sown a card gets that is not in a hurry.
const ENOUGH: f32 = 0.6;

pub(super) struct Meadow {
    sky: Sky,
    plants: Program,
    ground: Program,
    dome: Program,
    wings: Program,
    land: [Mesh; 3],
    stand: Stand,
    /// Which part of the field each kind is for.
    part: Vec<usize>,
    lit: Table,
    flies: Drawn,
    flutter: Flutter,
}

impl Meadow {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let air = Air { sun: sun(), span: (1.45, 0.98), size: (1664, 704), march: &["#define LEAN\n", AIR, LIES, include_str!("pasture/clouds.frag")], lasts: 3.0, exposure: 1.0 };
        let mesh = |s: &Shape| gl.large_mesh(&s.points, &s.order, &PARTS);
        let [ground, back, near] = &built.land;
        let plain = include_str!("meadow/plain.frag");
        Ok(Self {
            sky: Sky::new(gl, air, &built.block)?,
            plants: program(gl, "plants", &[AIR, KINDS, WIND, TURNED, LIGHT, GUST, include_str!("meadow/plants.vert")], &[plain])?,
            ground: program(gl, "ground", &[include_str!("solid.vert")], &[AIR, KINDS, LIGHT, include_str!("meadow/ground.frag")])?,
            dome: program(gl, "sky", &[include_str!("meadow/sky.vert")], &[AIR, KINDS, LIES, LIGHT, include_str!("meadow/sky.frag")])?,
            wings: program(gl, "butterflies", &[AIR, KINDS, WIND, LIGHT, GUST, WINGED, include_str!("meadow/wings.vert")], &[AIR, KINDS, LIGHT, include_str!("meadow/wings.frag")])?,
            land: [mesh(ground)?, mesh(back)?, mesh(near)?],
            stand: Stand::new(gl, &built.field.crowd)?,
            part: built.field.part.clone(),
            lit: gl.table(CELLS as i32, CELLS as i32, &built.lit, Kept::Smooth)?,
            flies: Drawn::new(gl, &built.flies)?,
            flutter: Flutter::new(FLIES, built.field.seats.clone(), plan::floor, eye(1.6).at),
        })
    }

    fn with<'a>(&self, frame: &'a Frame, program: &'a Program) -> Uniforms<'a> {
        let u = frame.gl.use_program(program);
        self.sky.show(&u, frame.secs);
        frame.eye.show(&u, false);
        u.table("uLit", 3, self.lit).v3("uLies", [FROM.0, FROM.1, FAR]).v4s("uFlies", &self.flutter.shadows());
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
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        // What is in front goes first: what it hides is not reckoned at all.
        let u = self.with(frame, &self.wings);
        u.table("uWings", 4, self.flies.sheets);
        for (one, held) in self.flutter.all.iter().zip(&self.flutter.held) {
            self.flies.put(gl, &u, one, held);
        }
        let last = plan::PARTS.iter().position(|to| frame.eye.half.0 <= *to).unwrap_or(plan::PARTS.len());
        let u = self.with(frame, &self.plants);
        self.stand.show(&u, 4);
        self.stand.draw_some(gl, &u, (frame.plenty.detail / ENOUGH).min(1.0), |n| self.part[n] <= last);
        self.with(frame, &self.ground);
        self.land.iter().for_each(|mesh| gl.draw(mesh));
        self.with(frame, &self.dome);
        gl.draw(&self.sky.square);
        Ok(())
    }

    fn close(self: Box<Self>, gl: &Gl) {
        self.sky.close(gl);
        for p in [self.plants, self.ground, self.dome, self.wings] {
            gl.drop_program(p);
        }
        self.land.into_iter().for_each(|m| gl.drop_mesh(m));
        self.stand.close(gl);
        self.flies.close(gl);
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
