//! Message files (#398): a `.eml`, an Outlook `.msg` or an mbox file, read
//! in a window of its own. The file is read and its messages rendered off
//! the main loop. An mbox of a few messages, such as a conversation saved
//! with Save as File, opens as one conversation; a bigger one, such as a
//! Thunderbird folder, opens as a list whose messages are rendered as they
//! are opened. Every message can be imported into a folder, one at a time or
//! all of them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use adw::prelude::*;
use relm4::prelude::*;

use crate::i18n::{i18n, i18n_f};
use crate::models::{Attachment, Message, SenderCheck};
use crate::ui::notifications::NotifyInput;

use super::conversation::body_key;
use super::model::AppModel;
use super::uri_queue::FILE_FOLDER;
use super::AppMsg;

/// The most messages an mbox file opens with as one conversation. A
/// conversation renders every message of it at once; past this many the
/// file opens as a list.
const CONVERSATION_MAX: usize = 50;

/// A message open from a file, kept while a window shows it: Save as File,
/// View Source and Import have no server to ask.
pub(super) struct FileMessage {
    /// Shared with an import under way, which outlives the window.
    pub(super) raw: Arc<Vec<u8>>,
    /// Maildir's letters, as the mbox file marks it; a `.eml` or `.msg` is
    /// imported read.
    pub(super) flags: String,
}

/// An mbox file open as a list, by its path.
pub(super) struct FileList {
    window: adw::Window,
    messages: Rc<Vec<Message>>,
}

/// One message as read off the disk, on the reading thread.
#[derive(Debug)]
pub(crate) struct ReadMessage {
    summary: Message,
    raw: Vec<u8>,
    /// Maildir's letters: `S` read, `F` starred, `R` answered.
    flags: String,
    rendered: Option<Rendered>,
}

/// A message rendered as the reader shows it.
#[derive(Debug)]
pub(crate) struct Rendered {
    body: String,
    check: SenderCheck,
    has_attachment: bool,
    attachments: Vec<Attachment>,
}

impl Rendered {
    fn of(raw: &[u8]) -> Self {
        let (body, check, has_attachment) = crate::worker::render_raw(raw);
        Rendered {
            body,
            check,
            has_attachment,
            attachments: crate::worker::attachments_of(raw).0,
        }
    }
}

/// Read a message file and every message in it, rendered when they will
/// open as a conversation. Runs on a thread of its own.
fn read_message_file(path: &Path, account_id: u32) -> Result<Vec<ReadMessage>, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let outlook = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("msg"));
    // (bytes, read and starred from the mbox, when it says)
    let raws: Vec<(Vec<u8>, Option<String>)> = if crate::mail::outlook_msg::is_msg(&bytes) {
        // An Outlook .msg is turned into a message first (see outlook_msg).
        vec![(
            crate::mail::outlook_msg::to_eml(&bytes).map_err(|e| e.to_string())?,
            None,
        )]
    } else if outlook {
        // Other programs name files .msg too (Tcl's catalogues).
        return Err(i18n("it is not an Outlook message"));
    } else if crate::mail::message_file::is_mbox(&bytes) {
        crate::mail::message_file::mbox_messages(&bytes)
            .into_iter()
            .map(|raw| {
                let flags = crate::mail::message_file::mbox_flags(&raw);
                (raw, flags)
            })
            .collect()
    } else {
        vec![(bytes, None)]
    };
    if raws.is_empty() {
        return Err(i18n("it holds no messages"));
    }
    let render = raws.len() <= CONVERSATION_MAX;
    Ok(raws
        .into_iter()
        .map(|(raw, flags)| ReadMessage {
            summary: crate::worker::summary_from_raw(account_id, FILE_FOLDER, 0, &raw),
            rendered: render.then(|| Rendered::of(&raw)),
            flags: flags.unwrap_or_else(|| "S".to_string()),
            raw,
        })
        .collect())
}

impl AppModel {
    /// Ask where to put a message's bytes, and write them there (#398),
    /// over `parent` (a message window) or else the main window.
    pub(super) fn save_message_file(
        &self,
        name: String,
        raw: Vec<u8>,
        parent: Option<gtk::Window>,
    ) {
        let dialog = gtk::FileDialog::new();
        dialog.set_title(&i18n("Save Message"));
        dialog.set_initial_name(Some(&name));
        let notifications = self.notifications.sender().clone();
        let parent = parent.unwrap_or_else(|| self.window.clone().upcast());
        dialog.save(Some(&parent), gtk::gio::Cancellable::NONE, move |res| {
            let Ok(file) = res else { return };
            let Some(path) = file.path() else { return };
            if let Err(e) = std::fs::write(&path, &raw) {
                tracing::warn!("save {}: {e}", path.display());
                let _ = notifications.send(NotifyInput::Push {
                    text: i18n_f("Could not save the message: {e}", &[("e", &e.to_string())]),
                    error: true,
                    connectivity: false,
                });
            }
        });
    }

    /// Pick a message file to read (#398).
    fn pick_message_file(&self, sender: &ComponentSender<Self>) {
        let dialog = gtk::FileDialog::new();
        dialog.set_title(&i18n("Open Message File"));
        let filter = gtk::FileFilter::new();
        filter.set_name(Some(&i18n("Email messages")));
        filter.add_mime_type("message/rfc822");
        filter.add_mime_type("application/vnd.ms-outlook");
        filter.add_mime_type("application/mbox");
        filter.add_suffix("eml");
        filter.add_suffix("msg");
        for suffix in crate::mail::message_file::MBOX_SUFFIXES {
            filter.add_suffix(suffix);
        }
        let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);
        dialog.set_filters(Some(&filters));
        let s = sender.input_sender().clone();
        dialog.open(
            Some(&self.window),
            gtk::gio::Cancellable::NONE,
            move |res| {
                if let Some(path) = res.ok().and_then(|f| f.path()) {
                    let _ = s.send(AppMsg::OpenMessageFile(path));
                }
            },
        );
    }

    /// Read a message file (#398). Its messages belong to the account in
    /// view, which is where Reply and Forward send from, and to no folder.
    fn open_message_file(&mut self, path: PathBuf, sender: &ComponentSender<Self>) {
        if let Some(list) = self.file_lists.get(&path) {
            list.window.present();
            return;
        }
        let name = file_name(&path);
        self.notifications.emit(NotifyInput::SetStatus(i18n_f(
            "Opening {file}…",
            &[("file", &name)],
        )));
        let account_id = self.active_account();
        let s = sender.input_sender().clone();
        std::thread::spawn(move || {
            let read = read_message_file(&path, account_id);
            let _ = s.send(AppMsg::MessageFileRead { path, read });
        });
    }

    /// A message file is read: one message opens in a window, a few as
    /// one conversation, oldest first, and more as a list.
    fn message_file_read(
        &mut self,
        path: PathBuf,
        read: Result<Vec<ReadMessage>, String>,
        sender: &ComponentSender<Self>,
    ) {
        self.notifications
            .emit(NotifyInput::SetStatus(self.copy_status()));
        let read = match read {
            Ok(read) => read,
            Err(e) => {
                tracing::warn!("open {}: {e}", path.display());
                self.notice_error(i18n_f(
                    "Could not open {file}: {e}",
                    &[("file", &path.display().to_string()), ("e", &e)],
                ));
                return;
            }
        };
        tracing::info!("open: {} as {} message(s)", path.display(), read.len());
        if read.len() > CONVERSATION_MAX {
            self.open_file_list(path, read, sender);
            return;
        }
        let mut messages: Vec<Message> = read.into_iter().map(|r| self.take_in(r)).collect();
        if messages.len() == 1 {
            self.open_message_window(messages.remove(0), Vec::new(), sender);
            return;
        }
        // A stable sort keeps the file's order among messages of one time.
        messages.sort_by_key(|m| m.timestamp);
        let newest = messages.last().cloned().expect("an mbox with messages");
        // Pop-outs follow the reading pane's display order (#70).
        if self.thread_newest_first {
            messages.reverse();
        }
        self.open_message_window(newest, messages, sender);
    }

    /// A message read from a file, given its id, its bytes kept and, when
    /// it came rendered, its body and files cached for the window.
    fn take_in(&mut self, read: ReadMessage) -> Message {
        let ReadMessage {
            summary: mut m,
            raw,
            flags,
            rendered,
        } = read;
        m.id = self.next_local_id;
        m.uid = m.id;
        self.next_local_id -= 1;
        m.unread = false;
        m.starred = flags.contains('F');
        if let Some(rendered) = rendered {
            self.cache_rendered(&mut m, rendered);
        }
        let raw = Arc::new(raw);
        self.file_raws
            .insert((m.account_id, m.id), FileMessage { raw, flags });
        m
    }

    fn cache_rendered(&mut self, m: &mut Message, rendered: Rendered) {
        let Rendered {
            body,
            mut check,
            has_attachment,
            attachments,
        } = rendered;
        // A file's sender checks were made by nobody this account knows:
        // it could be anyone's, headers and all.
        self.vouchers.gate(None, &mut check);
        m.has_attachment = has_attachment;
        m.body = body.clone();
        let key = body_key(m);
        self.body_cache.insert(key, body);
        self.attachment_cache.insert(key, attachments);
        self.sender_cache.insert(key, Box::new(check));
    }

    /// An mbox file too big for one conversation, as a list of its messages.
    fn open_file_list(
        &mut self,
        path: PathBuf,
        read: Vec<ReadMessage>,
        sender: &ComponentSender<Self>,
    ) {
        let messages: Vec<Message> = read
            .into_iter()
            .map(|r| {
                let unread = !r.flags.contains('S');
                let mut m = self.take_in(r);
                // Shown in bold in the list; a window opens it read.
                m.unread = unread;
                m
            })
            .collect();
        let messages = Rc::new(messages);
        let hooks = {
            let (open, import, closed) = (sender.clone(), sender.clone(), sender.clone());
            let (p1, p2, p3) = (path.clone(), path.clone(), path.clone());
            crate::ui::file_list::FileListHooks {
                open: Box::new(move |index| {
                    open.input(AppMsg::OpenFileListMessage {
                        path: p1.clone(),
                        index,
                    })
                }),
                import_all: Box::new(move |button| {
                    let Some(root) = button.root() else { return };
                    let Some(point) = button.compute_point(
                        &root,
                        &gtk::graphene::Point::new(0.0, button.height() as f32),
                    ) else {
                        return;
                    };
                    import.input(AppMsg::FileListImportAll {
                        path: p2.clone(),
                        x: point.x().into(),
                        y: point.y().into(),
                    });
                }),
                closed: Box::new(move || closed.input(AppMsg::FileListClosed(p3.clone()))),
            }
        };
        let window = crate::ui::file_list::show(
            self.window.upcast_ref(),
            &file_name(&path),
            messages.clone(),
            hooks,
        );
        self.file_lists.insert(path, FileList { window, messages });
    }

    /// Open one message of a list, rendering it now.
    fn open_file_list_message(
        &mut self,
        path: &Path,
        index: usize,
        sender: &ComponentSender<Self>,
    ) {
        let Some(mut m) = self
            .file_lists
            .get(path)
            .and_then(|l| l.messages.get(index))
            .cloned()
        else {
            return;
        };
        if !self.body_cache.contains_key(&body_key(&m)) {
            let Some(rendered) = self
                .file_raws
                .get(&(m.account_id, m.id))
                .map(|f| Rendered::of(&f.raw))
            else {
                return;
            };
            self.cache_rendered(&mut m, rendered);
        }
        m.unread = false;
        self.open_message_window(m, Vec::new(), sender);
    }

    /// The list's window closed: let go of its messages, except one still
    /// open in a window of its own, which lets go when that closes.
    fn file_list_closed(&mut self, path: &Path) {
        let Some(list) = self.file_lists.remove(path) else {
            return;
        };
        for m in list.messages.iter() {
            let key = (m.account_id, m.id);
            if !self.popouts.contains_key(&key) {
                self.file_raws.remove(&key);
            }
        }
    }

    /// Whether a list still shows the message, so its window closing keeps
    /// the bytes.
    pub(super) fn listed_in_file(&self, key: (u32, u32)) -> bool {
        self.file_lists
            .values()
            .any(|l| l.messages.iter().any(|m| (m.account_id, m.id) == key))
    }

    /// Import messages open from a file into a folder of any account that
    /// takes mail, picked over `parent` at (`x`, `y`). They are in no
    /// account yet, so each one's folders are under its name.
    pub(super) fn pick_file_import(
        &self,
        parent: &impl IsA<gtk::Widget>,
        x: f64,
        y: f64,
        keys: Vec<(u32, u32)>,
        sender: &ComponentSender<Self>,
    ) {
        let Some(own) = keys.first().map(|k| k.0) else {
            return;
        };
        let mut accounts = self.copy_picker_accounts(own, None);
        for a in &mut accounts {
            a.heading = Some(self.account_name(a.account_id));
            a.folders = self.import_folders(a.account_id);
        }
        if accounts.is_empty() {
            self.notice_error(super::mail_import::nowhere_to_import());
            return;
        }
        let s = sender.input_sender().clone();
        crate::ui::folder_picker::show_folder_picker(
            parent,
            x,
            y,
            accounts,
            None,
            move |account_id, dest, _| {
                let _ = s.send(AppMsg::ImportFilesTo {
                    keys: keys.clone(),
                    account_id,
                    dest,
                });
            },
        );
    }

    /// The bytes of a message open from a file (#398); `None` for mail on
    /// a server.
    pub(super) fn file_raw(&self, m: &Message) -> Option<&Vec<u8>> {
        if m.folder_id != FILE_FOLDER {
            return None;
        }
        self.file_raws
            .get(&(m.account_id, m.id))
            .map(|f| f.raw.as_ref())
    }

    /// The messages the router sends here (see `AppModel::route`).
    pub(super) fn on_message_files(&mut self, msg: AppMsg, sender: ComponentSender<Self>) {
        match msg {
            AppMsg::OpenMessageFile(path) => self.open_message_file(path, &sender),
            AppMsg::PickMessageFile => self.pick_message_file(&sender),
            AppMsg::MessageFileRead { path, read } => self.message_file_read(path, read, &sender),
            AppMsg::OpenFileListMessage { path, index } => {
                self.open_file_list_message(&path, index, &sender)
            }
            AppMsg::FileListClosed(path) => self.file_list_closed(&path),
            AppMsg::FileListImportAll { path, x, y } => {
                let Some(list) = self.file_lists.get(&path) else {
                    return;
                };
                let keys = list.messages.iter().map(|m| (m.account_id, m.id)).collect();
                self.pick_file_import(&list.window.clone(), x, y, keys, &sender);
            }
            _ => unreachable!("not routed to on_message_files"),
        }
    }
}

/// The name a window and a notice give a file.
fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// The map `AppModel::file_lists` is.
pub(super) type FileLists = HashMap<PathBuf, FileList>;

#[cfg(test)]
mod tests {
    use super::*;

    /// A file of its own under the temp folder, removed when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "hylki-message-files-{}-{name}",
                std::process::id()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn mbox(n: usize) -> Vec<u8> {
        let mut out = Vec::new();
        for i in 0..n {
            let status = if i % 2 == 0 { "RO" } else { "O" };
            out.extend_from_slice(
                format!(
                    "From x Mon Nov 30 09:00:00 2026\n\
                     From: a{i}@example.org\nSubject: s{i}\nStatus: {status}\n\
                     X-Status: {}\n\nbody {i}\n\n",
                    if i == 1 { "F" } else { "" }
                )
                .as_bytes(),
            );
        }
        out
    }

    #[test]
    fn a_small_mbox_comes_rendered_with_its_flags() {
        let dir = Scratch::new("small");
        let path = dir.0.join("Re- plans.mbox");
        std::fs::write(&path, mbox(3)).unwrap();
        let read = read_message_file(&path, 7).unwrap();
        assert_eq!(read.len(), 3);
        assert!(read.iter().all(|r| r.rendered.is_some()));
        assert_eq!(read[1].summary.subject, "s1");
        assert_eq!(read[1].summary.account_id, 7);
        assert_eq!(read[1].summary.folder_id, FILE_FOLDER);
        assert_eq!(
            read.iter()
                .map(|r| (r.flags.contains('S'), r.flags.contains('F')))
                .collect::<Vec<_>>(),
            [(true, false), (false, true), (true, false)]
        );
    }

    #[test]
    fn a_big_mbox_waits_to_be_rendered() {
        let dir = Scratch::new("big");
        let path = dir.0.join("Inbox");
        std::fs::write(&path, mbox(CONVERSATION_MAX + 1)).unwrap();
        let read = read_message_file(&path, 1).unwrap();
        assert_eq!(read.len(), CONVERSATION_MAX + 1);
        assert!(read.iter().all(|r| r.rendered.is_none()));
    }

    #[test]
    fn a_saved_message_is_copied_read() {
        let dir = Scratch::new("eml");
        let path = dir.0.join("one.eml");
        std::fs::write(&path, "From: a@b\nSubject: hi\n\nbody\n").unwrap();
        let read = read_message_file(&path, 1).unwrap();
        assert_eq!(read.len(), 1);
        assert!(read[0].flags == "S" && read[0].rendered.is_some());
        std::fs::write(&path, "From nobody\n").unwrap();
        assert!(read_message_file(&path, 1).is_ok(), "not an mbox: read as it is");
    }
}
