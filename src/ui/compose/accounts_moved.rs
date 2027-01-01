//! An open composer when an account is removed (#930): every account after
//! it gets another id, and the message keeps to its own account.

use std::collections::HashMap;

use adw::prelude::*;
use relm4::prelude::*;

use super::messages::OutgoingFields;
use super::types::ComposeAccount;
use super::{Compose, ComposeWidgets};

/// Each account's id before a change, with its id after it. A removed
/// account is not in it.
pub(crate) type AccountIds = HashMap<u32, u32>;

/// What tells one identity of the From list from another.
pub(super) type IdentityKey = (u32, String, Option<String>);

pub(super) fn identity_key(a: &ComposeAccount) -> IdentityKey {
    (a.id, a.email.clone(), a.alias_from.clone())
}

/// Bring the From list up to date. Where the picked identity is now; `None`
/// when its account went.
fn follow_identities(
    accounts: &mut Vec<ComposeAccount>,
    picked: usize,
    ids: &AccountIds,
) -> Option<usize> {
    let stays = |a: &ComposeAccount| ids.contains_key(&a.id);
    let at = accounts
        .get(picked)
        .filter(|a| stays(a))
        .map(|_| accounts[..picked].iter().filter(|a| stays(a)).count());
    accounts.retain_mut(|a| match ids.get(&a.id) {
        Some(id) => {
            a.id = *id;
            true
        }
        None => false,
    });
    at
}

/// The id now of an account known by `id` before the last of `changes`.
fn id_after(id: u32, changes: &[AccountIds]) -> Option<u32> {
    changes
        .iter()
        .try_fold(id, |id, change| change.get(&id).copied())
}

impl Compose {
    /// Handles [`super::ComposeInput::AccountsMoved`].
    pub(super) fn on_accounts_moved(
        &mut self,
        ids: AccountIds,
        widgets: &ComposeWidgets,
        sender: &ComponentSender<Self>,
    ) {
        self.draft_origin = self.draft_origin.take().and_then(|mut origin| {
            origin.account_id = *ids.get(&origin.account_id)?;
            Some(origin)
        });
        if self.draft_origin.is_none() {
            self.autosave_made = false;
            self.autosaved = None;
        }
        // The worker with the last automatic save is gone, and so is its
        // answer: the next save is not to wait for it.
        self.autosaving = false;
        self.autosave_pending = None;
        self.own_mail = std::mem::take(&mut self.own_mail)
            .into_iter()
            .filter_map(|(id, own)| Some((*ids.get(&id)?, own)))
            .collect();
        // No account has the id 0: the next one picked is another.
        self.from_account = ids.get(&self.from_account).copied().unwrap_or(0);

        let row = &widgets.from_row;
        let gone: Vec<usize> = (0..self.accounts.len())
            .filter(|i| !ids.contains_key(&self.accounts[*i].id))
            .collect();
        let at = follow_identities(&mut self.accounts, row.selected() as usize, &ids);
        self.account_changes.push(ids);
        if gone.is_empty() {
            return;
        }
        // The identity stays, so what the user set for it does too.
        self.from_settled = at.and_then(|i| self.accounts.get(i)).map(identity_key);
        if at.is_none() && self.custom_from {
            // Typed for the account that went.
            widgets.custom_from_row.set_text("");
            self.on_custom_from(false, widgets);
        }
        {
            // One notice for the row, not one for each line taken out.
            let _one = row.freeze_notify();
            if let Some(list) = row.model().and_downcast::<gtk::StringList>() {
                for i in gone.into_iter().rev() {
                    list.remove(i as u32);
                }
            }
            row.set_selected(at.unwrap_or(0) as u32);
        }
        if at.is_none() {
            // In view even with one address left: it is not the one the
            // message was written from.
            row.set_visible(true);
            sender.input(super::ComposeInput::AccountChanged);
        }
    }

    /// Handles [`super::ComposeInput::AccountChanged`]: the From row was put
    /// on another identity.
    pub(super) fn on_from_changed(
        &mut self,
        widgets: &ComposeWidgets,
        sender: &ComponentSender<Self>,
    ) {
        let picked = self.accounts.get(widgets.from_row.selected() as usize);
        let settled = self.from_settled.take();
        if settled.is_some() && settled == picked.map(identity_key) {
            return;
        }
        self.on_account_changed(widgets, sender);
        self.load_own_keys(widgets, sender);
        // Another From may have another key and preference.
        sender.input(super::ComposeInput::RecipientsChanged);
    }

    /// The account and From of fields read before the accounts changed: as
    /// they are now, or the picked account's when their own went.
    pub(super) fn current_from(&self, fields: &OutgoingFields) -> (u32, Option<String>) {
        let changes = self
            .account_changes
            .get(fields.account_changes..)
            .unwrap_or_default();
        match id_after(fields.from_account_id, changes) {
            Some(id) => (id, fields.from_alias.clone()),
            None => (self.from_account, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(id: u32, email: &str) -> ComposeAccount {
        ComposeAccount {
            id,
            email: email.into(),
            ..Default::default()
        }
    }

    fn list(accounts: &[ComposeAccount]) -> Vec<(u32, &str)> {
        accounts.iter().map(|a| (a.id, a.email.as_str())).collect()
    }

    fn from_list() -> Vec<ComposeAccount> {
        // In sidebar order, which is not the order of the ids.
        vec![
            account(3, "b"),
            account(1, "x"),
            account(1, "alias of x"),
            account(2, "a"),
        ]
    }

    #[test]
    fn the_picked_identity_keeps_its_account() {
        let ids = AccountIds::from([(2, 1), (3, 2)]);
        for (picked, at) in [(0, 0), (3, 1)] {
            let mut accounts = from_list();
            assert_eq!(follow_identities(&mut accounts, picked, &ids), Some(at));
            assert_eq!(list(&accounts), [(2, "b"), (1, "a")]);
        }
    }

    #[test]
    fn a_removed_account_leaves_with_its_aliases() {
        let ids = AccountIds::from([(2, 1), (3, 2)]);
        for picked in [1, 2] {
            let mut accounts = from_list();
            assert_eq!(follow_identities(&mut accounts, picked, &ids), None);
            assert_eq!(accounts.len(), 2);
        }
        assert_eq!(follow_identities(&mut Vec::new(), 0, &ids), None);
    }

    #[test]
    fn fields_read_earlier_go_through_every_change_since() {
        let first = AccountIds::from([(2, 1), (3, 2)]);
        let second = AccountIds::from([(2, 1)]);
        let changes = [first, second];
        assert_eq!(id_after(3, &changes), Some(1));
        assert_eq!(id_after(2, &changes), None);
        assert_eq!(id_after(2, &changes[1..]), Some(1));
        assert_eq!(id_after(2, &[]), Some(2));
    }
}
