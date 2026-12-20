//! The buttons a message row shows: which, where on the row, and whether
//! only under the pointer (Settings → Message List → Actions).

use super::load_privacy;
use crate::i18n::i18n_noop;

/// One button of a row's actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum HoverAction {
    Star,
    ReadUnread,
    Archive,
    Delete,
    Spam,
    Reply,
    ReplyAll,
    Forward,
}

/// How many buttons a row shows at most: every action there is.
pub(crate) const HOVER_ACTIONS_MAX: usize = 8;

impl HoverAction {
    pub(crate) const ALL: [HoverAction; 8] = [
        HoverAction::Star,
        HoverAction::ReadUnread,
        HoverAction::Archive,
        HoverAction::Delete,
        HoverAction::Spam,
        HoverAction::Reply,
        HoverAction::ReplyAll,
        HoverAction::Forward,
    ];

    pub(crate) const DEFAULT: [HoverAction; 3] =
        [HoverAction::Star, HoverAction::Archive, HoverAction::Delete];

    /// The stable name written to `privacy.toml`.
    pub(crate) fn key(self) -> &'static str {
        match self {
            HoverAction::Star => "star",
            HoverAction::ReadUnread => "read_unread",
            HoverAction::Archive => "archive",
            HoverAction::Delete => "delete",
            HoverAction::Spam => "spam",
            HoverAction::Reply => "reply",
            HoverAction::ReplyAll => "reply_all",
            HoverAction::Forward => "forward",
        }
    }

    pub(crate) fn from_key(key: &str) -> Option<HoverAction> {
        HoverAction::ALL.iter().copied().find(|a| a.key() == key)
    }

    /// The icon in its usual state: a star not yet set, a message read.
    pub(crate) fn icon(self) -> &'static str {
        match self {
            HoverAction::Star => "hylki-non-starred-symbolic",
            HoverAction::ReadUnread => "mail-unread-symbolic",
            HoverAction::Archive => "mail-archive-symbolic",
            HoverAction::Delete => "user-trash-symbolic",
            HoverAction::Spam => "mail-mark-junk-symbolic",
            HoverAction::Reply => "mail-reply-sender-symbolic",
            HoverAction::ReplyAll => "mail-reply-all-symbolic",
            HoverAction::Forward => "mail-forward-symbolic",
        }
    }

    /// The untranslated label (callers pass it through `i18n`).
    pub(crate) fn label(self) -> &'static str {
        match self {
            HoverAction::Star => i18n_noop("Star"),
            HoverAction::ReadUnread => i18n_noop("Read/Unread"),
            HoverAction::Archive => i18n_noop("Archive"),
            HoverAction::Delete => i18n_noop("Delete"),
            HoverAction::Spam => i18n_noop("Spam"),
            HoverAction::Reply => i18n_noop("Reply"),
            HoverAction::ReplyAll => i18n_noop("Reply All"),
            HoverAction::Forward => i18n_noop("Forward"),
        }
    }

    /// The buttons, in order, from their saved names: names this version
    /// does not know and repeats are skipped, and a hand-edited list stops
    /// at the most a row shows.
    pub(crate) fn from_keys(keys: &[String]) -> Vec<HoverAction> {
        let mut out: Vec<HoverAction> = Vec::new();
        for a in keys.iter().filter_map(|k| HoverAction::from_key(k)) {
            if !out.contains(&a) && out.len() < HOVER_ACTIONS_MAX {
                out.push(a);
            }
        }
        out
    }

    pub(crate) fn to_keys(actions: &[HoverAction]) -> Vec<String> {
        actions.iter().map(|a| a.key().to_string()).collect()
    }
}

/// Where on a row its buttons sit (#838).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case", from = "String")]
pub(crate) enum ActionsPlace {
    /// On a line of their own under the text.
    #[default]
    Under,
    Left,
    Right,
}

impl ActionsPlace {
    /// In the order Settings lists them.
    pub(crate) const ALL: [ActionsPlace; 3] =
        [ActionsPlace::Under, ActionsPlace::Left, ActionsPlace::Right];
}

/// From the saved name, so a place a later version adds does not make this
/// one throw the settings file away.
impl From<String> for ActionsPlace {
    fn from(key: String) -> Self {
        match key.as_str() {
            "left" => ActionsPlace::Left,
            "right" => ActionsPlace::Right,
            _ => ActionsPlace::Under,
        }
    }
}

/// The message list's actions setting.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RowActions {
    /// Whether rows show buttons at all.
    pub(crate) on: bool,
    /// Which, in order, kept while they are off.
    pub(crate) buttons: Vec<HoverAction>,
    /// Only on the row under the pointer, not on every row.
    pub(crate) on_hover: bool,
    pub(crate) place: ActionsPlace,
}

impl RowActions {
    pub(crate) fn from_prefs(p: &super::PrivacyFile) -> Self {
        RowActions {
            on: p.hover_actions,
            buttons: HoverAction::from_keys(&p.hover_action_buttons),
            on_hover: p.actions_on_hover,
            place: p.actions_place,
        }
    }

    /// The buttons a list's rows show: none when the setting is off, and no
    /// read toggle in Drafts, a draft being neither read nor unread.
    pub(crate) fn shown(&self, in_drafts: bool) -> Vec<HoverAction> {
        self.buttons
            .iter()
            .copied()
            .filter(|a| self.on && !(in_drafts && *a == HoverAction::ReadUnread))
            .collect()
    }
}

pub(super) fn default_hover_actions() -> Vec<String> {
    HoverAction::to_keys(&HoverAction::DEFAULT)
}

pub(crate) fn load_row_actions() -> RowActions {
    RowActions::from_prefs(&load_privacy())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_names_keep_their_order_without_repeats_or_strangers() {
        let keys: Vec<String> = ["delete", "bogus", "star", "delete", "reply"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(
            HoverAction::from_keys(&keys),
            vec![HoverAction::Delete, HoverAction::Star, HoverAction::Reply]
        );
        assert_eq!(
            HoverAction::from_keys(&default_hover_actions()),
            HoverAction::DEFAULT.to_vec()
        );
    }

    #[test]
    fn a_row_can_show_every_action() {
        let all = HoverAction::to_keys(&HoverAction::ALL);
        assert_eq!(HoverAction::from_keys(&all), HoverAction::ALL.to_vec());
        assert!(HOVER_ACTIONS_MAX >= HoverAction::ALL.len());
    }

    #[test]
    fn on_for_a_new_install_and_off_for_an_older_file() {
        assert!(crate::config::PrivacyFile::default().hover_actions);
        let p: crate::config::PrivacyFile = toml::from_str("").unwrap();
        assert!(!p.hover_actions);
        assert_eq!(
            HoverAction::from_keys(&p.hover_action_buttons),
            HoverAction::DEFAULT.to_vec()
        );
    }

    #[test]
    fn an_older_file_keeps_its_buttons_on_hover_under_the_text() {
        let p: crate::config::PrivacyFile = toml::from_str("hover_actions = true").unwrap();
        let actions = RowActions::from_prefs(&p);
        assert!(actions.on && actions.on_hover);
        assert_eq!(actions.place, ActionsPlace::Under);
    }

    #[test]
    fn a_place_is_saved_by_name_and_a_strange_one_is_the_default() {
        for place in ActionsPlace::ALL {
            let p = crate::config::PrivacyFile {
                actions_place: place,
                ..Default::default()
            };
            let back: crate::config::PrivacyFile =
                toml::from_str(&toml::to_string(&p).unwrap()).unwrap();
            assert_eq!(back.actions_place, place);
        }
        let p: crate::config::PrivacyFile = toml::from_str("actions_place = \"above\"").unwrap();
        assert_eq!(p.actions_place, ActionsPlace::Under);
    }

    #[test]
    fn drafts_have_no_read_toggle_and_off_has_no_buttons() {
        let mut actions = RowActions {
            on: true,
            buttons: vec![HoverAction::ReadUnread, HoverAction::Delete],
            ..Default::default()
        };
        assert_eq!(actions.shown(false).len(), 2);
        assert_eq!(actions.shown(true), vec![HoverAction::Delete]);
        actions.on = false;
        assert!(actions.shown(false).is_empty());
    }
}
