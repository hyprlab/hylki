//! The single-key shortcuts changed in Settings → System → Customize
//! Shortcuts (#803), kept apart for Hylki's keys and Gmail's so switching
//! between the two loses neither.

use std::collections::BTreeMap;

/// Each changed action's keys, by the action's stable name, as GDK key
/// names ("r", "R", "numbersign"). An empty list is an action whose key was
/// taken off; an action not listed has its default keys.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct KeyChanges {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) hylki: BTreeMap<String, Vec<String>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) gmail: BTreeMap<String, Vec<String>>,
}

impl KeyChanges {
    pub(crate) fn is_empty(&self) -> bool {
        self.hylki.is_empty() && self.gmail.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_survive_the_file() {
        let mut changes = KeyChanges::default();
        changes
            .hylki
            .insert("mark-read".into(), vec!["r".into()]);
        changes.hylki.insert("reply".into(), vec![]);
        let text = toml::to_string(&changes).unwrap();
        assert_eq!(toml::from_str::<KeyChanges>(&text).unwrap(), changes);
        // A file without the table reads as no changes.
        assert!(toml::from_str::<KeyChanges>("").unwrap().is_empty());
    }
}
