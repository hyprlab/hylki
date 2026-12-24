//! The scenes that mostly stand still: plates with the light of all that
//! does, and one shader that draws the fire, the snow or the stars over them.

use glow::HasContext;

use super::super::gl::{Canvas, Gl, Mesh, Program, Table, Uniforms};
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
    /// How far it looks to the left in a window higher than wide, where what
    /// there is to see would be past both edges.
    aside: f32,
    still: Sketch,
    /// Something soft that moves, drawn small first: its height in lines.
    soft: Option<(&'static [&'static str], i32)>,
    live: &'static [&'static str],
    exposure: f32,
}

const OVER: &str = include_str!("over.glsl");

pub(super) static LODGE: Plan = Plan {
    name: "lodge",
    at: [0.0, 0.0, 1.55],
    pitch: 4.0,
    opening: 52.0,
    aside: 34.0,
    still: Sketch {
        source: &[include_str!("lodge.glsl"), include_str!("lodge.still.frag")],
        most: 14.0,
        turns: 4,
        lump: 2.0,
        things: 10,
        lights: &[20, 16, 16],
        keen: 2.2,
    },
    soft: None,
    live: &[include_str!("lodge.glsl"), include_str!("lodge.frag")],
    exposure: 1.25,
};

pub(super) static AURORA: Plan = Plan {
    name: "aurora",
    at: [0.0, 0.0, 3.1],
    pitch: 9.0,
    opening: 48.0,
    aside: 0.0,
    still: Sketch {
        source: &[include_str!("woods.glsl"), include_str!("aurora.glsl"), include_str!("aurora.still.frag")],
        most: 5200.0,
        turns: 2,
        lump: 1.0,
        things: 10,
        lights: &[14, 10, 10],
        keen: 1.6,
    },
    soft: Some((&[include_str!("aurora.glsl"), include_str!("aurora.soft.frag")], 420)),
    live: &[include_str!("aurora.frag")],
    exposure: 1.35,
};

pub(super) static SNOWFALL: Plan = Plan {
    name: "snowfall",
    at: [0.0, 0.0, 1.75],
    pitch: 6.0,
    opening: 46.0,
    aside: 0.0,
    still: Sketch {
        source: &[include_str!("woods.glsl"), include_str!("snowfall.still.frag")],
        most: 90.0,
        turns: 2,
        lump: 2.0,
        things: 10,
        lights: &[16, 12],
        keen: 1.8,
    },
    soft: None,
    live: &[include_str!("snowfall.frag")],
    exposure: 0.90,
};

pub(super) static VAPORWAVE: Plan = Plan {
    name: "vaporwave",
    at: [0.0, 0.0, 1.9],
    pitch: 9.0,
    opening: 50.0,
    aside: 0.0,
    still: Sketch {
        source: &[include_str!("vaporwave.glsl"), include_str!("vaporwave.still.frag")],
        most: 60.0,
        turns: 3,
        lump: 2.0,
        things: 12,
        lights: &[16, 12, 14],
        keen: 1.8,
    },
    soft: None,
    live: &[include_str!("vaporwave.glsl"), include_str!("vaporwave.frag")],
    exposure: 1.0,
};

pub(super) static STARSHIP: Plan = Plan {
    name: "starship",
    at: [0.0, 0.0, 1.75],
    pitch: 9.0,
    opening: 58.0,
    aside: 0.0,
    still: Sketch {
        source: &[include_str!("starship.glsl"), include_str!("starship.still.frag")],
        most: 24.0,
        turns: 4,
        lump: 2.0,
        things: 12,
        lights: &[22, 14],
        keen: 2.0,
    },
    soft: None,
    live: &[include_str!("starship.glsl"), include_str!("starship.frag")],
    exposure: 1.1,
};

pub(super) struct Painted {
    plan: &'static Plan,
    still: Still,
    block: Table,
    soft: Option<(Program, Option<Canvas>)>,
    live: Program,
    square: Mesh,
}

impl Painted {
    pub(super) fn new(gl: &Gl, plan: &'static Plan, block: &[u8]) -> Result<Self, String> {
        let sees = include_str!("sky.vert");
        let over = |source: &[&str]| program(gl, plan.name, &[sees], &[&[OVER], source].concat());
        Ok(Self {
            plan,
            still: Still::new(gl, plan.name, &plan.still)?,
            block: gl.block(SIDE as i32, block)?,
            soft: plan.soft.map(|(source, _)| over(source)).transpose()?.map(|p| (p, None)),
            live: over(plan.live)?,
            square: gl.grid(1)?,
        })
    }

    fn with<'a>(&self, frame: &'a Frame, program: &'a Program, size: (i32, i32)) -> Uniforms<'a> {
        let u = frame.gl.use_program(program);
        frame.eye.show(&u, false);
        self.still.show(&u, 1, &frame.eye);
        u.table("uBlock", 0, self.block).f("uSecs", frame.secs).f("uExposure", self.plan.exposure).v2("uSize", size.0 as f32, size.1 as f32);
        u
    }
}

/// The unit of what is drawn small, after the plates'.
const SOFT: u32 = 5;

impl Set for Painted {
    fn eye(&self, room: f32) -> Eye {
        let aside = self.plan.aside.to_radians() * ((1.5 - room) / 0.5).clamp(0.0, 1.0);
        Eye::new(self.plan.at, -aside, self.plan.pitch.to_radians(), self.plan.opening.to_radians(), room)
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
        if let (Some((_, high)), Some((_, canvas))) = (&self.plan.soft, &mut self.soft) {
            let high = (*high).min(frame.size.1);
            super::fit(gl, canvas, high * frame.size.0 / frame.size.1, high, 0)?;
        }
        if let Some((soft, Some(canvas))) = &self.soft {
            gl.over(canvas);
            self.with(frame, soft, (canvas.picture.width, canvas.picture.height));
            gl.draw(&self.square);
        }
        gl.over(picture);
        let u = self.with(frame, &self.live, frame.size);
        if let Some((_, Some(canvas))) = &self.soft {
            u.picture("uSoft", SOFT, Some(&canvas.picture));
        }
        gl.draw(&self.square);
        Ok(())
    }

    fn close(self: Box<Self>, gl: &Gl) {
        self.still.close(gl);
        gl.drop_table(self.block);
        gl.drop_program(self.live);
        gl.drop_mesh(self.square);
        if let Some((program, canvas)) = self.soft {
            gl.drop_program(program);
            if let Some(canvas) = canvas {
                gl.drop_canvas(canvas);
            }
        }
    }
}
