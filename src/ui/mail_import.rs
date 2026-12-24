//! The Import Mail window (#398): the files and folders to import, each
//! with what was found in it, and the account and folder the mail goes to.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::i18n::{i18n, ni18n_f};
use crate::worker::import_plan::{plan, ImportItem};

/// An account mail can be imported into.
#[derive(Debug, Clone)]
pub(crate) struct ImportAccount {
    pub(crate) id: u32,
    pub(crate) name: String,
    /// Each folder's path and name.
    pub(crate) folders: Vec<(String, String)>,
    /// The path of the folder chosen to start with.
    pub(crate) start: Option<String>,
}

/// What the window asks for.
#[derive(Debug)]
pub(crate) struct ImportRequest {
    pub(crate) account_id: u32,
    /// The folder everything goes into; `None` for the folders the mail was
    /// kept in.
    pub(crate) into: Option<String>,
    pub(crate) sources: Vec<PathBuf>,
    pub(crate) items: Vec<ImportItem>,
}

/// A file or folder added, and its messages once counted.
struct Source {
    path: PathBuf,
    row: adw::ActionRow,
    items: Option<Vec<ImportItem>>,
}

struct Ui {
    window: adw::Window,
    accounts: Vec<ImportAccount>,
    import: gtk::Button,
    files: adw::PreferencesGroup,
    sources: RefCell<Vec<Source>>,
    account: adw::ComboRow,
    folder: adw::ComboRow,
    /// The folder list starts with Keep Folders.
    offers_keep: Cell<bool>,
}

impl Ui {
    fn account(&self) -> Option<&ImportAccount> {
        self.accounts.get(self.account.selected() as usize)
    }

    /// Whether every message found was kept in a folder, so the folders can
    /// be kept.
    fn can_keep(&self) -> bool {
        let sources = self.sources.borrow();
        let mut items = sources.iter().flat_map(|s| s.items.iter().flatten());
        items.clone().next().is_some() && items.all(|i| i.folder.is_some())
    }

    /// List the chosen account's folders, `keep` (Keep Folders first)
    /// offered or not, with the choice made before still chosen.
    fn fill_folders(&self, keep: bool, choose: Option<u32>) {
        let Some(account) = self.account() else {
            return;
        };
        let mut names: Vec<String> = Vec::new();
        if keep {
            names.push(i18n("Keep Folders"));
        }
        names.extend(account.folders.iter().map(|(_, n)| n.clone()));
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        self.offers_keep.set(keep);
        self.folder.set_model(Some(&gtk::StringList::new(&refs)));
        let start = account
            .start
            .as_ref()
            .and_then(|p| account.folders.iter().position(|(path, _)| path == p))
            .unwrap_or(0) as u32;
        self.folder
            .set_selected(choose.unwrap_or(start + u32::from(keep)));
    }

    /// The files changed, or one was counted: the folder list and the
    /// Import button follow.
    fn refresh(&self) {
        let keep = self.can_keep();
        if keep != self.offers_keep.get() {
            let chosen = self.folder.selected();
            let chosen = if keep {
                // Folders are kept unless told otherwise.
                0
            } else if chosen == 0 {
                self.fill_folders(false, None);
                return self.refresh_button();
            } else {
                chosen - 1
            };
            self.fill_folders(keep, Some(chosen));
        }
        self.refresh_button();
    }

    fn refresh_button(&self) {
        let sources = self.sources.borrow();
        let counted = sources.iter().all(|s| s.items.is_some());
        let any = sources
            .iter()
            .any(|s| s.items.as_ref().is_some_and(|i| !i.is_empty()));
        self.import.set_sensitive(counted && any);
    }

    /// Folders are kept: say what happens to one the account lacks.
    fn note_folder(&self) {
        let keeps = self.offers_keep.get() && self.folder.selected() == 0;
        self.folder.set_subtitle(&if keeps {
            i18n("Folders the account does not have are created.")
        } else {
            String::new()
        });
    }

    /// Add a file or folder to the list and count its messages off the main
    /// loop: a Thunderbird folder can hold gigabytes.
    fn add(self: &Rc<Self>, path: PathBuf) {
        if self.sources.borrow().iter().any(|s| s.path == path) {
            return;
        }
        let row = adw::ActionRow::builder()
            .title(file_title(&path))
            .use_markup(false)
            .subtitle(i18n("Counting messages…"))
            .build();
        let remove = gtk::Button::from_icon_name("window-close-symbolic");
        remove.set_tooltip_text(Some(&i18n("Remove")));
        remove.set_valign(gtk::Align::Center);
        remove.add_css_class("flat");
        row.add_suffix(&remove);
        self.files.add(&row);
        self.sources.borrow_mut().push(Source {
            path: path.clone(),
            row: row.clone(),
            items: None,
        });
        self.refresh();
        {
            let (ui, path) = (Rc::downgrade(self), path.clone());
            remove.connect_clicked(move |_| {
                let Some(ui) = ui.upgrade() else { return };
                ui.sources.borrow_mut().retain(|s| {
                    if s.path == path {
                        ui.files.remove(&s.row);
                    }
                    s.path != path
                });
                ui.refresh();
            });
        }
        let ui = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let at = path.clone();
            let found = gio::spawn_blocking(move || plan(&at))
                .await
                .unwrap_or_else(|_| Err(i18n("it could not be read")));
            let Some(ui) = ui.upgrade() else { return };
            row.set_subtitle(&match &found {
                Ok(items) => summary(items),
                Err(e) => e.clone(),
            });
            if found.is_err() {
                row.add_css_class("error");
            }
            if let Some(s) = ui.sources.borrow_mut().iter_mut().find(|s| s.path == path) {
                s.items = Some(found.unwrap_or_default());
            }
            ui.refresh();
        });
    }

    fn pick_files(self: &Rc<Self>) {
        let dialog = gtk::FileDialog::new();
        dialog.set_title(&i18n("Add Mail Files"));
        let mail = gtk::FileFilter::new();
        mail.set_name(Some(&i18n("Email messages")));
        mail.add_mime_type("message/rfc822");
        mail.add_mime_type("application/vnd.ms-outlook");
        mail.add_mime_type("application/mbox");
        mail.add_suffix("eml");
        mail.add_suffix("msg");
        for suffix in crate::mail::message_file::MBOX_SUFFIXES {
            mail.add_suffix(suffix);
        }
        // Thunderbird's mbox files have no suffix.
        let any = gtk::FileFilter::new();
        any.set_name(Some(&i18n("All files")));
        any.add_pattern("*");
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&mail);
        filters.append(&any);
        dialog.set_filters(Some(&filters));
        let ui = Rc::downgrade(self);
        dialog.open_multiple(Some(&self.window), gio::Cancellable::NONE, move |res| {
            if let (Some(ui), Ok(files)) = (ui.upgrade(), res) {
                ui.add_all(&files);
            }
        });
    }

    fn pick_folders(self: &Rc<Self>) {
        let dialog = gtk::FileDialog::new();
        dialog.set_title(&i18n("Add Mail Folders"));
        if let Some(evolution) = dirs::data_dir()
            .map(|d| d.join("evolution/mail/local"))
            .filter(|d| d.is_dir())
        {
            dialog.set_initial_folder(Some(&gio::File::for_path(evolution)));
        }
        let ui = Rc::downgrade(self);
        dialog.select_multiple_folders(Some(&self.window), gio::Cancellable::NONE, move |res| {
            if let (Some(ui), Ok(files)) = (ui.upgrade(), res) {
                ui.add_all(&files);
            }
        });
    }

    fn add_all(self: &Rc<Self>, files: &gio::ListModel) {
        for path in files.iter::<gio::File>().flatten().filter_map(|f| f.path()) {
            self.add(path);
        }
    }

    fn request(&self) -> Option<ImportRequest> {
        let account = self.account()?;
        let at = self.folder.selected() as usize;
        let into = match (self.offers_keep.get(), at) {
            (true, 0) => None,
            (keep, at) => Some(account.folders.get(at - usize::from(keep))?.0.clone()),
        };
        let sources = std::mem::take(&mut *self.sources.borrow_mut());
        let mut request = ImportRequest {
            account_id: account.id,
            into,
            sources: Vec::new(),
            items: Vec::new(),
        };
        for s in sources {
            let items = s.items.unwrap_or_default();
            if !items.is_empty() {
                request.sources.push(s.path);
                request.items.extend(items);
            }
        }
        Some(request)
    }
}

fn file_title(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// What was found in a file or folder.
fn summary(items: &[ImportItem]) -> String {
    if items.is_empty() {
        return i18n("No messages");
    }
    let n = items.len();
    let messages = ni18n_f(
        "{n} message",
        "{n} messages",
        n as u32,
        &[("n", &n.to_string())],
    );
    let folders: std::collections::HashSet<&str> =
        items.iter().filter_map(|i| i.folder.as_deref()).collect();
    if folders.len() < 2 {
        return messages;
    }
    let n = folders.len();
    let folders = ni18n_f(
        "{n} folder",
        "{n} folders",
        n as u32,
        &[("n", &n.to_string())],
    );
    format!("{messages} · {folders}")
}

/// Show the window over `parent`, the account at `at` chosen; `some_cannot`
/// when an account is missing from the list because it takes no mail.
/// `done` is never called when it is canceled.
pub(crate) fn show(
    parent: &gtk::Window,
    accounts: Vec<ImportAccount>,
    at: usize,
    some_cannot: bool,
    done: impl Fn(ImportRequest) + 'static,
) {
    let window = adw::Window::builder()
        .modal(true)
        .transient_for(parent)
        .default_width(520)
        .default_height(580)
        .title(i18n("Import Mail"))
        .build();
    let cancel = gtk::Button::with_label(&i18n("Cancel"));
    let import = gtk::Button::with_label(&i18n("Import"));
    import.add_css_class("suggested-action");
    import.set_sensitive(false);
    let header = adw::HeaderBar::builder()
        .show_start_title_buttons(false)
        .show_end_title_buttons(false)
        .build();
    header.pack_start(&cancel);
    header.pack_end(&import);
    let page = adw::PreferencesPage::new();

    let files = adw::PreferencesGroup::new();
    page.add(&files);
    let add = adw::PreferencesGroup::new();
    let add_row = |title: String, subtitle: String| {
        let row = adw::ActionRow::builder()
            .title(title)
            .subtitle(subtitle)
            .activatable(true)
            .build();
        row.add_prefix(&gtk::Image::from_icon_name("list-add-symbolic"));
        add.add(&row);
        row
    };
    let add_files = add_row(i18n("Add Files…"), i18n(".eml, .msg and mbox files"));
    let add_folders = add_row(
        i18n("Add Folders…"),
        i18n("Maildir folders, or folders of mail files"),
    );
    page.add(&add);

    let into = adw::PreferencesGroup::new();
    into.set_title(&i18n("Import into"));
    if some_cannot {
        into.set_description(Some(&i18n(
            "Microsoft 365 and POP3 accounts cannot take imported mail.",
        )));
    }
    let account = adw::ComboRow::new();
    account.set_title(&i18n("Account"));
    let names: Vec<&str> = accounts.iter().map(|a| a.name.as_str()).collect();
    account.set_model(Some(&gtk::StringList::new(&names)));
    account.set_selected(at as u32);
    let folder = adw::ComboRow::new();
    folder.set_title(&i18n("Folder"));
    folder.set_expression(Some(gtk::PropertyExpression::new(
        gtk::StringObject::static_type(),
        gtk::Expression::NONE,
        "string",
    )));
    folder.set_enable_search(true);
    folder.set_search_match_mode(gtk::StringFilterMatchMode::Substring);
    into.add(&account);
    into.add(&folder);
    page.add(&into);

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&page));
    window.set_content(Some(&toolbar));

    let ui = Rc::new(Ui {
        window: window.clone(),
        accounts,
        import: import.clone(),
        files,
        sources: RefCell::default(),
        account: account.clone(),
        folder: folder.clone(),
        offers_keep: Cell::new(false),
    });
    ui.fill_folders(false, None);
    {
        let ui = Rc::downgrade(&ui);
        folder.connect_selected_notify(move |_| {
            if let Some(ui) = ui.upgrade() {
                ui.note_folder();
            }
        });
    }
    {
        let ui = Rc::downgrade(&ui);
        account.connect_selected_notify(move |_| {
            let Some(ui) = ui.upgrade() else { return };
            let keep = ui.offers_keep.get();
            let kept = keep && ui.folder.selected() == 0;
            ui.fill_folders(keep, kept.then_some(0));
            ui.note_folder();
        });
    }
    {
        let ui = Rc::downgrade(&ui);
        add_files.connect_activated(move |_| {
            if let Some(ui) = ui.upgrade() {
                ui.pick_files();
            }
        });
    }
    {
        let ui = Rc::downgrade(&ui);
        add_folders.connect_activated(move |_| {
            if let Some(ui) = ui.upgrade() {
                ui.pick_folders();
            }
        });
    }
    let w = window.clone();
    cancel.connect_clicked(move |_| w.close());
    let escape = gtk::ShortcutController::new();
    escape.add_shortcut(gtk::Shortcut::new(
        gtk::ShortcutTrigger::parse_string("Escape"),
        Some(gtk::CallbackAction::new(|widget, _| {
            if let Some(w) = widget.downcast_ref::<gtk::Window>() {
                w.close();
            }
            glib::Propagation::Stop
        })),
    ));
    window.add_controller(escape);
    {
        let ui = Rc::downgrade(&ui);
        import.connect_clicked(move |_| {
            let Some(ui) = ui.upgrade() else { return };
            if let Some(request) = ui.request() {
                done(request);
            }
            ui.window.close();
        });
    }
    // The window keeps its state, and lets go of it when it is destroyed.
    let state = ui.clone();
    window.connect_destroy(move |_| {
        let _ = &state;
    });
    window.present();
    // HYLKI_IMPORT_MAIL=<path>[:<path>…] adds these as if they were chosen,
    // for a test rig, which has no file chooser.
    if let Some(paths) = std::env::var_os("HYLKI_IMPORT_MAIL") {
        for path in std::env::split_paths(&paths) {
            ui.add(path);
        }
    }
}
