//! Buffers on the card that OpenGL draws on and GTK's Vulkan reads, without a
//! copy: they are laid out in memory in a way that both of them know.

use std::ffi::{c_char, c_int, c_void, CStr};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use glow::HasContext;
use gtk::gdk;
use gtk::prelude::*;

use super::gl::Gl;

/// Red, green, blue and alpha, a byte each: `AB24`.
const FORMAT: u32 = u32::from_le_bytes(*b"AB24");
/// GTK holds on to one or two. When so many are out, something is wrong.
const MOST: usize = 8;

const EGL_NONE: c_int = 0x3038;
const EGL_WIDTH: c_int = 0x3057;
const EGL_HEIGHT: c_int = 0x3056;
const EGL_DEVICE: c_int = 0x322C;
const EGL_RENDER_NODE: c_int = 0x3377;
const EGL_LINUX_DMA_BUF: u32 = 0x3270;
const EGL_FOURCC: c_int = 0x3271;
const EGL_PLANE_FD: c_int = 0x3272;
const EGL_PLANE_OFFSET: c_int = 0x3273;
const EGL_PLANE_PITCH: c_int = 0x3274;
const EGL_PLANE_MODIFIER_LOW: c_int = 0x3443;
const EGL_PLANE_MODIFIER_HIGH: c_int = 0x3444;
const EGL_NATIVE_FENCE: u32 = 0x3144;
const GBM_USE_RENDERING: u32 = 1 << 2;
/// `DMA_BUF_IOCTL_IMPORT_SYNC_FILE`, and that it is written to until then.
const IMPORT_SYNC_FILE: libc::c_ulong = 0x4008_6203;
const SYNC_WRITE: u32 = 2;

type Ptr = *mut c_void;

/// What this takes of EGL.
struct Egl {
    display: Ptr,
    create_image: unsafe extern "C" fn(Ptr, Ptr, u32, Ptr, *const c_int) -> Ptr,
    destroy_image: unsafe extern "C" fn(Ptr, Ptr) -> u32,
    create_sync: unsafe extern "C" fn(Ptr, u32, *const c_int) -> Ptr,
    destroy_sync: unsafe extern "C" fn(Ptr, Ptr) -> u32,
    dup_fence: unsafe extern "C" fn(Ptr, Ptr) -> c_int,
    /// Of OpenGL: a texture that is an image.
    texture_of: unsafe extern "C" fn(u32, Ptr),
}

/// What hands out memory on the card.
struct Gbm {
    device: Ptr,
    create: unsafe extern "C" fn(Ptr, u32, u32, u32, *const u64, u32, u32) -> Ptr,
    destroy: unsafe extern "C" fn(Ptr),
    modifier: unsafe extern "C" fn(Ptr) -> u64,
    fd: unsafe extern "C" fn(Ptr) -> c_int,
    stride: unsafe extern "C" fn(Ptr, c_int) -> u32,
    offset: unsafe extern "C" fn(Ptr, c_int) -> u32,
    destroy_device: unsafe extern "C" fn(Ptr),
    /// Both are open for as long as the device is.
    _node: OwnedFd,
    _library: libloading::Library,
}

// SAFETY: libgbm may be called from any thread, and what is behind the pointer
// is only changed by calls that lock it themselves.
unsafe impl Send for Gbm {}
// SAFETY: as above.
unsafe impl Sync for Gbm {}

impl Drop for Gbm {
    fn drop(&mut self) {
        // SAFETY: every buffer holds on to this, so none is left.
        unsafe { (self.destroy_device)(self.device) }
    }
}

/// The memory of a buffer, which GTK may still read when all else is gone.
struct Memory {
    gbm: Arc<Gbm>,
    buffer: Ptr,
    fd: OwnedFd,
    /// GTK has it.
    out: AtomicBool,
}

// SAFETY: as with `Gbm`; the pointer is only used to give the buffer back.
unsafe impl Send for Memory {}
// SAFETY: as above.
unsafe impl Sync for Memory {}

impl Drop for Memory {
    fn drop(&mut self) {
        // SAFETY: it came from `create`, and is given back once.
        unsafe { (self.gbm.destroy)(self.buffer) }
    }
}

struct Buffer {
    memory: Arc<Memory>,
    size: (i32, i32),
    image: Ptr,
    texture: glow::Texture,
    frame: glow::Framebuffer,
}

pub(super) struct Handover {
    gl: Gl,
    egl: Egl,
    gbm: Arc<Gbm>,
    /// The layouts OpenGL can draw on and GTK can read.
    layouts: Vec<u64>,
    buffers: Vec<Buffer>,
    /// Which of them is drawn on.
    now: usize,
}

/// The function `name` of the context that is current, as what it is.
///
/// # Safety
/// `T` has to be the type of that function.
unsafe fn named<T: Copy>(gl: &Gl, name: &CStr) -> Result<T, String> {
    const { assert!(size_of::<T>() == size_of::<*const c_void>()) };
    let found = gl.function(name).ok_or_else(|| format!("there is no {}", name.to_string_lossy()))?;
    // SAFETY: a function pointer is as large as any, and of the type it is
    // asked for as (the caller's contract).
    Ok(unsafe { std::mem::transmute_copy(&found) })
}

impl Handover {
    /// With the area's context current.
    pub(super) fn new(display: &gdk::Display) -> Result<Self, String> {
        let gl = Gl::load()?;
        if gl.software {
            return Err("there is no card".into());
        }
        // SAFETY: the types are those the EGL and OpenGL registries have for
        // these names, and the context and its display are current.
        let (egl, node, known) = unsafe {
            let current: unsafe extern "C" fn() -> Ptr = named(&gl, c"eglGetCurrentDisplay")?;
            let egl = Egl {
                display: current(),
                create_image: named(&gl, c"eglCreateImageKHR")?,
                destroy_image: named(&gl, c"eglDestroyImageKHR")?,
                create_sync: named(&gl, c"eglCreateSyncKHR")?,
                destroy_sync: named(&gl, c"eglDestroySyncKHR")?,
                dup_fence: named(&gl, c"eglDupNativeFenceFDANDROID")?,
                texture_of: named(&gl, c"glEGLImageTargetTexture2DOES")?,
            };
            if egl.display.is_null() {
                return Err("no display is current".into());
            }
            let node = node_of(&gl, egl.display)?;
            let known = layouts_of(&gl, egl.display)?;
            (egl, node, known)
        };
        let formats = display.dmabuf_formats();
        let gbm = Gbm::open(node)?;
        let layouts: Vec<u64> = known.into_iter().filter(|m| formats.contains(FORMAT, *m) && gbm.planes(*m) == 1).collect();
        if layouts.is_empty() {
            return Err("OpenGL and GTK know no layout in common".into());
        }
        Ok(Self { gl, egl, gbm: Arc::new(gbm), layouts, buffers: Vec::new(), now: 0 })
    }

    /// Get a buffer of this size ready that GTK does not have.
    pub(super) fn next(&mut self, w: i32, h: i32) -> Result<(), String> {
        let (old, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.buffers).into_iter().partition(|b| b.size != (w, h));
        self.buffers = kept;
        for buffer in old {
            self.drop_buffer(buffer);
        }
        // The one that has been back the longest: the card may be reading the
        // last one yet.
        let count = self.buffers.len();
        let free = (1..=count).map(|n| (self.now + n) % count).find(|n| !self.buffers[*n].memory.out.load(Ordering::Acquire));
        self.now = match free {
            Some(n) => n,
            None if count < MOST => {
                let buffer = self.buffer(w, h)?;
                self.buffers.push(buffer);
                count
            }
            None => return Err("GTK gives no buffer back".into()),
        };
        Ok(())
    }

    /// Draw on it from here on.
    pub(super) fn attach(&self) {
        let Some(buffer) = self.buffers.get(self.now) else { return };
        // SAFETY: plain calls on the current context.
        unsafe {
            self.gl.raw.bind_framebuffer(glow::FRAMEBUFFER, Some(buffer.frame));
            self.gl.raw.viewport(0, 0, buffer.size.0, buffer.size.1);
            self.gl.raw.disable(glow::DEPTH_TEST);
        }
    }

    /// What was drawn, for GTK to read once the card is done with it.
    pub(super) fn hand_over(&mut self, display: &gdk::Display) -> Result<gdk::Texture, String> {
        let buffer = self.buffers.get(self.now).ok_or("nothing was drawn")?;
        self.fence(&buffer.memory)?;
        let memory = buffer.memory.clone();
        let raw = memory.buffer;
        memory.out.store(true, Ordering::Release);
        // SAFETY: the buffer and its descriptor live in `memory`, which goes
        // with what is called when GTK is done with it.
        let texture = unsafe {
            let builder = gdk::DmabufTextureBuilder::new();
            builder.set_display(display);
            builder.set_width(buffer.size.0 as u32);
            builder.set_height(buffer.size.1 as u32);
            builder.set_fourcc(FORMAT);
            builder.set_modifier((self.gbm.modifier)(raw));
            builder.set_premultiplied(true);
            builder.set_n_planes(1);
            builder.set_fd(0, memory.fd.as_raw_fd());
            builder.set_offset(0, (self.gbm.offset)(raw, 0));
            builder.set_stride(0, (self.gbm.stride)(raw, 0));
            builder.build_with_release_func(move || memory.out.store(false, Ordering::Release))
        };
        texture.map_err(|e| e.to_string())
    }

    /// Have whoever reads the buffer wait for what was drawn on it.
    fn fence(&self, memory: &Memory) -> Result<(), String> {
        // SAFETY: plain calls on the current context and its display. The
        // descriptor is a new one, and closed when it is dropped.
        unsafe {
            let sync = (self.egl.create_sync)(self.egl.display, EGL_NATIVE_FENCE, [EGL_NONE].as_ptr());
            self.gl.raw.flush();
            let fence = if sync.is_null() { -1 } else { (self.egl.dup_fence)(self.egl.display, sync) };
            if !sync.is_null() {
                (self.egl.destroy_sync)(self.egl.display, sync);
            }
            if fence < 0 {
                return Err("there is no fence to wait at".into());
            }
            let fence = OwnedFd::from_raw_fd(fence);
            // A kernel before 6.0 does not know this. There the driver has
            // told it already.
            let what = [SYNC_WRITE as c_int, fence.as_raw_fd()];
            libc::ioctl(memory.fd.as_raw_fd(), IMPORT_SYNC_FILE as _, what.as_ptr());
        }
        Ok(())
    }

    fn buffer(&self, w: i32, h: i32) -> Result<Buffer, String> {
        let gbm = &self.gbm;
        // SAFETY: the calls are as gbm.h and the extensions have them, on the
        // current context; what they return is looked at before it is used.
        unsafe {
            let raw = (gbm.create)(gbm.device, w as u32, h as u32, FORMAT, self.layouts.as_ptr(), self.layouts.len() as u32, GBM_USE_RENDERING);
            if raw.is_null() {
                return Err(format!("no buffer of {w}x{h}"));
            }
            let fd = (gbm.fd)(raw);
            if fd < 0 {
                (gbm.destroy)(raw);
                return Err("the buffer has no descriptor".into());
            }
            let memory = Arc::new(Memory { gbm: gbm.clone(), buffer: raw, fd: OwnedFd::from_raw_fd(fd), out: AtomicBool::new(false) });
            let modifier = (gbm.modifier)(raw);
            let how = [
                [EGL_WIDTH, w],
                [EGL_HEIGHT, h],
                [EGL_FOURCC, FORMAT as c_int],
                [EGL_PLANE_FD, fd],
                [EGL_PLANE_OFFSET, (gbm.offset)(raw, 0) as c_int],
                [EGL_PLANE_PITCH, (gbm.stride)(raw, 0) as c_int],
                [EGL_PLANE_MODIFIER_LOW, modifier as u32 as c_int],
                [EGL_PLANE_MODIFIER_HIGH, (modifier >> 32) as u32 as c_int],
                [EGL_NONE, EGL_NONE],
            ];
            let image = (self.egl.create_image)(self.egl.display, std::ptr::null_mut(), EGL_LINUX_DMA_BUF, std::ptr::null_mut(), how.as_ptr().cast());
            if image.is_null() {
                return Err(format!("OpenGL does not take a buffer laid out as {modifier:#x}"));
            }
            let gl = &self.gl.raw;
            let (texture, frame) = (gl.create_texture()?, gl.create_framebuffer()?);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            (self.egl.texture_of)(glow::TEXTURE_2D, image);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(frame));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
            let whole = gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
            let buffer = Buffer { memory, size: (w, h), image, texture, frame };
            if !whole {
                self.drop_buffer(buffer);
                return Err(format!("OpenGL does not draw on a buffer laid out as {modifier:#x}"));
            }
            if self.buffers.is_empty() {
                tracing::debug!(target: "hylki::holo", "GTK reads the frames of {w}x{h} as they are, laid out as {modifier:#x}");
            }
            Ok(buffer)
        }
    }

    fn drop_buffer(&self, buffer: Buffer) {
        // SAFETY: they were made in `buffer`, on this context.
        unsafe {
            self.gl.raw.delete_framebuffer(buffer.frame);
            self.gl.raw.delete_texture(buffer.texture);
            (self.egl.destroy_image)(self.egl.display, buffer.image);
        }
    }

    /// With the area's context current.
    pub(super) fn close(mut self) {
        for buffer in std::mem::take(&mut self.buffers) {
            self.drop_buffer(buffer);
        }
    }
}

/// Where the card is that `display` draws with.
///
/// # Safety
/// `display` has to be an EGL display that is set up.
unsafe fn node_of(gl: &Gl, display: Ptr) -> Result<OwnedFd, String> {
    // SAFETY: the types are those of the EGL registry; `display` is as the
    // caller has it, and the string lives as long as the library.
    let path = unsafe {
        let attribute: unsafe extern "C" fn(Ptr, c_int, *mut isize) -> u32 = named(gl, c"eglQueryDisplayAttribEXT")?;
        let text: unsafe extern "C" fn(Ptr, c_int) -> *const c_char = named(gl, c"eglQueryDeviceStringEXT")?;
        let mut device = 0;
        if attribute(display, EGL_DEVICE, &mut device) == 0 {
            return Err("the card has no name".into());
        }
        let path = text(device as Ptr, EGL_RENDER_NODE);
        if path.is_null() {
            return Err("the card has no render node".into());
        }
        CStr::from_ptr(path).to_string_lossy().into_owned()
    };
    std::fs::File::options().read(true).write(true).open(&path).map(OwnedFd::from).map_err(|e| format!("{path}: {e}"))
}

/// The layouts OpenGL can draw on.
///
/// # Safety
/// As with `node_of`.
unsafe fn layouts_of(gl: &Gl, display: Ptr) -> Result<Vec<u64>, String> {
    // SAFETY: the type is that of the EGL registry, and the room there is for
    // the answers is the one it is told of.
    unsafe {
        let query: unsafe extern "C" fn(Ptr, c_int, c_int, *mut u64, *mut u32, *mut c_int) -> u32 = named(gl, c"eglQueryDmaBufModifiersEXT")?;
        let mut count = 0;
        if query(display, FORMAT as c_int, 0, std::ptr::null_mut(), std::ptr::null_mut(), &mut count) == 0 {
            return Err("OpenGL does not say what layouts it knows".into());
        }
        let (mut all, mut only_read) = (vec![0u64; count as usize], vec![0u32; count as usize]);
        if query(display, FORMAT as c_int, count, all.as_mut_ptr(), only_read.as_mut_ptr(), &mut count) == 0 {
            return Err("OpenGL does not say what layouts it knows".into());
        }
        Ok(all.into_iter().zip(only_read).take(count as usize).filter(|(_, read)| *read == 0).map(|(m, _)| m).collect())
    }
}

impl Gbm {
    fn open(node: OwnedFd) -> Result<Self, String> {
        // SAFETY: the library is opened by its stable name, and the types are
        // those of gbm.h; it stays open for as long as they are called.
        unsafe {
            let library = libloading::Library::new("libgbm.so.1").map_err(|e| e.to_string())?;
            macro_rules! find {
                ($name:literal) => {
                    *library.get($name).map_err(|e| e.to_string())?
                };
            }
            let open: unsafe extern "C" fn(c_int) -> Ptr = find!(b"gbm_create_device\0");
            let mut gbm = Self {
                device: std::ptr::null_mut(),
                create: find!(b"gbm_bo_create_with_modifiers2\0"),
                destroy: find!(b"gbm_bo_destroy\0"),
                modifier: find!(b"gbm_bo_get_modifier\0"),
                fd: find!(b"gbm_bo_get_fd\0"),
                stride: find!(b"gbm_bo_get_stride_for_plane\0"),
                offset: find!(b"gbm_bo_get_offset\0"),
                destroy_device: find!(b"gbm_device_destroy\0"),
                _node: node,
                _library: library,
            };
            gbm.device = open(gbm._node.as_raw_fd());
            if gbm.device.is_null() {
                // There is nothing to close.
                std::mem::forget(gbm);
                return Err("the card hands out no memory".into());
            }
            Ok(gbm)
        }
    }

    /// In how many parts a picture laid out like that is. One of several has
    /// to be put together before it can be read.
    fn planes(&self, modifier: u64) -> c_int {
        // SAFETY: as in `open`.
        unsafe {
            let count: Result<libloading::Symbol<unsafe extern "C" fn(Ptr, u32, u64) -> c_int>, _> = self._library.get(b"gbm_device_get_format_modifier_plane_count\0");
            count.map_or(0, |count| count(self.device, FORMAT, modifier))
        }
    }
}
