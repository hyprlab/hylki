//! Settings → System helpers: the GNOME Files extension, downloaded mail,
//! links and error reports.

use super::*;

/// What the Links group says above the combo — which depends on whether
/// there are any browsers to name.
pub(super) fn link_group_description(browsers: &[crate::ui::launch::Browser]) -> String {
    if browsers.is_empty() {
        i18n(
            "Inside the Flatpak sandbox, links open through the desktop’s chooser. With “Ask each time”, it asks for a browser per link and can remember the answer.",
        )
    } else {
        i18n("With “Ask each time”, the desktop asks before each link.")
    }
}

/// The Files extension row's subtitle: where it stands, and where it lives.
pub(super) fn nautilus_status_text(state: &crate::desktop::nautilus_ext::State) -> String {
    use crate::desktop::nautilus_ext::Status;
    let state_text = match state.status {
        Status::NotInstalled => i18n("Not installed"),
        Status::Installed if state.loaded => i18n("Installed and loaded by Files"),
        Status::Installed if state.loader == Some(false) => {
            i18n("Installed, but nautilus-python is missing")
        }
        Status::Installed => i18n("Installed. Needs nautilus-python and a restart of Files."),
        Status::Outdated => i18n("Installed, but from another version"),
    };
    let state = state_text;
    match crate::desktop::nautilus_ext::path() {
        Some(p) => {
            let shown = p.display().to_string();
            let shown = match std::env::var("HOME") {
                Ok(home) if !home.is_empty() && shown.starts_with(&home) => {
                    format!("~{}", &shown[home.len()..])
                }
                _ => shown,
            };
            format!("{state} — {shown}")
        }
        None => state,
    }
}

/// Hide the "editable" pencil an `adw::EntryRow` draws whatever its
/// `editable` says (the icon carries the `edit-icon` style class).
pub(super) fn hide_edit_icon(widget: &gtk::Widget) {
    let mut child = widget.first_child();
    while let Some(c) = child {
        if c.has_css_class("edit-icon") {
            c.set_visible(false);
        } else {
            hide_edit_icon(&c);
        }
        child = c.next_sibling();
    }
}

/// What the Downloaded mail row says.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Storage {
    bodies: u64,
    files: u64,
    total: u64,
    search_only: bool,
}

impl Storage {
    pub(super) fn removable(self) -> bool {
        self.bodies + self.files > 0 || self.search_only
    }
}

pub(super) fn storage_text(storage: Option<Storage>) -> String {
    match storage {
        None => i18n("Measuring…"),
        Some(Storage {
            bodies,
            files,
            total,
            search_only,
        }) => {
            let mut text = i18n_f(
                "Messages {bodies}, attachments {files}. {total} in all, with the message list.",
                &[
                    ("bodies", gtk::glib::format_size(bodies).as_str()),
                    ("files", gtk::glib::format_size(files).as_str()),
                    ("total", gtk::glib::format_size(total).as_str()),
                ],
            );
            if search_only {
                text.push(' ');
                text.push_str(&i18n(
                    "Includes search data for messages without a saved body.",
                ));
            }
            text
        }
    }
}

/// A plain error alert over the settings window.
#[allow(deprecated)] // adw::MessageDialog: AlertDialog would change how it looks
fn report(parent: &adw::Window, heading: &str, body: &str) {
    let dialog = crate::ui::dialog::message_dialog(Some(parent), Some(heading), Some(body));
    dialog.add_response("ok", &i18n("OK"));
    dialog.set_close_response("ok");
    dialog.present();
}

impl Preferences {
    pub(super) fn on_change_renderer(&mut self, i: u32, sender: ComponentSender<Self>) {
        if let Some(r) = RENDERERS.get(i as usize) {
            let _ = sender.output(PrefOutput::SetRenderer((*r).to_string()));
        }
    }

    pub(super) fn on_change_language(&mut self, i: u32, sender: ComponentSender<Self>) {
        if let Some((_, code)) = language_choices().get(i as usize) {
            let _ = sender.output(PrefOutput::SetLanguage(code.clone()));
        }
    }

    pub(super) fn on_nautilus_install(&mut self, root: &adw::Window) {
        if let Err(e) = crate::desktop::nautilus_ext::install() {
            report(root, &i18n("Could Not Install the Extension"), &e);
        }
        self.nautilus = crate::desktop::nautilus_ext::State::read();
    }

    pub(super) fn on_measure_storage(&mut self, sender: ComponentSender<Self>) {
        let s = sender.input_sender().clone();
        gtk::glib::spawn_future_local(async move {
            let measured = gtk::gio::spawn_blocking(|| {
                let cache = crate::cache::Cache::open().ok();
                let (bodies, files) = cache
                    .as_ref()
                    .map(|c| c.downloaded_size())
                    .unwrap_or_default();
                Storage {
                    bodies,
                    files,
                    total: crate::cache::Cache::file_size(),
                    search_only: cache.is_some_and(|c| c.has_search_only()),
                }
            })
            .await;
            if let Ok(storage) = measured {
                let _ = s.send(PrefInput::StorageMeasured(storage));
            }
        });
    }

    pub(super) fn on_remove_downloads(
        &mut self,
        sender: ComponentSender<Self>,
        root: &adw::Window,
    ) {
        let mut body = i18n("Remove downloaded bodies, their search data and attached files from this computer. The message list stays. Syncing can download the mail again. Mail on the server stays unchanged.");
        let accounts = crate::config::load().unwrap_or_default();
        if !crate::cache::pop3_accounts(&accounts).is_empty() {
            body.push_str("\n\n");
            body.push_str(&i18n("Mail in the folders of a POP3 account, other than the inbox, is kept: it may no longer be on the server."));
        }
        let dialog = adw::AlertDialog::new(Some(&i18n("Remove Downloaded Mail?")), Some(&body));
        dialog.add_response("cancel", &i18n("Cancel"));
        dialog.add_response("remove", &i18n("Remove"));
        dialog.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        let s = sender.input_sender().clone();
        dialog.connect_response(None, move |_, resp| {
            if resp == "remove" {
                let _ = s.send(PrefInput::RemoveDownloadsNow);
            }
        });
        dialog.present(Some(root));
    }

    pub(super) fn on_remove_downloads_now(&mut self, sender: ComponentSender<Self>) {
        self.storage = None;
        let s = sender.input_sender().clone();
        gtk::glib::spawn_future_local(async move {
            let _ = gtk::gio::spawn_blocking(|| {
                // Without the account list nothing says what must stay.
                let Some(accounts) = crate::config::load() else {
                    tracing::warn!("storage: no account list, downloaded mail kept");
                    return;
                };
                let pop3 = crate::cache::pop3_accounts(&accounts);
                match crate::cache::Cache::open().and_then(|c| {
                    let n = c.remove_downloaded(None, &pop3)?;
                    let _ = c.compact();
                    Ok(n)
                }) {
                    Ok(n) => tracing::info!("storage: removed {n} downloaded message(s)"),
                    Err(e) => {
                        tracing::warn!("storage: could not remove downloaded mail: {e}")
                    }
                }
            })
            .await;
            let _ = s.send(PrefInput::MeasureStorage);
        });
    }

    pub(super) fn on_change_keep_downloads(&mut self, idx: u32, sender: ComponentSender<Self>) {
        let days = KEEP_DOWNLOADS_DAYS.get(idx as usize).copied().unwrap_or(0);
        let _ = sender.output(PrefOutput::SetKeepDownloads(days));
    }

    pub(super) fn on_nautilus_remove(&mut self, root: &adw::Window) {
        if let Err(e) = crate::desktop::nautilus_ext::remove() {
            report(root, &i18n("Could Not Remove the Extension"), &e);
        }
        self.nautilus = crate::desktop::nautilus_ext::State::read();
    }

    pub(super) fn on_change_files_action(&mut self, idx: u32, sender: ComponentSender<Self>) {
        use crate::config::FilesAction as A;
        let action = match idx {
            1 => A::New,
            2 => A::Draft,
            3 => A::Reply,
            _ => A::Ask,
        };
        if self.files.action != action {
            self.files.action = action;
            let _ = sender.output(PrefOutput::SetFilesPrefs(self.files));
        }
    }

    pub(super) fn on_change_files_large(&mut self, idx: u32, sender: ComponentSender<Self>) {
        use crate::config::FilesLarge as L;
        let large = match idx {
            1 => L::Attach,
            2 => L::Cloud,
            _ => L::Ask,
        };
        if self.files.large != large {
            self.files.large = large;
            let _ = sender.output(PrefOutput::SetFilesPrefs(self.files));
        }
    }

    pub(super) fn on_change_link_browser(&mut self, idx: u32, sender: ComponentSender<Self>) {
        let choice = match idx {
            0 => String::new(),
            1 => crate::ui::launch::ASK.to_string(),
            n => self
                .browsers
                .get(n as usize - 2)
                .map(|b| b.id.clone())
                .unwrap_or_default(),
        };
        let _ = sender.output(PrefOutput::SetLinkBrowser(choice));
    }

    pub(super) fn on_change_files_limit(&mut self, mb: u32, sender: ComponentSender<Self>) {
        let mb = mb.max(1);
        if self.files.limit_mb != mb {
            self.files.limit_mb = mb;
            let _ = sender.output(PrefOutput::SetFilesPrefs(self.files));
        }
    }

    pub(super) fn on_set_files_prefs(&mut self, p: crate::config::FilesPrefs) {
        self.files = p;
        if let Some((action, large, limit)) = self.files_rows.as_ref() {
            if action.selected() != files_action_index(p.action) {
                action.set_selected(files_action_index(p.action));
            }
            if large.selected() != files_large_index(p.large) {
                large.set_selected(files_large_index(p.large));
            }
            if limit.value().round() as u32 != p.limit_mb {
                limit.set_value(p.limit_mb as f64);
            }
        }
    }

    pub(super) fn on_nautilus_restart_files(&mut self, root: &adw::Window) {
        if let Err(e) = crate::desktop::nautilus_ext::quit_files() {
            report(root, &i18n("Could Not Restart Files"), &e);
        }
        self.nautilus = crate::desktop::nautilus_ext::State::read();
    }

    pub(super) fn on_change_tray_icon(&mut self, index: u32, sender: ComponentSender<Self>) {
        let icon = TRAY_ICONS
            .get(index as usize)
            .map(|(_, t)| *t)
            .unwrap_or_default();
        let _ = sender.output(PrefOutput::SetTrayIcon(icon));
    }

    pub(super) fn on_change_launcher_badge(&mut self, index: u32, sender: ComponentSender<Self>) {
        let badge = LAUNCHER_BADGES
            .get(index as usize)
            .map(|(_, b)| *b)
            .unwrap_or_default();
        let _ = sender.output(PrefOutput::SetLauncherBadge(badge));
    }
}

#[cfg(test)]
mod tests {
    use super::super::choices::{KEEP_DOWNLOADS_DAYS, RENDERERS};
    use super::*;

    #[test]
    fn system_page_choices() {
        assert_eq!(RENDERERS, ["", "vulkan", "gl", "cairo"]);
        assert_eq!(KEEP_DOWNLOADS_DAYS, [0, 365, 90, 30]);
        assert_eq!(storage_text(None), "Measuring…");
        assert!(Storage {
            bodies: 0,
            files: 0,
            total: 4096,
            search_only: true
        }
        .removable());
        assert_eq!(
            storage_text(Some(Storage {bodies:1000,files:2000,total:3000,search_only:false})),
            "Messages 1.0\u{a0}kB, attachments 2.0\u{a0}kB. 3.0\u{a0}kB in all, with the message list."
        );
    }
}
