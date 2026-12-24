//! Where the stack stands: the plain dark, the stars, or one of the places
//! painted on plates, with the light and the color of the air there.

use gtk::gdk;
use gtk::glib;

use crate::config::{HoloSettings, HoloTheme};

use super::gl::{Gl, Picture, Program, Uniforms, Wrap};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Place {
    /// Nothing behind the sheets.
    #[default]
    Plain,
    Space,
    Bliss,
    Vacation,
}

/// A picture a place is made of: what its shader calls it, the file, and how
/// it goes on past its edges.
struct Plate {
    name: &'static str,
    file: &'static [u8],
    wrap: Wrap,
}

macro_rules! plate {
    ($name:literal, $file:literal, $wrap:ident) => {
        Plate {
            name: $name,
            file: include_bytes!(concat!("../../../data/holo/", $file)),
            wrap: Wrap::$wrap,
        }
    };
}

static BLISS: [Plate; 4] = [
    plate!("uSky", "bliss-sky.jpg", Mirror),
    plate!("uLand", "bliss-land.jpg", Edge),
    plate!("uMaps", "bliss-matte.jpg", Edge),
    plate!("uFar", "bliss-far.png", Edge),
];
static VACATION: [Plate; 6] = [
    plate!("uSky", "vacation-sky.jpg", Mirror),
    plate!("uLand", "vacation-land.jpg", Edge),
    plate!("uMaps", "vacation-maps.jpg", Edge),
    plate!("uHeight", "vacation-height.png", Edge),
    plate!("uReef", "vacation-reef.jpg", Mirror),
    plate!("uWater", "water.jpg", Tile),
];

impl Place {
    pub(super) fn of(settings: &HoloSettings) -> Self {
        match settings.theme {
            _ if !settings.background => Place::Plain,
            HoloTheme::Space => Place::Space,
            HoloTheme::Bliss => Place::Bliss,
            HoloTheme::Vacation => Place::Vacation,
        }
    }

    /// What a sheet far off fades into.
    pub(super) fn air(self) -> [f32; 3] {
        match self {
            Place::Plain | Place::Space => [0.030, 0.034, 0.052],
            Place::Bliss => [0.50, 0.68, 0.90],
            Place::Vacation => [0.72, 0.40, 0.44],
        }
    }

    /// Whether what lies over it needs a ground of its own to stand out.
    pub(super) fn bright(self) -> bool {
        matches!(self, Place::Bliss | Place::Vacation)
    }

    /// Whether anything in it moves by itself.
    pub(super) fn lives(self) -> bool {
        self != Place::Plain
    }

    fn plates(self) -> &'static [Plate] {
        match self {
            Place::Plain | Place::Space => &[],
            Place::Bliss => &BLISS,
            Place::Vacation => &VACATION,
        }
    }

    /// Unpack its plates, off the main thread, and hand them over there.
    pub(super) fn unpack(self, done: impl FnOnce(Vec<gdk::Texture>) + 'static) {
        let jobs: Vec<_> = self
            .plates()
            .iter()
            .map(|plate| {
                let file = plate.file;
                gtk::gio::spawn_blocking(move || {
                    let picture = gdk::Texture::from_bytes(&glib::Bytes::from_static(file)).ok()?;
                    // GTK unpacks it when it is first read, which is here.
                    Some(Unpacked::of(&picture))
                })
            })
            .collect();
        glib::spawn_future_local(async move {
            let mut pictures = Vec::new();
            for job in jobs {
                match job.await {
                    Ok(Some(unpacked)) => pictures.push(unpacked.texture()),
                    _ => return,
                }
            }
            done(pictures);
        });
    }
}

/// The bytes of a picture, as the card takes them.
struct Unpacked {
    bytes: glib::Bytes,
    stride: usize,
    size: (i32, i32),
}

impl Unpacked {
    const FORMAT: gdk::MemoryFormat = gdk::MemoryFormat::R8g8b8a8Premultiplied;

    fn of(picture: &gdk::Texture) -> Self {
        use gtk::prelude::TextureExt;
        let mut download = gdk::TextureDownloader::new(picture);
        download.set_format(Self::FORMAT);
        let (bytes, stride) = download.download_bytes();
        Self { bytes, stride, size: (picture.width(), picture.height()) }
    }

    fn texture(&self) -> gdk::Texture {
        use gtk::prelude::Cast;
        gdk::MemoryTexture::new(self.size.0, self.size.1, Self::FORMAT, &self.bytes, self.stride).upcast()
    }
}

/// A place on the card.
pub(super) struct Room {
    pub(super) place: Place,
    pub(super) program: Program,
    pictures: Vec<Picture>,
}

impl Room {
    pub(super) fn build(gl: &Gl, place: Place) -> Result<Self, String> {
        let source = match place {
            Place::Plain | Place::Space => include_str!("room.frag"),
            Place::Bliss => concat!(include_str!("plate.glsl"), include_str!("bliss.frag")),
            Place::Vacation => concat!(include_str!("plate.glsl"), include_str!("vacation.frag")),
        };
        Ok(Self { place, program: gl.program(include_str!("full.vert"), source)?, pictures: Vec::new() })
    }

    /// Hang the next of its plates. Uploading one takes a moment, so they
    /// come a frame apart.
    pub(super) fn hang(&mut self, gl: &Gl, plates: &[gdk::Texture]) -> Result<(), String> {
        let next = self.pictures.len();
        if let (Some(plate), Some(picture)) = (self.place.plates().get(next), plates.get(next)) {
            self.pictures.push(gl.upload(picture, plate.wrap)?);
        }
        Ok(())
    }

    pub(super) fn ready(&self) -> bool {
        self.pictures.len() == self.place.plates().len()
    }

    pub(super) fn show(&self, u: &Uniforms) {
        for ((unit, plate), picture) in (0..).zip(self.place.plates()).zip(&self.pictures) {
            u.picture(plate.name, unit, Some(picture));
        }
    }

    pub(super) fn close(self, gl: &Gl) {
        for picture in self.pictures {
            gl.drop_picture(picture);
        }
        gl.drop_program(self.program);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_background_every_theme_is_plain() {
        for theme in HoloTheme::ALL {
            assert_eq!(Place::of(&HoloSettings { theme, background: false }), Place::Plain);
            assert_ne!(Place::of(&HoloSettings { theme, background: true }), Place::Plain);
        }
    }

    /// The shaders reckon with the shape the plates were rendered in.
    #[test]
    fn the_plates_are_there_and_sixteen_to_nine() {
        use gtk::prelude::TextureExt;
        for plate in BLISS.iter().chain(&VACATION) {
            let picture = gdk::Texture::from_bytes(&glib::Bytes::from_static(plate.file)).unwrap();
            let (w, h) = (picture.width(), picture.height());
            match plate.wrap {
                Wrap::Tile => assert_eq!(w, h),
                _ => assert_eq!(w * 9, h * 16, "{}", plate.name),
            }
        }
    }
}
