//! Where the stack stands: the plain dark or one of the live scenes, with the light and the color of the air there.

use gtk::{gdk, glib};

use crate::config::{HoloQuality, HoloSettings, HoloTheme};

use super::gl::{Gl, Program, Uniforms};
use super::live::{Built, Moment, Pace, Site, World};
use super::photo::{self, Photo};

/// What a place is made of, on its way to the card.
pub(super) enum Made {
    Scene(Built),
    Photo(gdk::Texture),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Place {
    /// Nothing behind the sheets.
    #[default]
    Plain,
    Space,
    Meadow,
    /// The same meadow blade by blade, for High and, on all but a slow card,
    /// Automatic.
    FineMeadow,
    /// And with the light followed on its way.
    UltraMeadow,
    Bliss,
    /// The island, with real waves in the finer two.
    Island,
    FineIsland,
    UltraIsland,
    /// The winter wood in the same way.
    Snowfall,
    FineSnowfall,
    UltraSnowfall,
    Vaporwave,
    Rain,
    Forest,
    /// The forest, and what it is besides, in the same way.
    FineForest,
    UltraForest,
    /// And the reef.
    Reef,
    FineReef,
    UltraReef,
}

impl Place {
    pub(super) fn of(settings: &HoloSettings) -> Self {
        match settings.theme {
            HoloTheme::Space => Place::Space,
            HoloTheme::Meadow if settings.quality == HoloQuality::Ultra => Place::UltraMeadow,
            HoloTheme::Meadow if settings.quality == HoloQuality::Medium => Place::Meadow,
            HoloTheme::Meadow => Place::FineMeadow,
            HoloTheme::Bliss => Place::Bliss,
            HoloTheme::Island if settings.quality == HoloQuality::Ultra => Place::UltraIsland,
            HoloTheme::Island if settings.quality == HoloQuality::Medium => Place::Island,
            HoloTheme::Island => Place::FineIsland,
            HoloTheme::Snowfall if settings.quality == HoloQuality::Ultra => Place::UltraSnowfall,
            HoloTheme::Snowfall if settings.quality == HoloQuality::Medium => Place::Snowfall,
            HoloTheme::Snowfall => Place::FineSnowfall,
            HoloTheme::Vaporwave => Place::Vaporwave,
            HoloTheme::Rain => Place::Rain,
            HoloTheme::Forest if settings.quality == HoloQuality::Ultra => Place::UltraForest,
            HoloTheme::Forest if settings.quality == HoloQuality::Medium => Place::Forest,
            HoloTheme::Forest => Place::FineForest,
            HoloTheme::Reef if settings.quality == HoloQuality::Ultra => Place::UltraReef,
            HoloTheme::Reef if settings.quality == HoloQuality::Medium => Place::Reef,
            HoloTheme::Reef => Place::FineReef,
        }
    }

    /// The same on a card too slow for High.
    pub(super) fn lighter(self) -> Self {
        match self {
            Place::FineMeadow => Place::Meadow,
            Place::FineIsland => Place::Island,
            Place::FineSnowfall => Place::Snowfall,
            Place::FineForest => Place::Forest,
            Place::FineReef => Place::Reef,
            _ => self,
        }
    }

    /// What a sheet far off fades into.
    pub(super) fn air(self) -> [f32; 3] {
        match self {
            Place::Plain => [0.030, 0.034, 0.052],
            Place::Space => [0.034, 0.032, 0.070],
            Place::Meadow | Place::FineMeadow | Place::UltraMeadow | Place::Bliss => [0.50, 0.68, 0.90],
            Place::Island | Place::FineIsland | Place::UltraIsland => [0.72, 0.40, 0.44],
            Place::Snowfall | Place::FineSnowfall | Place::UltraSnowfall => [0.66, 0.72, 0.82],
            Place::Vaporwave => [0.60, 0.26, 0.68],
            Place::Rain => [0.40, 0.54, 0.66],
            Place::Forest | Place::FineForest | Place::UltraForest => [0.45, 0.62, 0.48],
            Place::Reef | Place::FineReef | Place::UltraReef => [0.10, 0.55, 0.70],
        }
    }

    /// Whether there is anything in it, which moves by itself. What lies
    /// over that needs a ground of its own to stand out.
    pub(super) fn lives(self) -> bool {
        self != Place::Plain
    }

    /// The scene it is, if it is one.
    fn site(self) -> Option<Site> {
        match self {
            Place::Plain => None,
            Place::Space => Some(Site::Space),
            Place::Meadow => Some(Site::Meadow),
            Place::FineMeadow => Some(Site::FineMeadow),
            Place::UltraMeadow => Some(Site::UltraMeadow),
            Place::Bliss => Some(Site::Bliss),
            Place::Island => Some(Site::Lagoon),
            Place::FineIsland => Some(Site::FineIsland),
            Place::UltraIsland => Some(Site::UltraIsland),
            Place::Snowfall => Some(Site::Snowfall),
            Place::FineSnowfall => Some(Site::FineSnowfall),
            Place::UltraSnowfall => Some(Site::UltraSnowfall),
            Place::Vaporwave => Some(Site::Vaporwave),
            Place::Rain => Some(Site::Rain),
            Place::Forest => Some(Site::Forest),
            Place::FineForest => Some(Site::FineForest),
            Place::UltraForest => Some(Site::UltraForest),
            Place::Reef => Some(Site::Reef),
            Place::FineReef => Some(Site::FineReef),
            Place::UltraReef => Some(Site::UltraReef),
        }
    }

    /// Put together what it is made of, off the main thread, and hand it
    /// over there.
    pub(super) fn build(self, done: impl FnOnce(Option<Made>) + 'static) {
        let job = self.site().map(|site| {
            let photo = photo::is_all_there_is();
            gtk::gio::spawn_blocking(move || {
                // On a thread of its own, which can step back for good.
                let made = std::thread::spawn(move || {
                    super::live::step_back();
                    let photo = photo.then(|| photo::develop(site)).flatten();
                    photo.map_or_else(|| Made::Scene(site.fetch()), Made::Photo)
                });
                made.join().unwrap_or_else(|why| std::panic::resume_unwind(why))
            })
        });
        glib::spawn_future_local(async move {
            match job {
                None => done(None),
                Some(job) => {
                    if let Ok(made) = job.await {
                        done(Some(made));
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
    /// Shows in place of the scene where that would stand still.
    photo: Option<Photo>,
    /// It was asked for: there may be none.
    asked: bool,
    shows_photo: bool,
    /// The window it was last seen in.
    window: (i32, i32),
}

impl Room {
    pub(super) fn new(gl: &Gl, place: Place, made: Option<&Made>) -> Result<Self, String> {
        let (world, photo) = match (place.site(), made) {
            (None, _) => (None, None),
            (Some(_), Some(Made::Scene(built))) => (Some(World::new(gl, built)?), None),
            (Some(_), Some(Made::Photo(texture))) => (None, Some(Photo::new(gl, texture)?)),
            (Some(_), None) => return Err("there is nothing to build it of".into()),
        };
        let source = if place.site().is_some() { include_str!("live.frag") } else { include_str!("room.frag") };
        let program = gl.program(include_str!("full.vert"), source)?;
        Ok(Self { place, program, ready: world.is_none(), asked: world.is_none(), world, photo, shows_photo: false, window: (1, 1) })
    }

    /// Get the next part of it ready, which takes a moment: they come a
    /// frame apart. Whether that was the last.
    pub(super) fn ready_next(&mut self, gl: &Gl, moment: Moment) -> Result<bool, String> {
        if let Some(world) = self.world.as_mut().filter(|_| !self.ready) {
            self.ready = world.ready_next(gl, moment)?;
            if self.ready {
                self.hang_photo(gl, moment)?;
            }
        }
        Ok(self.ready)
    }

    /// The place it is now that it is ready: the card may have been too slow
    /// for the one asked for.
    pub(super) fn turned_out(&self) -> Place {
        if self.world.as_ref().is_some_and(World::is_lightened) { self.place.lighter() } else { self.place }
    }

    /// Whether nothing in it moves for want of a quicker card.
    pub(super) fn stands_still(&self, moment: Moment) -> bool {
        self.world.as_ref().map_or(self.photo.is_some(), |world| world.stands_still(moment))
    }

    /// How many pictures of it there are a second.
    pub(super) fn pace(&self, moment: Moment) -> Pace {
        self.world.as_ref().map_or(Pace::default(), |world| world.pace(moment))
    }

    /// Get the photo, if it is to show and is not there.
    fn hang_photo(&mut self, gl: &Gl, moment: Moment) -> Result<(), String> {
        if !self.asked && self.stands_still(moment) {
            self.asked = true;
            let texture = self.place.site().and_then(photo::develop);
            self.photo = texture.map(|t| Photo::new(gl, &t)).transpose()?;
        }
        Ok(())
    }

    /// See to it that there is a picture of it for `moment`.
    pub(super) fn take(&mut self, gl: &Gl, moment: Moment) -> Result<(), String> {
        self.window = moment.size;
        self.hang_photo(gl, moment)?;
        self.shows_photo = self.photo.is_some() && self.stands_still(moment);
        match &mut self.world {
            Some(world) if !self.shows_photo => world.take(gl, moment),
            _ => Ok(()),
        }
    }

    pub(super) fn show(&self, u: &Uniforms) {
        match (&self.photo, &self.world) {
            (Some(photo), _) if self.shows_photo => photo.show(u, self.window),
            (_, Some(world)) => world.show(u),
            _ => {}
        }
    }

    pub(super) fn close(self, gl: &Gl) {
        if let Some(world) = self.world {
            world.close(gl);
        }
        if let Some(photo) = self.photo {
            photo.close(gl);
        }
        gl.drop_program(self.program);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_has_a_place() {
        for theme in HoloTheme::ALL {
            assert_ne!(Place::of(&HoloSettings { theme, ..Default::default() }), Place::Plain);
        }
    }

    #[test]
    fn a_heavy_theme_has_a_lighter_place_which_is_that_of_medium() {
        for theme in HoloTheme::ALL {
            let of = |quality| Place::of(&HoloSettings { theme, quality, ..Default::default() });
            assert_eq!(of(HoloQuality::Auto).lighter(), of(HoloQuality::Medium));
            assert_eq!(of(HoloQuality::High) != of(HoloQuality::Medium), theme.is_heavy());
            assert_eq!(of(HoloQuality::High60), of(HoloQuality::High));
        }
    }
}
