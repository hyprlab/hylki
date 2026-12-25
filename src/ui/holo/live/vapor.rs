//! Vaporwave: a floor of light under a sun cut into stripes, palms, columns
//! and the head of David with a ring of neon behind him.

use std::f32::consts::{FRAC_PI_2, TAU};

use glow::HasContext;

use super::super::gl::{Canvas, Gl, Mesh, Program, Table, Uniforms};
use super::beach::{palm, FAR, NEAR};
use super::clouds::{self, SIDE};
use super::eye::Eye;
use super::marble::{broken, bust, capital, column, drum, gem, hills, pedestal, ring, squiggle, steps, CHROME, GLOSS, NEON};
use super::plants::ball;
use super::shape::{Shape, PARTS, V3};
use super::sky::program;
use super::stand::{Crowd, Place, Stand};
use super::{fit, Frame, Ready, Set};

const OVER: &str = include_str!("over.glsl");
const LAMPS: &str = include_str!("vapor.lamps.glsl");
const LIGHT: &str = concat!(include_str!("vapor.lamps.glsl"), include_str!("vapor.glsl"));
const KINDS: &str = concat!(include_str!("forest.kinds.glsl"), include_str!("vapor.kinds.glsl"));

/// The ring behind the bust, as vapor.lamps.glsl has it.
const RING: V3 = [-7.35, 12.7, 4.05];
const ROUND: f32 = 2.10;
/// Where the bust stands, and how high.
const BUST: V3 = [-3.80, 6.50, 1.50];

const SHADE_SIDE: i32 = 2048;
/// Where the balls of chrome float. What each mirrors is seen from there, in
/// four views this wide.
const BALLS: [V3; 2] = [[-2.95, 5.90, 0.90], [4.35, 8.30, 3.15]];
const VIEW: i32 = 512;
/// How many pictures one of the views is good for before the next is taken.
const RENEWED: u32 = 8;

fn at(x: f32, y: f32, z: f32, turn: f32) -> Place {
    [[x, y, z, turn], [1.0, x * 3.1 + y, 0.0, 0.0]]
}

/// The same, but it floats and turns, once in `every` seconds.
fn afloat(x: f32, y: f32, z: f32, turn: f32, every: f32) -> Place {
    [[x, y, z, turn], [1.0, x * 3.1 + y, 0.0, TAU / every]]
}

/// The same, but it only turns so far to both sides and back.
fn rocks(x: f32, y: f32, z: f32, turn: f32, far: f32, every: f32) -> Place {
    [[x, y, z, turn], [1.0, x * 3.1 + y, -far, TAU / every]]
}

fn sways(x: f32, y: f32, turn: f32, size: f32) -> Place {
    [[x, y, 0.0, turn], [size, x * 3.1 + y, 1.0, 0.0]]
}

/// Lay a thing that stands up over to one side.
fn leaning(mut shape: Shape, by: f32) -> Shape {
    let (s, c) = by.sin_cos();
    for p in shape.points.as_chunks_mut::<{ super::shape::POINT }>().0 {
        for i in [0, 3] {
            (p[i], p[i + 2]) = (p[i] * c - p[i + 2] * s, p[i] * s + p[i + 2] * c);
        }
    }
    shape
}

/// Tip a thing toward the eye, so that it is seen from above a little.
fn tipped(mut shape: Shape, by: f32) -> Shape {
    let (s, c) = by.sin_cos();
    for p in shape.points.as_chunks_mut::<{ super::shape::POINT }>().0 {
        for i in [1, 4] {
            (p[i], p[i + 1]) = (p[i] * c - p[i + 1] * s, p[i] * s + p[i + 1] * c);
        }
    }
    shape
}

fn set_up() -> Crowd {
    let sphere = |r: f32| {
        let mut shape = Shape::default();
        ball(&mut shape, [0.0; 3], r, (128, 64), |_, _| 1.0, |_| [CHROME, 0.0, 0.0, 1.0]);
        shape
    };
    let kinds: [&(dyn Fn() -> Shape + Sync); 17] = [
        &|| palm(3, 8.6, 0.10, NEAR),
        &|| palm(8, 7.2, -0.10, NEAR),
        &|| palm(5, 7.0, 0.10, FAR),
        &|| column(4.30),
        &|| broken(3, 1.55),
        &|| broken(7, 2.50),
        &|| drum(1.15),
        &|| {
            let mut shape = Shape::default();
            capital(&mut shape, 0.31, 0.0);
            shape
        },
        &|| steps(3.10, 1.70),
        &|| pedestal(BUST[2]),
        &|| bust(4.6),
        &|| ring(ROUND, 0.062, (160, 16), NEON),
        &|| sphere(0.38),
        &|| sphere(0.36),
        &gem,
        &|| tipped(ring(0.50, 0.20, (112, 48), GLOSS), 0.42),
        &|| leaning(squiggle(), -0.45),
    ];
    let places: [&[Place]; 17] = [
        &[sways(9.3, 13.2, 2.94, 1.0)],
        &[sways(7.6, 16.8, 0.24, 0.72), sways(-11.2, 16.0, 2.54, 1.0)],
        &[sways(15.5, 27.0, 2.14, 1.1), sways(12.4, 30.0, -0.86, 1.0), sways(-17.0, 29.0, 1.14, 1.1), sways(-20.5, 36.0, -1.86, 1.2), sways(24.0, 41.0, 2.94, 1.1)],
        &[at(-4.45, 10.7, 0.48, 0.0), at(-8.45, 10.7, 0.48, 0.0)],
        &[at(-6.55, 10.2, 0.48, -0.9)],
        &[at(6.35, 9.5, 0.0, -2.6)],
        &[at(4.45, 8.9, 0.0, -0.55)],
        &[at(5.35, 7.55, 0.0, -0.45)],
        &[at(-6.5, 10.75, 0.0, 0.0)],
        &[at(BUST[0], BUST[1], 0.0, 0.42)],
        &[at(BUST[0], BUST[1], BUST[2], 0.08)],
        &[at(RING[0], RING[1], RING[2], 0.0)],
        &[afloat(BALLS[0][0], BALLS[0][1], BALLS[0][2], 0.0, 60.0)],
        &[afloat(BALLS[1][0], BALLS[1][1], BALLS[1][2], 0.0, 70.0)],
        &[[[3.60, 6.35, 1.42, 0.0], [0.86, 1.0, 0.0, TAU / 46.0]]],
        &[rocks(-4.45, 8.1, 5.05, 0.35, 0.50, 26.0)],
        &[rocks(5.60, 8.8, 4.55, -0.45, 0.70, 34.0)],
    ];
    let mut crowd = Crowd::default();
    std::thread::scope(|s| {
        let made: Vec<_> = kinds.iter().map(|kind| s.spawn(kind)).collect();
        for (one, places) in made.into_iter().zip(places) {
            crowd.add(one.join().expect("what stands there"), places.iter().copied());
        }
    });
    crowd
}

/// Where the light round the ring hangs.
fn halo() -> Shape {
    let mut shape = Shape::default();
    let wide = ROUND + 2.6;
    let [a, b, c, d] = [(-wide, -wide), (wide, -wide), (wide, wide), (-wide, wide)].map(|(x, z)| shape.point([RING[0] + x, RING[1], RING[2] + z], [0.0, -1.0, 0.0], [0.0; 4]));
    shape.quad(a, b, c, d);
    shape
}

pub(super) struct Built {
    crowd: Crowd,
    hills: Shape,
    block: Vec<u8>,
}

impl Built {
    pub(super) fn new() -> Self {
        std::thread::scope(|s| {
            let (block, hills) = (s.spawn(clouds::block), s.spawn(hills));
            Self { crowd: set_up(), hills: hills.join().expect("the hills"), block: block.join().expect("the block") }
        })
    }
}

/// What a picture of it all is taken for.
#[derive(Clone, Copy, PartialEq)]
enum For {
    Eye,
    /// The floor, which has the world on its head.
    Floor,
    /// The chrome.
    Chrome,
}

pub(super) struct Vapor {
    block: Table,
    stand: Stand,
    hills: Mesh,
    halo: Mesh,
    square: Mesh,
    sky: Program,
    hill: Program,
    solid: Program,
    far: Program,
    glow: Program,
    /// What the key light sees, which is taken once.
    shade: Canvas,
    around: Canvas,
    mirror: Option<Canvas>,
    taken: u32,
}

impl Vapor {
    pub(super) fn new(gl: &Gl, built: &Built) -> Result<Self, String> {
        let (sees, stands) = (include_str!("sky.vert"), include_str!("solid.vert"));
        let things = ["const float TAU = 6.2831853;\n", KINDS, LAMPS, include_str!("vapor.vert")];
        let mesh = |s: &Shape| gl.large_mesh(&s.points, &s.order, &PARTS);
        Ok(Self {
            block: gl.block(SIDE as i32, &built.block)?,
            stand: Stand::new(gl, &built.crowd)?,
            hills: mesh(&built.hills)?,
            halo: mesh(&halo())?,
            square: gl.grid(1)?,
            sky: program(gl, "vapor sky", &[sees], &[OVER, LIGHT, include_str!("vapor.sky.frag")])?,
            hill: program(gl, "vapor hills", &[stands], &[OVER, LIGHT, include_str!("vapor.hills.frag")])?,
            solid: program(gl, "vapor things", &things, &[OVER, KINDS, LIGHT, include_str!("vapor.solid.frag")])?,
            far: program(gl, "vapor shade", &things, &[OVER, KINDS, LIGHT, include_str!("vapor.far.frag")])?,
            glow: program(gl, "vapor halo", &[stands], &[OVER, LIGHT, include_str!("vapor.halo.frag")])?,
            shade: gl.canvas(SHADE_SIDE, SHADE_SIDE, 1)?,
            around: gl.canvas(VIEW * 4, VIEW * 2, 4)?,
            mirror: None,
            taken: 0,
        })
    }

    fn with<'a>(&self, frame: &'a Frame, program: &'a Program, (eye, high): (&Eye, i32), what: For) -> Uniforms<'a> {
        let u = frame.gl.use_program(program);
        eye.show(&u, what == For::Floor);
        if what == For::Floor {
            // It looks up from as far below.
            u.v3("uEye", [eye.at[0], eye.at[1], -eye.at[2]]);
        }
        let secs = frame.secs;
        u.table("uBlock", 0, self.block)
            .picture("uShade", 1, Some(&self.shade.picture))
            .f("uSecs", secs)
            .f("uExposure", 1.0)
            .f("uFlat", 0.0)
            .f("uTurned", if what == For::Floor { 1.0 } else { 0.0 })
            .f("uProbe", if what == For::Chrome { 1.0 } else { 0.0 })
            .f("uPixel", 2.0 * eye.half.1 / high as f32)
            .f("uRingOn", 0.86 + 0.12 * (secs * 0.55).sin() + 0.02 * (secs * 2.3).sin());
        u
    }

    /// Draw everything as `eye` has it, on the canvas that is drawn on.
    fn all(&self, frame: &Frame, seen: (&Eye, i32), what: For) {
        let gl = frame.gl;
        // SAFETY: plain state on the current context.
        unsafe { gl.raw.disable(glow::DEPTH_TEST) };
        let u = self.with(frame, &self.sky, seen, what);
        // A picture nobody asks for has to be one all the same, and not the
        // one that is drawn on.
        let mirror = if what == For::Eye { self.mirror.as_ref() } else { None };
        u.picture("uMirror", 3, Some(&mirror.unwrap_or(&self.shade).picture)).v2("uSize", frame.size.0 as f32, frame.size.1 as f32);
        gl.draw(&self.square);
        // SAFETY: as above.
        unsafe { gl.raw.enable(glow::DEPTH_TEST) };
        let u = self.with(frame, &self.solid, seen, what);
        u.f("uViews", if what == For::Chrome || gl.software { 0.0 } else { 1.0 });
        u.picture("uAround", 4, Some(&if what == For::Chrome { &self.shade } else { &self.around }.picture));
        self.stand.show(&u, 2);
        self.stand.draw(gl, &u, frame.plenty.detail);
        self.with(frame, &self.hill, seen, what);
        gl.draw(&self.hills);
        // SAFETY: as above.
        unsafe {
            gl.raw.enable(glow::BLEND);
            gl.raw.blend_func(glow::ONE, glow::ONE);
            gl.raw.depth_mask(false);
        }
        self.with(frame, &self.glow, seen, what);
        gl.draw(&self.halo);
        // SAFETY: as above.
        unsafe {
            gl.raw.depth_mask(true);
            gl.raw.disable(glow::BLEND);
        }
    }

    /// One of the views of the chrome, four for each ball.
    fn look(&self, frame: &Frame, view: u32) {
        let gl = frame.gl;
        gl.over(&self.around);
        // SAFETY: plain state on the current context, put back below.
        unsafe {
            let (x, y) = (VIEW * (view % 4) as i32, VIEW * (view / 4) as i32);
            gl.raw.viewport(x, y, VIEW, VIEW);
            gl.raw.enable(glow::SCISSOR_TEST);
            gl.raw.scissor(x, y, VIEW, VIEW);
            gl.raw.clear(glow::DEPTH_BUFFER_BIT);
        }
        let eye = Eye::new(BALLS[view as usize / 4], FRAC_PI_2 * (view % 4) as f32, 0.0, FRAC_PI_2, 1.0);
        self.all(frame, (&eye, VIEW), For::Chrome);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::SCISSOR_TEST) };
    }
}

impl Set for Vapor {
    fn eye(&self, room: f32) -> Eye {
        Eye::new([0.0, 0.0, 1.9], 0.0, 9.0_f32.to_radians(), 50.0_f32.to_radians(), room)
    }

    fn ready(&mut self, _: &Frame) -> Result<Ready, String> {
        Ok(Ready::Done)
    }

    fn paint(&mut self, frame: &Frame, picture: &Canvas) -> Result<(), String> {
        let gl = frame.gl;
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.disable(glow::BLEND);
            gl.raw.enable(glow::DEPTH_TEST);
        }
        if self.taken == 0 {
            gl.onto(&self.shade);
            let u = self.with(frame, &self.far, (&frame.eye, SHADE_SIDE), For::Eye);
            u.f("uFlat", 1.0);
            self.stand.show(&u, 2);
            self.stand.draw(gl, &u, 1.0);
            gl.settle(&self.shade);
        }
        // Without a card the chrome makes do with the sky and the floor.
        if self.taken.is_multiple_of(RENEWED) && !gl.software {
            let views = if self.taken == 0 { 0..8 } else { self.taken / RENEWED % 8..self.taken / RENEWED % 8 + 1 };
            for view in views {
                self.look(frame, view);
            }
            gl.settle(&self.around);
        }
        self.taken = self.taken.wrapping_add(1).max(1);

        let half = ((frame.size.0 / 2).max(4), (frame.size.1 / 2).max(4));
        fit(gl, &mut self.mirror, half.0, half.1, if gl.software { 1 } else { 4 })?;
        if let Some(mirror) = &self.mirror {
            gl.onto(mirror);
            self.all(frame, (&frame.eye, half.1), For::Floor);
            gl.settle(mirror);
        }
        gl.onto(picture);
        self.all(frame, (&frame.eye, frame.size.1), For::Eye);
        Ok(())
    }

    fn close(self: Box<Self>, gl: &Gl) {
        for p in [self.sky, self.hill, self.solid, self.far, self.glow] {
            gl.drop_program(p);
        }
        for m in [self.hills, self.halo, self.square] {
            gl.drop_mesh(m);
        }
        self.stand.close(gl);
        gl.drop_table(self.block);
        for c in [Some(self.shade), Some(self.around), self.mirror].into_iter().flatten() {
            gl.drop_canvas(c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::shape::{dot, POINT};
    use super::*;

    #[test]
    fn everything_stands_where_it_is_seen() {
        let crowd = set_up();
        assert_eq!(crowd.kinds.len(), crowd.places.runs.len());
        for (n, shape) in crowd.kinds.iter().enumerate() {
            assert!(!shape.order.is_empty() && shape.order.iter().all(|i| (*i as usize) < shape.len()), "{n}");
            assert!(shape.points.iter().all(|v| v.is_finite()), "{n}");
        }
        // Nothing in the way of the road, and nothing in the eye.
        for [spot, _] in &crowd.places.all {
            assert!(spot[0].abs() > 2.5 && spot[1] > 4.5, "{spot:?}");
        }
        let faces: usize = crowd.kinds.iter().zip(&crowd.places.runs).map(|(k, r)| k.order.len() / 3 * r.1 as usize).sum();
        assert!((150_000..900_000).contains(&faces), "{faces}");
    }

    #[test]
    fn the_shaders_have_the_same_ring() {
        assert!(LIGHT.contains("RING = vec3(-7.35, 12.7, 4.05)") && LIGHT.contains("ROUND = 2.10"));
        let shape = halo();
        assert!(shape.points.as_chunks::<POINT>().0.iter().all(|p| p[1] == RING[1]));
    }

    #[test]
    fn what_leans_keeps_its_shape() {
        let before = ring(0.4, 0.1, (12, 6), GLOSS);
        let after = tipped(leaning(before.clone(), 0.7), 0.4);
        for (a, b) in before.points.as_chunks::<POINT>().0.iter().zip(after.points.as_chunks::<POINT>().0) {
            for i in [0, 3] {
                let (a, b): (V3, V3) = (std::array::from_fn(|c| a[i + c]), std::array::from_fn(|c| b[i + c]));
                assert!((dot(a, a) - dot(b, b)).abs() < 1e-4);
            }
        }
    }
}
