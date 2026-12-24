//! Where the stack stands: the plain dark, the stars, or one of the live
//! scenes, with the light and the color of the air there.

use gtk::glib;

use crate::config::{HoloSettings, HoloTheme};

use super::gl::{Gl, Program, Uniforms};
use super::live::{Built, Moment, Site, World};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Place {
    /// Nothing behind the sheets.
    #[default]
    Plain,
    Space,
    Bliss,
    Vacation,
    Lodge,
    Aurora,
    Snowfall,
    Vaporwave,
    Rain,
    Forest,
    Harbor,
    Reef,
    Starship,
}

impl Place {
    pub(super) fn of(settings: &HoloSettings) -> Self {
        match settings.theme {
            _ if !settings.background => Place::Plain,
            HoloTheme::Space => Place::Space,
            HoloTheme::Bliss => Place::Bliss,
            HoloTheme::Vacation => Place::Vacation,
            HoloTheme::Lodge => Place::Lodge,
            HoloTheme::Aurora => Place::Aurora,
            HoloTheme::Snowfall => Place::Snowfall,
            HoloTheme::Vaporwave => Place::Vaporwave,
            HoloTheme::Rain => Place::Rain,
            HoloTheme::Forest => Place::Forest,
            HoloTheme::Harbor => Place::Harbor,
            HoloTheme::Reef => Place::Reef,
            HoloTheme::Starship => Place::Starship,
        }
    }

    /// What a sheet far off fades into.
    pub(super) fn air(self) -> [f32; 3] {
        match self {
            Place::Plain | Place::Space => [0.030, 0.034, 0.052],
            Place::Bliss => [0.50, 0.68, 0.90],
            Place::Vacation => [0.72, 0.40, 0.44],
            Place::Lodge => [0.30, 0.15, 0.07],
            Place::Aurora => [0.10, 0.24, 0.30],
            Place::Snowfall => [0.66, 0.72, 0.82],
            Place::Vaporwave => [0.60, 0.26, 0.68],
            Place::Rain => [0.40, 0.54, 0.66],
            Place::Forest => [0.45, 0.62, 0.48],
            Place::Harbor => [0.16, 0.12, 0.24],
            Place::Reef => [0.10, 0.55, 0.70],
            Place::Starship => [0.24, 0.28, 0.42],
        }
    }

    /// Whether what lies over it needs a ground of its own to stand out.
    pub(super) fn busy(self) -> bool {
        !matches!(self, Place::Plain | Place::Space)
    }

    /// Whether anything in it moves by itself.
    pub(super) fn lives(self) -> bool {
        self != Place::Plain
    }

    /// The scene it is, if it is one.
    fn site(self) -> Option<Site> {
        match self {
            Place::Plain | Place::Space => None,
            Place::Bliss => Some(Site::Meadow),
            Place::Vacation => Some(Site::Lagoon),
            Place::Lodge => Some(Site::Lodge),
            Place::Aurora => Some(Site::Aurora),
            Place::Snowfall => Some(Site::Snowfall),
            Place::Vaporwave => Some(Site::Vaporwave),
            Place::Rain => Some(Site::Rain),
            Place::Forest => Some(Site::Forest),
            Place::Harbor => Some(Site::Harbor),
            Place::Reef => Some(Site::Reef),
            Place::Starship => Some(Site::Starship),
        }
    }

    /// Put together what it is built of, off the main thread, and hand it
    /// over there.
    pub(super) fn build(self, done: impl FnOnce(Option<Built>) + 'static) {
        let job = self.site().map(|site| gtk::gio::spawn_blocking(move || site.build()));
        glib::spawn_future_local(async move {
            match job {
                None => done(None),
                Some(job) => {
                    if let Ok(built) = job.await {
                        done(Some(built));
                    }
                }
            }
        });
    }
}

/// A place on the card.
pub(super) struct Room {
    pub(super) place: Place,
    pub(super) program: Program,
    world: Option<World>,
    ready: bool,
}

impl Room {
    pub(super) fn new(gl: &Gl, place: Place, built: Option<&Built>) -> Result<Self, String> {
        let world = match (place.site(), built) {
            (None, _) => None,
            (Some(_), Some(built)) => Some(World::new(gl, built)?),
            (Some(_), None) => return Err("there is nothing to build it of".into()),
        };
        let source = if world.is_some() { include_str!("live.frag") } else { include_str!("room.frag") };
        Ok(Self { place, program: gl.program(include_str!("full.vert"), source)?, ready: world.is_none(), world })
    }

    /// Get the next part of it ready, which takes a moment: they come a
    /// frame apart. Whether that was the last.
    pub(super) fn ready_next(&mut self, gl: &Gl, moment: Moment) -> Result<bool, String> {
        if let Some(world) = self.world.as_mut().filter(|_| !self.ready) {
            self.ready = world.ready_next(gl, moment)?;
        }
        Ok(self.ready)
    }

    /// See to it that there is a picture of it for `moment`.
    pub(super) fn take(&mut self, gl: &Gl, moment: Moment) -> Result<(), String> {
        self.world.as_mut().map_or(Ok(()), |world| world.take(gl, moment))
    }

    pub(super) fn show(&self, u: &Uniforms) {
        if let Some(world) = &self.world {
            world.show(u);
        }
    }

    pub(super) fn close(self, gl: &Gl) {
        if let Some(world) = self.world {
            world.close(gl);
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
}
