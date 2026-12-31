//! From a few rays a point to a picture without grain: what all of the fine
//! scenes do alike once they know what is where. The light of a picture is
//! added to that of those before, smoothed, and the edges with it.

use glow::HasContext;

use super::super::super::gl::{Canvas, Gl, Mesh, Picture, Program, Uniforms};
use super::super::sky::program;
use super::super::Frame;
use super::targets::{depths, sheet, soften, Of, Target};

/// Numbers spread evenly, for where a picture is taken from.
pub(in super::super) fn halton(mut n: u32, base: u32) -> f32 {
    let (mut sum, mut part) = (0.0, 1.0);
    while n > 0 {
        part /= base as f32;
        sum += part * (n % base) as f32;
        n /= base;
    }
    sum
}

/// All that is as large as the picture.
pub(in super::super) struct Sheets {
    pub(in super::super) size: (i32, i32),
    pub(in super::super) traced: bool,
    /// Of the first pass: which thing is there and where on it, as the
    /// colors and the way it faces are for all but what stands.
    pub(in super::super) which: [Picture; 2],
    /// Color, faces, then what Vulkan reads as well.
    pub(in super::super) base: Picture,
    pub(in super::super) faces: Picture,
    pub(in super::super) glow: Picture,
    pub(in super::super) place: Picture,
    /// The light of this picture alone.
    pub(in super::super) sun: Picture,
    pub(in super::super) light: Picture,
    /// Those gathered, this time's and last time's: the sun, the light, how
    /// old they are, and the places they are for.
    pub(in super::super) kept: [[Picture; 4]; 2],
    pub(in super::super) soft: [[Picture; 2]; 2],
    pub(in super::super) lit: Picture,
    pub(in super::super) beams: Picture,
    pub(in super::super) held: [Picture; 2],
    pub(in super::super) done: Picture,
    depth: glow::Renderbuffer,
    pub(in super::super) first: Target,
    pub(in super::super) coat: Target,
    pub(in super::super) guess: Option<Target>,
    pub(in super::super) gather: [Target; 2],
    pub(in super::super) smooth: [Target; 2],
    pub(in super::super) lights: Target,
    pub(in super::super) beam: Target,
    pub(in super::super) resolve: [Target; 2],
    pub(in super::super) finish: Target,
}

impl Sheets {
    /// `shared` are those that Vulkan has too, when it traces.
    pub(in super::super) fn new(gl: &Gl, size: (i32, i32), shared: Option<[Picture; 4]>) -> Result<Self, String> {
        let points = || sheet(gl, size, Of::Points);
        let traced = shared.is_some();
        let [place, glow, sun, light] = match shared {
            Some(all) => all,
            None => [sheet(gl, size, Of::Places)?, points()?, points()?, points()?],
        };
        let (base, faces, which) = (points()?, points()?, [points()?, points()?]);
        let kept = || -> Result<_, String> { Ok([points()?, points()?, points()?, sheet(gl, size, Of::Places)?]) };
        let kept = [kept()?, kept()?];
        let soft = [[points()?, points()?], [points()?, points()?]];
        let half = ((size.0 + 1) / 2, (size.1 + 1) / 2);
        let (lit, beams, done) = (sheet(gl, size, Of::Light)?, sheet(gl, half, Of::Light)?, sheet(gl, size, Of::Soft)?);
        let held = [sheet(gl, size, Of::Light)?, sheet(gl, size, Of::Light)?];
        let depth = depths(gl, size)?;
        let on = |pictures: &[Picture]| Target::new(gl, pictures, None);
        Ok(Self {
            size,
            traced,
            first: Target::new(gl, &[which[0], which[1], glow, place], Some(depth))?,
            coat: on(&[base, faces])?,
            guess: if traced { None } else { Some(on(&[sun, light])?) },
            gather: [on(&kept[0][..3])?, on(&kept[1][..3])?],
            smooth: [on(&soft[0])?, on(&soft[1])?],
            lights: Target::new(gl, &[lit], Some(depth))?,
            beam: on(&[beams])?,
            resolve: [on(&[held[0]])?, on(&[held[1]])?],
            finish: on(&[done])?,
            which,
            base,
            faces,
            glow,
            place,
            sun,
            light,
            kept,
            soft,
            lit,
            beams,
            held,
            done,
            depth,
        })
    }

    pub(in super::super) fn close(self, gl: &Gl) {
        let mut own = vec![self.which[0], self.which[1], self.base, self.faces, self.lit, self.beams, self.done];
        own.extend(self.kept.into_iter().flatten().chain(self.soft.into_iter().flatten()).chain(self.held));
        if !self.traced {
            own.extend([self.glow, self.place, self.sun, self.light]);
        }
        own.into_iter().for_each(|p| gl.drop_picture(p));
        let targets = [self.first, self.coat, self.lights, self.beam, self.finish].into_iter().chain(self.gather).chain(self.smooth).chain(self.resolve).chain(self.guess);
        targets.for_each(|t| t.close(gl));
        // SAFETY: the name is this context's, and is not used again.
        unsafe { gl.raw.delete_renderbuffer(self.depth) };
    }
}

/// What the sun sees: a picture of the heights of all that stands first.
pub(in super::super) struct Shade {
    pub(in super::super) picture: Picture,
    depth: glow::Renderbuffer,
    pub(in super::super) target: Target,
}

impl Shade {
    pub(in super::super) fn new(gl: &Gl, side: i32) -> Result<Self, String> {
        let (picture, depth) = (sheet(gl, (side, side), Of::Depth)?, depths(gl, (side, side))?);
        Ok(Self { picture, depth, target: Target::new(gl, &[picture], Some(depth))? })
    }

    pub(in super::super) fn close(self, gl: &Gl) {
        self.target.close(gl);
        gl.drop_picture(self.picture);
        // SAFETY: as above.
        unsafe { gl.raw.delete_renderbuffer(self.depth) };
    }
}

/// One picture on its way: when it is taken, and what of those before it can go
/// on with.
pub(in super::super) struct Shot<'a> {
    pub(in super::super) frame: &'a Frame<'a>,
    /// The moment of the last one.
    pub(in super::super) before: f32,
    /// How far beside the middle of each point it is taken.
    pub(in super::super) shift: [f32; 2],
    pub(in super::super) taken: u32,
    pub(in super::super) fresh: bool,
}

impl<'a> Shot<'a> {
    /// The next one after `taken` others.
    pub(in super::super) fn new(frame: &'a Frame, before: Option<f32>, taken: u32, since: u32) -> Self {
        let n = taken % 16 + 1;
        let (w, h) = (frame.size.0 as f32, frame.size.1 as f32);
        let shift = [(halton(n, 2) - 0.5) * 2.0 / w, (halton(n, 3) - 0.5) * 2.0 / h];
        Self { frame, before: before.unwrap_or(frame.secs), shift, taken, fresh: since == 0 }
    }

    /// Which of two is this one's, of what is kept for the next.
    pub(in super::super) fn now(&self) -> usize {
        (self.taken % 2) as usize
    }

    fn with_shift(&self, program: &'a Program, shift: [f32; 2]) -> Uniforms<'a> {
        let frame = self.frame;
        let u = frame.gl.use_program(program);
        frame.eye.show(&u, false);
        u.f("uSecs", frame.secs)
            .f("uBefore", self.before)
            .v2("uShift", shift[0], shift[1])
            .v2("uSize", frame.size.0 as f32, frame.size.1 as f32)
            .f("uTurn", (self.taken % 4096) as f32)
            .f("uFresh", if self.fresh { 1.0 } else { 0.0 });
        u
    }

    /// For what is drawn as the eye sees it.
    pub(in super::super) fn with(&self, program: &'a Program) -> Uniforms<'a> {
        self.with_shift(program, self.shift)
    }

    /// For what works on pictures point by point.
    pub(in super::super) fn flat(&self, program: &'a Program) -> Uniforms<'a> {
        self.with_shift(program, [0.0; 2])
    }
}

/// The programs for that.
pub(in super::super) struct Settle {
    gather: Program,
    smooth: Program,
    add: Program,
    resolve: Program,
    finish: Program,
}

/// How a scene's picture is taken: how much color is put back, how bright it
/// is, how much is made of its edges, whether there is water with waves, which
/// goes on where its surface stays, and whether it is all grass that sways,
/// finer than a point.
pub(in super::super) struct Film {
    pub(in super::super) vivid: f32,
    pub(in super::super) bright: f32,
    pub(in super::super) crisp: f32,
    pub(in super::super) flows: bool,
    pub(in super::super) grows: bool,
}

impl Settle {
    pub(in super::super) fn new(gl: &Gl, film: &Film) -> Result<Self, String> {
        let moves = format!("const bool FLOWS = {}, GROWS = {};\n", film.flows, film.grows);
        let film = format!("const float VIVID = {:.3}, BRIGHT = {:.3}, CRISP = {:.3};\n", film.vivid, film.bright, film.crisp);
        let over = |name, parts: &[&str]| program(gl, name, &[include_str!("page.vert")], parts);
        Ok(Self {
            gather: over("gathered light", &[include_str!("gather.frag")])?,
            smooth: over("smoothed light", &[include_str!("smooth.frag")])?,
            add: over("one on the other", &["in vec2 vUv;\nuniform highp sampler2D uNow;\nout vec4 oColor;\nvoid main() {\n    oColor = vec4(textureLod(uNow, vUv, 0.0).rgb, 0.0);\n}\n"])?,
            resolve: over("edges", &[&moves, include_str!("resolve.frag")])?,
            finish: over("the picture", &[&film, include_str!("finish.frag")])?,
        })
    }

    /// Gather the light over the pictures and smooth it, in fewer steps if it
    /// is to be `lean`. Which of the smooth ones it ends up on.
    pub(in super::super) fn gather(&self, shot: &Shot, s: &Sheets, square: &Mesh, lean: bool) -> usize {
        let (gl, now) = (shot.frame.gl, shot.now());
        let (is, was) = (&s.kept[now], &s.kept[1 - now]);
        let u = shot.flat(&self.gather);
        for (unit, (name, picture)) in
            [("uSunNow", s.sun), ("uLightNow", s.light), ("uFaces", s.glow), ("uPlace", s.place), ("uSunWas", was[0]), ("uLightWas", was[1]), ("uAgeWas", was[2]), ("uPlaceWas", was[3])].into_iter().enumerate()
        {
            u.picture(name, unit as u32, Some(&picture));
        }
        s.gather[now].fill(gl, square);
        // Where all of it was, for the next one.
        // SAFETY: plain calls on the current context, between two pictures
        // of one size and make.
        unsafe {
            gl.raw.bind_texture(glow::TEXTURE_2D, Some(is[3].id));
            gl.raw.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(s.first.frame()));
            gl.raw.read_buffer(glow::COLOR_ATTACHMENT3);
            gl.raw.copy_tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, 0, 0, s.size.0, s.size.1);
            gl.raw.read_buffer(glow::COLOR_ATTACHMENT0);
        }
        let mut from = [is[0], is[1]];
        let mut on = 0;
        let steps: &[i32] = if lean { &[1, 3] } else { &[1, 2, 4, 8] };
        for (n, step) in steps.iter().enumerate() {
            on = n % 2;
            let u = shot.flat(&self.smooth);
            u.picture("uSunNow", 0, Some(&from[0])).picture("uLightNow", 1, Some(&from[1])).picture("uFaces", 2, Some(&s.glow)).picture("uPlace", 3, Some(&s.place)).picture("uAge", 4, Some(&is[2])).i("uStep", *step);
            s.smooth[on].fill(gl, square);
            from = s.soft[on];
        }
        on
    }

    /// Put what was drawn small for itself over what is lit.
    pub(in super::super) fn add(&self, shot: &Shot, s: &Sheets, square: &Mesh, picture: &Picture) {
        let gl = shot.frame.gl;
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.enable(glow::BLEND);
            gl.raw.blend_func(glow::ONE, glow::ONE);
        }
        shot.flat(&self.add).picture("uNow", 0, Some(picture));
        s.lights.fill(gl, square);
        // SAFETY: as above.
        unsafe { gl.raw.disable(glow::BLEND) };
    }

    /// Smooth the edges over the pictures that follow each other. What comes
    /// after that is drawn on `finish`, and is not smoothed with them.
    pub(in super::super) fn resolve(&self, shot: &Shot, s: &Sheets, square: &Mesh) {
        let (gl, now) = (shot.frame.gl, shot.now());
        let u = shot.with(&self.resolve);
        u.picture("uNow", 0, Some(&s.lit)).picture("uWas", 1, Some(&s.held[1 - now])).picture("uFaces", 2, Some(&s.glow)).picture("uPlace", 3, Some(&s.place)).picture("uPlaceWas", 4, Some(&s.kept[1 - now][3]));
        s.resolve[now].fill(gl, square);
        shot.flat(&self.add).picture("uNow", 0, Some(&s.held[now]));
        s.finish.fill(gl, square);
    }

    /// Make a picture of the light.
    pub(in super::super) fn finish(&self, shot: &Shot, s: &Sheets, square: &Mesh, picture: &Canvas) {
        let gl = shot.frame.gl;
        soften(gl, s.done);
        gl.over(picture);
        shot.flat(&self.finish).picture("uNow", 0, Some(&s.done)).picture("uSoft", 1, Some(&s.done));
        gl.draw(square);
    }

    pub(in super::super) fn close(self, gl: &Gl) {
        for p in [self.gather, self.smooth, self.add, self.resolve, self.finish] {
            gl.drop_program(p);
        }
    }
}
