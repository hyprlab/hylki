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
}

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

    /// The scene it is, if it is one.
    fn site(self) -> Option<Site> {
        match self {
            Place::Plain | Place::Space => None,
            Place::Bliss => Some(Site::Meadow),
            Place::Vacation => Some(Site::Lagoon),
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
            assert_eq!(Place::of(&HoloSettings { theme, background: false, dark: None }), Place::Plain);
            assert_ne!(Place::of(&HoloSettings { theme, background: true, dark: None }), Place::Plain);
        }
    }
}
