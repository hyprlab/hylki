//! Import Mail… (#398): message files, mbox files and Maildir folders
//! stored in a folder of any account that takes mail, and Import… in the
//! window of a message opened from a file. On This Computer imports by
//! itself (see `worker::local::import`); for an account on a server each
//! message is read off the disk as its turn comes and handed to its worker,
//! a few at a time, so what is clicked meanwhile is not kept waiting.

use std::collections::{HashMap, HashSet, VecDeque};

use adw::prelude::*;
use relm4::prelude::*;

use crate::i18n::{i18n, i18n_f, ni18n_f};
use crate::models::{Folder, FolderHierarchy, FolderKind};
use crate::ui::mail_import::{ImportAccount, ImportRequest};
use crate::ui::notifications::NotifyInput;
use crate::worker::import_plan::{
    message_id_of, read_mail, sent_at, ImportItem, ImportMail, MailSource, INBOX,
};
use crate::worker::{FromFile, MailRequest, Stored};

use super::account_ids::{NewIds, REMOVED};
use super::model::AppModel;
use super::msg::AppMsg;

/// Messages read or at a worker at once. Each is held whole in memory, and
/// a worker serves one request at a time.
const IN_FLIGHT: usize = 2;

/// Messages refused in a row before the rest are left alone: the account is
/// full or out of reach, and thousands more would fail the same way.
const GIVE_UP_AFTER: usize = 5;

/// An import of more messages than this says that it has started: the
/// window that asked for it is gone, and the mail takes a while to show.
const SAY_STARTED: usize = 20;

/// Where some of an import's mail goes.
#[derive(Debug, Clone, PartialEq)]
struct Dest {
    account_id: u32,
    path: String,
    /// Made for the import, so nothing is in it yet.
    new_folder: bool,
}

struct Item {
    source: MailSource,
    /// Its place in [`MailImport::dests`].
    dest: usize,
    tried: bool,
}

/// One message handed out, and the path it was sent to, which the server
/// may have put elsewhere since.
struct Out {
    item: Item,
    path: String,
}

/// One message as the reading thread has it.
#[derive(Debug)]
pub(crate) struct ReadMail {
    mail: ImportMail,
    message_id: Option<String>,
    sent: Option<i64>,
}

/// The import under way, everything asked for since it started together.
#[derive(Default)]
pub(super) struct MailImport {
    dests: Vec<Dest>,
    queue: VecDeque<Item>,
    out: HashMap<u64, Out>,
    /// The messages each folder was given, for one that is in the import
    /// twice.
    given: HashSet<(usize, String)>,
    total: usize,
    stored: usize,
    held: usize,
    /// Marked as deleted by their mbox file.
    left_out: usize,
    failed: usize,
    failed_in_a_row: usize,
    /// The first failure's reason, for the report.
    error: Option<String>,
}

impl MailImport {
    fn add(&mut self, dest: Dest, sources: impl IntoIterator<Item = MailSource>) {
        let at = match self
            .dests
            .iter()
            .position(|d| d.account_id == dest.account_id && d.path == dest.path)
        {
            Some(at) => at,
            None => {
                self.dests.push(dest);
                self.dests.len() - 1
            }
        };
        let before = self.queue.len();
        self.queue.extend(sources.into_iter().map(|source| Item {
            source,
            dest: at,
            tried: false,
        }));
        self.total += self.queue.len() - before;
    }

    /// The next message to read, now under way as `token`.
    fn hand_out(&mut self, token: u64) -> Option<MailSource> {
        if self.out.len() >= IN_FLIGHT {
            return None;
        }
        let item = self.queue.pop_front()?;
        let source = item.source.clone();
        let path = self.dests[item.dest].path.clone();
        self.out.insert(token, Out { item, path });
        Some(source)
    }

    /// A message is read: what to ask of which account, or `None` when it
    /// goes no further.
    fn read(
        &mut self,
        token: u64,
        read: Result<Option<ReadMail>, String>,
    ) -> Option<(u32, MailRequest)> {
        let read = match read {
            Ok(Some(read)) => read,
            Ok(None) => {
                self.out.remove(&token)?;
                self.left_out += 1;
                return None;
            }
            Err(e) => {
                self.out.remove(&token)?;
                self.count_failed(e);
                return None;
            }
        };
        let out = self.out.get_mut(&token)?;
        let (dest, tried) = (out.item.dest, out.item.tried);
        if let Some(id) = read.message_id {
            if !self.given.insert((dest, id)) && !tried {
                self.out.remove(&token);
                self.held += 1;
                return None;
            }
        }
        let to = &self.dests[dest];
        out.path = to.path.clone();
        let has = |f| read.mail.flags.contains(f);
        Some((
            to.account_id,
            MailRequest::ImportRaw {
                token,
                path: to.path.clone(),
                seen: has('S'),
                flagged: has('F'),
                keywords: Vec::new(),
                from_file: Some(FromFile {
                    answered: has('R'),
                    received: read.sent,
                    // A message tried before may have been stored after all.
                    new_folder: to.new_folder && !tried,
                }),
                raw: read.mail.raw,
            },
        ))
    }

    /// The worker's answer for `token`; false when it is not this import's.
    fn answered(&mut self, token: u64, result: &Result<Stored, String>) -> bool {
        let Some(out) = self.out.remove(&token) else {
            return false;
        };
        match result {
            Ok(stored) => {
                match stored {
                    Stored::New => self.stored += 1,
                    Stored::AlreadyThere => self.held += 1,
                }
                self.failed_in_a_row = 0;
            }
            // Its folder turned out to be somewhere else, or it has a second
            // try coming: a connection that dropped is back for that one.
            Err(_) if self.dests[out.item.dest].path != out.path || !out.item.tried => {
                self.queue.push_front(Item {
                    tried: true,
                    ..out.item
                });
            }
            Err(e) => {
                tracing::warn!("import: a message could not be stored: {e}");
                let account_id = self.dests[out.item.dest].account_id;
                self.count_failed(e.clone());
                if self.failed_in_a_row >= GIVE_UP_AFTER {
                    self.drop_queued(account_id);
                }
            }
        }
        true
    }

    fn count_failed(&mut self, e: String) {
        self.failed += 1;
        self.failed_in_a_row += 1;
        self.error.get_or_insert(e);
    }

    /// Leave alone what still waits for an account, counted as failed.
    fn drop_queued(&mut self, account_id: u32) {
        let before = self.queue.len();
        let dests = &self.dests;
        self.queue
            .retain(|i| dests[i.dest].account_id != account_id);
        self.failed += before - self.queue.len();
    }

    /// The accounts have new ids: the rest still goes to the same ones.
    pub(super) fn follow_accounts(&mut self, ids: &NewIds) {
        for d in &mut self.dests {
            ids.follow(&mut d.account_id);
        }
    }

    /// Let go of what waits for an account that is no longer `there`. One
    /// that was removed is not counted as a failure.
    fn let_go(&mut self, there: impl Fn(u32) -> bool) {
        let before = self.queue.len();
        let dests = &self.dests;
        self.queue.retain(|i| dests[i.dest].account_id != REMOVED);
        self.total -= before - self.queue.len();
        for account_id in self.dests.iter().map(|d| d.account_id).collect::<Vec<_>>() {
            if account_id == REMOVED || there(account_id) {
                continue;
            }
            let failed = self.failed;
            self.drop_queued(account_id);
            if self.failed > failed {
                self.error
                    .get_or_insert_with(|| i18n("the connection to the server was restarted"));
            }
        }
    }

    /// A message read for an account that is not there to take it.
    fn not_taken(&mut self, token: u64) {
        let Some(out) = self.out.remove(&token) else {
            return;
        };
        if self.dests[out.item.dest].account_id == REMOVED {
            self.total -= 1;
        } else {
            self.count_failed(i18n("the connection to the server was restarted"));
        }
    }

    /// The server put a folder made at `asked` at `made`.
    fn folder_made_at(&mut self, account_id: u32, asked: &str, made: &str) {
        for d in &mut self.dests {
            if d.account_id == account_id && d.path == asked {
                d.path = made.to_string();
            }
        }
    }

    fn done(&self) -> usize {
        self.stored + self.held + self.left_out + self.failed
    }

    fn is_over(&self) -> bool {
        self.queue.is_empty() && self.out.is_empty()
    }
}

/// The folders to have for mail kept in `folder` (its levels between
/// slashes, the Inbox as [`INBOX`]), the outermost first and the one the
/// mail goes in last. A character the account's names can't hold is written
/// as a dash.
fn paths_for(h: &FolderHierarchy, inbox: &str, folder: &str) -> Result<Vec<String>, String> {
    let mut levels = folder.split('/').peekable();
    let mut paths: Vec<String> = Vec::new();
    if levels.peek().is_some_and(|l| l.eq_ignore_ascii_case(INBOX)) {
        levels.next();
        paths.push(inbox.to_string());
    }
    for level in levels {
        let leaf = h.leaf_for(level).or_else(|why| match h.delimiter {
            Some(d) => h.leaf_for(&level.replace(d, "-")),
            None => Err(why),
        })?;
        let parent = paths.last().map(String::as_str).unwrap_or_default();
        let path = h.child(parent, &leaf).ok_or_else(|| {
            if parent.is_empty() {
                i18n("This account cannot have folders at the top level.")
            } else {
                i18n("Folders on this account cannot hold other folders.")
            }
        })?;
        paths.push(path);
    }
    Ok(paths)
}

/// No account takes mail: only Microsoft 365 or POP3 ones are here.
pub(super) fn nowhere_to_import() -> String {
    i18n("No account here takes imported mail. Add On This Computer in Settings → Accounts.")
}

/// What a finished import says: it lands in a folder that may not be on
/// screen.
fn report(stored: usize, held: usize) -> String {
    let n = stored.to_string();
    if stored == 0 {
        return i18n("That mail is already there");
    }
    if held == 0 {
        return ni18n_f(
            "Imported one message",
            "Imported {n} messages",
            stored as u32,
            &[("n", &n)],
        );
    }
    ni18n_f(
        "Imported one message, {held} already there",
        "Imported {n} messages, {held} already there",
        stored as u32,
        &[("n", &n), ("held", &held.to_string())],
    )
}

/// Each folder's name with those of the folders above it.
fn full_names(folders: &[Folder], h: &FolderHierarchy) -> Vec<(String, String)> {
    folders
        .iter()
        .map(|f| {
            let mut name = f.name.clone();
            let mut above = h.parent(&f.path);
            while !above.is_empty() {
                let named = folders.iter().find(|p| p.path == above);
                name = format!("{} / {name}", named.map_or(above.as_str(), |p| &p.name));
                above = h.parent(&above);
            }
            (f.path.clone(), name)
        })
        .collect()
}

impl AppModel {
    /// The folders of an account mail can be imported into: an Inbox on On
    /// This Computer too, which lists one only while it holds mail.
    pub(super) fn import_folders(&self, account_id: u32) -> Vec<Folder> {
        let mut folders = self.folders.get(&account_id).cloned().unwrap_or_default();
        let local = self
            .account_config(account_id)
            .is_some_and(|c| c.is_local());
        if local && !folders.iter().any(|f| f.kind == FolderKind::Inbox) {
            folders.insert(
                0,
                Folder {
                    id: 0,
                    account_id,
                    name: i18n("Inbox"),
                    path: INBOX.to_string(),
                    kind: FolderKind::Inbox,
                    unread: 0,
                    total: 0,
                    childless: false,
                },
            );
        }
        folders
    }

    /// Main Menu → Import Mail…: the import window, or, while mail is being
    /// imported, how far it is and a way to stop it.
    fn show_mail_import(&self, sender: &ComponentSender<Self>) {
        if let Some(import) = &self.mail_import {
            self.ask_stop_import(import, sender);
            return;
        }
        let active = self.active_account();
        let mut ids: Vec<u32> = self
            .ordered_emails()
            .iter()
            .filter_map(|e| self.accounts.iter().find(|a| a.email == *e))
            .map(|a| a.id)
            .collect();
        let all = ids.len();
        ids.retain(|id| self.can_receive(*id));
        let some_cannot = ids.len() < all;
        let accounts: Vec<ImportAccount> = ids
            .into_iter()
            .map(|id| {
                let folders = self.import_folders(id);
                // The folder in view, else the Inbox.
                let open = self
                    .selected
                    .as_ref()
                    .filter(|s| s.account_id == id && !self.unified)
                    .map(|s| s.path.clone());
                let inbox = folders.iter().find(|f| f.kind == FolderKind::Inbox);
                ImportAccount {
                    id,
                    name: self.account_label(id),
                    start: open.or_else(|| inbox.map(|f| f.path.clone())),
                    folders: full_names(&folders, &self.drawn_hierarchy(id)),
                }
            })
            .filter(|a| !a.folders.is_empty())
            .collect();
        if accounts.is_empty() {
            self.notice_error(nowhere_to_import());
            return;
        }
        let at = accounts.iter().position(|a| a.id == active).unwrap_or(0);
        let s = sender.input_sender().clone();
        crate::ui::mail_import::show(
            self.window.upcast_ref(),
            accounts,
            at,
            some_cannot,
            move |request| s.emit(AppMsg::MailImportChosen(Box::new(request))),
        );
    }

    fn ask_stop_import(&self, import: &MailImport, sender: &ComponentSender<Self>) {
        let dialog = adw::AlertDialog::new(
            Some(&i18n("Mail Is Being Imported")),
            Some(&i18n_f(
                "{done} of {total} messages are done. What is imported already stays if you stop.",
                &[
                    ("done", &import.done().to_string()),
                    ("total", &import.total.to_string()),
                ],
            )),
        );
        dialog.add_response("cancel", &i18n("Keep Importing"));
        dialog.add_response("stop", &i18n("Stop Import"));
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        dialog.set_response_appearance("stop", adw::ResponseAppearance::Destructive);
        let s = sender.clone();
        dialog.connect_response(Some("stop"), move |_, _| s.input(AppMsg::StopMailImport));
        dialog.present(Some(&self.window));
    }

    /// The import window's answer.
    fn import_chosen(&mut self, request: ImportRequest, sender: &ComponentSender<Self>) {
        let ImportRequest {
            account_id,
            into,
            sources,
            items,
        } = request;
        let count = items.len();
        if self
            .account_config(account_id)
            .is_some_and(|c| c.is_local())
        {
            self.send_to(account_id, MailRequest::ImportMail { sources, into });
        } else if let Some(into) = into {
            let dest = Dest {
                account_id,
                path: into,
                new_folder: false,
            };
            self.mail_import
                .get_or_insert_default()
                .add(dest, items.into_iter().map(|i| i.source));
        } else if !self.import_by_folder(account_id, items) {
            return;
        }
        self.say_started(count, account_id);
        self.pump_import(sender);
    }

    /// Queue each message for the folder it was kept in, making the ones
    /// the account does not have. False, with word why, when one can't be.
    fn import_by_folder(&mut self, account_id: u32, items: Vec<ImportItem>) -> bool {
        let Some(h) = self.hierarchy_for_change(account_id) else {
            return false;
        };
        let inbox = self
            .inbox_of(account_id)
            .map_or(INBOX, |f| f.path.as_str())
            .to_string();
        // Folder by folder, in the order the files have them.
        let mut folders: Vec<(String, Vec<MailSource>)> = Vec::new();
        let mut at: HashMap<String, usize> = HashMap::new();
        for item in items {
            let folder = item.folder.unwrap_or_else(|| INBOX.to_string());
            let i = *at.entry(folder.clone()).or_insert_with(|| {
                folders.push((folder, Vec::new()));
                folders.len() - 1
            });
            folders[i].1.push(item.source);
        }
        let mut planned = Vec::new();
        for (folder, sources) in folders {
            match paths_for(&h, &inbox, &folder) {
                Ok(paths) => planned.push((paths, sources)),
                Err(why) => {
                    self.notice_error(why);
                    return false;
                }
            }
        }
        let mut made: HashSet<String> = HashSet::new();
        for (paths, sources) in planned {
            for path in &paths {
                if self.folder_by_path(account_id, path).is_none() {
                    self.create_folder(account_id, path.clone());
                    made.insert(path.clone());
                }
            }
            let Some(path) = paths.last() else { continue };
            let dest = Dest {
                account_id,
                path: path.clone(),
                new_folder: made.contains(path),
            };
            self.mail_import.get_or_insert_default().add(dest, sources);
        }
        true
    }

    fn say_started(&self, count: usize, account_id: u32) {
        if count > SAY_STARTED {
            self.show_toast(&adw::Toast::new(&i18n_f(
                "Importing {n} messages to {account}…",
                &[
                    ("n", &count.to_string()),
                    ("account", &self.account_label(account_id)),
                ],
            )));
        }
    }

    /// Import… in the window of a file: its messages, by their keys in
    /// `file_raws`, into `dest`. They are imported whether or not the
    /// window stays open.
    fn import_open_files(
        &mut self,
        keys: Vec<(u32, u32)>,
        account_id: u32,
        dest: String,
        sender: &ComponentSender<Self>,
    ) {
        let sources: Vec<MailSource> = keys
            .iter()
            .filter_map(|key| self.file_raws.get(key))
            .map(|f| MailSource::Open {
                raw: f.raw.clone(),
                flags: f.flags.clone(),
            })
            .collect();
        let count = sources.len();
        self.mail_import.get_or_insert_default().add(
            Dest {
                account_id,
                path: dest,
                new_folder: false,
            },
            sources,
        );
        self.say_started(count, account_id);
        self.pump_import(sender);
    }

    /// Read the next messages, or wind the import up.
    fn pump_import(&mut self, sender: &ComponentSender<Self>) {
        let Some(import) = self.mail_import.as_mut() else {
            return;
        };
        while let Some(source) = import.hand_out(self.next_transfer) {
            let token = self.next_transfer;
            self.next_transfer += 1;
            let s = sender.input_sender().clone();
            std::thread::spawn(move || {
                let read = read_mail(&source)
                    .map(|mail| {
                        mail.map(|mail| ReadMail {
                            message_id: message_id_of(&mail.raw),
                            sent: sent_at(&mail.raw),
                            mail,
                        })
                    })
                    .map_err(|e| e.to_string());
                let _ = s.send(AppMsg::ImportRead { token, read });
            });
        }
        if import.is_over() {
            self.finish_import();
            return;
        }
        let text = i18n_f(
            "Importing {done} of {total} messages…",
            &[
                ("done", &import.done().to_string()),
                ("total", &import.total.to_string()),
            ],
        );
        self.notifications.emit(NotifyInput::SetStatus(text));
    }

    /// Everything is through: a fresh look at the folders the mail went
    /// into, and how it went.
    fn finish_import(&mut self) {
        let Some(import) = self.mail_import.take() else {
            return;
        };
        self.notifications
            .emit(NotifyInput::SetStatus(self.copy_status()));
        for dest in &import.dests {
            if let Some(folder_id) = self
                .folder_by_path(dest.account_id, &dest.path)
                .map(|f| f.id)
            {
                self.send_to(
                    dest.account_id,
                    MailRequest::SyncFolder {
                        folder_id,
                        path: dest.path.clone(),
                    },
                );
            }
        }
        tracing::info!(
            "import: {} message(s) stored, {} already there, {} marked deleted, {} failed",
            import.stored,
            import.held,
            import.left_out,
            import.failed
        );
        let mut names: Vec<String> = Vec::new();
        for dest in import.dests.iter().filter(|d| d.account_id != REMOVED) {
            let name = self.account_label(dest.account_id);
            if !names.contains(&name) {
                names.push(name);
            }
        }
        self.report_import(
            &names.join(", "),
            (import.stored, import.held, import.failed),
            import.error.as_deref(),
        );
    }

    fn report_import(
        &self,
        account: &str,
        (stored, held, failed): (usize, usize, usize),
        error: Option<&str>,
    ) {
        if stored + held > 0 {
            self.show_toast(&adw::Toast::new(&report(stored, held)));
        }
        if failed > 0 {
            self.notice_error(ni18n_f(
                "One message could not be imported to {account}: {error}",
                "{n} messages could not be imported to {account}: {error}",
                failed as u32,
                &[
                    ("n", &failed.to_string()),
                    ("account", account),
                    ("error", error.unwrap_or_default()),
                ],
            ));
        }
    }

    /// A worker's answer to an `ImportRaw`, `true` when `token` was one of
    /// the import's.
    pub(super) fn import_answered(
        &mut self,
        token: u64,
        result: &Result<Stored, String>,
        sender: &ComponentSender<Self>,
    ) -> bool {
        let ours = self
            .mail_import
            .as_mut()
            .is_some_and(|i| i.answered(token, result));
        if ours {
            self.pump_import(sender);
        }
        ours
    }

    /// The server put a folder of the import's elsewhere (#554).
    pub(super) fn import_folder_made_at(&mut self, account_id: u32, asked: &str, made: &str) {
        if let Some(import) = self.mail_import.as_mut() {
            import.folder_made_at(account_id, asked, made);
        }
    }

    /// An account's worker stopped with what it was asked: those messages
    /// go to the new one.
    pub(super) fn fail_stalled_import(&mut self, account_id: u32, sender: &ComponentSender<Self>) {
        let Some(import) = self.mail_import.as_mut() else {
            return;
        };
        let stalled: Vec<u64> = import
            .out
            .iter()
            .filter(|(_, o)| import.dests[o.item.dest].account_id == account_id)
            .map(|(token, _)| *token)
            .collect();
        for token in stalled {
            import.answered(
                token,
                &Err(i18n("the connection to the server was restarted")),
            );
        }
        self.pump_import(sender);
    }

    /// The workers were replaced: the mail for an account that has none now,
    /// removed or switched off, is not imported. What the old workers still
    /// have is answered for.
    pub(super) fn stop_cut_off_import(&mut self, sender: &ComponentSender<Self>) {
        let Some(import) = self.mail_import.as_mut() else {
            return;
        };
        import.let_go(|id| self.workers.contains_key(&id));
        self.pump_import(sender);
    }

    /// The messages the router sends here (see `AppModel::route`).
    pub(super) fn on_mail_import(&mut self, msg: AppMsg, sender: ComponentSender<Self>) {
        match msg {
            AppMsg::ImportMail => self.show_mail_import(&sender),
            AppMsg::MailImportChosen(request) => self.import_chosen(*request, &sender),
            AppMsg::ImportFilesTo {
                keys,
                account_id,
                dest,
            } => self.import_open_files(keys, account_id, dest, &sender),
            AppMsg::ImportRead { token, read } => {
                let Some(import) = self.mail_import.as_mut() else {
                    return;
                };
                // Old mail that was never read is not new mail.
                if let Ok(Some(ReadMail {
                    message_id: Some(id),
                    ..
                })) = &read
                {
                    self.imported_ids.insert(id.clone());
                }
                if let Some((account_id, req)) = import.read(token, read) {
                    if self.workers.contains_key(&account_id) {
                        self.send_to(account_id, req);
                    } else if let Some(import) = self.mail_import.as_mut() {
                        import.not_taken(token);
                    }
                }
                self.pump_import(&sender);
            }
            // The messages at a worker still land; the rest are let go.
            AppMsg::StopMailImport => {
                if let Some(import) = self.mail_import.as_mut() {
                    import.total -= import.queue.len();
                    import.queue.clear();
                }
                self.pump_import(&sender);
            }
            AppMsg::MailImported {
                account_id,
                stored,
                held,
                failed,
                error,
            } => {
                let account = self.account_label(account_id);
                self.report_import(&account, (stored, held, failed), error.as_deref());
            }
            _ => unreachable!("not routed to on_mail_import"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dest(path: &str) -> Dest {
        Dest {
            account_id: 1,
            path: path.into(),
            new_folder: true,
        }
    }

    fn sources(n: usize) -> Vec<MailSource> {
        vec![MailSource::Message("x.eml".into()); n]
    }

    fn mail(id: &str) -> Result<Option<ReadMail>, String> {
        Ok(Some(ReadMail {
            mail: ImportMail {
                raw: Vec::new(),
                flags: "RS".into(),
                keywords: Vec::new(),
            },
            message_id: Some(id.into()),
            sent: Some(5),
        }))
    }

    fn refused() -> Result<Stored, String> {
        Err("full".into())
    }

    #[test]
    fn a_message_is_read_sent_and_counted() {
        let mut i = MailImport::default();
        i.add(dest("Work"), sources(3));
        assert!(i.hand_out(1).is_some() && i.hand_out(2).is_some());
        // No more than two at once.
        assert!(i.hand_out(3).is_none());
        let Some((
            1,
            MailRequest::ImportRaw {
                path,
                seen: true,
                flagged: false,
                from_file: Some(f),
                ..
            },
        )) = i.read(1, mail("a@x"))
        else {
            panic!("not sent");
        };
        assert_eq!(path, "Work");
        assert_eq!(
            (f.answered, f.received, f.new_folder),
            (true, Some(5), true)
        );
        // The same message a second time goes no further.
        assert!(i.read(2, mail("a@x")).is_none());
        assert!(i.answered(1, &Ok(Stored::New)));
        assert!(!i.answered(9, &Ok(Stored::New)));
        assert!(i.hand_out(3).is_some());
        // Marked as deleted in its file.
        assert!(i.read(3, Ok(None)).is_none());
        assert!(i.is_over());
        assert_eq!((i.stored, i.held, i.left_out, i.done()), (1, 1, 1, 3));
    }

    #[test]
    fn an_import_goes_on_to_the_same_accounts() {
        let to = |account_id| Dest {
            account_id,
            ..dest("Work")
        };
        let mut i = MailImport::default();
        i.add(to(2), sources(2));
        i.add(to(3), sources(2));
        i.add(to(4), sources(3));
        i.hand_out(1);
        // 1 and 3 were removed, and 4, now 2, is switched off.
        i.follow_accounts(&NewIds::from_pairs([(2, 1), (4, 2)]));
        i.let_go(|id| id == 1);
        let Some((1, _)) = i.read(1, mail("a@x")) else {
            panic!("not sent to the account it was for");
        };
        i.answered(1, &Ok(Stored::New));
        assert_eq!(i.queue.len(), 1);
        assert_eq!((i.total, i.stored, i.failed), (5, 1, 3));
        // One read while its account went is let go too.
        i.hand_out(2);
        i.follow_accounts(&NewIds::from_pairs([]));
        i.not_taken(2);
        assert!(i.is_over() && i.done() == i.total);
    }

    #[test]
    fn a_failure_is_tried_once_more_and_looked_for_first() {
        let mut i = MailImport::default();
        i.add(dest("Work"), sources(1));
        i.hand_out(1);
        i.read(1, mail("a@x"));
        i.answered(1, &refused());
        assert_eq!(i.failed, 0);
        i.hand_out(2);
        let Some((_, MailRequest::ImportRaw { from_file, .. })) = i.read(2, mail("a@x")) else {
            panic!("not sent again");
        };
        assert!(!from_file.unwrap().new_folder);
        i.answered(2, &refused());
        assert!(i.is_over());
        assert_eq!((i.failed, i.error.as_deref()), (1, Some("full")));
    }

    #[test]
    fn an_account_that_takes_nothing_is_given_up_on() {
        let mut i = MailImport::default();
        i.add(dest("Work"), sources(100));
        let mut token = 0;
        while !i.is_over() {
            token += 1;
            assert!(token < 20, "went on");
            i.hand_out(token);
            i.read(token, mail(&token.to_string()));
            i.answered(token, &refused());
        }
        assert_eq!(i.failed, 100);
    }

    #[test]
    fn a_folder_the_server_put_elsewhere_is_followed() {
        let mut i = MailImport::default();
        i.add(dest("Work"), sources(2));
        i.hand_out(1);
        i.read(1, mail("a@x"));
        i.folder_made_at(1, "Work", "INBOX.Work");
        i.answered(1, &refused());
        i.hand_out(2);
        let Some((_, MailRequest::ImportRaw { path, .. })) = i.read(2, mail("a@x")) else {
            panic!("not sent again");
        };
        assert_eq!(path, "INBOX.Work");
    }

    #[test]
    fn kept_folders_become_the_accounts_own_paths() {
        let slash = FolderHierarchy::imap(Some('/'), Some(String::new()));
        let courier = FolderHierarchy::imap(Some('.'), Some("INBOX.".into()));
        assert_eq!(paths_for(&slash, "INBOX", INBOX).unwrap(), ["INBOX"]);
        assert_eq!(
            paths_for(&slash, "INBOX", "Work/2025").unwrap(),
            ["Work", "Work/2025"]
        );
        // A dot separates folders there, so a name can't hold it.
        assert_eq!(
            paths_for(&courier, "INBOX", "Work/v2.0").unwrap(),
            ["INBOX.Work", "INBOX.Work.v2-0"]
        );
        // Thunderbird's folders below its Inbox.
        assert_eq!(
            paths_for(&slash, "INBOX", "Inbox/Bills").unwrap(),
            ["INBOX", "INBOX/Bills"]
        );
        let flat = FolderHierarchy::imap(None, Some(String::new()));
        assert!(paths_for(&flat, "INBOX", "Work/2025").is_err());
    }

    #[test]
    fn folders_are_listed_with_the_ones_above_them() {
        let folder = |path: &str, name: &str| Folder {
            id: 1,
            account_id: 1,
            name: name.into(),
            path: path.into(),
            kind: FolderKind::Custom,
            unread: 0,
            total: 0,
            childless: false,
        };
        let h = FolderHierarchy::imap(Some('.'), Some("INBOX.".into()));
        assert_eq!(
            full_names(&[folder("INBOX.a", "A"), folder("INBOX.a.b", "B")], &h),
            [
                ("INBOX.a".to_string(), "A".to_string()),
                ("INBOX.a.b".to_string(), "A / B".to_string())
            ]
        );
    }
}
