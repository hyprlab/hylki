//! Settings → Composing.

use super::choices::{compose_format_at, reply_position_at, signature_position_at};
use super::*;

impl Preferences {
    /// "Send new messages from": the open folder's account, then every
    /// enabled account and identity, labelled as the composer's From row
    /// labels them. Only meaningful with more than one identity.
    pub(super) fn fill_default_from_row(&self) {
        let Some(row) = &self.default_from_row else {
            return;
        };
        let mut labels: Vec<String> = vec![i18n("Account of the current folder")];
        labels.extend(self.identities.iter().map(|(name, addr)| {
            if name.trim().is_empty() {
                addr.clone()
            } else {
                format!("{name} <{addr}>")
            }
        }));
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        row.set_model(Some(&gtk::StringList::new(&refs)));
        row.set_selected(self.default_from_index());
        row.set_visible(self.identities.len() > 1);
    }

    /// The row for the saved address, 0 (the folder's account) when no
    /// identity has it.
    fn default_from_index(&self) -> u32 {
        let want = self.compose_default_from.as_str();
        if want.is_empty() {
            return 0;
        }
        self.identities
            .iter()
            .position(|(_, addr)| addr.eq_ignore_ascii_case(want))
            .map_or(0, |i| i as u32 + 1)
    }

    /// New identities, refilled only when they differ so an open combo
    /// is not rebuilt under the pointer for nothing.
    pub(super) fn on_set_identities(&mut self, identities: Vec<(String, String)>) {
        if self.identities == identities {
            return;
        }
        self.identities = identities;
        self.fill_default_from_row();
        if let Some(p) = &self.pgp_keys {
            p.emit(crate::ui::pgp_keys::PgpKeysInput::SetIdentities(
                self.identities.clone(),
            ));
        }
    }

    /// A choice made on the row. Refilling the row moves its selection
    /// too, which is not a choice: an index no longer selected is stale,
    /// and one that shows the setting as it is changes nothing. So an
    /// address no identity has yet (a JMAP server's, before it connects)
    /// stays saved while the row shows the folder's account.
    pub(super) fn on_change_compose_default_from(
        &mut self,
        index: u32,
        sender: ComponentSender<Self>,
    ) {
        let Some(row) = &self.default_from_row else {
            return;
        };
        if row.selected() != index || index == self.default_from_index() {
            return;
        }
        let addr = (index > 0)
            .then(|| self.identities.get(index as usize - 1))
            .flatten()
            .map(|(_, addr)| addr.clone())
            .unwrap_or_default();
        self.compose_default_from = addr.clone();
        let _ = sender.output(PrefOutput::SetComposeDefaultFrom(addr));
    }

    pub(super) fn on_change_compose_format(&mut self, idx: u32, sender: ComponentSender<Self>) {
        let format = compose_format_at(idx);
        let _ = sender.output(PrefOutput::SetComposeFormat(format));
    }

    pub(super) fn on_change_reply_position(&mut self, idx: u32, sender: ComponentSender<Self>) {
        let position = reply_position_at(idx);
        let _ = sender.output(PrefOutput::SetReplyPosition(position));
    }

    pub(super) fn on_change_undo_send(&mut self, idx: u32, sender: ComponentSender<Self>) {
        if let Some(&secs) = crate::config::UNDO_SEND_CHOICES.get(idx as usize) {
            let _ = sender.output(PrefOutput::SetUndoSend(secs));
        }
    }

    pub(super) fn on_change_signature_position(&mut self, idx: u32, sender: ComponentSender<Self>) {
        let position = signature_position_at(idx);
        let _ = sender.output(PrefOutput::SetSignaturePosition(position));
    }
}
