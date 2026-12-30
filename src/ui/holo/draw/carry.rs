//! Large pictures on their way to the card. GTK draws them on the card, but
//! gives them out only by way of the computer's memory, on the thread that
//! everything else runs on: a page takes about ten thousandths of a second and
//! a 4K window forty, in which no frame is shown. So they go over in strips,
//! one with each frame, and are put up once all of them are there.

use gtk::prelude::*;
use gtk::{gdk, glib, graphene, gsk};

use super::{turn_leaf, Painter};
use crate::ui::holo::gl::Picture;
use crate::ui::holo::page::Drawing;
use crate::ui::holo::scene::Key;
use crate::ui::holo::HoloStage;

/// How many pixels a strip has. GTK waits for the card with every one, which
/// takes two thousandths of a second however few they are, and as long again
/// for a million of them.
const STRIP: i32 = 1_000_000;
/// The window is waited for, and little else moves meanwhile.
const STILL_STRIP: i32 = 2 * STRIP;

/// How a page comes onto its sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::holo) enum Lay {
    /// With the next frame, however long that takes: the live one goes with it.
    Now,
    /// When it is there.
    Soon,
    /// When it is there, and over the last one.
    Fade,
}

/// What a picture is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui::holo) enum What {
    /// The window as it stood, and its size in window pixels.
    Still((f32, f32)),
    /// `key`'s page, and whether it fades in.
    Page(Key, bool),
}

struct Parcel {
    what: What,
    drawing: Drawing,
    picture: Picture,
    /// How many of its rows are there.
    rows: i32,
}

/// All that are on their way, in their order.
#[derive(Default)]
pub(super) struct Parcels(Vec<Parcel>);

/// The next strip to go: of which drawing, and its first row and how many.
type Strip = (Drawing, i32, i32);

/// The rows of the strip that begins at `first`.
fn rows(most: i32, width: i32, height: i32, first: i32) -> i32 {
    // Not a few that are left over for another frame.
    let rows = (most / width.max(1)).max(16);
    if height - first <= rows + rows / 4 { height - first } else { rows }
}

/// The pixels of a strip, in `into`, and how many bytes apart its rows are.
fn pixels(renderer: &gsk::Renderer, (drawing, first, rows): &Strip, into: &mut Vec<u8>) -> usize {
    let view = &drawing.view;
    let part = graphene::Rect::new(view.x(), view.y() + *first as f32, view.width(), *rows as f32);
    let part = renderer.render_texture(&drawing.node, Some(&part));
    let stride = part.width() as usize * 4;
    let bytes = stride * part.height() as usize;
    into.clear();
    into.reserve(bytes);
    let mut download = gdk::TextureDownloader::new(&part);
    download.set_format(gdk::MemoryFormat::R8g8b8a8Premultiplied);
    // SAFETY: there is room for all of its rows, each right after the last,
    // and every byte of them is written.
    unsafe {
        gdk::ffi::gdk_texture_downloader_download_into(glib::translate::ToGlibPtr::to_glib_none(&download).0, into.as_mut_ptr(), stride);
        into.set_len(bytes);
    }
    stride
}

impl Painter {
    /// Have `drawing` brought over.
    pub(in crate::ui::holo) fn send(&mut self, what: What, drawing: Drawing) -> Result<(), String> {
        if let What::Page(key, _) = what {
            self.call_back(key);
        }
        let picture = self.gl.blank(drawing.view.width() as i32, drawing.view.height() as i32)?;
        // Somebody waits for the window.
        let at = if matches!(what, What::Still(_)) { 0 } else { self.parcels.0.len() };
        self.parcels.0.insert(at, Parcel { what, drawing, picture, rows: 0 });
        Ok(())
    }

    /// A page that is to be put up at once: what is still coming for it is out
    /// of date.
    pub(super) fn call_back(&mut self, key: Key) {
        self.leave_out(|what| !matches!(what, What::Page(k, _) if k == key));
    }

    /// Give up those that are not to `stay`.
    pub(super) fn leave_out(&mut self, stay: impl Fn(What) -> bool) {
        for parcel in self.parcels.0.extract_if(.., |p| !stay(p.what)) {
            self.gl.drop_picture(parcel.picture);
        }
    }

    pub(super) fn awaits(&self, key: Key) -> bool {
        self.parcels.0.iter().any(|p| matches!(p.what, What::Page(k, _) if k == key))
    }

    pub(in crate::ui::holo) fn awaits_still(&self) -> bool {
        self.parcels.0.iter().any(|p| matches!(p.what, What::Still(_)))
    }

    /// Whether anything is on its way.
    pub(in crate::ui::holo) fn is_sent(&self) -> bool {
        !self.parcels.0.is_empty()
    }

    fn next_strip(&self) -> Option<Strip> {
        let parcel = self.parcels.0.first()?;
        let (w, h) = (parcel.picture.width, parcel.picture.height);
        let most = if matches!(parcel.what, What::Still(_)) { STILL_STRIP } else { STRIP };
        Some((parcel.drawing.clone(), parcel.rows, rows(most, w, h, parcel.rows)))
    }

    /// The strip that was next is there. Whether that was the last of its
    /// picture, which is put up then.
    fn take_strip(&mut self, count: i32, bytes: &[u8], stride: usize) -> bool {
        let Some(parcel) = self.parcels.0.first_mut() else { return false };
        self.gl.fill(&parcel.picture, parcel.rows, count, bytes, stride);
        parcel.rows += count;
        if parcel.rows < parcel.picture.height {
            return false;
        }
        let parcel = self.parcels.0.remove(0);
        self.gl.finish_picture(&parcel.picture);
        self.put_up(parcel.what, parcel.picture);
        true
    }

    fn put_up(&mut self, what: What, picture: Picture) {
        match what {
            What::Still(size) => {
                if let Some((old, _)) = self.still.replace((picture, size)) {
                    self.gl.drop_picture(old);
                }
            }
            What::Page(key, fade) => turn_leaf(&self.gl, &mut self.pages, key, picture, fade),
        }
    }
}

/// What came of a frame's strip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui::holo) struct Carried {
    /// A picture was put up.
    pub(in crate::ui::holo) up: bool,
    /// There is more to come.
    pub(in crate::ui::holo) more: bool,
}

impl HoloStage {
    /// Bring the next strip over, if there is one.
    pub(in crate::ui::holo) fn carry(&self) -> Carried {
        let mut scratch = self.0.scratch.borrow_mut();
        let renderer = self.0.stage.native().and_then(|n| n.renderer());
        let (Some(renderer), Some(strip)) = (renderer, self.with_painter(|p| p.next_strip()).flatten()) else {
            return Carried::default();
        };
        let stride = pixels(&renderer, &strip, &mut scratch);
        // GTK may have made another context current for that.
        let carried = self.with_painter(|p| {
            let up = p.take_strip(strip.2, &scratch, stride);
            Carried { up, more: p.is_sent() }
        });
        let carried = carried.unwrap_or_default();
        if !carried.more {
            *scratch = Vec::new();
        }
        carried
    }

    /// Bring the window's picture over, and then go on with `then`, if the
    /// stage is still as it is now. It is told whether the picture is there.
    pub(in crate::ui::holo) fn carry_still(&self, still: Option<Drawing>, then: impl FnOnce(&Self, bool) + 'static) {
        let inner = &self.0;
        let size = (inner.panes.width() as f32, inner.panes.height() as f32);
        match still.and_then(|still| self.with_painter(|p| p.send(What::Still(size), still))) {
            Some(Ok(())) => {}
            Some(Err(why)) => return self.fail(why),
            None => return then(self, false),
        }
        let (state, entered) = (inner.state.get(), inner.entered.get());
        let then = std::cell::Cell::new(Some(then));
        let this = self.clone();
        inner.stage.add_tick_callback(move |_, _| {
            let inner = &this.0;
            if (inner.state.get(), inner.entered.get()) != (state, entered) {
                return glib::ControlFlow::Break;
            }
            this.carry();
            if this.with_painter(|p| p.awaits_still()).unwrap_or(false) {
                return glib::ControlFlow::Continue;
            }
            if let Some(then) = then.take() {
                then(&this, true);
            }
            glib::ControlFlow::Break
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strips_make_up_the_picture() {
        for (w, h) in [(3840, 2160), (860, 1892), (1, 5), (900_000, 40), (1, 900_000)] {
            let (mut first, mut count) = (0, 0);
            while first < h {
                let n = rows(STRIP, w, h, first);
                assert!(n > 0 && first + n <= h);
                first += n;
                count += 1;
            }
            assert_eq!(first, h);
            assert!(i64::from(count) <= i64::from(w) * i64::from(h) / i64::from(STRIP) * 2 + 1, "{w}x{h}: {count}");
        }
    }
}
