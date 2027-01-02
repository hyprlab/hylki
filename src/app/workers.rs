//! The mail workers: one per account.

use adw::prelude::*;
use relm4::prelude::*;
use tokio::sync::mpsc::UnboundedSender;

use crate::config::{AccountConfig, Protocol};
use crate::i18n::i18n;
use crate::models::{Account, Folder, FolderKind};
use crate::ui::message_list::MessageListInput;
use crate::ui::message_view::MessageViewInput;
use crate::ui::notifications::NotifyInput;
use crate::ui::sidebar::SidebarInput;
use crate::worker::{self, FlushWhat, MailRequest};

use super::demo::demo_mode;
use super::folders::fit_to_account;
use super::model::AppModel;
use super::msg::AppMsg;
use super::sidebar::set_sidebar_header_compact;
use super::sidebar_peek::SIDEBAR_RAIL_WIDTH;
use super::worker_events::map_event;
use super::AppModelWidgets;

/// The sidebar must know all enabled accounts before it chooses the launch
/// view. A worker reporting late must not leave its cached inbox out.
fn startup_accounts(config: &[AccountConfig]) -> Vec<Account> {
    config
        .iter()
        .enumerate()
        .filter(|(_, c)| c.enabled)
        .map(|(i, c)| Account::from_config(i as u32 + 1, c))
        .collect()
}

/// A Refresh button's two faces: the icon, and the spinner shown while
/// any account is busy.
fn fill_refresh_faces(stack: &gtk::Stack, spinner: &gtk::Spinner) {
    let icon = gtk::Image::from_icon_name("view-refresh-symbolic");
    stack.add_named(&icon, Some("icon"));
    stack.add_named(spinner, Some("spinner"));
    stack.set_visible_child_name("icon");
}

impl AppModel {
    /// Tell the message list whether the folder(s) currently shown are fully
    /// indexed, so it knows whether to expect more rows while scrolling.
    pub(super) fn push_index_complete(&self) {
        self.message_list.emit(MessageListInput::SetIndexComplete(
            self.current_index_complete(),
        ));
    }

    fn current_index_complete(&self) -> bool {
        if self.unified {
            self.unified_targets()
                .iter()
                .all(|(a, f, _)| self.indexed_folders.contains(&(*a, *f)))
        } else if let Some(sel) = &self.selected {
            self.indexed_folders
                .contains(&(sel.account_id, sel.folder_id))
        } else {
            true
        }
    }

    /// (Re)arm the repeating auto-fetch timer to the current interval.
    /// Sockets left open across a suspend or a network drop are dead.
    /// Reconnect drops the stale session, logs in fresh and re-arms IMAP IDLE,
    /// and it unsticks any worker parked inside an IDLE wait, since the
    /// request breaks its select loop. Then reload the visible folder so new
    /// mail appears without waiting for the next auto-fetch.
    fn reconnect_workers(&self, sender: &ComponentSender<Self>) {
        for w in self.workers.values() {
            let _ = w.send(MailRequest::Reconnect);
        }
        sender.input(AppMsg::Refresh);
        // A Gravatar lookup that failed while the network was down gets
        // another go now that it is back (#189).
        self.warm_own_gravatars(sender);
    }

    /// The Refresh buttons and the status bar follow the network (#442).
    fn show_network_state(&self) {
        let offline = !crate::desktop::power::online();
        crate::ui::show_refresh_offline(&self.sidebar_refresh, offline);
        if let Some(button) = self
            .peek_refresh_stack
            .parent()
            .and_downcast::<gtk::Button>()
        {
            crate::ui::show_refresh_offline(&button, offline);
        }
        self.sidebars_emit(SidebarInput::SetOffline(offline));
        self.notifications.emit(NotifyInput::SetOffline(offline));
    }

    /// The work held back on a metered connection may go again: wake every
    /// worker, whose idle loop then picks up what it set aside. A worker
    /// waits on its next request, and a recount is one it does anyway
    /// (#442).
    pub(super) fn saving_data_changed(&self, was: bool) {
        if was && !crate::desktop::power::saving_data() {
            tracing::info!("saving data no longer: resuming the work done ahead");
            for w in self.workers.values() {
                let _ = w.send(MailRequest::RefreshUnread);
            }
        }
    }

    pub(super) fn arm_auto_fetch(&mut self, sender: &ComponentSender<Self>) {
        if let Some(id) = self.auto_fetch_source.take() {
            id.remove();
        }
        if self.fetch_interval_secs > 0 {
            let input = sender.input_sender().clone();
            let secs = self.fetch_interval_secs.min(u32::MAX as u64) as u32;
            let id = gtk::glib::timeout_add_seconds_local(secs, move || {
                // Offline the check would only fail, and a Refresh would
                // try anyway (#442).
                if crate::desktop::power::online() {
                    let _ = input.send(AppMsg::Refresh);
                }
                gtk::glib::ControlFlow::Continue
            });
            self.auto_fetch_source = Some(id);
        }
    }

    /// Send a request to a specific account's worker.
    ///
    /// A request that takes mail out of a folder is recorded in
    /// `pending_moves` and followed by a [`MailRequest::Settle`], so the
    /// mail stays off that folder's list until the worker has run it,
    /// whichever of the many move paths sent it. Where the mail goes is kept
    /// in `pending_into`, so the destination's total counts it at once.
    pub(super) fn send_to(&self, account_id: u32, req: MailRequest) {
        let Some(worker) = self.workers.get(&account_id) else {
            return;
        };
        // One message's body is asked for by something the user did: a
        // passphrase prompt cancelled before may be asked again (#792).
        if matches!(req, MailRequest::LoadBody { .. }) {
            crate::mail::pgp::new_open();
        }
        let taken = match &req {
            MailRequest::MoveMessage { path, uid, dest }
            | MailRequest::MarkSpam { path, uid, dest }
            | MailRequest::MarkHam { path, uid, dest } => {
                Some((path.clone(), vec![*uid], Some(dest.clone())))
            }
            MailRequest::MoveMessages { path, uids, dest }
            | MailRequest::MarkHamMany { path, uids, dest } => {
                Some((path.clone(), uids.clone(), Some(dest.clone())))
            }
            MailRequest::PurgeMessages { path, uids } => Some((path.clone(), uids.clone(), None)),
            _ => None,
        };
        let _ = worker.send(req);
        if let Some((path, uids, dest)) = taken {
            let now = std::time::Instant::now();
            let mut pending = self.pending_moves.borrow_mut();
            let mut into = self.pending_into.borrow_mut();
            for uid in &uids {
                pending.insert((account_id, path.clone(), *uid), now);
                if let Some(dest) = &dest {
                    into.insert((account_id, path.clone(), *uid), dest.clone());
                }
            }
            let _ = worker.send(MailRequest::Settle { path, uids });
        }
    }

    /// Before anything reads the cache on disk: an account removed since the
    /// last start has moved the ones after it up a place, and their cached
    /// mail has to move with them (see `Cache::claim_accounts`). Unmatched,
    /// an account would read the mail of the one that held its place, so
    /// the cache stays shut, the app's connection included, until a later
    /// claim succeeds.
    fn claim_cached_accounts(&mut self) {
        if self.config.is_empty() {
            return;
        }
        let owners: Vec<(u32, String)> = self
            .config
            .iter()
            .enumerate()
            .map(|(i, a)| (i as u32 + 1, a.email.clone()))
            .collect();
        let Some(cache) = self.cache.take().or_else(|| {
            crate::cache::Cache::open_to_claim()
                .map_err(|e| tracing::warn!("cache unavailable to match to the accounts: {e}"))
                .ok()
        }) else {
            return;
        };
        match cache.claim_for(&owners) {
            Ok(()) => self.cache = Some(cache),
            Err(e) => {
                tracing::error!("cache: could not match the cached mail to the accounts: {e}");
                self.notice_error(i18n(
                    "Cached mail is not shown: it could not be matched to the accounts",
                ));
            }
        }
    }

    /// Once at start, with no worker writing yet: rows of folders the accounts
    /// do not have go (see `Cache::drop_rows_of_missing_folders`).
    fn tidy_cached_folders(&self) {
        let Some(cache) = self.cache.as_ref().filter(|_| !demo_mode()) else {
            return;
        };
        let on_a_server: Vec<(u32, Vec<String>)> = self
            .config
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                matches!(
                    a.protocol,
                    Protocol::Imap | Protocol::Graph | Protocol::Jmap
                )
            })
            .map(|(i, a)| (i as u32 + 1, a.hidden_folders.clone()))
            .collect();
        let started = std::time::Instant::now();
        match cache.drop_rows_of_missing_folders(&on_a_server) {
            Ok(0) => {}
            Ok(gone) => tracing::info!(
                "cache: dropped {gone} messages of folders the accounts do not have, in {:?}",
                started.elapsed()
            ),
            Err(e) => tracing::warn!("cache: could not drop rows of missing folders: {e}"),
        }
    }

    /// List every enabled account with the folders the cache holds for it, so
    /// the sidebar is whole before any worker has reported: they report one
    /// by one, and the view picked on the first would miss the rest.
    fn list_accounts_from_cache(&mut self) {
        let accounts = startup_accounts(&self.config);
        // Layout not remembered: an account starts folded up. Only on
        // arrival, so opening it by hand sticks for the session.
        if !self.remember_sidebar {
            for a in &accounts {
                let known = self.accounts.iter().any(|old| old.email == a.email);
                if !known && !self.collapsed.contains(&a.email) {
                    self.collapsed.push(a.email.clone());
                }
            }
        }
        self.accounts = accounts;
        let Some(cache) = &self.cache else { return };
        for account in &self.accounts {
            let account_id = account.id;
            let Some(c) = self.config.get(account_id as usize - 1) else {
                continue;
            };
            let mut folders = cache.load_folders(account_id);
            if folders.is_empty() {
                continue;
            }
            let hierarchy = cache.load_imap_hierarchy(account_id);
            let delimiter = hierarchy
                .as_ref()
                .map_or_else(
                    || crate::models::FolderHierarchy::inferred(&folders).delimiter,
                    |h| h.delimiter,
                )
                .map(String::from);
            if let Some(h) = hierarchy {
                self.hierarchies.insert(account_id, h);
            }
            fit_to_account(c, delimiter.as_deref(), &mut folders);
            for f in folders.iter().filter(|f| f.unread > 0) {
                self.folder_unread.insert((account_id, f.id), f.unread);
            }
            self.folders.insert(account_id, folders);
        }
    }

    /// Paint the mail panes straight from the disk cache, before any worker
    /// has spoken: every enabled account's inbox is loaded synchronously at
    /// startup, so "All Inboxes" (the launch view) is full the instant the
    /// window appears. The workers' own cache-first loads and syncs then
    /// replace each slice with whatever changed since the app last ran.
    fn prime_from_cache(&mut self) {
        let Some(cache) = &self.cache else { return };
        for account in &self.accounts {
            let Some(folders) = self.folders.get(&account.id) else {
                continue;
            };
            // The folders counting filters file into (#116) as well, so the
            // tray menu can list their unread mail before any sync.
            let counted = |f: &&Folder| {
                !matches!(
                    f.kind,
                    FolderKind::Inbox | FolderKind::Trash | FolderKind::Junk
                ) && self
                    .filters
                    .iter()
                    .any(|r| r.count_unread && r.files_into(&account.email, &f.path))
            };
            let inbox = folders.iter().find(|f| f.kind == FolderKind::Inbox);
            for f in inbox.into_iter().chain(folders.iter().filter(counted)) {
                let messages = cache.load_messages(account.id, &f.path, f.id);
                if !messages.is_empty() {
                    self.message_cache
                        .insert((account.id, f.id), messages.into());
                }
            }
        }
    }

    /// Spawn one worker per configured account (or a single mock worker when no
    /// account is configured).
    fn spawn_workers(&mut self, sender: &ComponentSender<Self>) {
        self.id_owners = self.config.iter().map(|c| c.email.clone()).collect();
        self.message_list
            .emit(MessageListInput::SetOwnAddresses(self.own_addresses()));
        // account_id is the config index + 1 (a load-bearing invariant), so we keep
        // every account's slot but only spawn a worker for enabled ones — disabled
        // accounts simply have no worker (no sync, no sidebar presence). With no
        // accounts configured, the app is blank — the sample/demo data only appears
        // when explicitly requested via HYLKI_DEMO (so removing all real accounts
        // doesn't fall back to fake content).
        if self.config.is_empty() {
            if demo_mode() {
                for account_id in [1, 2, 3] {
                    let worker = self.spawn_worker(account_id, None, sender);
                    self.workers.insert(account_id, worker);
                }
            }
        } else {
            for account_id in 1..=self.config.len() as u32 {
                let Some(account) = self.worker_account(account_id) else {
                    continue;
                };
                let worker = self.spawn_worker(account_id, Some(account), sender);
                self.workers.insert(account_id, worker);
                // Anything left queued by a previous run has to show up now, not
                // only after the next failed send.
                self.send_to(account_id, MailRequest::LoadOutbox);
            }
        }
    }

    /// The account as its worker is given it; `None` when it is off.
    pub(super) fn worker_account(&self, account_id: u32) -> Option<AccountConfig> {
        let mut account = self
            .config
            .get(account_id.checked_sub(1)? as usize)
            .filter(|a| a.enabled)?
            .clone();
        // Copying to On This Computer (#552) needs it there, and on.
        account.copy_to_local &= self.config.iter().any(|c| c.is_local() && c.enabled);
        Some(account)
    }

    pub(super) fn spawn_worker(
        &self,
        account_id: u32,
        account: Option<AccountConfig>,
        sender: &ComponentSender<Self>,
    ) -> UnboundedSender<MailRequest> {
        let input = sender.input_sender().clone();
        let generation = self.worker_generation;
        worker::spawn(account_id, account, move |event| {
            let _ = input.send(AppMsg::FromWorker {
                generation,
                msg: Box::new(map_event(account_id, event)),
            });
        })
    }

    /// Tear down all workers and reconnect from the current config.
    pub(super) fn reconnect_all(&mut self, sender: &ComponentSender<Self>) {
        self.workers.clear();
        self.follow_account_ids();
        let config = &self.config;
        self.troubles.keep(|id| {
            config
                .get((id as usize).wrapping_sub(1))
                .is_some_and(|c| c.enabled)
        });
        // What the workers dropped here have yet to say goes unheard.
        self.worker_generation += 1;
        self.folders.clear();
        self.folder_unread.clear();
        self.hierarchies.clear();
        self.selected = None;
        self.unified = false;
        self.tag_view = None;
        self.smart_view = None;
        self.unified_slices.clear();
        self.message_cache.clear();
        self.body_cache.clear();
        self.attachments.clear();
        self.sync_attachment_drawer();
        self.attachments_loading = false;
        self.attachment_cache.clear();
        self.current = None;
        self.busy.clear();
        self.update_busy_indicator();
        self.show_message(None, false);
        self.message_list.emit(MessageListInput::SetLoading);
        // The sidebar still shows the view selected; it picks it again, and
        // says so, once the account behind it is listed with its folders.
        // Without this the list stayed empty until another folder was
        // clicked and the first one clicked again.
        self.sidebar.emit(SidebarInput::Reannounce);
        // What is left of a sweeping change stays undone: the chunks the old
        // workers hold are never answered for.
        self.drop_sweeps();
        self.unified_boot_requested.clear();
        self.claim_cached_accounts();
        // Their folders only: the view picked again reads its newest messages
        // from the cache itself, and whole inboxes would hold up the window.
        self.list_accounts_from_cache();
        self.rebuild_sidebar();
        self.spawn_workers(sender);
        self.stop_cut_off_transfers();
        self.stop_cut_off_import(sender);
    }

    /// Spin the header's Refresh while any account syncs (the rail's own
    /// refresh button mirrors this via `SidebarInput::SetBusy`).
    fn set_header_refresh_busy(&self, busy: bool) {
        let face = if busy { "spinner" } else { "icon" };
        for (spinner, stack) in [
            (&self.sidebar_refresh_spinner, &self.sidebar_refresh_stack),
            (&self.peek_refresh_spinner, &self.peek_refresh_stack),
        ] {
            spinner.set_spinning(busy);
            stack.set_visible_child_name(face);
        }
    }

    /// Spin the refresh button (header and rail) while anything is happening
    /// in the background — an account sync, or bulk moves/deletions still
    /// being applied on the server. The at-a-glance "working on something"
    /// signal; the status bar has the words.
    pub(super) fn update_busy_indicator(&self) {
        let busy = !self.busy.is_empty() || self.bulk_pending > 0 || self.copies_left > 0;
        self.sidebars_emit(SidebarInput::SetBusy(busy));
        self.set_header_refresh_busy(busy);
    }

    /// The messages the router sends here (see `AppModel::route`).
    pub(super) fn on_workers(&mut self, msg: AppMsg, sender: ComponentSender<Self>) {
        match msg {
            AppMsg::Refresh => {
                self.resend_launcher_count();
                if self.showing_contacts && !demo_mode() {
                    super::contacts::sync_contact_books(&sender, true, 0);
                }
                // The monitor can be wrong about the network (one with no
                // default route): a Refresh asked for while it says offline
                // tries the servers anyway (#442).
                if !crate::desktop::power::online() {
                    crate::desktop::power::try_anyway();
                }
                if self.unified {
                    let reqs = self.unified_targets();
                    for (account_id, folder_id, path) in reqs {
                        self.send_to(account_id, MailRequest::LoadMessages { folder_id, path });
                    }
                    self.refresh_unified_starred(&sender);
                } else {
                    match self.selected.clone() {
                        Some(sel) => self.send_to(
                            sel.account_id,
                            MailRequest::LoadMessages {
                                folder_id: sel.folder_id,
                                path: sel.path,
                            },
                        ),
                        None => {
                            for w in self.workers.values() {
                                let _ = w.send(MailRequest::Reconnect);
                            }
                        }
                    }
                }
                // Only the visible folder (and the IDLE-watched inbox) re-synced
                // above; every other folder's unread chip would drift until it
                // was selected. Have each account re-check them all.
                for w in self.workers.values() {
                    let _ = w.send(MailRequest::RefreshUnread);
                }
                // A tag view lists what the index holds, and the index only
                // learns a folder's flags when that folder syncs: have the
                // accounts in scope re-read their keywords (#166).
                self.sync_tag_keywords();
                // The same for the stars and read state a Smart Folder or
                // the Starred view lists (#532).
                self.sync_view_flags();
            }

            AppMsg::SystemResumed => {
                // The dock may have come back from the lock screen without
                // the badge; nothing else would send it again.
                self.resend_launcher_count();
                // logind and the clock check both report the same wake.
                let now = std::time::Instant::now();
                if self
                    .last_wake
                    .is_some_and(|t| now - t < std::time::Duration::from_secs(30))
                {
                    return;
                }
                self.last_wake = Some(now);
                // Realign the auto-fetch timer to now; its monotonic countdown
                // did not advance during sleep.
                self.arm_auto_fetch(&sender);
                // Still rejoining the Wi-Fi: a reconnect now would fail and
                // leave the account offline until the next auto-fetch.
                // NetworkBack does it once the network is up.
                if !crate::desktop::power::online() {
                    return;
                }
                self.troubles.forget_unshown();
                self.reconnect_workers(&sender);
                super::contacts::sync_own_contact_books(&sender);
                // The network monitor can lag the wake by a moment and call a
                // dead network up; one more pass shortly after catches that.
                let input = sender.input_sender().clone();
                gtk::glib::timeout_add_seconds_local_once(20, move || {
                    let _ = input.send(AppMsg::Refresh);
                });
            }

            AppMsg::NetworkBack => {
                self.show_network_state();
                // Errors from while it was down say nothing about now.
                self.notifications
                    .emit(NotifyInput::ClearConnectivity(None));
                self.troubles.forget_unshown();
                self.reconnect_workers(&sender);
                super::contacts::sync_own_contact_books(&sender);
                // What waited in the Outbox goes now. An IMAP account sends
                // it as its session comes back, but JMAP, Graph and POP3 only
                // send when asked, so their mail sat there until a manual
                // retry (#442).
                let queued: Vec<u32> = self
                    .outbox_by_account
                    .iter()
                    .filter(|(_, items)| !items.is_empty())
                    .map(|(id, _)| *id)
                    .collect();
                for account_id in queued {
                    self.send_to(account_id, MailRequest::FlushOutbox { what: FlushWhat::Waiting });
                }
            }

            AppMsg::NetworkLost => self.show_network_state(),

            AppMsg::MeteredChanged => {
                // The flag has already flipped, so before it the connection
                // was the other way.
                let was = self.metered_save_data && !crate::desktop::power::metered();
                self.saving_data_changed(was);
            }

            AppMsg::LauncherCountLost => self.resend_launcher_count(),

            AppMsg::WindowInFront => {
                self.arrivals.clear();
                self.resend_launcher_count();
            }
            _ => unreachable!("not routed to on_workers"),
        }
    }

    /// The header Refresh's icon/spinner faces, and its click.
    pub(super) fn init_refresh_buttons(
        &self,
        widgets: &AppModelWidgets,
        sender: &ComponentSender<Self>,
    ) {
        {
            fill_refresh_faces(&self.sidebar_refresh_stack, &self.sidebar_refresh_spinner);
            self.sidebar_refresh
                .set_child(Some(&self.sidebar_refresh_stack));
            let s = sender.input_sender().clone();
            self.sidebar_refresh.connect_clicked(move |_| {
                let _ = s.send(AppMsg::Refresh);
            });
            // Long-press slides the status bar down — the place to see what
            // the spinner is spinning about. Claiming the sequence keeps the
            // release from also firing the button's click (a refresh).
            let long = gtk::GestureLongPress::new();
            let s = sender.input_sender().clone();
            long.connect_pressed(move |gesture, _, _| {
                gesture.set_state(gtk::EventSequenceState::Claimed);
                let _ = s.send(AppMsg::ToggleNotifications);
            });
            self.sidebar_refresh.add_controller(long);
        }
        // The peek panel's Refresh: the same icon/spinner faces.
        fill_refresh_faces(&self.peek_refresh_stack, &self.peek_refresh_spinner);
        // Started with no network: orange from the first frame (#442).
        if !crate::desktop::power::online() {
            self.show_network_state();
        }
        if self.rail_active {
            widgets
                .sidebar_split
                .set_min_sidebar_width(SIDEBAR_RAIL_WIDTH);
            widgets
                .sidebar_split
                .set_max_sidebar_width(SIDEBAR_RAIL_WIDTH);
        } else {
            let width = self.sidebar_width();
            widgets.sidebar_split.set_min_sidebar_width(width);
            widgets.sidebar_split.set_max_sidebar_width(width);
        }
        if self.rail_active || self.account_rail_now() {
            set_sidebar_header_compact(
                &widgets.sidebar_header,
                &self.sidebar_title,
                &widgets.sidebar_menu,
                &self.sidebar_refresh,
                &self.sidebar_rail_head,
                self.rail_active,
                self.rail_column(),
            );
        }
        // The floating sidebar is the expanded one, the account rail and all.
        let width = self.peek_sidebar_width();
        widgets.peek_split.set_min_sidebar_width(width);
        widgets.peek_split.set_max_sidebar_width(width);
    }

    pub(super) fn prime_and_connect(&mut self, sender: &ComponentSender<Self>) {
        self.claim_cached_accounts();
        self.tidy_cached_folders();
        self.list_accounts_from_cache();
        self.prime_from_cache();
        self.refresh_tag_css();
        if self.filters.iter().any(|r| r.needs_contacts()) {
            self.saved_addresses.refresh();
        }
        self.message_list
            .emit(MessageListInput::SetTags(self.tags.clone()));
        self.message_view
            .emit(MessageViewInput::SetTags(self.tags.clone()));
        // Build the whole sidebar once before the workers report individually.
        // This also refreshes the faces on our own mail (#189).
        if self.accounts.is_empty() {
            self.refresh_own_faces();
        } else {
            self.rebuild_sidebar();
        }
        self.warm_own_gravatars(sender);
        self.spawn_workers(sender);
        // The sidebar gives the launch view's account a while to list its
        // folders once it is listed itself (#642). An account whose worker
        // never lists it at all must not leave the window without a view.
        let s = self.sidebar.sender().clone();
        gtk::glib::timeout_add_seconds_local_once(30, move || {
            let _ = s.send(SidebarInput::DropStart);
        });
    }
}

/// Watch GNOME Online Accounts so a change there (account removed, Mail
/// toggled) is reflected in Hylki live, no restart needed. The watcher
/// debounces signal bursts and snapshots GOA on its own thread;
/// reconciliation happens on GoaChanged.
pub(super) fn watch_system_events(sender: &ComponentSender<AppModel>) {
    crate::services::goa::watch_changes({
        let s = sender.input_sender().clone();
        move |state| {
            let _ = s.send(AppMsg::GoaChanged(state));
        }
    });
    // Watch for resume-from-sleep: suspended IMAP sockets die silently, so
    // on wake we reconnect every worker and refresh, otherwise no new mail
    // arrives until the next auto-fetch (#322). logind is instant but out
    // of the Flatpak's reach; the clock check covers it there.
    crate::desktop::power::watch_resume({
        let s = sender.input_sender().clone();
        move || {
            let _ = s.send(AppMsg::SystemResumed);
        }
    });
    crate::desktop::power::watch_clock_gap({
        let s = sender.input_sender().clone();
        move || {
            let _ = s.send(AppMsg::SystemResumed);
        }
    });
    // A dock that has just (re)started holds no badge until we send it.
    crate::desktop::launcher_badge::watch_dock({
        let s = sender.input_sender().clone();
        move || {
            let _ = s.send(AppMsg::LauncherCountLost);
        }
    });
    crate::desktop::power::watch_network({
        let s = sender.input_sender().clone();
        move |change| {
            let _ = s.send(match change {
                crate::desktop::power::NetworkChange::Back => AppMsg::NetworkBack,
                crate::desktop::power::NetworkChange::Lost => AppMsg::NetworkLost,
                crate::desktop::power::NetworkChange::Metered(_) => AppMsg::MeteredChanged,
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::children::sidebar_output_msg;
    use crate::app::worker_events::map_event;
    use crate::worker::WorkerEvent;
    use crate::app::types::UnifiedView;
    use crate::ui::sidebar::SidebarOutput;

    #[test]
    fn startup_keeps_enabled_accounts_in_their_config_slots() {
        let mut disabled = crate::config::blank_account();
        disabled.enabled = false;
        let mut separate = crate::config::blank_account();
        separate.in_unified = false;
        let accounts = startup_accounts(&[crate::config::blank_account(), disabled, separate]);
        assert_eq!(accounts.iter().map(|a| a.id).collect::<Vec<_>>(), [1, 3]);
        assert!(startup_accounts(&[]).is_empty());
    }

    #[test]
    fn sidebar_and_worker_outputs_map_to_app_messages() {
        let dbg = |m: AppMsg| format!("{m:?}");
        assert_eq!(
            dbg(sidebar_output_msg(SidebarOutput::UnifiedSelected)),
            dbg(AppMsg::UnifiedSelected(UnifiedView::Kind(
                FolderKind::Inbox
            )))
        );
        assert_eq!(
            dbg(sidebar_output_msg(SidebarOutput::UnifiedTagsSelected)),
            dbg(AppMsg::TagSelected {
                keyword: None,
                account: None
            })
        );
        assert_eq!(
            dbg(map_event(3, WorkerEvent::BulkComplete)),
            dbg(AppMsg::BulkComplete)
        );
        assert_eq!(
            dbg(map_event(
                3,
                WorkerEvent::AttachmentsScanned {
                    folder_path: "INBOX".into(),
                    added: 1,
                    remaining: 2
                }
            )),
            dbg(AppMsg::AttachmentsScanned {
                account_id: 3,
                folder_path: "INBOX".into(),
                added: 1,
                remaining: 2
            })
        );
    }
}
