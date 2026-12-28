//! The sky of the island and of the pasture: marched through ray by ray, a strip at a time, on a map
//! of all of it. One whole map goes over into the next while a third is being
//! drawn, and the wind moves both on.

use super::super::super::gl::{Gl, Mesh, Picture, Program, Table, Uniforms};
use super::super::sky::program;
use super::super::ultra::targets::{sheet, soften, Of, Target};

const SIZE: (i32, i32) = (3072, 1280);
/// How many strips a map is drawn in while the picture moves, and before
/// there is one.
const STRIPS: f32 = 96.0;
const FIRST: f32 = 9.0;

struct Map {
    picture: Picture,
    target: Target,
    /// The moment it is of.
    secs: f32,
}

pub(in super::super) struct Heaven {
    march: Program,
    maps: [Map; 3],
    /// How much of the third is drawn, and how many are done.
    drawn: f32,
    done: u32,
    secs: f32,
}

impl Heaven {
    /// `march` is what a map is drawn with.
    pub(in super::super) fn new(gl: &Gl, march: &[&str]) -> Result<Self, String> {
        let map = || -> Result<Map, String> {
            let picture = sheet(gl, SIZE, Of::Soft)?;
            Ok(Map { picture, target: Target::new(gl, &[picture], None)?, secs: 0.0 })
        };
        Ok(Self {
            march: program(gl, "clouds", &[include_str!("../../full.vert")], march)?,
            maps: [map()?, map()?, map()?],
            drawn: 0.0,
            done: 0,
            secs: 0.0,
        })
    }

    fn work(&mut self, gl: &Gl, square: &Mesh, block: Table, secs: f32, part: f32) {
        if self.drawn == 0.0 {
            self.secs = secs;
        }
        let to = (self.drawn + part).min(1.0);
        self.maps[2].target.over(gl);
        let u = gl.use_program(&self.march);
        u.v4("uPart", [self.drawn, 0.0, to - self.drawn, 1.0]).f("uSecs", self.secs).f("uTurn", self.done as f32).table("uBlock", 0, block);
        gl.draw(square);
        self.drawn = to;
        if to >= 1.0 {
            soften(gl, self.maps[2].picture);
            self.maps[2].secs = self.secs;
            self.maps.rotate_left(1);
            (self.drawn, self.done) = (0.0, self.done + 1);
        }
    }

    /// Get the next part of the first map ready. Whether there is one.
    pub(in super::super) fn ready(&mut self, gl: &Gl, square: &Mesh, block: Table, secs: f32) -> bool {
        if self.done == 0 {
            self.work(gl, square, block, secs, 1.0 / FIRST);
        }
        self.done > 0
    }

    /// The strip that goes with a picture.
    pub(in super::super) fn go_on(&mut self, gl: &Gl, square: &Mesh, block: Table, secs: f32) {
        self.work(gl, square, block, secs, 1.0 / STRIPS);
    }

    /// What heaven.glsl needs, in two units from `at` on.
    pub(in super::super) fn show(&self, u: &Uniforms, at: u32, secs: f32) {
        // Until there are two, the one is both.
        let was = if self.done > 1 { &self.maps[0] } else { &self.maps[1] };
        let now = &self.maps[1];
        let gone = |map: &Map| (secs - map.secs).clamp(-60.0, 60.0);
        u.picture("uSkyWas", at, Some(&was.picture)).picture("uSkyNow", at + 1, Some(&now.picture)).f("uSkyMix", self.drawn).v2("uSkyAge", gone(was), gone(now));
    }

    pub(in super::super) fn close(self, gl: &Gl) {
        gl.drop_program(self.march);
        for map in self.maps {
            map.target.close(gl);
            gl.drop_picture(map.picture);
        }
    }
}
