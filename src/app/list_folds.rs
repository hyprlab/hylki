//! The sections each view keeps folded (#659): a folder, a unified row, a tag
//! or a smart folder remembers the dates folded while it was open, as it
//! remembers its sort (#574), and the people (#900) until Hylki is closed.

use std::collections::BTreeMap;

use relm4::prelude::*;

use crate::ui::message_list::{ListFolds, MessageListInput};

use super::model::AppModel;

/// Keep `days` as the sections folded in the view `name`, and say whether
/// that changed anything. A view with none folded is not kept.
fn keep_folds(own: &mut BTreeMap<String, Vec<String>>, name: &str, days: Vec<String>) -> bool {
    if days.is_empty() {
        own.remove(name).is_some()
    } else {
        own.insert(name.to_string(), days.clone()) != Some(days)
    }
}

impl AppModel {
    /// Give the list the sections the open view keeps folded.
    pub(super) fn apply_view_folds(&self) {
        let name = self.list_view_name();
        let days = name.as_ref().and_then(|n| self.list_folded_days.get(n));
        let people = name.as_ref().and_then(|n| self.list_folded_people.get(n));
        self.message_list
            .emit(MessageListInput::SetFolds(ListFolds::new(
                days.map_or(&[], |d| d),
                people.cloned().unwrap_or_default(),
            )));
    }

    /// A section was folded or opened in the open view.
    pub(super) fn keep_view_folds(&mut self, folds: ListFolds) {
        if let Some(name) = self.list_view_name() {
            let (days, people) = folds.into_parts();
            self.list_folded_people.insert(name.clone(), people);
            if keep_folds(&mut self.list_folded_days, &name, days) {
                self.save_settings();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_keeps_its_folded_sections_until_none_are() {
        let mut own = BTreeMap::new();
        assert!(keep_folds(&mut own, "a@x\tInbox", vec!["older".into()]));
        assert!(!keep_folds(&mut own, "a@x\tInbox", vec!["older".into()]));
        assert_eq!(own.get("a@x\tInbox"), Some(&vec!["older".to_string()]));
        assert!(keep_folds(&mut own, "a@x\tInbox", Vec::new()));
        assert!(own.is_empty());
        assert!(!keep_folds(&mut own, "a@x\tInbox", Vec::new()));
    }
}
