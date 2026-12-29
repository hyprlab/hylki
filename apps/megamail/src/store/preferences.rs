//! User preference persistence (`~/.config/megamail/prefs.json`).

use std::io::Read as _;
use std::path::Path;

use crate::store::types::{
    CustomThemeColors, Density, NamedTheme, ThemePreset, UiScale, UserPrefs, clamp_corner_radius,
};

const FILE: &str = "prefs.json";
const MAX_BYTES: u64 = 256 * 1024;

pub enum ThemeEdit<'a> {
    Mode(Option<bool>),
    Preset(ThemePreset),
    Density(Density),
    Scale(UiScale),
    Radius(u8),
    Custom(CustomThemeColors, u8),
    Save(&'a str, CustomThemeColors, u8),
    Apply(&'a str),
    Delete(&'a str),
}

impl ThemeEdit<'_> {
    pub fn apply(self, prefs: &mut UserPrefs) -> Result<(), String> {
        match self {
            Self::Mode(mode) => prefs.dark_mode = mode,
            Self::Preset(preset) => prefs.theme_preset = preset,
            Self::Density(density) => prefs.density = density,
            Self::Scale(scale) => prefs.ui_scale = scale,
            Self::Radius(radius) => prefs.corner_radius = clamp_corner_radius(radius),
            Self::Custom(colors, radius) => {
                prefs.custom_theme = colors;
                prefs.corner_radius = clamp_corner_radius(radius);
                prefs.theme_preset = ThemePreset::Custom;
            }
            Self::Save(name, colors, radius) => {
                let name = name.trim();
                if name.is_empty() {
                    return Err("Enter a theme name before saving.".into());
                }
                let contrast = crate::ui::tokens::validate_custom_theme(
                    &colors,
                    radius,
                    prefs.density,
                    prefs.ui_scale,
                );
                if !contrast.is_valid() {
                    return Err(contrast.summary());
                }
                let existing = prefs
                    .saved_themes
                    .iter()
                    .position(|t| t.name.eq_ignore_ascii_case(name));
                let id = match existing {
                    Some(i) => prefs.saved_themes[i].id.clone(),
                    None => unique_id(NamedTheme::slug_for_name(name), |id| {
                        prefs.saved_themes.iter().any(|t| t.id == id)
                    }),
                };
                let entry = NamedTheme::new(
                    id.clone(),
                    name.into(),
                    colors,
                    radius,
                    prefs.density,
                    prefs.ui_scale,
                );
                match existing {
                    Some(i) => prefs.saved_themes[i] = entry,
                    None => prefs.saved_themes.push(entry),
                }
                return ThemeEdit::Apply(&id).apply(prefs);
            }
            Self::Apply(id) => {
                let theme = prefs
                    .saved_themes
                    .iter()
                    .find(|t| t.id == id)
                    .ok_or("Theme no longer exists.")?;
                prefs.theme_preset = ThemePreset::Custom;
                prefs.custom_theme = theme.colors.clone();
                prefs.corner_radius = theme.corner_radius;
                prefs.density = theme.density;
                prefs.ui_scale = theme.ui_scale;
                prefs.active_theme_id = Some(theme.id.clone());
            }
            Self::Delete(id) => {
                let index = prefs
                    .saved_themes
                    .iter()
                    .position(|t| t.id == id)
                    .ok_or("Theme no longer exists.")?;
                prefs.saved_themes.remove(index);
            }
        }
        clear_stale_theme(prefs);
        Ok(())
    }
}

fn unique_id(base: String, taken: impl Fn(&str) -> bool) -> String {
    let mut id = base.clone();
    let mut suffix = 2;
    while taken(&id) {
        id = format!("{base}-{suffix}");
        suffix += 1;
    }
    id
}

fn clear_stale_theme(prefs: &mut UserPrefs) {
    if let Some(id) = prefs.active_theme_id.as_deref()
        && !prefs.saved_themes.iter().any(|t| {
            t.id == id
                && prefs.theme_preset == ThemePreset::Custom
                && t.colors == prefs.custom_theme
                && t.corner_radius == prefs.corner_radius
                && t.density == prefs.density
                && t.ui_scale == prefs.ui_scale
        })
    {
        prefs.active_theme_id = None;
    }
}

fn sanitize_theme_prefs(prefs: &mut UserPrefs) {
    prefs.corner_radius = clamp_corner_radius(prefs.corner_radius);
    prefs.saved_themes.retain(|t| !t.name.trim().is_empty());
    let mut seen_ids = std::collections::HashSet::new();
    for theme in &mut prefs.saved_themes {
        theme.version = theme.version.max(1);
        theme.name = theme.name.trim().to_owned();
        theme.corner_radius = clamp_corner_radius(theme.corner_radius);
        let base_id = if theme.id.trim().is_empty() {
            NamedTheme::slug_for_name(&theme.name)
        } else {
            theme.id.trim().to_owned()
        };
        theme.id = unique_id(base_id, |id| seen_ids.contains(id));
        seen_ids.insert(theme.id.clone());
    }
    clear_stale_theme(prefs);
}

pub fn load() -> UserPrefs {
    let Some(path) = megamail_core::config::config_base().map(|dir| dir.join(FILE)) else {
        return UserPrefs::default();
    };
    load_from(&path)
}

pub fn save(prefs: &UserPrefs) -> Result<(), String> {
    let dir = megamail_core::config::config_base()
        .ok_or_else(|| "Preferences directory is unavailable.".to_owned())?;
    save_to(&dir.join(FILE), prefs)
}

pub fn load_from(path: &Path) -> UserPrefs {
    let mut bytes = Vec::new();
    let ok = std::fs::File::open(path)
        .and_then(|file| file.take(MAX_BYTES).read_to_end(&mut bytes))
        .is_ok();
    if !ok {
        return UserPrefs::default();
    }
    let mut prefs: UserPrefs = serde_json::from_slice(&bytes).unwrap_or_default();
    sanitize_theme_prefs(&mut prefs);
    prefs
}

pub fn save_to(path: &Path, prefs: &UserPrefs) -> Result<(), String> {
    let json = serde_json::to_string_pretty(prefs)
        .map_err(|e| format!("Could not encode preferences: {e}"))?;
    if json.len() as u64 > MAX_BYTES {
        return Err("Preferences exceed 256 KiB. Shorten the name or remove a saved theme.".into());
    }
    megamail_core::config::write_private_file(path, &json)
        .map_err(|e| format!("Could not save preferences: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::types::{DEFAULT_CORNER_RADIUS, LayoutMode, MAX_CORNER_RADIUS, ReaderMode};

    #[test]
    fn prefs_round_trip_and_defaults() {
        let dir = std::env::temp_dir().join(format!("megamail-prefs-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(FILE);

        let defaults = load_from(&path);
        assert_eq!(defaults.layout, LayoutMode::Right);
        assert_eq!(defaults.reader_mode, ReaderMode::Original);
        assert_eq!(defaults.corner_radius, DEFAULT_CORNER_RADIUS);
        assert!(defaults.saved_themes.is_empty());
        assert_eq!(defaults.active_theme_id, None);
        assert!(defaults.auto_load_images);
        assert!(!defaults.show_sender_panel);

        let mut updated = defaults;
        updated.layout = LayoutMode::Below;
        updated.reader_mode = ReaderMode::Clean;
        updated.dark_mode = Some(true);
        updated.nav_collapsed = true;
        updated.density = Density::Compact;
        updated.ui_scale = UiScale::Large;
        let saved = NamedTheme::new(
            "night-studio".into(),
            "Night Studio".into(),
            CustomThemeColors::default(),
            14,
            Density::Compact,
            UiScale::Large,
        );
        ThemeEdit::Save("Night Studio", saved.colors.clone(), 14)
            .apply(&mut updated)
            .expect("save named theme");
        save_to(&path, &updated).expect("save prefs");

        let loaded = load_from(&path);
        assert_eq!(loaded.layout, LayoutMode::Below);
        assert_eq!(loaded.reader_mode, ReaderMode::Clean);
        assert_eq!(loaded.dark_mode, Some(true));
        assert!(loaded.nav_collapsed);
        assert_eq!(loaded.theme_preset, ThemePreset::Custom);
        assert_eq!(loaded.corner_radius, 14);
        assert_eq!(loaded.saved_themes, vec![saved]);
        assert_eq!(loaded.active_theme_id.as_deref(), Some("night-studio"));

        ThemeEdit::Save("night STUDIO", CustomThemeColors::default(), 16)
            .apply(&mut updated)
            .expect("replace named theme");
        assert_eq!(updated.saved_themes.len(), 1);
        assert_eq!(updated.corner_radius, 16);
        ThemeEdit::Scale(UiScale::Default)
            .apply(&mut updated)
            .unwrap();
        assert!(updated.active_theme_id.is_none());
        ThemeEdit::Apply("night-studio")
            .apply(&mut updated)
            .unwrap();
        assert_eq!(updated.ui_scale, UiScale::Large);

        updated.saved_themes[0].name = "x".repeat(MAX_BYTES as usize);
        assert!(save_to(&path, &updated).is_err());
        assert_eq!(load_from(&path).saved_themes, loaded.saved_themes);
        ThemeEdit::Delete("night-studio")
            .apply(&mut updated)
            .unwrap();
        assert!(updated.saved_themes.is_empty());
        assert!(updated.active_theme_id.is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_prefs_json_preserves_theme_defaults_and_clamps_bounds() {
        let dir =
            std::env::temp_dir().join(format!("megamail-prefs-legacy-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(FILE);

        std::fs::write(
            &path,
            r#"{"layout":"Right","reader_mode":"Original","dark_mode":true,"theme_preset":"Paper"}"#,
        )
        .expect("write legacy prefs");
        let legacy = load_from(&path);
        assert_eq!(legacy.theme_preset, ThemePreset::Paper);
        assert_eq!(legacy.corner_radius, DEFAULT_CORNER_RADIUS);
        assert!(legacy.saved_themes.is_empty());
        assert_eq!(legacy.active_theme_id, None);

        std::fs::write(
            &path,
            r#"{"corner_radius":99,"active_theme_id":"missing","saved_themes":[{"name":"Warm","corner_radius":88}]}"#,
        )
        .expect("write out-of-range prefs");
        let clamped = load_from(&path);
        assert_eq!(clamped.corner_radius, MAX_CORNER_RADIUS);
        assert_eq!(clamped.active_theme_id, None);
        assert_eq!(clamped.saved_themes.len(), 1);
        assert_eq!(clamped.saved_themes[0].id, "warm");
        assert_eq!(clamped.saved_themes[0].version, 1);
        assert_eq!(clamped.saved_themes[0].corner_radius, MAX_CORNER_RADIUS);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
