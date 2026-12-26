//! What the picture is made on, step by step: pictures of floats, and the
//! frames that draw on one or several of them at once.

use glow::HasContext;

use super::super::super::gl::{Gl, Mesh, Picture};

/// How a picture keeps its points, and how it is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum Of {
    /// Half floats, read in between.
    Light,
    /// The same, read point by point.
    Points,
    /// Whole floats, point by point.
    Places,
    /// One whole float a point.
    Depth,
    /// Half floats with smaller copies, going on at the edges.
    Tile,
    /// Half floats with smaller copies.
    Soft,
}

pub(in super::super) fn sheet(gl: &Gl, (width, height): (i32, i32), of: Of) -> Result<Picture, String> {
    let (inner, format, kind) = match of {
        Of::Places => (glow::RGBA32F, glow::RGBA, glow::FLOAT),
        Of::Depth => (glow::R32F, glow::RED, glow::FLOAT),
        _ => (glow::RGBA16F, glow::RGBA, glow::HALF_FLOAT),
    };
    let (small, large) = match of {
        Of::Light => (glow::LINEAR, glow::LINEAR),
        Of::Tile | Of::Soft => (glow::LINEAR_MIPMAP_LINEAR, glow::LINEAR),
        _ => (glow::NEAREST, glow::NEAREST),
    };
    let wrap = if of == Of::Tile { glow::REPEAT } else { glow::CLAMP_TO_EDGE };
    // SAFETY: plain calls on the current context.
    unsafe {
        let id = gl.raw.create_texture()?;
        gl.raw.bind_texture(glow::TEXTURE_2D, Some(id));
        gl.raw.tex_image_2d(glow::TEXTURE_2D, 0, inner as i32, width, height, 0, format, kind, glow::PixelUnpackData::Slice(None));
        for (name, value) in [(glow::TEXTURE_MIN_FILTER, small), (glow::TEXTURE_MAG_FILTER, large), (glow::TEXTURE_WRAP_S, wrap), (glow::TEXTURE_WRAP_T, wrap)] {
            gl.raw.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
        }
        Ok(Picture { id, width, height })
    }
}

/// Make a picture's smaller copies.
pub(in super::super) fn soften(gl: &Gl, picture: Picture) {
    // SAFETY: plain calls on the current context.
    unsafe {
        gl.raw.bind_texture(glow::TEXTURE_2D, Some(picture.id));
        gl.raw.generate_mipmap(glow::TEXTURE_2D);
    }
}

/// A buffer of depths that several frames can share.
pub(in super::super) fn depths(gl: &Gl, (w, h): (i32, i32)) -> Result<glow::Renderbuffer, String> {
    // SAFETY: plain calls on the current context.
    unsafe {
        let id = gl.raw.create_renderbuffer()?;
        gl.raw.bind_renderbuffer(glow::RENDERBUFFER, Some(id));
        gl.raw.renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH_COMPONENT24, w, h);
        Ok(id)
    }
}

/// Draws on all of its pictures at once. They are not its own.
pub(in super::super) struct Target {
    frame: glow::Framebuffer,
    size: (i32, i32),
}

impl Target {
    pub(in super::super) fn new(gl: &Gl, pictures: &[Picture], depth: Option<glow::Renderbuffer>) -> Result<Self, String> {
        // SAFETY: plain calls on the current context.
        unsafe {
            let frame = gl.raw.create_framebuffer()?;
            gl.raw.bind_framebuffer(glow::FRAMEBUFFER, Some(frame));
            let mut on = Vec::new();
            for (n, picture) in pictures.iter().enumerate() {
                let at = glow::COLOR_ATTACHMENT0 + n as u32;
                gl.raw.framebuffer_texture_2d(glow::FRAMEBUFFER, at, glow::TEXTURE_2D, Some(picture.id), 0);
                on.push(at);
            }
            gl.raw.draw_buffers(&on);
            if depth.is_some() {
                gl.raw.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::RENDERBUFFER, depth);
            }
            match gl.raw.check_framebuffer_status(glow::FRAMEBUFFER) {
                glow::FRAMEBUFFER_COMPLETE => Ok(Self { frame, size: (pictures[0].width, pictures[0].height) }),
                status => {
                    gl.raw.delete_framebuffer(frame);
                    Err(format!("incomplete target ({status:#x})"))
                }
            }
        }
    }

    /// To be read from.
    pub(in super::super) fn frame(&self) -> glow::Framebuffer {
        self.frame
    }

    /// Draw on it from here, over what is there.
    pub(in super::super) fn over(&self, gl: &Gl) {
        // SAFETY: plain calls on the current context.
        unsafe {
            gl.raw.bind_framebuffer(glow::FRAMEBUFFER, Some(self.frame));
            gl.raw.viewport(0, 0, self.size.0, self.size.1);
        }
    }

    /// And cleared to `v`.
    pub(in super::super) fn onto(&self, gl: &Gl, v: f32) {
        self.over(gl);
        // SAFETY: as above.
        unsafe {
            gl.raw.clear_color(v, v, v, v);
            gl.raw.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        }
    }

    pub(in super::super) fn fill(&self, gl: &Gl, square: &Mesh) {
        self.over(gl);
        gl.draw(square);
    }

    pub(in super::super) fn close(self, gl: &Gl) {
        // SAFETY: the name is this context's, and is not used again.
        unsafe { gl.raw.delete_framebuffer(self.frame) }
    }
}
