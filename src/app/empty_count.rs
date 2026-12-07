//! Empty Trash / Empty Junk ask first, and say how much will go (#676). The
//! question opens with the total the sidebar shows (the cache's count when
//! there is none); the servers are asked as well, and their answer becomes
//! the sidebar's total and the question's number alike, so the two never
//! disagree. A busy account answers late (a slow server can hold the
//! request behind a sync already under way), so the question takes the
//! server's number when it arrives.

use adw::prelude::*;
use relm4::prelude::*;

use crate::i18n::{i18n, i18n_f, ni18n_f};
use crate::models::FolderKind;
use crate::ui::dialog::confirm_destructive_with;
use crate::worker::MailRequest;

use super::model::AppModel;
use super::msg::AppMsg;

/// How long the question waits for the counts before it opens without
/// them. Long enough for an idle server's round trip, so the number is
/// usually there from the start, short enough that the menu still feels like
/// it answered.
const COUNT_WAIT_MS: u64 = 800;

/// The list of accounts a question covering every account erases from:
/// the width of a GNOME message dialog's body (372 less 24 each side), and
/// how wide, in characters, an account's name asks to be in it. The names
/// wrap to the room the list gives them, and asking for no more than this
/// keeps the dialog at GNOME's narrow width (see `ui::dialog`).
const LIST_WIDTH: i32 = 324;
const NAME_MAX_CHARS: i32 = 20;

/// One folder an empty would erase.
pub(super) struct EmptyTarget {
    account_id: u32,
    folder_id: u32,
    name: String,
    path: String,
    /// How the multi-account question names the account.
    account: String,
    /// The best number known: the cache's first, then the server's.
    count: Option<u32>,
    /// Whether the server has answered (or cannot be asked).
    settled: bool,
}

impl EmptyTarget {
    /// Take the server's answer. With no number from it, the cached one
    /// stands.
    fn settle(&mut self, count: Option<u32>) {
        self.settled = true;
        if count.is_some() {
            self.count = count;
        }
    }
}

/// An empty waiting for its counts before it asks.
pub(super) struct EmptyAsk {
    gen: u32,
    /// The unified row's kind, when the question covers every account.
    every: Option<FolderKind>,
    targets: Vec<EmptyTarget>,
    /// The question once it is open, so a late count can still reach it.
    #[allow(deprecated)] // adw::MessageDialog, see ui::dialog
    open: Option<gtk::glib::WeakRef<adw::MessageDialog>>,
}

impl EmptyAsk {
    fn answered(&self) -> bool {
        self.targets.iter().all(|t| t.settled)
    }

    /// The question's heading and body with the counts known so far. A
    /// question covering every account lists them under the body (see
    /// [`show_accounts`]).
    fn text(&self) -> (String, String) {
        match self.every {
            None => {
                let t = &self.targets[0];
                (
                    i18n_f("Empty “{name}”?", &[("name", &t.name)]),
                    one_folder_body(t.count),
                )
            }
            Some(kind) => every_account_text(kind, &self.targets),
        }
    }
}

impl AppModel {
    /// Empty one Trash or Junk folder, once asked (#152).
    pub(super) fn confirm_empty_folder(
        &mut self,
        account_id: u32,
        folder_id: u32,
        name: String,
        path: String,
        sender: &ComponentSender<Self>,
    ) {
        let account = self.account_label(account_id);
        self.ask_empty(
            None,
            vec![EmptyTarget {
                account_id,
                folder_id,
                name,
                path,
                account,
                count: None,
                settled: false,
            }],
            sender,
        );
    }

    /// Empty every unified account's Trash or Junk (#413). One folder asks
    /// the way its own row does; more name each account they belong to.
    pub(super) fn confirm_empty_all(&mut self, kind: FolderKind, sender: &ComponentSender<Self>) {
        let targets: Vec<EmptyTarget> = self
            .accounts
            .iter()
            .filter(|a| self.in_unified(a.id))
            .filter_map(|a| {
                let f = self.folder_of_kind(a.id, kind)?;
                Some(EmptyTarget {
                    account_id: a.id,
                    folder_id: f.id,
                    name: f.name.clone(),
                    path: f.path.clone(),
                    account: self.account_label(a.id),
                    count: None,
                    settled: false,
                })
            })
            .collect();
        let every = (targets.len() > 1).then_some(kind);
        self.ask_empty(every, targets, sender);
    }

    /// Ask each folder's server for its count, then the user.
    fn ask_empty(
        &mut self,
        every: Option<FolderKind>,
        mut targets: Vec<EmptyTarget>,
        sender: &ComponentSender<Self>,
    ) {
        if targets.is_empty() {
            return;
        }
        for t in &mut targets {
            t.count = self
                .shown_total(t.account_id, t.folder_id)
                .filter(|n| *n > 0)
                .or_else(|| self.cached_count(t.account_id, &t.path));
            let asked = self.workers.get(&t.account_id).is_some_and(|w| {
                w.send(MailRequest::CountFolder {
                    path: t.path.clone(),
                })
                .is_ok()
            });
            if !asked {
                t.settled = true;
            }
        }
        self.empty_ask_gen = self.empty_ask_gen.wrapping_add(1);
        let gen = self.empty_ask_gen;
        self.empty_ask = Some(EmptyAsk {
            gen,
            every,
            targets,
            open: None,
        });
        if self.empty_ask.as_ref().is_some_and(EmptyAsk::answered) {
            self.show_empty_ask(sender);
            return;
        }
        let s = sender.clone();
        gtk::glib::timeout_add_local_once(
            std::time::Duration::from_millis(COUNT_WAIT_MS),
            move || s.input(AppMsg::EmptyCountWait(gen)),
        );
    }

    /// How many messages the cache holds for a folder. Nothing cached is
    /// no number at all: a folder never opened has an empty index, not an
    /// empty server folder.
    fn cached_count(&self, account_id: u32, path: &str) -> Option<u32> {
        let n = self.cache.as_ref()?.count_messages(account_id, path);
        u32::try_from(n).ok().filter(|n| *n > 0)
    }

    /// The messages the router sends here (see `AppModel::route`).
    #[allow(deprecated)] // adw::MessageDialog, see ui::dialog
    pub(super) fn on_empty_count(&mut self, msg: AppMsg, sender: ComponentSender<Self>) {
        match msg {
            AppMsg::FolderCounted {
                account_id,
                path,
                count,
            } => {
                // The server's count is the sidebar's total too, and the
                // question says what the sidebar says: the count, with the
                // mail moved in since (#676).
                let folder_id = self.folder_by_path(account_id, &path).map(|f| f.id);
                if let Some(folder_id) = folder_id {
                    if self.take_counted_total(account_id, folder_id, count) {
                        self.push_unread_counts();
                    }
                }
                let count = match (count, folder_id) {
                    (Some(_), Some(folder_id)) => self.shown_total(account_id, folder_id),
                    _ => count,
                };
                let Some(ask) = self.empty_ask.as_mut() else {
                    return;
                };
                let Some(t) = ask
                    .targets
                    .iter_mut()
                    .find(|t| t.account_id == account_id && t.path == path && !t.settled)
                else {
                    return;
                };
                t.settle(count);
                match &ask.open {
                    // Already asking: give the question the number.
                    Some(open) => match open.upgrade().filter(|d| d.is_visible()) {
                        Some(dialog) => {
                            dialog.set_body(&ask.text().1);
                            show_accounts(&dialog, ask);
                            if ask.answered() {
                                self.empty_ask = None;
                            }
                        }
                        None => self.empty_ask = None,
                    },
                    None if ask.answered() => self.show_empty_ask(&sender),
                    None => {}
                }
            }
            AppMsg::EmptyCountWait(gen) => {
                if self
                    .empty_ask
                    .as_ref()
                    .is_some_and(|a| a.gen == gen && a.open.is_none())
                {
                    self.show_empty_ask(&sender);
                }
            }
            _ => unreachable!("not routed to on_empty_count"),
        }
    }

    /// Ask, with whatever counts came back; the ones still out fill in
    /// while the question is open. There is no undo, so always ask.
    fn show_empty_ask(&mut self, sender: &ComponentSender<Self>) {
        let Some(ask) = self.empty_ask.as_mut() else {
            return;
        };
        let (heading, body) = ask.text();
        let erase: Vec<(u32, u32, String)> = ask
            .targets
            .iter()
            .map(|t| (t.account_id, t.folder_id, t.path.clone()))
            .collect();
        let s = sender.clone();
        let dialog = confirm_destructive_with(
            Some(self.window.upcast_ref()),
            &heading,
            &body,
            account_list(ask).as_ref().map(|g| g.upcast_ref()),
            "empty",
            &i18n("Empty"),
            move || {
                for (account_id, folder_id, path) in erase {
                    s.input(AppMsg::EmptyFolder {
                        account_id,
                        folder_id,
                        path,
                    });
                }
            },
        );
        if ask.answered() {
            self.empty_ask = None;
        } else {
            ask.open = Some(dialog.downgrade());
        }
    }
}

/// What emptying one folder erases.
fn one_folder_body(count: Option<u32>) -> String {
    match count {
        Some(n) => ni18n_f(
            "{count} message will be erased from the server.\nThis cannot be undone.",
            "{count} messages will be erased from the server.\nThis cannot be undone.",
            n,
            &[("count", &n.to_string())],
        ),
        None => i18n("Every message in it will be erased from the server.\nThis cannot be undone."),
    }
}

/// The heading and body for emptying a kind of folder in every account:
/// the total when every server answered. Each account's own count is listed
/// under it (see [`account_rows`]).
fn every_account_text(kind: FolderKind, targets: &[EmptyTarget]) -> (String, String) {
    let heading = if kind == FolderKind::Trash {
        i18n("Empty Trash in Every Account?")
    } else {
        i18n("Empty Junk in Every Account?")
    };
    let counts: Option<Vec<u32>> = targets.iter().map(|t| t.count).collect();
    let body = match counts {
        Some(counts) => {
            let n = counts.iter().fold(0u32, |sum, c| sum.saturating_add(*c));
            ni18n_f(
                "{count} message will be erased from the server.\nThis cannot be undone.",
                "{count} messages will be erased from the server.\nThis cannot be undone.",
                n,
                &[("count", &n.to_string())],
            )
        }
        None => {
            i18n("Every message in them will be erased from the server.\nThis cannot be undone.")
        }
    };
    (heading, body)
}

/// Each account a question covering every account erases from, with its
/// count once known.
fn account_rows(targets: &[EmptyTarget]) -> Vec<(String, Option<String>)> {
    targets
        .iter()
        .map(|t| {
            let count = t.count.map(|n| {
                ni18n_f(
                    "{count} message",
                    "{count} messages",
                    n,
                    &[("count", &n.to_string())],
                )
            });
            (t.account.clone(), count)
        })
        .collect()
}

/// Bring the accounts under an open question up to date.
#[allow(deprecated)] // adw::MessageDialog, see ui::dialog
fn show_accounts(dialog: &adw::MessageDialog, ask: &EmptyAsk) {
    if let Some(grid) = account_list(ask) {
        dialog.set_extra_child(Some(&grid));
    }
}

/// The accounts a question covering every account erases from, in two
/// columns: the account on the left and its count on the right, so the
/// numbers line up whatever the length of the names.
fn account_list(ask: &EmptyAsk) -> Option<gtk::Grid> {
    ask.every?;
    let grid = gtk::Grid::new();
    grid.set_column_spacing(18);
    grid.set_row_spacing(6);
    // As wide as the body of GNOME's message dialog, which the names wrap
    // to; their own width asks for less.
    grid.set_size_request(LIST_WIDTH, -1);
    for (row, (account, count)) in (0..).zip(account_rows(&ask.targets)) {
        let name = gtk::Label::new(Some(&account));
        name.set_xalign(0.0);
        name.set_hexpand(true);
        name.set_wrap(true);
        name.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        name.set_max_width_chars(NAME_MAX_CHARS);
        name.set_valign(gtk::Align::Start);
        grid.attach(&name, 0, row, 1, 1);
        let count = gtk::Label::new(count.as_deref());
        count.set_xalign(1.0);
        count.set_valign(gtk::Align::Start);
        count.add_css_class("numeric");
        count.add_css_class("dim-label");
        grid.attach(&count, 1, row, 1, 1);
    }
    Some(grid)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(account: &str, count: Option<u32>, settled: bool) -> EmptyTarget {
        EmptyTarget {
            account_id: 1,
            folder_id: 1,
            name: "Trash".into(),
            path: "Trash".into(),
            account: account.into(),
            count,
            settled,
        }
    }

    #[test]
    fn one_folder_says_how_many() {
        assert!(one_folder_body(Some(47)).starts_with("47 messages will be erased"));
        assert!(one_folder_body(Some(1)).starts_with("1 message will be erased"));
        assert!(one_folder_body(None).starts_with("Every message in it"));
    }

    #[test]
    fn every_account_totals_when_all_answered() {
        let (heading, body) = every_account_text(
            FolderKind::Trash,
            &[target("a@x", Some(40), true), target("b@x", Some(7), true)],
        );
        assert_eq!(heading, "Empty Trash in Every Account?");
        assert!(body.starts_with("47 messages will be erased"));
        assert!(body.ends_with("This cannot be undone."));
        let rows = account_rows(&[target("a@x", Some(40), true), target("b@x", Some(7), true)]);
        assert_eq!(
            rows,
            vec![
                ("a@x".to_string(), Some("40 messages".to_string())),
                ("b@x".to_string(), Some("7 messages".to_string())),
            ]
        );
    }

    #[test]
    fn every_account_without_a_total_when_one_is_missing() {
        let (_, body) = every_account_text(
            FolderKind::Junk,
            &[target("a@x", Some(1), true), target("b@x", None, true)],
        );
        assert!(body.starts_with("Every message in them"));
        let rows = account_rows(&[target("a@x", Some(1), true), target("b@x", None, true)]);
        assert_eq!(rows[0].1.as_deref(), Some("1 message"));
        assert_eq!(rows[1], ("b@x".to_string(), None));
    }

    #[test]
    fn answered_waits_for_every_target() {
        let mut ask = EmptyAsk {
            gen: 1,
            every: None,
            targets: vec![target("a@x", Some(3), false), target("b@x", None, true)],
            open: None,
        };
        assert!(!ask.answered());
        ask.targets[0].settle(Some(3));
        assert!(ask.answered());
    }

    #[test]
    fn late_count_reaches_the_text() {
        let mut ask = EmptyAsk {
            gen: 1,
            every: None,
            targets: vec![target("a@x", None, false)],
            open: None,
        };
        assert!(ask.text().1.starts_with("Every message in it"));
        ask.targets[0].settle(Some(47));
        assert_eq!(ask.text().0, "Empty “Trash”?");
        assert!(ask.text().1.starts_with("47 messages will be erased"));
    }

    /// The cached number shows at once; the server's replaces it, and a
    /// server with no number leaves it standing.
    #[test]
    fn server_count_replaces_the_cached_one() {
        let mut t = target("a@x", Some(47), false);
        assert!(one_folder_body(t.count).starts_with("47 messages"));
        t.settle(Some(59));
        assert_eq!(t.count, Some(59));
        let mut t = target("a@x", Some(47), false);
        t.settle(None);
        assert!(t.settled);
        assert_eq!(t.count, Some(47));
    }
}
