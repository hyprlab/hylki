//! Holo Mode and holo.toml.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use super::{config_file, default_on, read_toml, save_plain_toml};
use crate::i18n::i18n_noop;

/// Where the messages of Holo Mode stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum HoloTheme {
    /// The dark, with stars and beams in the accounts' colors.
    #[default]
    Space,
    /// Green hills under a blue sky.
    /// `bliss` is what it was saved as at first.
    #[serde(alias = "bliss")]
    Meadow,
    /// What the Meadow was at first. Kept, but not offered: only
    /// `theme = "old-bliss"` in holo.toml brings it up.
    #[serde(rename = "old-bliss")]
    Bliss,
    /// A lagoon at sunset. `vacation` is what it was saved as at first.
    #[serde(alias = "vacation")]
    Island,
    /// Snow coming down among the firs.
    Snowfall,
    /// A grid, a low sun and marble columns. Kept, but no longer offered.
    Vaporwave,
    /// Drops on the glass, and mountains in the mist beyond it.
    Rain,
    /// Broad leaves over a brook, in the rain.
    Forest,
    /// Under the sea, with what swims there.
    Reef,
}

impl HoloTheme {
    /// The ones to pick from.
    pub(crate) const ALL: [HoloTheme; 7] = [
        HoloTheme::Space,
        HoloTheme::Meadow,
        HoloTheme::Island,
        HoloTheme::Snowfall,
        HoloTheme::Rain,
        HoloTheme::Forest,
        HoloTheme::Reef,
    ];

    /// Its name, for `i18n()`.
    pub(crate) fn label(self) -> &'static str {
        match self {
            HoloTheme::Space => i18n_noop("Space"),
            HoloTheme::Meadow => i18n_noop("Meadow"),
            HoloTheme::Bliss => "Bliss",
            HoloTheme::Island => i18n_noop("Lagoon"),
            HoloTheme::Snowfall => i18n_noop("Winter Woods"),
            HoloTheme::Vaporwave => "Vaporwave",
            HoloTheme::Rain => i18n_noop("Rainy Window"),
            HoloTheme::Forest => i18n_noop("Rainforest"),
            HoloTheme::Reef => i18n_noop("Coral Reef"),
        }
    }

    /// Whether it is far more work above Medium than the others are.
    pub(crate) fn is_heavy(self) -> bool {
        matches!(self, HoloTheme::Meadow | HoloTheme::Island | HoloTheme::Snowfall | HoloTheme::Forest | HoloTheme::Reef)
    }
}

/// How finely the place behind the messages is drawn. What stands in front of
/// it always has every pixel of the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum HoloResolution {
    /// As the graphics card can, up to 1080 lines.
    #[default]
    Auto,
    /// Every pixel of the screen.
    Native,
    #[serde(rename = "1440p")]
    P1440,
    #[serde(rename = "1080p")]
    P1080,
    #[serde(rename = "720p")]
    P720,
    #[serde(rename = "540p")]
    P540,
}

/// How much there is in the place behind the messages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum HoloQuality {
    /// High, or Medium on a card that is too slow for that.
    #[default]
    Auto,
    /// Also what was saved as one lower that there once was.
    #[serde(alias = "low")]
    Medium,
    /// At 30 pictures a second, which is easy on the card.
    High,
    /// The same at 60.
    #[serde(rename = "high-60")]
    High60,
    /// All there is, for a card with power to spare.
    Ultra,
}

/// How what is in the mode stands, as picked with the icons beside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct HoloView {
    /// In a list beside the open one, rather than in a stack behind it.
    pub(crate) list: bool,
    /// All of it side by side, over either.
    pub(crate) grid: bool,
}

/// Each view of the window has its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct HoloViews {
    pub(crate) mail: HoloView,
    pub(crate) contacts: HoloView,
    pub(crate) attachments: HoloView,
    pub(crate) calendar: HoloView,
}

impl Default for HoloViews {
    fn default() -> Self {
        let stack = HoloView::default();
        // Files are looked through rather than read.
        Self { mail: stack, contacts: stack, attachments: HoloView { grid: true, ..stack }, calendar: stack }
    }
}

/// Settings → Holo Mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct HoloSettings {
    /// Whether there is a Holo Mode at all: off, nothing in the window leads
    /// to it.
    #[serde(default = "default_on")]
    pub(crate) enabled: bool,
    #[serde(default)]
    pub(crate) theme: HoloTheme,
    #[serde(default)]
    pub(crate) resolution: HoloResolution,
    #[serde(default)]
    pub(crate) quality: HoloQuality,
    /// Ultra follows the light with the card's ray tracing units, if it has
    /// them.
    #[serde(default = "default_on")]
    pub(crate) ray_tracing: bool,
    /// Left alone for so many minutes, the messages and controls go and only
    /// the theme is there.
    #[serde(default)]
    pub(crate) relax: bool,
    #[serde(default = "default_relax_after")]
    pub(crate) relax_after: u32,
    /// The window is maximized as the mode comes on.
    #[serde(default)]
    pub(crate) maximize: bool,
    /// It has the size it had before again when the mode ends.
    #[serde(default)]
    pub(crate) restore_size: bool,
    /// Changed in the mode itself.
    #[serde(default)]
    pub(crate) views: HoloViews,
}

/// The fewest and the most minutes that can be set.
pub(crate) const RELAX_MINUTES: (u32, u32) = (1, 120);

fn default_relax_after() -> u32 {
    3
}

impl HoloSettings {
    pub(crate) fn relax_minutes(&self) -> u32 {
        self.relax_after.clamp(RELAX_MINUTES.0, RELAX_MINUTES.1)
    }
}

impl Default for HoloSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            theme: HoloTheme::default(),
            resolution: HoloResolution::default(),
            quality: HoloQuality::default(),
            ray_tracing: true,
            relax: false,
            relax_after: default_relax_after(),
            maximize: false,
            restore_size: false,
            views: HoloViews::default(),
        }
    }
}

fn holo_path() -> Option<PathBuf> {
    config_file("holo.toml")
}

pub(crate) fn load_holo() -> HoloSettings {
    read_toml::<HoloSettings>(holo_path()).unwrap_or_default()
}

pub(crate) fn save_holo(holo: &HoloSettings) {
    save_plain_toml(holo_path(), holo);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_saved_by_its_old_name_is_still_that_theme() {
        for (name, theme) in [("bliss", HoloTheme::Meadow), ("meadow", HoloTheme::Meadow), ("vacation", HoloTheme::Island), ("island", HoloTheme::Island)] {
            let holo: HoloSettings = toml::from_str(&format!("theme = \"{name}\"")).unwrap();
            assert_eq!(holo.theme, theme);
        }
        assert!(toml::to_string(&HoloSettings { theme: HoloTheme::Meadow, ..Default::default() }).unwrap().contains("\"meadow\""));
    }

    #[test]
    fn a_quality_that_is_no_more_is_the_one_nearest_to_it() {
        for (name, quality) in [("auto", HoloQuality::Auto), ("low", HoloQuality::Medium), ("medium", HoloQuality::Medium)] {
            let holo: HoloSettings = toml::from_str(&format!("theme = \"reef\"\nquality = \"{name}\"")).unwrap();
            assert_eq!((holo.theme, holo.quality), (HoloTheme::Reef, quality));
        }
    }

    #[test]
    fn both_kinds_of_high_are_saved_by_their_own_name() {
        for (name, quality) in [("high", HoloQuality::High), ("high-60", HoloQuality::High60)] {
            let holo = HoloSettings { quality, ..Default::default() };
            let text = toml::to_string(&holo).unwrap();
            assert!(text.contains(&format!("quality = \"{name}\"")), "{text}");
            assert_eq!(toml::from_str::<HoloSettings>(&text).unwrap(), holo);
        }
    }

    #[test]
    fn each_view_stands_as_it_was_left() {
        let mut holo = HoloSettings::default();
        assert!(holo.views.attachments.grid && !holo.views.mail.grid && !holo.views.calendar.grid);
        holo.views.attachments.grid = false;
        holo.views.mail.list = true;
        holo.views.calendar.grid = true;
        assert_eq!(toml::from_str::<HoloSettings>(&toml::to_string(&holo).unwrap()).unwrap(), holo);
        // What is not in the file is as it is at first.
        let some: HoloSettings = toml::from_str("[views.mail]\ngrid = true").unwrap();
        assert_eq!(some.views, HoloViews { mail: HoloView { grid: true, list: false }, ..Default::default() });
    }

    #[test]
    fn retired_themes_are_there_but_not_offered() {
        for (name, theme) in [("old-bliss", HoloTheme::Bliss), ("vaporwave", HoloTheme::Vaporwave)] {
            assert!(!HoloTheme::ALL.contains(&theme));
            let holo: HoloSettings = toml::from_str(&format!("theme = \"{name}\"")).unwrap();
            assert_eq!(holo.theme, theme);
            assert_eq!(toml::from_str::<HoloSettings>(&toml::to_string(&holo).unwrap()).unwrap(), holo);
        }
    }
}
