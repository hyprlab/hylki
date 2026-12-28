//! Contacts: the address books, syncing them, and importing vCards.

use adw::prelude::*;
use relm4::prelude::*;

use crate::i18n::{i18n, i18n_f, ni18n_f};
use crate::mail::quote::message_text;
use crate::models::Message;
use crate::ui::contacts_page::{show_add_contact, ContactsPageInput};
use crate::ui::message_list::MessageListInput;
use crate::ui::message_view::MessageViewInput;
use crate::ui::message_window::MessageWindowInput;
use crate::ui::notifications::NotifyInput;
use crate::ui::preferences::PrefInput;
use crate::ui::sidebar::SidebarInput;
use crate::worker::MailRequest;

use super::demo::demo_mode;
use super::model::AppModel;
use super::msg::AppMsg;

/// Sync the address books that sync with a server, after `delay_ms` and
/// off the main thread, and read the contacts again if any did (#408).
/// Unless `force`d, a book synced in the last few minutes is left alone.
pub(super) fn sync_contact_books(sender: &ComponentSender<AppModel>, force: bool, delay_ms: u64) {
    let s = sender.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        if crate::contacts::carddav::sync_books(force) {
            s.input(AppMsg::ContactBooksSynced);
        }
        tell_contact_notices(&s);
    });
}

/// [`sync_contact_books`] for the books Hylki syncs itself, which nothing
/// else brings up to date (#882).
pub(super) fn sync_own_contact_books(sender: &ComponentSender<AppModel>) {
    if demo_mode() {
        return;
    }
    let s = sender.clone();
    std::thread::spawn(move || {
        if crate::contacts::carddav::sync_own_books() {
            s.input(AppMsg::ContactBooksSynced);
        }
        tell_contact_notices(&s);
    });
}

/// Tell what became of changes to contacts sent to their server late.
fn tell_contact_notices(sender: &ComponentSender<AppModel>) {
    for text in crate::contacts::online::take_notices() {
        sender.input(AppMsg::Notice(text));
    }
}

/// How often the address books Hylki syncs itself are.
const OWN_SYNC_EVERY: u32 = 15 * 60;

/// Runs a contact write off the main thread (EDS is talked to over
/// blocking D-Bus) and reports its error, if any, as ContactWriteDone.
fn spawn_contact_write(
    sender: &ComponentSender<AppModel>,
    write: impl FnOnce() -> Option<String> + Send + 'static,
) {
    let s = sender.clone();
    std::thread::spawn(move || {
        let err = write();
        s.input(AppMsg::ContactWriteDone(err));
        tell_contact_notices(&s);
    });
}

/// Read the contacts, the books new ones can go to and the Hylki book's
/// size off the main thread, after `delay_ms` (EDS takes a moment to flush
/// a write to the cache the read goes through).
pub(super) fn reload_contacts(sender: &ComponentSender<AppModel>, delay_ms: u64) {
    let s = sender.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        if demo_mode() {
            s.input(AppMsg::ContactsLoaded(crate::contacts::demo_contacts()));
            s.input(AppMsg::ContactBooksLoaded {
                books: crate::contacts::demo_books(),
                local_count: 1,
            });
            return;
        }
        let contacts = crate::contacts::read_contact_details();
        crate::services::avatar::retain_photo_thumbnails(
            &contacts.iter().map(|c| c.photo_key).collect(),
        );
        s.input(AppMsg::ContactsLoaded(contacts));
        s.input(AppMsg::ContactBooksLoaded {
            books: crate::contacts::writable_books(),
            local_count: crate::contacts::local::count(),
        });
    });
}

/// The notification text for a finished contacts import, and whether it is an error.
fn import_summary(o: &crate::contacts::local::ImportOutcome) -> (String, bool) {
    if o.added + o.updated == 0 {
        return (
            i18n("No contacts were found in the selected files"),
            o.errors > 0,
        );
    }
    let counts = [
        ("added", o.added.to_string()),
        ("updated", o.updated.to_string()),
        ("skipped", o.skipped.to_string()),
        ("errors", o.errors.to_string()),
    ];
    let args: Vec<(&str, &str)> = counts.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let text = if o.skipped + o.errors > 0 {
        i18n_f(
            "Contacts imported: {added} new, {updated} updated, {skipped} skipped, {errors} damaged",
            &args,
        )
    } else {
        i18n_f("Contacts imported: {added} new, {updated} updated", &args)
    };
    (text, false)
}

impl AppModel {
    /// Read the names "Show names from Contacts" puts on mail (#541) off
    /// the main thread, or let them go when the switch is off.
    pub(super) fn read_contact_names(&self, sender: &ComponentSender<Self>) {
        if !self.contact_names || demo_mode() {
            sender.input(AppMsg::ContactNamesRead(Default::default()));
            return;
        }
        let s = sender.clone();
        std::thread::spawn(move || {
            s.input(AppMsg::ContactNamesRead(crate::contacts::read_saved_names()));
        });
    }

    /// Name mail by its Reply-To sender, or by From (#641), and redraw
    /// what names it when that changed.
    pub(super) fn apply_reply_to_sender(&self) {
        if crate::contacts::set_reply_to_sender(self.reply_to_sender) {
            self.message_list
                .emit(MessageListInput::ContactNamesChanged);
            self.message_view.emit(MessageViewInput::FacesChanged);
            self.popouts_emit(|| MessageWindowInput::FacesChanged);
        }
    }

    /// Show the addresses behind Duck Address relays, or the relays
    /// (#708), and redraw what names them when that changed.
    pub(super) fn apply_duck_addresses(&self) {
        if crate::contacts::set_duck_addresses(self.duck_addresses) {
            self.message_list
                .emit(MessageListInput::ContactNamesChanged);
            self.message_view.emit(MessageViewInput::FacesChanged);
            self.popouts_emit(|| MessageWindowInput::FacesChanged);
        }
    }

    /// The window a dialog opened from Settings belongs to: Settings while
    /// it is open, else the main window.
    pub(super) fn dialog_parent(&self) -> Option<gtk::Window> {
        let prefs = self
            .prefs
            .as_ref()
            .map(|p| p.widget().clone().upcast::<gtk::Window>());
        prefs
            .filter(|w| w.is_visible())
            .or_else(|| Some(self.window.clone().upcast()))
    }

    /// Add to Contacts (#894) for `email`, an address of `message`. What the
    /// form opens with is read first, off the UI thread.
    pub(super) fn add_contact(
        &self,
        email: String,
        message: Option<Box<Message>>,
        sender: &ComponentSender<Self>,
    ) {
        let name = message.as_ref().map(|m| m.name_of(&email));
        let name = name.unwrap_or_default();
        let (input, demo) = (sender.input_sender().clone(), demo_mode());
        std::thread::spawn(move || {
            let start = Box::new(crate::contacts::add_start(&name, &email, demo));
            let _ = input.send(AppMsg::AddContactReady { start, message });
        });
    }

    /// Open the form, and get the message's text for it if that is still on
    /// the server.
    fn show_add_contact(
        &mut self,
        start: crate::contacts::AddStart,
        message: Option<Box<Message>>,
        sender: &ComponentSender<Self>,
    ) {
        // A pop-out's menu opens the form over the pop-out.
        let parent = relm4::main_application()
            .active_window()
            .unwrap_or_else(|| self.window.clone().upcast());
        let input = sender.input_sender().clone();
        let text = show_add_contact(&parent, start, demo_mode(), move |result| {
            let _ = input.send(AppMsg::ContactAdded(result));
        });
        self.pending_contact_text = None;
        let Some(m) = message.map(|m| self.with_cached_body(*m)) else {
            return;
        };
        if !m.body.is_empty() {
            text.set(&message_text(&m.body));
        } else if let Some(path) = self.resolve_folder_path(&m) {
            self.pending_contact_text = Some(((m.account_id, m.id), text));
            self.send_to(
                m.account_id,
                MailRequest::LoadBody {
                    message_id: m.id,
                    path,
                    uid: m.uid,
                },
            );
        }
    }

    /// A body has arrived: the open form may be waiting for it.
    pub(super) fn resume_contact_text(&mut self, account_id: u32, message_id: u32, body: &str) {
        let key = (account_id, message_id);
        if let Some((_, text)) = self.pending_contact_text.take_if(|(k, _)| *k == key) {
            text.set(&message_text(body));
        }
    }

    /// Show Contacts in place of the mail panes, read afresh.
    fn show_contacts_view(&mut self, sender: &ComponentSender<Self>) {
        self.close_sidebar_peek();
        self.showing_outbox = false;
        self.leave_gallery();
        self.showing_contacts = true;
        self.showing_calendar = false;
        // Read EDS off the UI thread (SQLite + photo decoding); the page
        // shows its loading face until the list lands.
        self.contacts_page.emit(ContactsPageInput::SetLoading);
        reload_contacts(sender, 0);
        if !demo_mode() {
            sync_contact_books(sender, false, 0);
        }
    }

    /// The messages the router sends here (see `AppModel::route`).
    pub(super) fn on_contacts(&mut self, msg: AppMsg, sender: ComponentSender<Self>) {
        match msg {
            AppMsg::AddContact { email, message } => self.add_contact(email, message, &sender),

            AppMsg::AddContactReady { start, message } => {
                self.show_add_contact(*start, message, &sender);
            }

            AppMsg::ContactAdded(result) => {
                use crate::contacts::AddOutcome;
                if result.is_ok() {
                    // As after any other write.
                    reload_contacts(&sender, 500);
                }
                let (text, error) = match result {
                    Ok(AddOutcome::Changed) => return,
                    Ok(AddOutcome::Created) => (i18n("Added to Contacts"), false),
                    Ok(AddOutcome::Merged(name)) => {
                        (i18n_f("Added email to {name}", &[("name", &name)]), false)
                    }
                    Err(e) => (
                        i18n_f("Could not add contact: {e}", &[("e", &e.to_string())]),
                        true,
                    ),
                };
                self.notifications.emit(NotifyInput::Push {
                    text,
                    error,
                    connectivity: false,
                });
            }
            AppMsg::ContactPhotosChanged => {
                // The list skips the work when avatars are off; the
                // reader's cards draw initials only, so it has nothing to do.
                self.message_list
                    .emit(MessageListInput::ContactPhotosChanged);
                if self.contact_names {
                    self.read_contact_names(&sender);
                }
                // The books' files changed: a sync landed, which EDS writes
                // after its refresh call has already returned (#408).
                if self.showing_contacts && !demo_mode() {
                    reload_contacts(&sender, 0);
                }
            }

            AppMsg::ShowContactsPage => {
                crate::desktop::session::present_window(&self.window);
                sender.input(AppMsg::OpenContacts);
            }

            AppMsg::OpenContacts => {
                self.mirror_selection(crate::ui::sidebar::Sel::Contacts);
                self.show_contacts_view(&sender);
            }

            AppMsg::ContactTree(tree) => {
                self.sidebar
                    .emit(SidebarInput::SetContactTree(tree.clone()));
                self.peek_sidebar.emit(SidebarInput::SetContactTree(tree));
            }

            AppMsg::ContactScope(scope) => {
                // A book or group under the sidebar's Contacts row opens
                // Contacts on it.
                if !self.showing_contacts {
                    self.show_contacts_view(&sender);
                } else {
                    self.close_sidebar_peek();
                }
                self.contacts_page.emit(ContactsPageInput::SetScope(scope));
            }

            AppMsg::ContactBooksSynced => {
                // EDS writes what it fetched just after the sync returns.
                // Read even while Contacts is hidden: the page keeps its
                // list between visits, and this keeps that list current.
                reload_contacts(&sender, 1500);
                if self.filters.iter().any(|r| r.needs_contacts()) {
                    self.saved_addresses.refresh();
                }
            }

            AppMsg::ContactBooksLoaded { books, local_count } => {
                if let Some(p) = &self.prefs {
                    p.emit(PrefInput::SetContactBooks(books.clone()));
                    p.emit(PrefInput::SetLocalContactCount(local_count));
                }
                self.contacts_page.emit(ContactsPageInput::SetBooks(books));
            }

            AppMsg::ContactSuggestions => {
                let own: Vec<(String, String)> = self
                    .config
                    .iter()
                    .map(|c| (c.name.clone(), c.email.clone()))
                    .collect();
                let page = self.contacts_page.sender().clone();
                std::thread::spawn(move || {
                    let _ = page.send(ContactsPageInput::SuggestionsLoaded(
                        crate::contacts::suggestions(&own),
                    ));
                });
            }

            AppMsg::ContactsLoaded(contacts) => {
                self.contacts_page
                    .emit(ContactsPageInput::SetContacts(contacts));
                // A contact was saved, deleted or imported: the rules on
                // whether a sender is in Contacts should know.
                if self.filters.iter().any(|r| r.needs_contacts()) {
                    self.saved_addresses.refresh();
                }
                if self.contact_names {
                    self.read_contact_names(&sender);
                }
            }

            AppMsg::ContactNamesRead(names) => {
                // A late read must not bring back names switched off since.
                let names = if self.contact_names {
                    names
                } else {
                    Default::default()
                };
                if crate::contacts::set_contact_names(names) {
                    self.message_list
                        .emit(MessageListInput::ContactNamesChanged);
                    self.message_view.emit(MessageViewInput::FacesChanged);
                    self.popouts_emit(|| MessageWindowInput::FacesChanged);
                }
            }

            AppMsg::LaunchGnomeContacts => crate::ui::contacts_browser::launch_gnome_contacts(),

            AppMsg::SaveContact {
                book_uid,
                from,
                vcard,
            } => {
                spawn_contact_write(&sender, move || {
                    let result = crate::contacts::save_contact(&book_uid, &from, &vcard);
                    result.err()
                });
            }

            AppMsg::CreateContact { book_uid, vcard } => {
                spawn_contact_write(&sender, move || {
                    // No book picked (none was listed yet): the default one.
                    let book_uid = match book_uid {
                        Some(uid) => Some(uid),
                        None => crate::contacts::writable_books()
                            .first()
                            .map(|b| b.uid.clone()),
                    };
                    let result = match book_uid {
                        Some(uid) => crate::contacts::create_contact(&uid, &vcard),
                        None => Err(i18n("No address book available")),
                    };
                    result.err()
                });
            }

            AppMsg::SaveGroup {
                book_uid,
                format,
                original,
                edit,
            } => {
                spawn_contact_write(&sender, move || {
                    let result =
                        crate::contacts::save_group(&book_uid, format, original.as_deref(), edit);
                    result.err()
                });
            }

            AppMsg::DeleteContacts(keys) => {
                spawn_contact_write(&sender, move || {
                    // One call per book.
                    let mut by_book: Vec<(String, Vec<String>)> = Vec::new();
                    for (book, uid) in keys {
                        match by_book.iter_mut().find(|(b, _)| *b == book) {
                            Some((_, uids)) => uids.push(uid),
                            None => by_book.push((book, vec![uid])),
                        }
                    }
                    by_book
                        .iter()
                        .filter_map(|(book, uids)| {
                            crate::contacts::delete_contacts(book, uids).err()
                        })
                        .next()
                });
            }

            AppMsg::MoveGroup {
                from,
                uid,
                to,
                format,
                edit,
            } => {
                spawn_contact_write(&sender, move || {
                    let result = crate::contacts::move_group(&from, &uid, &to, format, edit);
                    result.err()
                });
            }

            AppMsg::ContactDrop { keys, on, moving } => {
                self.contacts_page
                    .emit(ContactsPageInput::DropContacts { keys, on, moving });
            }

            AppMsg::ContactTreeAction(action) => {
                self.close_sidebar_peek();
                self.contacts_page.emit(ContactsPageInput::Tree(action));
            }

            AppMsg::ContactsFolded(keys) => {
                self.contacts_folded = keys;
                self.save_sidebar_state();
            }

            AppMsg::RenameBook { uid, name } => {
                if let Err(e) = crate::contacts::contact_sources::set_name(&uid, name.as_deref()) {
                    self.notice_error(i18n_f(
                        "Could not rename the address book: {e}",
                        &[("e", &e)],
                    ));
                }
                // Every name of the book is read again with the books.
                reload_contacts(&sender, 0);
            }

            AppMsg::CopyContacts { to, cards } => {
                spawn_contact_write(&sender, move || {
                    let failed: Vec<String> = cards
                        .iter()
                        .filter_map(|card| crate::contacts::create_contact(&to, card).err())
                        .collect();
                    failed.first().map(|e| {
                        let n = failed.len() as u32;
                        ni18n_f(
                            "{n} contact was not copied: {e}",
                            "{n} contacts were not copied: {e}",
                            n,
                            &[("n", &n.to_string()), ("e", e)],
                        )
                    })
                });
            }

            AppMsg::MoveContacts { to, cards } => {
                spawn_contact_write(&sender, move || {
                    let failed: Vec<String> = cards
                        .iter()
                        .filter_map(|(book, uid, vcard)| {
                            crate::contacts::move_contact(book, uid, vcard, &to).err()
                        })
                        .collect();
                    failed.first().map(|e| {
                        let n = failed.len() as u32;
                        ni18n_f(
                            "{n} contact was not moved: {e}",
                            "{n} contacts were not moved: {e}",
                            n,
                            &[("n", &n.to_string()), ("e", e)],
                        )
                    })
                });
            }

            AppMsg::ContactWriteDone(err) => {
                if let Some(e) = err {
                    // What was taken off the list may still be there.
                    self.contacts_page.emit(ContactsPageInput::WriteFailed);
                    self.notice_error(i18n_f(
                        "Could not update contact: {e}",
                        &[("e", &(e).to_string())],
                    ));
                }
                // Success or not, re-read so the card shows what EDS holds.
                // A short pause lets EDS flush the write to its SQLite cache
                // (that is what the read goes through).
                reload_contacts(&sender, 500);
            }

            AppMsg::ImportContacts { paths, book } => {
                let s = sender.clone();
                std::thread::spawn(move || {
                    let books = if demo_mode() {
                        crate::contacts::demo_books()
                    } else {
                        crate::contacts::writable_books()
                    };
                    let start = crate::contacts::import::prepare(paths, books, book);
                    s.input(AppMsg::ContactImportReady(Box::new(start)));
                });
            }

            AppMsg::ImportThunderbird { book } => {
                let s = sender.clone();
                std::thread::spawn(move || {
                    let paths = crate::contacts::thunderbird::profile_roots();
                    s.input(if paths.is_empty() {
                        AppMsg::ChooseThunderbirdFolder { book }
                    } else {
                        AppMsg::ImportContacts { paths, book }
                    });
                });
            }

            // A profile kept somewhere of its own, or a sandbox that cannot
            // see the usual folders: the folder chosen opens through the
            // portal.
            AppMsg::ChooseThunderbirdFolder { book } => {
                let dialog = gtk::FileDialog::builder()
                    .title(i18n("Choose Thunderbird’s Profile Folder"))
                    .build();
                let s = sender.input_sender().clone();
                dialog.select_folder(
                    self.dialog_parent().as_ref(),
                    gtk::gio::Cancellable::NONE,
                    move |res| {
                        if let Some(path) = res.ok().and_then(|f| f.path()) {
                            let _ = s.send(AppMsg::ImportContacts {
                                paths: vec![path],
                                book,
                            });
                        }
                    },
                );
            }

            AppMsg::ImportFromMail { book } => {
                let own = self.own_addresses();
                let places = self.places_to_import_from();
                let skip: std::collections::HashSet<(u32, String)> = self
                    .folders
                    .iter()
                    .flat_map(|(aid, fs)| fs.iter().map(move |f| (*aid, f)))
                    .filter(|(_, f)| {
                        matches!(
                            f.kind,
                            crate::models::FolderKind::Trash | crate::models::FolderKind::Junk
                        )
                    })
                    .map(|(aid, f)| (aid, f.path.clone()))
                    .collect();
                let s = sender.input_sender().clone();
                crate::ui::contact_from_mail::show(
                    self.dialog_parent().as_ref(),
                    crate::contacts::from_mail::FromMailStart {
                        demo: demo_mode(),
                        book,
                        places,
                        own,
                        skip,
                    },
                    move |req| {
                        let _ = s.send(AppMsg::RunContactImport(req));
                    },
                );
            }

            AppMsg::ContactImportReady(start) => {
                let s = sender.input_sender().clone();
                crate::ui::contact_import::show(
                    self.dialog_parent().as_ref(),
                    *start,
                    move |req| {
                        let _ = s.send(AppMsg::RunContactImport(req));
                    },
                );
            }

            AppMsg::RunContactImport(req) => {
                let s = sender.clone();
                std::thread::spawn(move || {
                    s.input(AppMsg::ContactsImported(crate::contacts::import::run(&req)));
                });
            }

            AppMsg::ContactsImported(result) => {
                let (text, error) = match &result {
                    Err(e) => (i18n_f("Could not import contacts: {e}", &[("e", e)]), true),
                    Ok(o) => import_summary(o),
                };
                // The bar opens for errors only; a good import shows in the
                // list, and its counts wait in the bar for whoever opens it.
                if error {
                    self.notifications.emit(NotifyInput::Push {
                        text,
                        error,
                        connectivity: false,
                    });
                } else {
                    self.notifications.emit(NotifyInput::SetStatus(text));
                }
                if let Ok(o) = &result {
                    if !o.failed_files.is_empty() {
                        self.notice_error(i18n_f(
                            "Could not read: {files}",
                            &[("files", &o.failed_files.join("; "))],
                        ));
                    }
                }
                reload_contacts(&sender, 0);
            }
            _ => unreachable!("not routed to on_contacts"),
        }
    }
}

impl AppModel {
    /// Where Import from Mail can look (#677): each account, then its
    /// folders, less Trash and Junk, which it never reads.
    fn places_to_import_from(&self) -> Vec<crate::contacts::from_mail::Place> {
        use crate::contacts::from_mail::Place;
        use crate::models::FolderKind;
        let mut out = Vec::new();
        for id in (1..=self.effective_config().len()).map(|i| i as u32) {
            let short = self
                .account_config(id)
                .map(|c| c.display_label())
                .unwrap_or_else(|| self.account_label(id));
            let label = self.account_label(id);
            out.push(Place {
                account: id,
                folder: None,
                name: label.clone(),
                label,
            });
            for f in self.folders.get(&id).into_iter().flatten() {
                if matches!(f.kind, FolderKind::Trash | FolderKind::Junk) {
                    continue;
                }
                out.push(Place {
                    account: id,
                    folder: Some(f.path.clone()),
                    name: f.name.clone(),
                    label: i18n_f(
                        "{folder} in {account}",
                        &[("folder", &f.name), ("account", &short)],
                    ),
                });
            }
        }
        out
    }
}

/// Nothing keeps a CardDAV or Online Accounts address book in step
/// unless an app holds it open, and off GNOME there may be no other
/// (#408). A moment after the window, not in its way.
pub(super) fn start_contacts_sync(sender: &ComponentSender<AppModel>) {
    if !demo_mode() {
        sync_contact_books(sender, false, 5000);
        let s = sender.clone();
        gtk::glib::timeout_add_seconds_local(OWN_SYNC_EVERY, move || {
            sync_own_contact_books(&s);
            gtk::glib::ControlFlow::Continue
        });
    }
    // Contacts is read and listed in the background, so the first visit
    // shows it at once (#477); a visit re-reads it to catch up.
    reload_contacts(sender, 4000);
    // Refresh visible avatars when the GNOME Contacts photo index
    // changes (first load finishing, or an EDS/CardDAV sync).
    crate::contacts::watch_photo_changes({
        let input = sender.input_sender().clone();
        move || {
            let _ = input.send(AppMsg::ContactPhotosChanged);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contact_import_summary_counts() {
        use crate::contacts::local::ImportOutcome;
        let none = ImportOutcome {
            errors: 1,
            ..Default::default()
        };
        assert_eq!(
            import_summary(&none),
            (
                "No contacts were found in the selected files".to_string(),
                true
            )
        );
        let ok = ImportOutcome {
            added: 2,
            updated: 1,
            ..Default::default()
        };
        assert_eq!(
            import_summary(&ok),
            ("Contacts imported: 2 new, 1 updated".to_string(), false)
        );
        let mixed = ImportOutcome {
            added: 1,
            skipped: 3,
            ..Default::default()
        };
        assert_eq!(
            import_summary(&mixed).0,
            "Contacts imported: 1 new, 0 updated, 3 skipped, 0 damaged"
        );
    }
}
