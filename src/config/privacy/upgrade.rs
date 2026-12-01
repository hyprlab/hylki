//! Bringing an older privacy.toml up to date as it is read: the switches
//! that once placed the sidebar's sections, and the defaults that changed
//! since (see `load_privacy`).

use super::super::default_on;
use super::{PrivacyFile, SectionPlacement};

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
    changed
}
