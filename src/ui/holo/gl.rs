//! The little of OpenGL that Holo Mode draws with: programs, meshes,
//! pictures and offscreen canvases, over GTK's own context. Everything here
//! needs that context current.

use std::cell::RefCell;
use std::collections::HashMap;

use glow::HasContext;
use gtk::gdk;
use gtk::prelude::*;

/// A program and where its uniforms are.
pub(super) struct Program {
    id: glow::Program,
    places: RefCell<HashMap<&'static str, Option<glow::UniformLocation>>>,
}

/// Vertices on the card, drawn by index.
pub(super) struct Mesh {
    array: glow::VertexArray,
    buffers: [glow::Buffer; 2],
    count: i32,
    /// The type of its indices.
    index: u32,
}

/// Numbers for the shaders to look up: one texture, not a picture.
#[derive(Clone, Copy)]
pub(super) struct Table {
    id: glow::Texture,
    target: u32,
}

/// How a table of numbers is kept and read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kept {
    /// Four floats each, read one by one.
    Fours,
    /// One half float each, read in between too.
    Smooth,
}

/// A picture on the card.
#[derive(Clone, Copy)]
pub(super) struct Picture {
    pub(super) id: glow::Texture,
    pub(super) width: i32,
    pub(super) height: i32,
}

/// An offscreen canvas, smoothed by `samples` when there are any.
pub(super) struct Canvas {
    frame: glow::Framebuffer,
    pub(super) picture: Picture,
    many: Option<(glow::Framebuffer, glow::Renderbuffer, glow::Renderbuffer)>,
}

type Find = unsafe extern "C" fn(*const std::ffi::c_char) -> *const std::ffi::c_void;

pub(super) struct Gl {
    pub(super) raw: glow::Context,
    find: Find,
    header: &'static str,
    /// There is no card, the processor does its work.
    pub(super) software: bool,
    /// Kept open for as long as its functions are called.
    _egl: libloading::Library,
}

impl Gl {
    /// The functions of the context that is current.
    pub(super) fn load() -> Result<Self, String> {
        // SAFETY: libEGL is the library GTK's own context came from, opened
        // by its stable name; eglGetProcAddress has had this signature since
        // EGL 1.0. The context is current (the caller's contract), so what
        // glow asks it on the way in is answered.
        unsafe {
            let egl = libloading::Library::new("libEGL.so.1").map_err(|e| e.to_string())?;
            let find: Find = *egl.get::<Find>(b"eglGetProcAddress\0").map_err(|e| e.to_string())?;
            if find(c"glGetString".as_ptr()).is_null() {
                return Err("no OpenGL functions".into());
            }
            let raw = glow::Context::from_loader_function_cstr(|name| find(name.as_ptr()));
            let version = raw.version();
            let (es, major, minor) = (version.is_embedded, version.major, version.minor);
            if major < 3 || (!es && (major, minor) < (3, 2)) {
                return Err(format!("OpenGL {major}.{minor} is too old"));
            }
            let header = if es {
                "#version 300 es\nprecision highp float;\nprecision highp int;\n#define ON(n) layout(location = n)\n"
            } else {
                "#version 150\n#define ON(n)\n"
            };
            let card = raw.get_parameter_string(glow::RENDERER);
            let software = ["llvmpipe", "softpipe", "swrast", "SwiftShader"].iter().any(|name| card.contains(name));
            Ok(Self { raw, find, header, software, _egl: egl })
        }
    }

    /// Have the log say what it draws with.
    pub(super) fn tell(&self) {
        let version = self.raw.version();
        // SAFETY: a plain call on the current context.
        let card = unsafe { self.raw.get_parameter_string(glow::RENDERER) };
        tracing::info!(target: "hylki::holo", "OpenGL {}.{}{}: {card}", version.major, version.minor, if version.is_embedded { " ES" } else { "" });
    }

    /// One of its functions that glow does not have.
    pub(super) fn function(&self, name: &std::ffi::CStr) -> Option<*const std::ffi::c_void> {
        // SAFETY: the library the function came from is still open.
        let found = unsafe { (self.find)(name.as_ptr()) };
        (!found.is_null()).then_some(found)
    }

    /// Wait until the card has done all it was told to.
    pub(super) fn finish(&self) {
        // SAFETY: a plain call on the current context.
        unsafe { self.raw.finish() }
    }

    pub(super) fn program(&self, vertex: &str, fragment: &str) -> Result<Program, String> {
        let gl = &self.raw;
        // SAFETY: plain calls on the current context.
        unsafe {
            let id = gl.create_program()?;
            let mut shaders = Vec::new();
            for (kind, source) in [(glow::VERTEX_SHADER, vertex), (glow::FRAGMENT_SHADER, fragment)] {
                let shader = gl.create_shader(kind)?;
                gl.shader_source(shader, &format!("{}{source}", self.header));
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    return Err(gl.get_shader_info_log(shader));
                }
                gl.attach_shader(id, shader);
                shaders.push(shader);
            }
            for (at, name) in [(0, "aPos"), (0, "aPos3"), (1, "aNormal"), (2, "aTint")] {
                gl.bind_attrib_location(id, at, name);
            }
            // The outputs of a program that draws on several pictures at once,
            // which only the newer versions let a shader say itself.
            if !self.raw.version().is_embedded && fragment.contains("ON(0)") {
                for (on, name) in ["oBase", "oFaces", "oGlow", "oPlace"].into_iter().enumerate() {
                    gl.bind_frag_data_location(id, on as u32, name);
                }
            }
            gl.link_program(id);
            if !gl.get_program_link_status(id) {
                return Err(gl.get_program_info_log(id));
            }
            for shader in shaders {
                gl.detach_shader(id, shader);
                gl.delete_shader(shader);
            }
            Ok(Program { id, places: RefCell::default() })
        }
    }

    /// `parts` says how many floats each attribute takes, in order.
    pub(super) fn mesh(&self, vertices: &[f32], indices: &[u16], parts: &[i32]) -> Result<Mesh, String> {
        self.mesh_of(vertices, bytes_of(indices), indices.len(), glow::UNSIGNED_SHORT, parts)
    }

    /// A mesh of more points than two bytes count.
    pub(super) fn large_mesh(&self, vertices: &[f32], indices: &[u32], parts: &[i32]) -> Result<Mesh, String> {
        self.mesh_of(vertices, bytes_of(indices), indices.len(), glow::UNSIGNED_INT, parts)
    }

    fn mesh_of(&self, vertices: &[f32], index_bytes: &[u8], count: usize, index: u32, parts: &[i32]) -> Result<Mesh, String> {
        let gl = &self.raw;
        // SAFETY: the buffers hold exactly what the attributes read.
        unsafe {
            let array = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(array));
            let points = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(points));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes_of(vertices), glow::STATIC_DRAW);
            let order = gl.create_buffer()?;
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(order));
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, index_bytes, glow::STATIC_DRAW);
            let stride = parts.iter().sum::<i32>() * 4;
            let mut offset = 0;
            for (i, n) in parts.iter().enumerate() {
                gl.enable_vertex_attrib_array(i as u32);
                gl.vertex_attrib_pointer_f32(i as u32, *n, glow::FLOAT, false, stride, offset);
                offset += n * 4;
            }
            gl.bind_vertex_array(None);
            Ok(Mesh { array, buffers: [points, order], count: count as i32, index })
        }
    }

    /// A square of `n` by `n` cells over 0..1.
    pub(super) fn grid(&self, n: u16) -> Result<Mesh, String> {
        let mut points = Vec::new();
        let mut order = Vec::new();
        for y in 0..=n {
            for x in 0..=n {
                points.extend([f32::from(x) / f32::from(n), f32::from(y) / f32::from(n)]);
                if x < n && y < n {
                    let a = y * (n + 1) + x;
                    let b = a + n + 1;
                    order.extend([a, b, a + 1, a + 1, b, b + 1]);
                }
            }
        }
        self.mesh(&points, &order, &[2])
    }

    /// Put a GTK texture on the card, with the smaller copies distance and
    /// blur read from.
    pub(super) fn upload(&self, texture: &gdk::Texture) -> Result<Picture, String> {
        let picture = self.blank(texture.width(), texture.height())?;
        let mut download = gdk::TextureDownloader::new(texture);
        download.set_format(gdk::MemoryFormat::R8g8b8a8Premultiplied);
        let (bytes, stride) = download.download_bytes();
        self.fill(&picture, 0, picture.height, &bytes, stride);
        self.finish_picture(&picture);
        Ok(picture)
    }

    /// Room on the card for a picture, with nothing on it yet.
    pub(super) fn blank(&self, width: i32, height: i32) -> Result<Picture, String> {
        let gl = &self.raw;
        // SAFETY: plain calls on the current context.
        unsafe {
            let largest = gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE);
            if width > largest || height > largest {
                return Err(format!("a picture of {width}x{height} is too large"));
            }
            let id = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(id));
            let nothing = glow::PixelUnpackData::Slice(None);
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, width, height, 0, glow::RGBA, glow::UNSIGNED_BYTE, nothing);
            Ok(Picture { id, width, height })
        }
    }

    /// Put `rows` rows of it on the card, from `first` on: `bytes` has them,
    /// each `stride` bytes after the last.
    pub(super) fn fill(&self, picture: &Picture, first: i32, rows: i32, bytes: &[u8], stride: usize) {
        let (gl, rows) = (&self.raw, rows.min(picture.height - first));
        assert!(rows > 0 && stride >= picture.width as usize * 4 && bytes.len() >= stride * (rows as usize - 1) + picture.width as usize * 4);
        // SAFETY: `bytes` holds that many rows of `stride` bytes, which is
        // what the unpack row length tells the card.
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(picture.id));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, (stride / 4) as i32);
            let from = glow::PixelUnpackData::Slice(Some(bytes));
            gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, first, picture.width, rows, glow::RGBA, glow::UNSIGNED_BYTE, from);
            gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 0);
        }
    }

    /// All of it is there.
    pub(super) fn finish_picture(&self, picture: &Picture) {
        // SAFETY: plain calls on the current context.
        unsafe {
            self.raw.bind_texture(glow::TEXTURE_2D, Some(picture.id));
            self.raw.generate_mipmap(glow::TEXTURE_2D);
            self.smooth(true);
        }
    }

    /// The bound texture's filters.
    unsafe fn smooth(&self, mipmaps: bool) {
        let gl = &self.raw;
        let small = if mipmaps { glow::LINEAR_MIPMAP_LINEAR } else { glow::LINEAR };
        for (name, value) in [
            (glow::TEXTURE_MIN_FILTER, small),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
        }
    }

    pub(super) fn drop_picture(&self, picture: Picture) {
        // SAFETY: the name is this context's, and is not used again.
        unsafe { self.raw.delete_texture(picture.id) }
    }

    pub(super) fn drop_mesh(&self, mesh: Mesh) {
        // SAFETY: as above.
        unsafe {
            self.raw.delete_vertex_array(mesh.array);
            for buffer in mesh.buffers {
                self.raw.delete_buffer(buffer);
            }
        }
    }

    pub(super) fn drop_program(&self, program: Program) {
        // SAFETY: as above.
        unsafe { self.raw.delete_program(program.id) }
    }

    /// A canvas; with `samples` it has depth, and with more than one its
    /// edges are smoothed.
    pub(super) fn canvas(&self, width: i32, height: i32, samples: i32) -> Result<Canvas, String> {
        self.canvas_of(width, height, samples, (glow::RGBA8, glow::UNSIGNED_BYTE))
    }

    /// A canvas of half floats, for light that is added up on it.
    pub(super) fn deep_canvas(&self, width: i32, height: i32) -> Result<Canvas, String> {
        self.canvas_of(width, height, 0, (glow::RGBA16F, glow::HALF_FLOAT))
    }

    fn canvas_of(&self, width: i32, height: i32, samples: i32, (inner, kind): (u32, u32)) -> Result<Canvas, String> {
        let gl = &self.raw;
        // SAFETY: plain calls on the current context.
        unsafe {
            let id = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(id));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                inner as i32,
                width,
                height,
                0,
                glow::RGBA,
                kind,
                glow::PixelUnpackData::Slice(None),
            );
            self.smooth(false);
            let frame = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(frame));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(id), 0);
            self.complete()?;
            let many = if samples > 0 {
                let samples = samples.min(gl.get_parameter_i32(glow::MAX_SAMPLES));
                let many = gl.create_framebuffer()?;
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(many));
                let color = gl.create_renderbuffer()?;
                gl.bind_renderbuffer(glow::RENDERBUFFER, Some(color));
                gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, samples, glow::RGBA8, width, height);
                gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::RENDERBUFFER, Some(color));
                let depth = gl.create_renderbuffer()?;
                gl.bind_renderbuffer(glow::RENDERBUFFER, Some(depth));
                gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, samples, glow::DEPTH_COMPONENT24, width, height);
                gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::RENDERBUFFER, Some(depth));
                self.complete()?;
                Some((many, color, depth))
            } else {
                None
            };
            Ok(Canvas { frame, picture: Picture { id, width, height }, many })
        }
    }

    unsafe fn complete(&self) -> Result<(), String> {
        match self.raw.check_framebuffer_status(glow::FRAMEBUFFER) {
            glow::FRAMEBUFFER_COMPLETE => Ok(()),
            status => Err(format!("incomplete canvas ({status:#x})")),
        }
    }

    pub(super) fn drop_canvas(&self, canvas: Canvas) {
        // SAFETY: the names are this context's, and are not used again.
        unsafe {
            self.raw.delete_framebuffer(canvas.frame);
            if let Some((frame, color, depth)) = canvas.many {
                self.raw.delete_framebuffer(frame);
                self.raw.delete_renderbuffer(color);
                self.raw.delete_renderbuffer(depth);
            }
        }
        self.drop_picture(canvas.picture);
    }

    /// Draw on `canvas` from here, over what is on it.
    pub(super) fn over(&self, canvas: &Canvas) {
        // SAFETY: plain calls on the current context.
        unsafe {
            let frame = canvas.many.as_ref().map_or(canvas.frame, |m| m.0);
            self.raw.bind_framebuffer(glow::FRAMEBUFFER, Some(frame));
            self.raw.viewport(0, 0, canvas.picture.width, canvas.picture.height);
        }
    }

    /// What is drawn on now, whoever made it.
    pub(super) fn drawn_on(&self) -> Option<glow::Framebuffer> {
        // SAFETY: a query on the current context.
        unsafe { self.raw.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING) }
    }

    /// Go back to drawing on that.
    pub(super) fn draw_on(&self, frame: Option<glow::Framebuffer>, (w, h): (i32, i32)) {
        // SAFETY: plain calls on the current context.
        unsafe {
            self.raw.bind_framebuffer(glow::FRAMEBUFFER, frame);
            self.raw.viewport(0, 0, w, h);
        }
    }

    /// Put a part of what is on the canvas drawn on where it is on `to`, which
    /// is as large.
    pub(super) fn take_part(&self, to: &Picture, [x, y, w, h]: [i32; 4]) {
        // SAFETY: plain calls on the current context; the part is within both.
        unsafe {
            self.raw.bind_texture(glow::TEXTURE_2D, Some(to.id));
            self.raw.copy_tex_sub_image_2d(glow::TEXTURE_2D, 0, x, y, x, y, w, h);
        }
    }

    /// Start with black, and leave how solid it is alone from here on, or do
    /// not: what is behind the window is not to shine through.
    pub(super) fn solid(&self, stays: bool) {
        // SAFETY: plain calls on the current context.
        unsafe {
            if stays {
                self.raw.clear_color(0.0, 0.0, 0.0, 1.0);
                self.raw.clear(glow::COLOR_BUFFER_BIT);
            }
            self.raw.color_mask(true, true, true, !stays);
        }
    }

    /// Draw on `canvas` from here, cleared to nothing.
    pub(super) fn onto(&self, canvas: &Canvas) {
        self.over(canvas);
        // SAFETY: plain calls on the current context.
        unsafe {
            self.raw.clear_color(0.0, 0.0, 0.0, 0.0);
            self.raw.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        }
    }

    /// Settle a smoothed canvas into its picture, with its smaller copies.
    pub(super) fn settle(&self, canvas: &Canvas) {
        let gl = &self.raw;
        let (w, h) = (canvas.picture.width, canvas.picture.height);
        // SAFETY: plain calls on the current context.
        unsafe {
            if let Some((many, _, _)) = &canvas.many {
                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(*many));
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(canvas.frame));
                gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, glow::COLOR_BUFFER_BIT, glow::NEAREST);
            }
            gl.bind_texture(glow::TEXTURE_2D, Some(canvas.picture.id));
            gl.generate_mipmap(glow::TEXTURE_2D);
            self.smooth(true);
        }
    }

    pub(super) fn draw(&self, mesh: &Mesh) {
        // SAFETY: the mesh's array and index buffer are bound together.
        unsafe {
            self.raw.bind_vertex_array(Some(mesh.array));
            self.raw.draw_elements(glow::TRIANGLES, mesh.count, mesh.index, 0);
            self.raw.bind_vertex_array(None);
        }
    }

    /// Draw `mesh` `times` over. The shader tells one from another by
    /// gl_InstanceID and looks up where it stands.
    pub(super) fn draw_many(&self, mesh: &Mesh, times: i32) {
        // SAFETY: as above.
        unsafe {
            self.raw.bind_vertex_array(Some(mesh.array));
            self.raw.draw_elements_instanced(glow::TRIANGLES, mesh.count, mesh.index, 0, times);
            self.raw.bind_vertex_array(None);
        }
    }

    /// Strips of `points` points, `times` over, which the shader makes up by
    /// itself: `none` is a mesh whose array is bound only because one has to
    /// be.
    pub(super) fn draw_strips(&self, none: &Mesh, points: i32, times: i32) {
        // SAFETY: the shader in use reads no attribute.
        unsafe {
            self.raw.bind_vertex_array(Some(none.array));
            self.raw.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, points, times);
            self.raw.bind_vertex_array(None);
        }
    }

    /// A table `width` by `height` of `values`.
    pub(super) fn table(&self, width: i32, height: i32, values: &[f32], kept: Kept) -> Result<Table, String> {
        let (inner, format, each, filter) = match kept {
            Kept::Fours => (glow::RGBA32F, glow::RGBA, 4, glow::NEAREST),
            Kept::Smooth => (glow::R16F, glow::RED, 1, glow::LINEAR),
        };
        assert_eq!(values.len(), (width * height * each) as usize);
        let bytes: Vec<u8> = values.iter().flat_map(|f| f.to_ne_bytes()).collect();
        let gl = &self.raw;
        // SAFETY: `bytes` holds as many floats as the size and format say.
        unsafe {
            let id = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(id));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            let data = glow::PixelUnpackData::Slice(Some(&bytes));
            gl.tex_image_2d(glow::TEXTURE_2D, 0, inner as i32, width, height, 0, format, glow::FLOAT, data);
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, filter),
                (glow::TEXTURE_MAG_FILTER, filter),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            Ok(Table { id, target: glow::TEXTURE_2D })
        }
    }

    /// Put other `values` in a table of fours made as large as this.
    pub(super) fn change_table(&self, table: Table, width: i32, height: i32, values: &[f32]) {
        assert_eq!(values.len(), (width * height * 4) as usize);
        let bytes: Vec<u8> = values.iter().flat_map(|f| f.to_ne_bytes()).collect();
        let gl = &self.raw;
        // SAFETY: `bytes` holds four floats for each of the table's points.
        unsafe {
            gl.bind_texture(table.target, Some(table.id));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            let data = glow::PixelUnpackData::Slice(Some(&bytes));
            gl.tex_sub_image_2d(table.target, 0, 0, 0, width, height, glow::RGBA, glow::FLOAT, data);
        }
    }

    /// A block of `side` cubed points of four bytes that goes on in every
    /// direction.
    pub(super) fn block(&self, side: i32, points: &[u8]) -> Result<Table, String> {
        assert_eq!(points.len(), 4 * (side as usize).pow(3));
        let gl = &self.raw;
        // SAFETY: `points` holds the block, tightly packed.
        unsafe {
            let id = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_3D, Some(id));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            let data = glow::PixelUnpackData::Slice(Some(points));
            gl.tex_image_3d(glow::TEXTURE_3D, 0, glow::RGBA8 as i32, side, side, side, 0, glow::RGBA, glow::UNSIGNED_BYTE, data);
            gl.generate_mipmap(glow::TEXTURE_3D);
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::REPEAT),
                (glow::TEXTURE_WRAP_T, glow::REPEAT),
                (glow::TEXTURE_WRAP_R, glow::REPEAT),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_3D, name, value as i32);
            }
            Ok(Table { id, target: glow::TEXTURE_3D })
        }
    }

    /// Sheets of `side` by `side` points of four bytes, one after the other,
    /// that go on at their edges and stay sharp at a slant.
    pub(super) fn sheets(&self, side: i32, points: &[u8]) -> Result<Table, String> {
        let each = 4 * (side as usize).pow(2);
        assert!(!points.is_empty() && points.len().is_multiple_of(each));
        const MOST: u32 = 0x84FF;
        const SLANT: u32 = 0x84FE;
        let gl = &self.raw;
        // SAFETY: `points` holds the sheets, tightly packed.
        unsafe {
            let id = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D_ARRAY, Some(id));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            let data = glow::PixelUnpackData::Slice(Some(points));
            let count = (points.len() / each) as i32;
            gl.tex_image_3d(glow::TEXTURE_2D_ARRAY, 0, glow::RGBA8 as i32, side, side, count, 0, glow::RGBA, glow::UNSIGNED_BYTE, data);
            gl.generate_mipmap(glow::TEXTURE_2D_ARRAY);
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::REPEAT),
                (glow::TEXTURE_WRAP_T, glow::REPEAT),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D_ARRAY, name, value as i32);
            }
            if gl.supported_extensions().contains("GL_EXT_texture_filter_anisotropic") {
                gl.tex_parameter_f32(glow::TEXTURE_2D_ARRAY, SLANT, gl.get_parameter_f32(MOST).min(8.0));
            }
            Ok(Table { id, target: glow::TEXTURE_2D_ARRAY })
        }
    }

    /// A picture of two bytes a point, sharp near by and soft far off.
    pub(super) fn sheet(&self, width: i32, height: i32, points: &[u8]) -> Result<Table, String> {
        assert_eq!(points.len(), (2 * width * height) as usize);
        let gl = &self.raw;
        // SAFETY: `points` holds the picture, tightly packed.
        unsafe {
            let id = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(id));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 2);
            let data = glow::PixelUnpackData::Slice(Some(points));
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RG8 as i32, width, height, 0, glow::RG, glow::UNSIGNED_BYTE, data);
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            gl.generate_mipmap(glow::TEXTURE_2D);
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            Ok(Table { id, target: glow::TEXTURE_2D })
        }
    }

    pub(super) fn drop_table(&self, table: Table) {
        // SAFETY: the name is this context's, and is not used again.
        unsafe { self.raw.delete_texture(table.id) }
    }

    pub(super) fn use_program<'a>(&'a self, program: &'a Program) -> Uniforms<'a> {
        // SAFETY: the program linked.
        unsafe { self.raw.use_program(Some(program.id)) };
        Uniforms { gl: self, program }
    }
}

/// Numbers as the card takes them.
fn bytes_of<T: Copy + Into<f64>>(values: &[T]) -> &[u8] {
    // SAFETY: plain numbers have no gaps between their bytes, and any byte is
    // one that may be read.
    unsafe { std::slice::from_raw_parts(values.as_ptr().cast(), std::mem::size_of_val(values)) }
}

/// The uniforms of the program in use. One the driver dropped as unused has
/// no place, and setting it does nothing.
pub(super) struct Uniforms<'a> {
    gl: &'a Gl,
    program: &'a Program,
}

impl Uniforms<'_> {
    fn at(&self, name: &'static str) -> Option<glow::UniformLocation> {
        let mut places = self.program.places.borrow_mut();
        // SAFETY: a query about a linked program.
        *places
            .entry(name)
            .or_insert_with(|| unsafe { self.gl.raw.get_uniform_location(self.program.id, name) })
    }

    pub(super) fn f(&self, name: &'static str, v: f32) -> &Self {
        // SAFETY: here and below, the program is in use and the uniform's
        // type matches the shader's.
        unsafe { self.gl.raw.uniform_1_f32(self.at(name).as_ref(), v) };
        self
    }

    pub(super) fn i(&self, name: &'static str, v: i32) -> &Self {
        unsafe { self.gl.raw.uniform_1_i32(self.at(name).as_ref(), v) };
        self
    }

    pub(super) fn v2(&self, name: &'static str, x: f32, y: f32) -> &Self {
        unsafe { self.gl.raw.uniform_2_f32(self.at(name).as_ref(), x, y) };
        self
    }

    pub(super) fn v3(&self, name: &'static str, v: [f32; 3]) -> &Self {
        unsafe { self.gl.raw.uniform_3_f32(self.at(name).as_ref(), v[0], v[1], v[2]) };
        self
    }

    pub(super) fn v4(&self, name: &'static str, v: [f32; 4]) -> &Self {
        unsafe { self.gl.raw.uniform_4_f32(self.at(name).as_ref(), v[0], v[1], v[2], v[3]) };
        self
    }

    pub(super) fn v3s(&self, name: &'static str, v: &[[f32; 3]]) -> &Self {
        unsafe { self.gl.raw.uniform_3_f32_slice(self.at(name).as_ref(), v.as_flattened()) };
        self
    }

    pub(super) fn v4s(&self, name: &'static str, v: &[[f32; 4]]) -> &Self {
        unsafe { self.gl.raw.uniform_4_f32_slice(self.at(name).as_ref(), v.as_flattened()) };
        self
    }

    pub(super) fn matrix(&self, name: &'static str, m: &[f32; 16]) -> &Self {
        unsafe { self.gl.raw.uniform_matrix_4_f32_slice(self.at(name).as_ref(), false, m) };
        self
    }

    pub(super) fn table(&self, name: &'static str, unit: u32, table: Table) -> &Self {
        unsafe {
            self.gl.raw.active_texture(glow::TEXTURE0 + unit);
            self.gl.raw.bind_texture(table.target, Some(table.id));
        }
        self.i(name, unit as i32)
    }

    pub(super) fn picture(&self, name: &'static str, unit: u32, picture: Option<&Picture>) -> &Self {
        unsafe {
            self.gl.raw.active_texture(glow::TEXTURE0 + unit);
            self.gl.raw.bind_texture(glow::TEXTURE_2D, picture.map(|p| p.id));
        }
        self.i(name, unit as i32)
    }
}
