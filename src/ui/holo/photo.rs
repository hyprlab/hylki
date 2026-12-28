//! Pictures of the places, for a computer that cannot draw them itself: one
//! without a graphics card, or with one too slow for anything that moves.

use std::cell::OnceCell;

use gtk::prelude::*;
use gtk::{gdk, glib};

use super::gl::{Gl, Picture, Uniforms};
use super::live::Site;

/// The picture of `site`, taken of the scene itself. None of one that is in
/// no list.
fn file(site: Site) -> Option<&'static [u8]> {
    Some(match site {
        Site::Space => include_bytes!("../../../data/holo/space.jpg"),
        Site::Meadow | Site::FineMeadow | Site::UltraMeadow => include_bytes!("../../../data/holo/meadow.jpg"),
        Site::Bliss => return None,
        Site::Lagoon | Site::FineIsland | Site::UltraIsland => include_bytes!("../../../data/holo/island.jpg"),
        Site::Snowfall | Site::FineSnowfall | Site::UltraSnowfall => include_bytes!("../../../data/holo/snowfall.jpg"),
        Site::Vaporwave => include_bytes!("../../../data/holo/vaporwave.jpg"),
        Site::Rain => include_bytes!("../../../data/holo/rain.jpg"),
        Site::Forest | Site::FineForest | Site::UltraForest => include_bytes!("../../../data/holo/forest.jpg"),
        Site::Reef | Site::FineReef | Site::UltraReef => include_bytes!("../../../data/holo/reef.jpg"),
    })
}

/// Takes a while, on the kind of computer that needs it.
pub(super) fn develop(site: Site) -> Option<gdk::Texture> {
    gdk::Texture::from_bytes(&glib::Bytes::from_static(file(site)?)).ok()
}

/// Whether the processor does what a graphics card would. Asked of a context
/// of its own the first time, before there is one to draw on: nothing needs
/// to be built for a scene then.
pub(super) fn is_all_there_is() -> bool {
    fn ask() -> Option<bool> {
        let context = gdk::Display::default()?.create_gl_context().ok()?;
        context.realize().ok()?;
        context.make_current();
        let software = Gl::load().ok().map(|gl| gl.software);
        gdk::GLContext::clear_current();
        software
    }
    thread_local! {
        static SOFTWARE: OnceCell<bool> = const { OnceCell::new() };
    }
    SOFTWARE.with(|s| {
        *s.get_or_init(|| {
            let software = ask().unwrap_or(false);
            if software {
                super::live::found_slow();
            }
            software
        })
    })
}

/// The part of a picture as wide and high as `picture` that fills a window
/// like `window`, from the middle of it: its corner and size in 0..1.
fn part(picture: (i32, i32), window: (i32, i32)) -> [f32; 4] {
    let shape = |(w, h): (i32, i32)| w.max(1) as f32 / h.max(1) as f32;
    let narrower = shape(window) / shape(picture);
    let (w, h) = (narrower.min(1.0), (1.0 / narrower).min(1.0));
    [(1.0 - w) / 2.0, (1.0 - h) / 2.0, w, h]
}

/// One of them on the card.
pub(super) struct Photo(Picture);

impl Photo {
    pub(super) fn new(gl: &Gl, texture: &gdk::Texture) -> Result<Self, String> {
        gl.upload(texture).map(Self)
    }

    /// Hand it to the program that shows it in a window of this size.
    pub(super) fn show(&self, u: &Uniforms, window: (i32, i32)) {
        let [x, y, w, h] = part((self.0.width, self.0.height), window);
        // Its first row is the top one, a scene's the lowest.
        u.picture("uScene", 0, Some(&self.0)).v4("uCut", [x, y + h, w, -h]);
    }

    pub(super) fn close(self, gl: &Gl) {
        gl.drop_picture(self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_fills_a_window_of_any_shape_undistorted() {
        let full_hd = (1920, 1080);
        assert_eq!(part(full_hd, (3840, 2160)), [0.0, 0.0, 1.0, 1.0]);
        for window in [(1920, 1080), (1400, 900), (3440, 1440), (360, 720), (1, 1)] {
            let [x, y, w, h] = part(full_hd, window);
            assert!(w.max(h) > 0.999 && x >= 0.0 && y >= 0.0 && x + w < 1.001 && y + h < 1.001, "{window:?}");
            let shape = w * 1920.0 / (h * 1080.0);
            assert!((shape - window.0 as f32 / window.1 as f32).abs() < 0.01, "{window:?}");
        }
    }

    #[test]
    fn there_is_one_of_every_place_but_the_one_in_no_list() {
        use Site as S;
        for site in [S::Space, S::Meadow, S::Lagoon, S::Snowfall, S::Vaporwave, S::Rain, S::Forest, S::Reef] {
            let texture = develop(site).unwrap_or_else(|| panic!("{site:?}"));
            assert_eq!((texture.width(), texture.height()), (1920, 1080), "{site:?}");
        }
        assert!(develop(Site::Bliss).is_none());
    }
}
