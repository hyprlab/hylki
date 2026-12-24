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
}

impl HoloTheme {
    pub(crate) const ALL: [HoloTheme; 3] = [HoloTheme::Space, HoloTheme::Bliss, HoloTheme::Vacation];

    /// Its name, for `i18n()`.
    pub(crate) fn label(self) -> &'static str {
        match self {
            HoloTheme::Space => i18n_noop("Space"),
            HoloTheme::Bliss => i18n_noop("Bliss"),
            HoloTheme::Vacation => i18n_noop("Vacation"),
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
    /// Its messages are dark, or light, whatever the app is. Not set, they
    /// go by the app.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) dark: Option<bool>,
}

impl Default for HoloSettings {
    fn default() -> Self {
        Self { theme: HoloTheme::default(), background: true, dark: None }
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
