//! The scenes that mostly stand still: plates with the light of all that
//! does, and one shader that draws the snow or the glow of the neon over them.

use glow::HasContext;

use super::super::gl::{Canvas, Gl, Mesh, Program, Table};
use super::clouds::SIDE;
use super::eye::Eye;
use super::shape::V3;
use super::sky::program;
use super::still::{Sketch, Still};
use super::{Frame, Ready, Set};

/// What such a scene is made of.
pub(super) struct Plan {
    name: &'static str,
    /// Where the eye is, how far it looks up, and how much it takes in up
    /// and down, in degrees.
    at: V3,
    pitch: f32,
    opening: f32,
    still: Sketch,
    live: &'static [&'static str],
    exposure: f32,
}

const OVER: &str = include_str!("over.glsl");

pub(super) static SNOWFALL: Plan = Plan {
    name: "snowfall",
    at: [0.0, 0.0, 1.75],
    pitch: 6.0,
    opening: 46.0,
    still: Sketch {
        source: &[include_str!("woods.glsl"), include_str!("snowfall.still.frag")],
        most: 90.0,
        turns: 2,
        lump: 2.0,
        things: 10,
        lights: &[16, 12],
        keen: 1.8,
    },
    live: &[include_str!("snowfall.frag")],
    exposure: 0.90,
};

pub(super) static VAPORWAVE: Plan = Plan {
    name: "vaporwave",
    at: [0.0, 0.0, 1.9],
    pitch: 9.0,
    opening: 50.0,
    still: Sketch {
        source: &[include_str!("vaporwave.glsl"), include_str!("vaporwave.still.frag")],
        most: 60.0,
        turns: 3,
        lump: 2.0,
        things: 12,
        lights: &[16, 12, 14],
        keen: 1.8,
    },
    live: &[include_str!("vaporwave.glsl"), include_str!("vaporwave.frag")],
    exposure: 1.0,
};

pub(super) struct Painted {
    plan: &'static Plan,
    still: Still,
    block: Table,
    live: Program,
    square: Mesh,
}

impl Painted {
    pub(super) fn new(gl: &Gl, plan: &'static Plan, block: &[u8]) -> Result<Self, String> {
        let sees = include_str!("sky.vert");
        Ok(Self {
            plan,
            still: Still::new(gl, plan.name, &plan.still)?,
            block: gl.block(SIDE as i32, block)?,
            live: program(gl, plan.name, &[sees], &[&[OVER], plan.live].concat())?,
            square: gl.grid(1)?,
        })
    }
}

impl Set for Painted {
    fn eye(&self, room: f32) -> Eye {
        Eye::new(self.plan.at, 0.0, self.plan.pitch.to_radians(), self.plan.opening.to_radians(), room)
    }

    fn ready(&mut self, frame: &Frame) -> Result<Ready, String> {
        self.still.ready(frame, self.block)
    }

    fn busy(&self) -> bool {
        self.still.busy()
    }

    fn paint(&mut self, frame: &Frame, picture: &Canvas) -> Result<(), String> {
        let gl = frame.gl;
        self.still.aside(frame, self.block)?;
        // SAFETY: plain state on the current context.
        unsafe {
            gl.raw.disable(glow::DEPTH_TEST);
            gl.raw.disable(glow::BLEND);
        }
        gl.over(picture);
        let u = gl.use_program(&self.live);
        frame.eye.show(&u, false);
        self.still.show(&u, 1, &frame.eye);
        u.table("uBlock", 0, self.block)
            .f("uSecs", frame.secs)
            .f("uExposure", self.plan.exposure)
            .v2("uSize", frame.size.0 as f32, frame.size.1 as f32);
        gl.draw(&self.square);
        Ok(())
    }

    fn close(self: Box<Self>, gl: &Gl) {
        self.still.close(gl);
        gl.drop_table(self.block);
        gl.drop_program(self.live);
        gl.drop_mesh(self.square);
    }
}
