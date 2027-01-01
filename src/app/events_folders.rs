//! Worker events about folders: listings, unread counts, and marks the
//! server has settled.

use std::collections::HashMap;

use relm4::prelude::*;

use crate::config;
use crate::models::{Folder, Message};
use crate::ui::notifications::NotifyInput;
use crate::worker::MailRequest;

use super::folders::{fit_to_account, keep_known_totals, merged_unread, same_folder_list};
use super::model::AppModel;
use super::msg::AppMsg;
use super::pending::{PENDING_MOVE_MAX, PENDING_SEEN_MAX, PENDING_TAG_SETTLED};

/// Number sorted folders as their worker will, answering each old id's new
/// one. A worker counts the folders it leaves out of the listing too (hidden
/// ones, the empty Inbox of On This Computer), so their ids stay unused. A
/// folder just made has the id 0.
pub(super) fn renumber(folders: &mut [Folder]) -> HashMap<u32, u32> {
    let mut ids: Vec<u32> = folders.iter().map(|f| f.id).filter(|id| *id > 0).collect();
    ids.sort_unstable();
    let next = ids.last().map_or(1, |last| last + 1);
    folders
        .iter_mut()
        .zip(ids.into_iter().chain(next..))
        .map(|(f, id)| (std::mem::replace(&mut f.id, id), id))
        .collect()
}

/// The cached lists after `account_id`'s folders were numbered anew: each
/// goes with its folder from the old id to the new one, and the list of a
/// folder not in `ids` is dropped.
fn renumbered_lists<L>(
    cached: HashMap<(u32, u32), L>,
    account_id: u32,
    ids: &HashMap<u32, u32>,
) -> HashMap<(u32, u32), L>
where
    for<'a> &'a mut L: IntoIterator<Item = &'a mut Message>,
{
    cached
        .into_iter()
        .filter_map(|((a, fid), mut list)| {
            if a != account_id {
                return Some(((a, fid), list));
            }
            let id = *ids.get(&fid)?;
            if id != fid {
                for m in &mut list {
                    m.folder_id = id;
                }
            }
            Some(((a, id), list))
        })
        .collect()
}

/// `account_id`'s messages among `rows`, each given its folder's new id.
fn renumber_rows<'a>(
    rows: impl IntoIterator<Item = &'a mut Message>,
    account_id: u32,
    ids: &HashMap<u32, u32>,
) {
    // 0 is no folder: a message of none, and a folder only just made.
    for m in rows
        .into_iter()
        .filter(|m| m.account_id == account_id && m.folder_id != 0)
    {
        if let Some(&id) = ids.get(&m.folder_id) {
            m.folder_id = id;
        }
    }
}

impl AppModel {
    /// The messages the router sends here (see `AppModel::route`).
    pub(super) fn on_events_folders(&mut self, msg: AppMsg, sender: ComponentSender<Self>) {
        match msg {
            AppMsg::SetFolders {
                account_id,
                folders,
            } => self.on_set_folders(account_id, folders, sender),

            AppMsg::FolderMadeAt {
                account_id,
                asked,
                made,
            } => {
                self.folder_made_at(account_id, &asked, &made);
                self.import_folder_made_at(account_id, &asked, &made);
            }

            AppMsg::SetHierarchy {
                account_id,
                hierarchy,
            } => {
                if self.hierarchies.get(&account_id) != Some(&hierarchy) {
                    self.hierarchies.insert(account_id, hierarchy);
                    if self.folders.contains_key(&account_id) {
                        self.rebuild_sidebar();
                    }
                }
            }

            AppMsg::FolderUnread {
                account_id,
                folder_id,
                unread,
                total,
            } => {
                // A whole-folder mark is in the cache once its count comes
                // back: the chips counted from the cache can be recounted.
                if self.folder_write_settled(account_id, folder_id) {
                    self.schedule_smart_counts(&sender);
                }
                let total_moved = self.take_folder_total(account_id, folder_id, total);
                // A count fetched ahead of a read mark still in the worker's
                // queue: the app's own count (adjusted when the mark was
                // made) stands until the mark is stored, and the server is
                // asked again once it is (#333).
                if self.pending_seen_in_folder(account_id, folder_id) {
                    self.dropped_unread.insert((account_id, folder_id));
                    if total_moved {
                        self.push_unread_counts();
                    }
                    return;
                }
                // Nothing unread left where the notification points: it is
                // answered, wherever the mail was read (#333).
                if unread == 0
                    && crate::desktop::notify::posted_for(account_id)
                        .is_some_and(|(f, _)| f == folder_id)
                {
                    crate::desktop::notify::withdraw_mail(account_id);
                }
                // Likewise while mail is being taken out of the folder: each
                // move changes the server's count before the app hears the
                // move is done, and every change started another sync of the
                // folder, which put the mail back on the list (#255).
                if self
                    .folder_path(account_id, folder_id)
                    .is_some_and(|p| self.pending_moves_in(account_id, &p))
                {
                    self.dropped_unread.insert((account_id, folder_id));
                    return;
                }
                let prev = self.folder_unread.insert((account_id, folder_id), unread);
                if prev != Some(unread) {
                    self.sync_background_folder(account_id, folder_id);
                }
                self.push_unread_counts();
            }

            AppMsg::SeenSettled {
                account_id,
                path,
                uid,
            } => {
                self.pending_seen.remove(&(account_id, path, uid));
                self.pending_seen
                    .retain(|_, (_, at)| at.elapsed() < PENDING_SEEN_MAX);
                // Counts the server sent while the marks were on their way
                // were set aside; with the last one stored, ask for fresh
                // ones, or the badge keeps the app's guess until the next
                // change (#333).
                if !self.pending_seen.keys().any(|(a, _, _)| *a == account_id) {
                    self.resync_dropped_unread(account_id);
                }
                // The index holds the mark now: the smart folders' and tag
                // rows' chips follow it.
                self.schedule_smart_counts(&sender);
            }

            AppMsg::FlagsSettled {
                account_id,
                path,
                uids,
                flag,
                ok,
            } => self.on_flags_settled(account_id, path, uids, flag, ok, &sender),

            AppMsg::Answered {
                account_id,
                path,
                uid,
                forwarded,
            } => {
                let fid = self.folder_by_path(account_id, &path).map(|f| f.id);
                if let Some(fid) = fid {
                    self.show_answered(account_id, fid, uid, forwarded, true);
                }
            }

            AppMsg::TagsSettled {
                account_id,
                path,
                uids,
                keyword,
                ok,
            } => self.on_tags_settled(account_id, path, uids, keyword, ok, &sender),

            AppMsg::TagSettled {
                account_id,
                path,
                uid,
                keyword,
            } => {
                self.tag_write_settled(account_id, &path, uid, &keyword);
                let soon = std::time::Instant::now() + PENDING_TAG_SETTLED;
                if let Some((_, until, _)) =
                    self.pending_tags
                        .get_mut(&(account_id, path, uid, keyword.to_lowercase()))
                {
                    *until = (*until).min(soon);
                }
                self.schedule_smart_counts(&sender);
            }

            AppMsg::MovesSettled {
                account_id,
                path,
                uids,
            } => {
                self.settle_arrivals(account_id, &path, &uids);
                let mut pending = self.pending_moves.borrow_mut();
                for uid in uids {
                    pending.remove(&(account_id, path.clone(), uid));
                }
                pending.retain(|_, at| at.elapsed() < PENDING_MOVE_MAX);
                drop(pending);
                if !self.pending_moves_in(account_id, &path)
                    && !self.pending_seen_in(account_id, &path)
                {
                    self.resync_dropped_unread(account_id);
                }
            }

            AppMsg::FolderUnreadByPath {
                account_id,
                path,
                unread,
                total,
            } => {
                // Resolve against the current list; a path the app no longer
                // knows (folder deleted/renamed under a live watcher) is
                // dropped rather than guessed at.
                let id = self.folder_by_path(account_id, &path).map(|f| f.id);
                let total_moved = id
                    .is_some_and(|folder_id| self.take_folder_total(account_id, folder_id, total));
                if self.pending_seen_in(account_id, &path)
                    || self.pending_moves_in(account_id, &path)
                {
                    if let Some(folder_id) = id {
                        self.dropped_unread.insert((account_id, folder_id));
                    }
                    if total_moved {
                        self.push_unread_counts();
                    }
                    return;
                }
                if let Some(folder_id) = id {
                    if unread == 0
                        && crate::desktop::notify::posted_for(account_id)
                            .is_some_and(|(f, _)| f == folder_id)
                    {
                        crate::desktop::notify::withdraw_mail(account_id);
                    }
                    let prev = self.folder_unread.insert((account_id, folder_id), unread);
                    if prev != Some(unread) {
                        self.sync_background_folder(account_id, folder_id);
                    }
                    self.push_unread_counts();
                }
            }

            AppMsg::BodyHits {
                account_id,
                folder_id,
                hits,
            } => {
                // The whole answer for the sync about to land; the previous
                // one described mail that sync lists again anyway.
                self.body_hits.insert((account_id, folder_id), hits);
            }
            _ => unreachable!("not routed to on_events_folders"),
        }
    }

    /// An account's folder list, from the worker's cache or the server.
    fn on_set_folders(
        &mut self,
        account_id: u32,
        folders: Vec<Folder>,
        sender: ComponentSender<Self>,
    ) {
        self.notifications.emit(NotifyInput::ClearConnectivity);
        // Defence in depth against a wedged session's empty LIST (the
        // worker filters these too): never trade a real folder list
        // for nothing.
        if folders.is_empty()
            && self
                .folders
                .get(&account_id)
                .is_some_and(|old| !old.is_empty())
        {
            return;
        }
        let mut folders = folders;
        self.prepare_folder_list(account_id, &mut folders);
        // Keep the settings editor's folder choices current while open.
        if let Some(acc) = &self.accounts_win {
            acc.emit(crate::ui::accounts::AccountsInput::SetFolderChoices(
                self.folder_choice_map_with(account_id, &folders),
            ));
        }
        self.merge_folder_unread(account_id, &folders);
        keep_known_totals(
            self.folders.get(&account_id).map(Vec::as_slice),
            &mut folders,
        );
        // An identical list — above all the refresh confirming an
        // optimistic folder move, whose local reshape mirrors the
        // worker exactly — changes nothing on screen: skip the rebuild
        // so the sidebar's rows don't vanish and reappear for it.
        let unchanged = self
            .folders
            .get(&account_id)
            .is_some_and(|old| same_folder_list(old, &folders));
        // Ids are list positions, so a folder another client added,
        // renamed or removed shifts them (a refresh re-lists the
        // folders). The open folder and the cached lists follow their
        // folder by path; a list whose folder is gone is dropped.
        // The first listing has nothing to follow from.
        let renumbered = !unchanged
            && self
                .folders
                .get(&account_id)
                .is_some_and(|old| !old.is_empty())
            && self.follow_folder_ids(account_id, &folders);
        let before = self.folders.insert(account_id, folders);
        if before.is_none_or(|old| old.is_empty()) {
            self.filters_can_reach(account_id);
        }
        if renumbered {
            self.refresh_list_display();
        }
        self.push_template_folders();
        // Snoozed mail (#527): the rows follow the folder ids, and an
        // account listed at last can have its mail back.
        self.push_snoozed();
        self.push_receipt_marks();
        self.wake_due();
        if unchanged {
            self.push_unread_counts();
        } else {
            self.rebuild_sidebar();
        }
        self.request_unified_boot(account_id);
        self.schedule_preload(&sender);
        if self.flag_starred_accounts().contains(&account_id) {
            self.refresh_unified_starred(&sender);
        }
        self.index_sent_folders(account_id);
        // A unified view merges one folder per account, and this
        // account's folders may only now have arrived — so the set the
        // completeness flag is measured over just changed. It is
        // otherwise recomputed on `BackfillDone` alone, which meant an
        // account joining after every other one had finished left the
        // list claiming a complete index, or (once its own load
        // landed) spinning with no event left to clear it (#218).
        self.push_index_complete();
    }

    /// A new listing made ready to keep: Exchange's non-mail folders
    /// hidden the first time, hidden folders left out, manual roles laid
    /// over, special folders named in the app's language.
    fn prepare_folder_list(&mut self, account_id: u32, folders: &mut Vec<Folder>) {
        // The first listing of an account is looked over once for
        // Exchange's non-mail folders (#239), which are hidden the
        // way any folder is: the account editor lists them, and can
        // bring any of them back. Noted as done either way, so a
        // folder brought back stays back.
        let seed = self
            .config
            .get(account_id as usize - 1)
            .filter(|cfg| !cfg.folders_seeded)
            .map(|_| crate::models::exchange_non_mail_folders(folders));
        if let Some(seed) = seed {
            if let Some(cfg) = self.config.get_mut(account_id as usize - 1) {
                cfg.folders_seeded = true;
                if let Err(e) = config::save(&self.config) {
                    tracing::warn!("could not note the folder look-over: {e}");
                }
            }
            if !seed.is_empty() {
                tracing::info!("account {account_id}: hiding Exchange's non-mail folders {seed:?}");
                self.hide_folders(account_id, seed);
            }
        }
        // A listing from before a hide (the cache at startup, an
        // answer already on its way) still carries what is hidden.
        if let Some(cfg) = self.config.get(account_id as usize - 1) {
            let d = self.drawn_hierarchy(account_id).delimiter.map(String::from);
            // Manual special-folder assignments (#82) ride over whatever the
            // worker detected; the names come after the look-over above,
            // which goes by the English ones.
            fit_to_account(cfg, d.as_deref(), folders);
        } else {
            // The demo's accounts are not in the config.
            crate::models::localize_special_folder_names(folders);
        }
    }

    /// Store a folder's total (#720) as its count brought it, unless mail
    /// is being moved out of it: each move changes the server's number
    /// before the app hears it is done, and the app's own count stands
    /// until then, as the unread one does. Whether the number changed.
    pub(super) fn take_folder_total(
        &mut self,
        account_id: u32,
        folder_id: u32,
        total: Option<u32>,
    ) -> bool {
        // Mail moved in is counted by the app until its move settles; a
        // count from another connection may already hold it (#676).
        let arriving = self
            .folder_path(account_id, folder_id)
            .is_some_and(|p| self.arriving_in(account_id, &p) > 0);
        !arriving && self.take_counted_total(account_id, folder_id, total)
    }

    /// A count the worker made in turn with its moves (`CountFolder`, #676):
    /// every move sent before it has run, so only mail taken out since
    /// holds it back. Mail moved in since is added on top by
    /// [`Self::shown_total`].
    pub(super) fn take_counted_total(
        &mut self,
        account_id: u32,
        folder_id: u32,
        total: Option<u32>,
    ) -> bool {
        let Some(total) = total else {
            return false;
        };
        let moving = self
            .folder_path(account_id, folder_id)
            .is_some_and(|p| self.pending_moves_in(account_id, &p));
        if moving {
            return false;
        }
        let Some(f) = self
            .folders
            .get_mut(&account_id)
            .and_then(|fs| fs.iter_mut().find(|f| f.id == folder_id))
        else {
            return false;
        };
        let moved = f.total != total;
        f.total = total;
        moved
    }

    /// The total the sidebar shows for a folder: the last count, with the
    /// mail on its way in by moves not yet settled (#676).
    pub(super) fn shown_total(&self, account_id: u32, folder_id: u32) -> Option<u32> {
        let f = self
            .folders
            .get(&account_id)?
            .iter()
            .find(|f| f.id == folder_id)?;
        Some(
            f.total
                .saturating_add(self.arriving_in(account_id, &f.path)),
        )
    }

    /// The app's own change to a folder's total (#720), ahead of the
    /// server's next count: mail taken out, or put back by Undo.
    pub(super) fn bump_folder_total(&mut self, account_id: u32, folder_id: u32, by: i64) {
        if let Some(f) = self
            .folders
            .get_mut(&account_id)
            .and_then(|fs| fs.iter_mut().find(|f| f.id == folder_id))
        {
            f.total = (i64::from(f.total) + by).clamp(0, i64::from(u32::MAX)) as u32;
        }
    }

    /// The new list's unread counts, never trading a known count for a
    /// zero the listing did not measure (see `merged_unread`).
    fn merge_folder_unread(&mut self, account_id: u32, folders: &[Folder]) {
        let unread = merged_unread(
            account_id,
            self.folders.get(&account_id).map(Vec::as_slice),
            &self.folder_unread,
            folders,
        );
        self.folder_unread.retain(|(a, _), _| *a != account_id);
        for (folder_id, n) in unread {
            self.folder_unread.insert((account_id, folder_id), n);
        }
    }

    /// The cached lists, the views and the reader's messages follow their
    /// folders from the old ids to the new. Returns whether any id changed:
    /// the list on show then has rows that name the wrong folder, and needs
    /// [`Self::refresh_list_display`] once the new folders are in place, or
    /// an action on a row took the message with its UID from another folder
    /// (#931).
    #[must_use]
    pub(super) fn renumber_lists(&mut self, account_id: u32, ids: &HashMap<u32, u32>) -> bool {
        let cached = std::mem::take(&mut self.message_cache);
        self.message_cache = renumbered_lists(cached, account_id, ids);
        let slices = std::mem::take(&mut self.unified_slices);
        self.unified_slices = renumbered_lists(slices, account_id, ids);
        if ids.iter().all(|(old, new)| *old == 0 || old == new) {
            return false;
        }
        self.unified_unfilled = std::mem::take(&mut self.unified_unfilled)
            .into_iter()
            .filter_map(|(a, fid)| match a == account_id {
                true => ids.get(&fid).map(|id| (a, *id)),
                false => Some((a, fid)),
            })
            .collect();
        let views = self.tag_view_cache.values_mut();
        let views = views.chain(self.smart_view_cache.values_mut()).flatten();
        let open = self.current.iter_mut().chain(&mut self.current_thread);
        renumber_rows(views.chain(open), account_id, ids);
        for slot in self.list_slots.iter_mut().filter(|s| s.0 == account_id) {
            slot.1 = ids.get(&slot.1).copied().unwrap_or(slot.1);
        }
        true
    }

    /// Ids are list positions: the open folder and the cached lists
    /// follow their folder by path to its new id; a list whose folder is
    /// gone is dropped.
    fn follow_folder_ids(&mut self, account_id: u32, folders: &[Folder]) -> bool {
        let new_ids: HashMap<&str, u32> = folders.iter().map(|f| (f.path.as_str(), f.id)).collect();
        let ids: HashMap<u32, u32> = self
            .folders
            .get(&account_id)
            .into_iter()
            .flatten()
            .filter_map(|f| Some((f.id, *new_ids.get(f.path.as_str())?)))
            .collect();
        let renumbered = self.renumber_lists(account_id, &ids);
        if let Some(sel) = self
            .selected
            .as_mut()
            .filter(|s| s.account_id == account_id)
        {
            if let Some(&id) = new_ids.get(sel.path.as_str()) {
                if std::mem::replace(&mut sel.folder_id, id) != id {
                    // An answer on its way names the old id, and would be
                    // taken for another folder's.
                    let path = sel.path.clone();
                    self.send_to(
                        account_id,
                        MailRequest::LoadMessages {
                            folder_id: id,
                            path,
                        },
                    );
                }
            }
        }
        renumbered
    }

    /// Launch with "All Inboxes" already selected: UnifiedSelected
    /// fired before any folder list existed, so its inbox requests
    /// went nowhere and the list sat empty until the user visited a
    /// folder by hand. The first time an account's folders arrive
    /// while the unified view is up, ask for its inbox — the cache
    /// priming already painted its slice, and this is what brings
    /// in whatever changed since the app last ran.
    fn request_unified_boot(&mut self, account_id: u32) {
        if self.unified && self.unified_boot_requested.insert(account_id) {
            let mine: Vec<(u32, u32, String)> = self
                .unified_targets()
                .into_iter()
                .filter(|(a, _, _)| *a == account_id)
                .collect();
            for (_, folder_id, path) in mine {
                self.send_to(account_id, MailRequest::LoadMessages { folder_id, path });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::types::FolderMessages;
    use crate::models::test_util::msg;

    #[test]
    fn folders_are_numbered_around_the_ones_left_out() {
        let folder = |id: u32, path: &str| Folder {
            id,
            account_id: 1,
            name: path.to_string(),
            path: path.to_string(),
            kind: crate::models::FolderKind::Custom,
            unread: 0,
            total: 0,
            childless: false,
        };
        // Id 1 is a folder the listing leaves out, folder 3 was renamed past
        // folder 4, and "New" was just made.
        let mut folders = [
            folder(2, "Trash"),
            folder(4, "Lists"),
            folder(0, "New"),
            folder(3, "Zoo"),
        ];
        let ids = renumber(&mut folders);
        assert_eq!(folders.each_ref().map(|f| f.id), [2, 3, 4, 5]);
        assert_eq!((ids[&2], ids[&4], ids[&3]), (2, 3, 5));
    }

    #[test]
    fn cached_lists_go_with_their_folders_to_new_ids() {
        // Folder 5 renamed past folder 6: the two change places.
        let cached = HashMap::from([
            ((1, 5), FolderMessages::from(vec![msg(1, 5, 50)])),
            ((1, 6), FolderMessages::from(vec![msg(1, 6, 60)])),
            ((1, 7), FolderMessages::from(vec![msg(1, 7, 70)])),
            ((2, 5), FolderMessages::from(vec![msg(2, 5, 55)])),
        ]);
        let lists = renumbered_lists(cached, 1, &HashMap::from([(5, 6), (6, 5)]));
        let row = |key| lists.get(&key).map(|l| (l[0].uid, l[0].folder_id));
        assert_eq!(row((1, 6)), Some((50, 6)));
        assert_eq!(row((1, 5)), Some((60, 5)));
        assert_eq!(row((1, 7)), None, "its folder is gone");
        assert_eq!(row((2, 5)), Some((55, 5)), "another account's stays");
    }

    #[test]
    fn rows_on_show_go_with_their_folders_to_new_ids() {
        // A folder made between 5 and 6 pushed 6 to 7.
        let mut rows = [msg(1, 5, 1), msg(1, 6, 1), msg(1, 0, 1), msg(2, 6, 1)];
        renumber_rows(&mut rows, 1, &HashMap::from([(5, 5), (6, 7), (0, 6)]));
        assert_eq!(rows.each_ref().map(|m| m.folder_id), [5, 7, 0, 6]);
    }
}
