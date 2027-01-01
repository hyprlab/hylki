//! Delete Old Messages… (#842): a folder can have its mail go to Trash once
//! it has passed an age chosen for that folder.
//!
//! The server only says which messages are old enough
//! ([`MailRequest::FindOld`]). The same answer is the number in the dialog
//! and the list of what is moved, and the move is the one a deleted
//! selection makes (`sweep.rs`), so it works alike on every kind of account
//! and what it takes can be found in Trash.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use adw::prelude::*;
use relm4::prelude::*;

use crate::config::{AgeUnit, MailAge};
use crate::i18n::{i18n, i18n_f, ni18n_f};
use crate::models::{Folder, FolderHierarchy, FolderKind, Message};
use crate::ui::message_list::MessageListInput;
use crate::worker::MailRequest;

use super::folders::{kind_label, rekey_folder_key};
use super::hierarchy::follow_rename;
use super::model::AppModel;
use super::msg::AppMsg;
use super::sidebar::folder_key;

/// The first look after launch waits for the accounts to connect.
const FIRST_LOOK: Duration = Duration::from_secs(60);
/// How often the folders are gone through for one that is due.
const LOOK_EVERY: Duration = Duration::from_secs(60 * 60);
/// How long a folder is left alone once looked at, in seconds. By the wall
/// clock, which goes on while the computer sleeps.
const DUE_AFTER: i64 = 6 * 60 * 60;
/// The dialog counts once its number has stood still this long.
const COUNT_AFTER: Duration = Duration::from_millis(300);
/// What the dialog offers for a folder with no age yet.
const FIRST_AGE: (u32, AgeUnit) = (30, AgeUnit::Days);
const MOST: f64 = 999.0;

#[derive(Debug)]
pub(crate) enum OldMailMsg {
    /// Go through the folders that have an age.
    Look,
    /// The dialog shows another age: count again.
    Count {
        account_id: u32,
        path: String,
        age: MailAge,
    },
    /// The age numbered by this generation has stood still.
    CountNow(u32),
    /// The dialog's switch between once and automatically was flipped.
    Switched,
    /// The dialog's answer: do it now and from now on; no age turns it off.
    Save {
        account_id: u32,
        path: String,
        age: Option<MailAge>,
    },
    /// The dialog's other answer: do it now, this once.
    Once {
        account_id: u32,
        path: String,
        age: MailAge,
    },
    /// A worker's answer to [`MailRequest::FindOld`].
    Found { gen: u32, uids: Option<Vec<u32>> },
}

/// What has a folder's old mail looked for.
#[derive(Clone, Copy, PartialEq)]
enum Why {
    /// The folder has an age, and was due.
    Due,
    /// It was given that age in the dialog just now.
    Saved,
    /// Asked for in the dialog this once, with no age kept.
    Once,
}

/// What a request sent to a worker was for.
struct Ask {
    account_id: u32,
    path: String,
    age: MailAge,
    why: Why,
}

/// The dialog's number, which its worker is still to give.
struct Count {
    gen: u32,
    account_id: u32,
    path: String,
    age: MailAge,
}

/// What the open dialog knows of the mail old enough right now.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Counted {
    Counting,
    Known(usize),
    Failed,
}

/// The parts of the open dialog that follow its switch and the count.
#[allow(deprecated)] // adw::MessageDialog, see ui::dialog
struct Shown {
    dialog: gtk::glib::WeakRef<adw::MessageDialog>,
    switch: adw::SwitchRow,
    /// The number and its unit.
    age_row: gtk::Box,
    label: gtk::Label,
    /// The folder had an age when the dialog opened.
    was_on: bool,
    counted: Counted,
}

impl Shown {
    #[allow(deprecated)]
    fn refresh(&self) {
        let Some(dialog) = self.dialog.upgrade() else {
            return;
        };
        let auto = self.switch.is_active();
        let turning_off = self.was_on && !auto;
        self.age_row.set_sensitive(!turning_off);
        self.label.set_text(&if turning_off {
            i18n("Old messages will stay in this folder.")
        } else {
            count_text(self.counted)
        });
        dialog.set_response_label(
            "go",
            &if turning_off {
                i18n("Turn Off")
            } else if auto {
                i18n("Save")
            } else {
                i18n("Move to Trash")
            },
        );
        dialog.set_response_enabled(
            "go",
            auto || turning_off || self.counted != Counted::Known(0),
        );
    }
}

#[derive(Default)]
pub(super) struct OldMail {
    gen: u32,
    asks: HashMap<u32, Ask>,
    /// When each folder, by its sidebar key, was last looked at.
    last: HashMap<String, i64>,
    count: Option<Count>,
    /// The dialog last opened.
    shown: Option<Shown>,
}

impl OldMail {
    /// The accounts changed: what was asked for them is not answered any
    /// more. A folder that was due is looked at again when it next is.
    pub(super) fn forget_asks(&mut self) {
        self.asks.clear();
        self.count = None;
    }
}

/// The folders this is offered for. Junk and Trash have settings of their
/// own, and the other kinds hold what was put there on purpose.
pub(crate) fn takes_an_age(kind: FolderKind) -> bool {
    matches!(kind, FolderKind::Inbox | FolderKind::Custom)
}

/// Whether a folder's sidebar key is one of the account `email`.
pub(super) fn in_account(key: &str, email: &str) -> bool {
    key.strip_prefix(email).is_some_and(|k| k.starts_with('\t'))
}

fn send(sender: &ComponentSender<AppModel>, msg: OldMailMsg) {
    sender.input(AppMsg::OldMail(msg));
}

fn unit_label(unit: AgeUnit) -> String {
    match unit {
        AgeUnit::Days => i18n("Days"),
        AgeUnit::Weeks => i18n("Weeks"),
        AgeUnit::Months => i18n("Months"),
        AgeUnit::Years => i18n("Years"),
    }
}

/// What the dialog says about the mail old enough right now.
fn count_text(counted: Counted) -> String {
    match counted {
        Counted::Counting => i18n("Counting messages…"),
        Counted::Known(0) => i18n("No messages are that old yet."),
        Counted::Known(n) => ni18n_f(
            "{count} message will be moved now.",
            "{count} messages will be moved now.",
            n as u32,
            &[("count", &n.to_string())],
        ),
        Counted::Failed => i18n("The messages could not be counted."),
    }
}

/// The number typed, whether or not the field was left; `None` while it is
/// not one the field takes.
fn typed_count(text: &str) -> Option<u32> {
    let n: u32 = text.trim().parse().ok()?;
    (1..=MOST as u32).contains(&n).then_some(n)
}

/// Which of the messages found go. The server's answer is a moment old:
/// one starred here meanwhile stays, and so does one already on its way
/// out. `reading` are the messages open in the reader, which are not taken
/// away from under the user.
fn to_trash(
    found: Vec<u32>,
    rows: &[Message],
    leaving: &HashSet<u32>,
    reading: &HashSet<u32>,
) -> Vec<u32> {
    let starred: HashSet<u32> = rows.iter().filter(|m| m.starred).map(|m| m.uid).collect();
    found
        .into_iter()
        .filter(|uid| !starred.contains(uid) && !leaving.contains(uid) && !reading.contains(uid))
        .collect()
}

impl AppModel {
    /// Called once the window is built.
    pub(super) fn start_old_mail(&self, sender: &ComponentSender<Self>) {
        let s = sender.clone();
        gtk::glib::timeout_add_local_once(FIRST_LOOK, move || {
            send(&s, OldMailMsg::Look);
            gtk::glib::timeout_add_local(LOOK_EVERY, move || {
                send(&s, OldMailMsg::Look);
                gtk::glib::ControlFlow::Continue
            });
        });
    }

    pub(super) fn on_old_mail(&mut self, msg: OldMailMsg, sender: &ComponentSender<Self>) {
        match msg {
            OldMailMsg::Look => self.look_for_old_mail(),
            OldMailMsg::Count {
                account_id,
                path,
                age,
            } => {
                let gen = self.next_old_mail_gen();
                self.old_mail.count = Some(Count {
                    gen,
                    account_id,
                    path,
                    age,
                });
                self.show_counted(Counted::Counting);
                let s = sender.clone();
                gtk::glib::timeout_add_local_once(COUNT_AFTER, move || {
                    send(&s, OldMailMsg::CountNow(gen));
                });
            }
            OldMailMsg::CountNow(gen) => {
                let Some(count) = self.old_mail.count.as_ref().filter(|c| c.gen == gen) else {
                    return;
                };
                let (account_id, path) = (count.account_id, count.path.clone());
                let sent = count
                    .age
                    .cutoff(chrono::Utc::now())
                    .is_some_and(|before| self.ask_old(account_id, path, before, gen));
                if !sent {
                    self.show_old_count(gen, None);
                }
            }
            OldMailMsg::Save {
                account_id,
                path,
                age,
            } => self.save_mail_age(account_id, path, age),
            OldMailMsg::Switched => {
                if let Some(shown) = &self.old_mail.shown {
                    shown.refresh();
                }
            }
            OldMailMsg::Once {
                account_id,
                path,
                age,
            } => self.ask_for_trash(account_id, path, age, Why::Once),
            OldMailMsg::Found { gen, uids } => {
                if self.old_mail.count.as_ref().is_some_and(|c| c.gen == gen) {
                    self.show_old_count(gen, uids.as_deref());
                } else if let Some(ask) = self.old_mail.asks.remove(&gen) {
                    self.trash_old(ask, uids);
                }
            }
        }
    }

    fn next_old_mail_gen(&mut self) -> u32 {
        self.old_mail.gen = self.old_mail.gen.wrapping_add(1);
        self.old_mail.gen
    }

    /// Ask an account's worker; false when it has none.
    fn ask_old(&self, account_id: u32, path: String, before: i64, gen: u32) -> bool {
        self.workers
            .get(&account_id)
            .is_some_and(|w| w.send(MailRequest::FindOld { path, before, gen }).is_ok())
    }

    fn show_old_count(&mut self, gen: u32, uids: Option<&[u32]>) {
        if self.old_mail.count.as_ref().is_some_and(|c| c.gen == gen) {
            self.old_mail.count = None;
            self.show_counted(uids.map_or(Counted::Failed, |u| Counted::Known(u.len())));
        }
    }

    fn show_counted(&mut self, counted: Counted) {
        if let Some(shown) = &mut self.old_mail.shown {
            shown.counted = counted;
            shown.refresh();
        }
    }

    /// Ask for an age, whether it is for this once or from now on, saying how
    /// many messages it would take now.
    #[allow(deprecated)] // adw::MessageDialog, see ui::dialog
    pub(super) fn show_mail_age(
        &mut self,
        account_id: u32,
        path: String,
        sender: &ComponentSender<Self>,
    ) {
        let (Some(folder), Some(email)) = (
            self.folder_by_path(account_id, &path).cloned(),
            self.email_of(account_id),
        ) else {
            return;
        };
        if self
            .folder_path_for(account_id, FolderKind::Trash)
            .is_none()
        {
            self.notice_error(i18n_f(
                "No {v1} folder available",
                &[("v1", &kind_label(FolderKind::Trash))],
            ));
            return;
        }
        let set = self.mail_ages.get(&folder_key(&email, &path)).cloned();
        let (count, unit) = set
            .as_ref()
            .and_then(|a| Some((a.count, AgeUnit::from_key(&a.unit)?)))
            .unwrap_or(FIRST_AGE);

        let mut body = i18n_f(
            "Messages in “{name}” older than this move to Trash. Starred messages stay.",
            &[("name", &folder.name)],
        );
        if self.gmail_labels(account_id) {
            body.push(' ');
            body.push_str(&i18n("On Gmail they lose their other labels too."));
        }
        let dialog = crate::ui::dialog::message_dialog(
            Some(&self.window),
            Some(&i18n("Delete Old Messages")),
            Some(&body),
        );

        let spin = gtk::SpinButton::with_range(1.0, MOST, 1.0);
        spin.set_value(f64::from(count));
        spin.set_activates_default(true);
        spin.update_property(&[gtk::accessible::Property::Label(&i18n(
            "Delete Old Messages",
        ))]);
        let labels: Vec<String> = AgeUnit::ALL.into_iter().map(unit_label).collect();
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let units = gtk::DropDown::from_strings(&labels);
        let at = AgeUnit::ALL.iter().position(|u| *u == unit).unwrap_or(0);
        units.set_selected(at as u32);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        row.set_halign(gtk::Align::Center);
        row.append(&spin);
        row.append(&units);
        let switch = adw::SwitchRow::new();
        switch.set_title(&i18n("Delete automatically"));
        switch.set_subtitle(&i18n("Keeps checking this folder for old messages"));
        switch.set_active(set.is_some());
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("boxed-list");
        list.append(&switch);
        let label = gtk::Label::new(None);
        label.set_wrap(true);
        label.set_justify(gtk::Justification::Center);
        label.add_css_class("dim-label");
        let extra = gtk::Box::new(gtk::Orientation::Vertical, 12);
        extra.append(&row);
        extra.append(&list);
        extra.append(&label);
        // Wide enough for its buttons to stay side by side whatever the switch
        // names them.
        extra.set_size_request(340, -1);
        dialog.set_extra_child(Some(&extra));

        dialog.add_response("cancel", &i18n("Cancel"));
        // Named by `Shown::refresh` for what it will do.
        dialog.add_response("go", &i18n("Save"));
        dialog.set_response_appearance("go", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("go"));
        dialog.set_close_response("cancel");
        let shown = Shown {
            dialog: dialog.downgrade(),
            switch: switch.clone(),
            age_row: row,
            label,
            was_on: set.is_some(),
            counted: Counted::Counting,
        };
        shown.refresh();
        self.old_mail.shown = Some(shown);
        let s = sender.clone();
        switch.connect_active_notify(move |_| send(&s, OldMailMsg::Switched));

        let chosen = {
            let (spin, units) = (spin.clone(), units.clone());
            move || {
                let unit = AgeUnit::ALL
                    .get(units.selected() as usize)
                    .copied()
                    .unwrap_or(FIRST_AGE.1);
                let count =
                    typed_count(&spin.text()).unwrap_or_else(|| spin.value_as_int().max(1) as u32);
                MailAge::new(count, unit)
            }
        };
        let recount = {
            let (s, path, chosen) = (sender.clone(), path.clone(), chosen.clone());
            move || {
                send(
                    &s,
                    OldMailMsg::Count {
                        account_id,
                        path: path.clone(),
                        age: chosen(),
                    },
                );
            }
        };
        recount();
        let again = recount.clone();
        // As it is typed, not only once the field is left.
        spin.connect_changed(move |_| again());
        units.connect_selected_notify(move |_| recount());

        let s = sender.clone();
        dialog.connect_response(None, move |_, response| {
            if response != "go" {
                return;
            }
            let path = path.clone();
            let answer = match (switch.is_active(), set.is_some()) {
                (false, false) => OldMailMsg::Once {
                    account_id,
                    path,
                    age: chosen(),
                },
                (auto, _) => OldMailMsg::Save {
                    account_id,
                    path,
                    age: auto.then(&chosen),
                },
            };
            send(&s, answer);
        });
        dialog.present();
    }

    fn save_mail_age(&mut self, account_id: u32, path: String, age: Option<MailAge>) {
        let Some(email) = self.email_of(account_id) else {
            return;
        };
        let key = folder_key(&email, &path);
        let changed = match &age {
            Some(age) => self.mail_ages.insert(key, age.clone()).as_ref() != Some(age),
            None => self.mail_ages.remove(&key).is_some(),
        };
        if changed {
            self.save_settings();
        }
        if let Some(age) = age {
            self.ask_for_trash(account_id, path, age, Why::Saved);
        }
    }

    /// Ask after every folder that has an age and was not looked at lately.
    fn look_for_old_mail(&mut self) {
        if !crate::desktop::power::online() {
            return;
        }
        let now = crate::datefmt::now();
        let due: Vec<(u32, String, MailAge)> = self
            .accounts
            .iter()
            .filter_map(|a| Some((a, self.folders.get(&a.id)?)))
            .flat_map(|(a, folders)| {
                folders.iter().filter_map(|f| {
                    let key = folder_key(&a.email, &f.path);
                    let age = self.mail_ages.get(&key)?.clone();
                    let last = self.old_mail.last.get(&key);
                    // A clock set back makes a folder due, not never due.
                    let rested = last.is_none_or(|t| !(0..DUE_AFTER).contains(&(now - t)));
                    rested.then(|| (a.id, f.path.clone(), age))
                })
            })
            .collect();
        for (account_id, path, age) in due {
            self.ask_for_trash(account_id, path, age, Why::Due);
        }
    }

    fn ask_for_trash(&mut self, account_id: u32, path: String, age: MailAge, why: Why) {
        let Some(before) = age.cutoff(chrono::Utc::now()) else {
            return;
        };
        // One answer a folder: an older question's is no longer wanted.
        self.old_mail
            .asks
            .retain(|_, a| a.account_id != account_id || a.path != path);
        let gen = self.next_old_mail_gen();
        if self.ask_old(account_id, path.clone(), before, gen) {
            self.old_mail.asks.insert(
                gen,
                Ask {
                    account_id,
                    path,
                    age,
                    why,
                },
            );
        }
    }

    /// A folder's old mail is known: it goes to Trash, unless the folder or
    /// its age changed since it was asked for.
    fn trash_old(&mut self, ask: Ask, found: Option<Vec<u32>>) {
        let Ask {
            account_id,
            path,
            age,
            why,
        } = ask;
        let Some(found) = found else {
            match why {
                Why::Due => {}
                Why::Saved => self.notice_error(i18n(
                    "The old messages could not be moved now. They will be at a later check.",
                )),
                Why::Once => self.notice_error(i18n("The old messages could not be moved.")),
            }
            return;
        };
        let Some(email) = self.email_of(account_id) else {
            return;
        };
        let key = folder_key(&email, &path);
        let folder = self
            .folder_by_path(account_id, &path)
            .filter(|f| takes_an_age(f.kind))
            .cloned();
        let trash = self.folder_path_for(account_id, FolderKind::Trash);
        let (Some(folder), Some(trash)) = (folder, trash) else {
            return;
        };
        if trash == path {
            return;
        }
        if why != Why::Once {
            if self.mail_ages.get(&key) != Some(&age) {
                return;
            }
            self.old_mail.last.insert(key, crate::datefmt::now());
        }
        if found.is_empty() {
            return;
        }
        let n = self.move_old(account_id, &folder, found, trash, why != Why::Due);
        tracing::info!(
            "old mail: {n} message(s) past {} {} go to Trash from {path} on account {account_id}",
            age.count,
            age.unit
        );
    }

    /// Move a folder's old mail as a deleted selection moves, with no undo:
    /// nobody is there to have asked for it. Returns how many went.
    fn move_old(
        &mut self,
        account_id: u32,
        folder: &Folder,
        found: Vec<u32>,
        trash: String,
        asked: bool,
    ) -> usize {
        let wanted: HashSet<u32> = found.iter().copied().collect();
        let rows = self.old_rows(account_id, folder, &wanted);
        let leaving: HashSet<u32> = self
            .pending_moves
            .borrow()
            .keys()
            .filter(|(a, p, _)| *a == account_id && *p == folder.path)
            .map(|(_, _, uid)| *uid)
            .collect();
        let reading: HashSet<u32> = if asked {
            HashSet::new()
        } else {
            self.current
                .iter()
                .chain(&self.current_thread)
                .filter(|m| m.account_id == account_id && m.folder_id == folder.id)
                .map(|m| m.uid)
                .collect()
        };
        let uids = to_trash(found, &rows, &leaving, &reading);
        if uids.is_empty() {
            return 0;
        }
        let going: HashSet<u32> = uids.iter().copied().collect();
        let taken: Vec<&Message> = rows.iter().filter(|m| going.contains(&m.uid)).collect();
        let moving: HashSet<(u32, u32)> = taken.iter().map(|m| (m.account_id, m.id)).collect();
        let read = if self.reads_unlisted(account_id, folder.id, &trash) {
            uids.clone()
        } else {
            Vec::new()
        };
        let removed = self.discard_moved_many(&taken, &moving);
        let n = uids.len();
        // Mail the index does not hold yet counts in the total all the same.
        self.bump_folder_total(account_id, folder.id, -((n - taken.len()) as i64));
        self.start_move_sweep(
            account_id,
            folder.path.clone(),
            uids,
            Some(trash),
            false,
            read,
        );
        self.message_list
            .emit(MessageListInput::RemoveMany(removed));
        self.push_unread_counts();
        n
    }

    /// The rows of a folder's old mail: from memory where the folder's list
    /// is there, else from the index on disk.
    fn old_rows(&self, account_id: u32, folder: &Folder, wanted: &HashSet<u32>) -> Vec<Message> {
        let key = (account_id, folder.id);
        let mut rows: Vec<Message> = Vec::new();
        let mut have: HashSet<u32> = HashSet::new();
        let listed = self.message_cache.get(&key).map(|l| &**l);
        for m in listed
            .into_iter()
            .chain(self.unified_slices.get(&key))
            .flatten()
        {
            if wanted.contains(&m.uid) && have.insert(m.uid) {
                rows.push(m.clone());
            }
        }
        let missing: HashSet<u32> = wanted.difference(&have).copied().collect();
        if let Some(cache) = &self.cache {
            rows.extend(cache.messages_by_uid(account_id, &folder.path, folder.id, &missing));
        }
        rows
    }

    /// A folder was renamed or moved: its age, and those of the folders
    /// inside it, go with it.
    pub(super) fn rekey_mail_ages(
        &mut self,
        key_prefix: &str,
        h: &FolderHierarchy,
        path: &str,
        new_path: &str,
    ) {
        let before = self.mail_ages.clone();
        self.mail_ages = std::mem::take(&mut self.mail_ages)
            .into_iter()
            .map(|(mut key, age)| {
                rekey_folder_key(&mut key, key_prefix, h, path, new_path);
                (key, age)
            })
            .collect();
        if self.mail_ages != before {
            self.save_settings();
        }
    }

    /// A folder was deleted, with what was inside it: a folder made later
    /// under the same name starts without an age.
    pub(super) fn forget_mail_ages(&mut self, email: &str, h: &FolderHierarchy, path: &str) {
        let key_prefix = format!("{email}\t");
        self.keep_mail_ages(|key| {
            key.strip_prefix(&key_prefix)
                .is_none_or(|p| follow_rename(h, p, path, "").is_none())
        });
    }

    /// An account was removed: added again, it starts without any.
    pub(super) fn forget_account_mail_ages(&mut self, email: &str) {
        self.keep_mail_ages(|key| !in_account(key, email));
    }

    fn keep_mail_ages(&mut self, keep: impl Fn(&str) -> bool) {
        let before = self.mail_ages.len();
        self.mail_ages.retain(|key, _| keep(key));
        if self.mail_ages.len() != before {
            self.save_settings();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starred_leaving_and_open_mail_stays() {
        let row = |uid, starred| Message {
            starred,
            ..crate::models::test_util::msg(1, 1, uid)
        };
        let rows = [row(1, false), row(2, true), row(3, false), row(4, false)];
        let set = |uids: &[u32]| uids.iter().copied().collect::<HashSet<u32>>();
        // 5 is not in the index: the server's word is all there is on it.
        assert_eq!(
            to_trash(vec![1, 2, 3, 4, 5], &rows, &set(&[3]), &set(&[4])),
            [1, 5]
        );
    }

    #[test]
    fn only_the_inbox_and_the_users_folders_take_an_age() {
        assert!(takes_an_age(FolderKind::Inbox) && takes_an_age(FolderKind::Custom));
        for kind in [
            FolderKind::Trash,
            FolderKind::Junk,
            FolderKind::Sent,
            FolderKind::Drafts,
            FolderKind::Snoozed,
            FolderKind::Templates,
            FolderKind::Archive,
            FolderKind::Starred,
        ] {
            assert!(!takes_an_age(kind), "{kind:?}");
        }
    }

    #[test]
    fn a_key_belongs_to_the_whole_address_only() {
        assert!(in_account("ann@x.org\tLists", "ann@x.org"));
        assert!(!in_account("ann@x.org.uk\tLists", "ann@x.org"));
        assert!(!in_account("joann@x.org\tLists", "ann@x.org"));
    }

    #[test]
    fn the_dialog_tells_none_from_no_answer() {
        let text = |n| count_text(Counted::Known(n));
        assert_eq!(text(0), "No messages are that old yet.");
        assert_eq!(text(1), "1 message will be moved now.");
        assert_eq!(text(2), "2 messages will be moved now.");
        assert_eq!(
            count_text(Counted::Failed),
            "The messages could not be counted."
        );
    }

    #[test]
    fn a_number_being_typed_counts_once_it_is_one_the_field_takes() {
        assert_eq!(typed_count("90"), Some(90));
        assert_eq!(typed_count(" 7 "), Some(7));
        for text in ["", "0", "-3", "1000", "3x"] {
            assert_eq!(typed_count(text), None, "{text:?}");
        }
    }
}
