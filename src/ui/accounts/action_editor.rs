//! The "Then" part of the filter editor: one row per action a rule takes
//! (Forward, Mark as Read, Move, Delete, Stop Processing), added and removed on the page.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use crate::config::{parse_forward_addresses, FilterRule};
use crate::i18n::{i18n, i18n_f};

/// The kinds of action a rule can hold, in the order the menu lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ActionKind {
    Forward,
    MarkRead,
    Move,
    Delete,
    Stop,
}

impl ActionKind {
    const ALL: [ActionKind; 5] = [
        ActionKind::Forward,
        ActionKind::MarkRead,
        ActionKind::Move,
        ActionKind::Delete,
        ActionKind::Stop,
    ];

    /// The menu entry for this kind.
    fn label(self) -> String {
        match self {
            ActionKind::Forward => i18n("Forward to"),
            ActionKind::MarkRead => i18n("Mark as Read"),
            ActionKind::Move => i18n("Move to"),
            ActionKind::Delete => i18n("Delete"),
            ActionKind::Stop => i18n("Stop Processing"),
        }
    }
}

/// What the actions of a rule add to its line in the filters list, after the
/// destination folder: `forwards to a@x.org`, `marked as read`, `deleted`.
pub(super) fn action_summary(rule: &FilterRule) -> Vec<String> {
    let mut parts = Vec::new();
    if !rule.forward_to.is_empty() {
        parts.push(i18n_f(
            "forwards to {to}",
            &[("to", &rule.forward_to.join(", "))],
        ));
    }
    if rule.mark_read {
        parts.push(i18n("marked as read"));
    }
    if rule.delete {
        parts.push(i18n("deleted for good"));
    }
    if rule.stop {
        parts.push(i18n("stops later filters"));
    }
    parts
}

/// One action's rows.
struct ActionRow {
    kind: adw::ComboRow,
    forward: adw::EntryRow,
    move_to: MoveRows,
}

impl ActionRow {
    fn selected(&self) -> ActionKind {
        ActionKind::ALL[self.kind.selected() as usize % ActionKind::ALL.len()]
    }
}

/// An account a rule can move mail into.
#[derive(Clone, Default)]
pub(super) struct DestAccount {
    /// Its address; empty for the account the rule is for.
    pub(super) email: String,
    pub(super) label: String,
    /// Its folders, as (path, display name). One with no path only asks for
    /// a choice.
    pub(super) folders: Vec<(String, String)>,
}

/// Where a Move row files: an account, and one of its folders.
#[derive(Clone)]
struct MoveRows {
    account: adw::ComboRow,
    folder: adw::ComboRow,
    /// What the two rows list, in their order.
    accounts: Rc<RefCell<Vec<DestAccount>>>,
}

impl MoveRows {
    fn new(changed: &Rc<dyn Fn()>) -> Self {
        let account = adw::ComboRow::new();
        account.set_title(&i18n("Account"));
        let folder = adw::ComboRow::new();
        folder.set_title(&i18n("Folder"));
        let rows = MoveRows {
            account,
            folder,
            accounts: Default::default(),
        };
        {
            // Weak: the handler is on one of the rows it would hold.
            let folder = rows.folder.downgrade();
            let accounts = rows.accounts.clone();
            rows.account.connect_selected_notify(move |row| {
                let accounts = accounts.borrow();
                if let (Some(folder), Some(a)) =
                    (folder.upgrade(), accounts.get(row.selected() as usize))
                {
                    list_names(&folder, a.folders.iter().map(|(_, name)| name));
                }
            });
        }
        {
            let changed = changed.clone();
            rows.folder.connect_selected_notify(move |_| changed());
        }
        rows
    }

    /// Offer `accounts`, with the folder at `path` on the account of `email`
    /// picked. One that is not listed now is offered all the same: the rule
    /// would be saved with another folder.
    fn fill(&self, mut accounts: Vec<DestAccount>, email: &str, path: &str) {
        let same = |a: &DestAccount| a.email.eq_ignore_ascii_case(email);
        if !path.is_empty() {
            if !accounts.iter().any(same) {
                accounts.push(DestAccount {
                    email: email.to_string(),
                    label: email.to_string(),
                    folders: Vec::new(),
                });
            }
            if let Some(a) = accounts.iter_mut().find(|a| same(a)) {
                if !a.folders.iter().any(|(p, _)| p == path) {
                    a.folders.push((path.to_string(), path.to_string()));
                }
            }
        }
        let at = accounts.iter().position(same).unwrap_or(0);
        let chosen = accounts.get(at).cloned().unwrap_or_default();
        *self.accounts.borrow_mut() = accounts.clone();
        list_names(&self.account, accounts.iter().map(|a| &a.label));
        self.account.set_selected(at as u32);
        list_names(&self.folder, chosen.folders.iter().map(|(_, name)| name));
        if let Some(i) = chosen.folders.iter().position(|(p, _)| p == path) {
            self.folder.set_selected(i as u32);
        }
    }

    /// The account's address (empty for the rule's own) and the folder's
    /// path, or `None` while no folder is picked.
    fn chosen(&self) -> Option<(String, String)> {
        let accounts = self.accounts.borrow();
        let account = accounts.get(self.account.selected() as usize)?;
        let (path, _) = account.folders.get(self.folder.selected() as usize)?;
        if path.is_empty() {
            return None;
        }
        Some((account.email.clone(), path.clone()))
    }

    /// The account is only asked for when there is a choice of them.
    fn show(&self, on: bool) {
        self.folder.set_visible(on);
        self.account
            .set_visible(on && self.accounts.borrow().len() > 1);
    }
}

fn list_names<'a>(row: &adw::ComboRow, names: impl Iterator<Item = &'a String>) {
    let names: Vec<&str> = names.map(String::as_str).collect();
    row.set_model(Some(&gtk::StringList::new(&names)));
}

/// The actions group of the filter editor and the rows in it.
#[derive(Clone)]
pub(super) struct ActionList {
    /// Titled "Then"; holds the action rows.
    pub(super) group: adw::PreferencesGroup,
    /// The Add Action row, in a group of its own below.
    pub(super) add_group: adw::PreferencesGroup,
    rows: Rc<RefCell<Vec<ActionRow>>>,
    dests: Rc<RefCell<Vec<DestAccount>>>,
    changed: Rc<dyn Fn()>,
    own: Vec<(String, String)>,
}

impl ActionList {
    /// An empty list; `changed` is called whenever a row is added, removed
    /// or edited.
    /// `own` are the accounts' (name, address) pairs, for the address
    /// suggestions of the Forward rows.
    pub(super) fn new(changed: Rc<dyn Fn()>, own: Vec<(String, String)>) -> Self {
        let group = adw::PreferencesGroup::new();
        group.set_title(&i18n("Then"));
        let add_group = adw::PreferencesGroup::new();
        let add_row = adw::ActionRow::new();
        add_row.set_title(&i18n("Add Action"));
        add_row.set_activatable(true);
        add_row.add_prefix(&gtk::Image::from_icon_name("list-add-symbolic"));
        add_group.add(&add_row);
        let list = ActionList {
            group,
            add_group,
            rows: Default::default(),
            dests: Default::default(),
            changed,
            own,
        };
        let adder = list.clone();
        add_row.connect_activated(move |_| adder.add(ActionKind::Forward, "", ""));
        list
    }

    /// Offer these accounts to every Move row, the rule's own first. A row
    /// set to another account's folder keeps it.
    pub(super) fn set_destinations(&self, accounts: Vec<DestAccount>) {
        for row in self.rows.borrow().iter() {
            let (email, path) = row
                .move_to
                .chosen()
                .filter(|(email, _)| accounts.iter().any(|a| a.email == *email))
                .filter(|(email, _)| !email.is_empty())
                .unwrap_or_default();
            row.move_to.fill(accounts.clone(), &email, &path);
            row.move_to.show(row.selected() == ActionKind::Move);
        }
        *self.dests.borrow_mut() = accounts;
    }

    /// Fill the list from `rule`: one row per action it takes.
    pub(super) fn load(&self, rule: &FilterRule) {
        if !rule.forward_to.is_empty() {
            self.add(ActionKind::Forward, &rule.forward_to.join(", "), "");
        }
        if rule.mark_read {
            self.add(ActionKind::MarkRead, "", "");
        }
        if !rule.dest_path.is_empty() {
            self.add(ActionKind::Move, &rule.dest_path, &rule.dest_account);
        }
        if rule.delete {
            self.add(ActionKind::Delete, "", "");
        }
        if rule.stop {
            self.add(ActionKind::Stop, "", "");
        }
    }

    /// Add a row set to `init` with its value: the addresses of a Forward,
    /// the path of a Move, on the account of `email`.
    fn add(&self, init: ActionKind, value: &str, email: &str) {
        let kind = adw::ComboRow::new();
        kind.set_title(&i18n("Action"));
        let labels: Vec<String> = ActionKind::ALL.iter().map(|k| k.label()).collect();
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        kind.set_model(Some(&gtk::StringList::new(&refs)));
        let trash = gtk::Button::from_icon_name("user-trash-symbolic");
        trash.add_css_class("flat");
        trash.set_valign(gtk::Align::Center);
        trash.set_tooltip_text(Some(i18n("Remove action").as_str()));
        kind.add_suffix(&trash);
        let forward = adw::EntryRow::new();
        forward.set_title(&i18n("Addresses, separated by commas"));
        crate::ui::address_suggest::attach(&forward, self.own.clone());
        let move_to = MoveRows::new(&self.changed);
        let path = if init == ActionKind::Move { value } else { "" };
        move_to.fill(self.dests.borrow().clone(), email, path);
        if init == ActionKind::Forward {
            forward.set_text(value);
        }
        kind.set_selected(ActionKind::ALL.iter().position(|k| *k == init).unwrap_or(0) as u32);
        let row = ActionRow {
            kind: kind.clone(),
            forward: forward.clone(),
            move_to: move_to.clone(),
        };
        let show = {
            let (forward, move_to) = (forward.clone(), move_to.clone());
            move |kind: &adw::ComboRow| {
                let chosen = ActionKind::ALL[kind.selected() as usize % ActionKind::ALL.len()];
                forward.set_visible(chosen == ActionKind::Forward);
                move_to.show(chosen == ActionKind::Move);
                kind.set_subtitle(&match chosen {
                    ActionKind::Delete => i18n("Permanently deletes the message."),
                    ActionKind::Stop => i18n("Filters below this one skip the message."),
                    _ => String::new(),
                });
            }
        };
        show(&kind);
        {
            let changed = self.changed.clone();
            kind.connect_selected_notify(move |k| {
                show(k);
                changed();
            });
        }
        {
            let changed = self.changed.clone();
            forward.connect_changed(move |_| changed());
        }
        self.group.add(&kind);
        self.group.add(&forward);
        self.group.add(&move_to.account);
        self.group.add(&move_to.folder);
        crate::ui::tight::fit(&self.group);
        {
            let list = self.clone();
            trash.connect_clicked(move |_| {
                list.group.remove(&kind);
                list.group.remove(&forward);
                list.group.remove(&move_to.account);
                list.group.remove(&move_to.folder);
                list.rows.borrow_mut().retain(|r| r.kind != kind);
                (list.changed)();
            });
        }
        self.rows.borrow_mut().push(row);
        (self.changed)();
    }

    /// The actions as the rows stand, or `None` while they cannot be
    /// saved: a kind used twice, Move together with Delete, a Move with no
    /// folder, a Forward with no address or with one that is not an
    /// address (that row is marked).
    pub(super) fn read(&self) -> Option<Actions> {
        let mut out = Actions::default();
        let mut seen: Vec<ActionKind> = Vec::new();
        let mut valid = true;
        for row in self.rows.borrow().iter() {
            let kind = row.selected();
            if seen.contains(&kind) {
                valid = false;
            }
            seen.push(kind);
            match kind {
                ActionKind::Forward => match parse_forward_addresses(&row.forward.text()) {
                    Ok(to) if !to.is_empty() => {
                        row.forward.remove_css_class("error");
                        out.forward_to = to;
                    }
                    Ok(_) => valid = false,
                    Err(_) => {
                        row.forward.add_css_class("error");
                        valid = false;
                    }
                },
                ActionKind::MarkRead => out.mark_read = true,
                ActionKind::Move => match row.move_to.chosen() {
                    Some((account, path)) => (out.dest_account, out.dest_path) = (account, path),
                    None => valid = false,
                },
                ActionKind::Delete => out.delete = true,
                ActionKind::Stop => out.stop = true,
            }
        }
        if out.delete && !out.dest_path.is_empty() {
            valid = false;
        }
        valid.then_some(out)
    }
}

/// What the rows of an [`ActionList`] add up to.
#[derive(Default, Debug, PartialEq, Eq)]
pub(super) struct Actions {
    pub(super) forward_to: Vec<String>,
    pub(super) mark_read: bool,
    pub(super) dest_path: String,
    /// The account `dest_path` is on, when it is not the rule's own.
    pub(super) dest_account: String,
    pub(super) delete: bool,
    pub(super) stop: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{FilterField, FilterMatch};

    fn rule() -> FilterRule {
        let mut r = FilterRule::draft_from_message("a@b.c", "x@y.z", "");
        r.field = FilterField::FromAddress;
        r.matcher = FilterMatch::Equals;
        r.dest_path = String::new();
        r
    }

    #[test]
    fn summary_lists_every_action() {
        let mut r = rule();
        assert!(action_summary(&r).is_empty());
        r.forward_to = vec!["a@x.org".into(), "b@x.org".into()];
        r.mark_read = true;
        r.delete = true;
        r.stop = true;
        assert_eq!(
            action_summary(&r),
            vec![
                "forwards to a@x.org, b@x.org".to_string(),
                "marked as read".to_string(),
                "deleted for good".to_string(),
                "stops later filters".to_string()
            ]
        );
    }
}
