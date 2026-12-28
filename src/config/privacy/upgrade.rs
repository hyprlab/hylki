//! Bringing an older privacy.toml up to date as it is read: the switches
//! that once placed the sidebar's sections, and the defaults that changed
//! since (see `load_privacy`).

use super::super::{default_on, save_private_toml};
use super::{load_privacy, privacy_path, save_privacy, PrivacyFile, SectionPlacement};
use crate::config::ActionsPlace;
use std::path::PathBuf;

/// The switches that once kept Filters, Tags, Favorites and Contacts in
/// the unified section. That section no longer holds them: a file from
/// then has them placed above the accounts where their switch was on, and
/// off where it was off.
#[derive(serde::Deserialize)]
pub(in crate::config) struct LegacySwitches {
    #[serde(default = "default_on")]
    unified_filtered: bool,
    #[serde(default = "default_on")]
    unified_tags: bool,
    #[serde(default = "default_on")]
    unified_favorites: bool,
    #[serde(default = "default_on")]
    show_contacts: bool,
}

impl LegacySwitches {
    /// Whether any placement moved.
    pub(in crate::config) fn place(&self, file: &mut PrivacyFile) -> bool {
        let mut moved = false;
        for (at, on) in [
            (&mut file.filtered_placement, self.unified_filtered),
            (&mut file.tags_placement, self.unified_tags),
            (&mut file.favorites_placement, self.unified_favorites),
            (&mut file.contacts_placement, self.show_contacts),
        ] {
            if *at == SectionPlacement::AllInboxes {
                *at = if on {
                    SectionPlacement::AboveAccounts
                } else {
                    SectionPlacement::Off
                };
                moved = true;
            }
        }
        moved
    }
}

/// Bring a file from before a default changed up to it, once: every save
/// writes every key, so an older install carries the old value without
/// anyone having chosen it. Whether anything changed.
pub(in crate::config) fn apply_new_defaults(file: &mut PrivacyFile) -> bool {
    let mut changed = false;
    // The inset card for a lone message became the default on 2026-08-31
    // (#153).
    if !file.single_card_default_applied {
        file.single_card_default_applied = true;
        file.single_message_card = true;
        changed = true;
    }
    // Grouping the list by date, the default since 1.44 (#435).
    if !file.date_groups_default_applied {
        file.date_groups_default_applied = true;
        file.list_group_by_date = true;
        changed = true;
    }
    // Contacts back in the footer, the default since 1.45; switched off
    // stays off.
    if !file.contacts_footer_default_applied {
        file.contacts_footer_default_applied = true;
        if file.contacts_placement != SectionPlacement::Off {
            file.contacts_placement = SectionPlacement::Footer;
        }
        changed = true;
    }
    // Contacts off is a switch of its own, no longer a placement: the
    // placement goes back to the footer, kept for when it is on again.
    if file.contacts_placement == SectionPlacement::Off {
        file.contacts_placement = SectionPlacement::Footer;
        file.contacts_enabled = false;
        changed = true;
    }
    // Favorites, Filters and Tags off are switches of their own, no
    // longer placements: the placement goes back above the accounts.
    for (at, on) in [
        (&mut file.favorites_placement, &mut file.favorites_enabled),
        (&mut file.filtered_placement, &mut file.filters_enabled),
        (&mut file.tags_placement, &mut file.tags_enabled),
    ] {
        if *at == SectionPlacement::Off {
            *at = SectionPlacement::AboveAccounts;
            *on = false;
            changed = true;
        }
    }
    // The account rail, the sidebar's layout since 2.0, for everyone once:
    // the old one is a switch away (Main Menu → Layout, Settings → Sidebar).
    if !file.account_rail_default_applied {
        file.account_rail_default_applied = true;
        file.account_rail = true;
        changed = true;
    }
    // The sidebar button's hover, which replaced hovering the rail in 2.0,
    // for everyone once: it was off by default before, so an older file
    // carries an off nobody chose.
    if !file.hover_button_default_applied {
        file.hover_button_default_applied = true;
        file.sidebar_hover_expand = true;
        changed = true;
    }
    // One window for the messages opened out of the list, the default since
    // 2.3. It was off by default in the betas before.
    if !file.message_tabs_default_applied {
        file.message_tabs_default_applied = true;
        file.message_tabs = true;
        changed = true;
    }
    changed
}

/// Write privacy.toml at the start of a launch that finds none. It is
/// otherwise written only once a setting is changed, so an install that
/// kept every default has no file, and a default changed for new installs
/// would change it there too.
///
/// A first run can find a file all the same: Hylki was installed before and
/// removed, with no account in it, and its settings stayed behind. That is a
/// new install to whoever starts it, so it gets the look of one, once.
pub(crate) fn settle_privacy(new_install: bool) {
    settle_at(privacy_path(), new_install);
    if new_install {
        let mut file = load_privacy();
        if apply_new_install_look(&mut file) {
            save_privacy(file);
        }
    }
}

/// Give a file left by an earlier install the look a new one starts with:
/// the settings whose defaults changed for new installs alone. Whether
/// anything changed.
fn apply_new_install_look(file: &mut PrivacyFile) -> bool {
    if file.new_install_look_applied {
        return false;
    }
    let new = PrivacyFile::default();
    file.new_install_look_applied = true;
    file.compose_button = new.compose_button;
    file.actions_place = new.actions_place;
    file.hover_actions = new.hover_actions;
    file.list_layout = new.list_layout;
    file.toolbar_fold_right = new.toolbar_fold_right;
    true
}

fn settle_at(path: Option<PathBuf>, new_install: bool) {
    let Some(path) = path.filter(|p| matches!(p.try_exists(), Ok(false))) else {
        return;
    };
    let file = PrivacyFile {
        // Off for new installs since 2.3.
        compose_button: !new_install,
        // At the right for new installs since 2.3 (#838).
        actions_place: if new_install {
            ActionsPlace::Right
        } else {
            ActionsPlace::Under
        },
        ..PrivacyFile::default()
    };
    save_private_toml(Some(path), &file, "privacy settings", true);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The New Message button is off for a new install alone: one from
    /// before, with a file or without, keeps what it had.
    #[test]
    fn only_a_new_install_starts_without_the_new_message_button() {
        let dir = std::env::temp_dir().join(format!("hylki-settle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let read = |path: &PathBuf| -> PrivacyFile {
            toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
        };
        let path = dir.join("new/privacy.toml");
        settle_at(Some(path.clone()), true);
        assert!(!read(&path).compose_button);
        assert_eq!(read(&path).actions_place, ActionsPlace::Right);
        // The next launch finds the accounts the first one added.
        settle_at(Some(path.clone()), false);
        assert!(!read(&path).compose_button);
        assert_eq!(read(&path).actions_place, ActionsPlace::Right);

        let path = dir.join("older/privacy.toml");
        settle_at(Some(path.clone()), false);
        assert!(read(&path).compose_button);
        assert_eq!(read(&path).actions_place, ActionsPlace::Under);

        // A file there is never touched, one from before the key included.
        std::fs::write(&path, "threading = false\n").unwrap();
        settle_at(Some(path.clone()), true);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "threading = false\n"
        );
        assert!(read(&path).compose_button);
        assert_eq!(read(&path).actions_place, ActionsPlace::Under);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Settings left behind by an install that never had an account start
    /// out looking new, once; what is changed afterwards stays.
    #[test]
    fn leftover_settings_get_a_new_installs_look_once() {
        let mut file: PrivacyFile = toml::from_str("threading = false\n").unwrap();
        assert!(!file.toolbar_fold_right && file.compose_button);
        assert!(apply_new_install_look(&mut file));
        assert!(file.toolbar_fold_right && !file.compose_button);
        assert_eq!(file.actions_place, ActionsPlace::Right);
        // Not part of the look: what was chosen stays.
        assert!(!file.threading);

        file.toolbar_fold_right = false;
        assert!(!apply_new_install_look(&mut file));
        assert!(!file.toolbar_fold_right);
        // A new file needs none of it.
        assert!(!apply_new_install_look(&mut PrivacyFile::default()));
    }
}
