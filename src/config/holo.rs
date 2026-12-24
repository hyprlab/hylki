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
    Bliss,
    /// A lagoon at sunset.
    Vacation,
    /// A log cabin with a fire on the hearth.
    Lodge,
    /// Northern lights over a fjord.
    Aurora,
    /// Snow coming down among the firs.
    Snowfall,
    /// A grid, a low sun and marble columns.
    Vaporwave,
    /// Drops on the glass, and mountains in the mist beyond it.
    Rain,
    /// Broad leaves over a brook, in the rain.
    Forest,
    /// The towers across the water at night.
    Harbor,
    /// Under the sea, with what swims there.
    Reef,
    /// A room of glass at the nose of a ship, going fast.
    Starship,
}

impl HoloTheme {
    pub(crate) const ALL: [HoloTheme; 12] = [
        HoloTheme::Space,
        HoloTheme::Bliss,
        HoloTheme::Vacation,
        HoloTheme::Lodge,
        HoloTheme::Aurora,
        HoloTheme::Snowfall,
        HoloTheme::Vaporwave,
        HoloTheme::Rain,
        HoloTheme::Forest,
        HoloTheme::Harbor,
        HoloTheme::Reef,
        HoloTheme::Starship,
    ];

    /// Its name, for `i18n()`.
    pub(crate) fn label(self) -> &'static str {
        match self {
            HoloTheme::Space => i18n_noop("Space"),
            HoloTheme::Bliss => i18n_noop("Bliss"),
            HoloTheme::Vacation => i18n_noop("Vacation"),
            HoloTheme::Lodge => i18n_noop("Ski Lodge"),
            HoloTheme::Aurora => i18n_noop("Aurora"),
            HoloTheme::Snowfall => i18n_noop("Winter Woods"),
            HoloTheme::Vaporwave => i18n_noop("Vaporwave"),
            HoloTheme::Rain => i18n_noop("Rainy Window"),
            HoloTheme::Forest => i18n_noop("Rainforest"),
            HoloTheme::Harbor => i18n_noop("Hong Kong"),
            HoloTheme::Reef => i18n_noop("Coral Reef"),
            HoloTheme::Starship => i18n_noop("Starship Lounge"),
        }
    }
}

/// Settings → Holo Mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct HoloSettings {
    #[serde(default)]
    pub(crate) theme: HoloTheme,
    /// The theme shows behind the messages; off, it is plain and still there.
    #[serde(default = "default_on")]
    pub(crate) background: bool,
}

impl Default for HoloSettings {
    fn default() -> Self {
        Self { theme: HoloTheme::default(), background: true }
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
