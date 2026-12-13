//! The update dialog, after Sparkle's on macOS: what was found, with
//! Update, Later or Skip This Version; then the download's progress; then
//! Restart Now. The packages' dialog gives the command instead, since
//! installing them needs the administrator. It opens when asked for (the
//! sidebar's indicator, the burger menu), never by itself.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use adw::prelude::*;
use relm4::ComponentSender;

use super::{send, State, UpdateMsg};
use crate::app::AppModel;
use crate::desktop::updates::{Found, Install};
use crate::i18n::{i18n, i18n_f};

/// The release page for a version, where its notes are.
fn release_notes_url(version: &str) -> String {
    format!("https://github.com/hyprlab/hylki/releases/tag/v{version}")
}

impl AppModel {
    /// Show the dialog for where the update stands.
    pub(in crate::app) fn show_update_dialog(&mut self, sender: &ComponentSender<Self>) {
        tracing::info!("updates: dialog, {:?}", self.updates.state);
        self.close_update_dialog();
        let dialog = match self.updates.state.clone() {
            State::Available(found) => self.available_dialog(&found, sender),
            State::Installing(..) => self.installing_dialog(),
            State::Ready(version) => self.ready_dialog(version.map(|v| v.display()), sender),
            State::Idle | State::Checking => return,
        };
        dialog.present();
        self.updates.dialog = Some(dialog);
    }

    #[allow(deprecated)] // adw::MessageDialog: AlertDialog would change how it looks
    fn available_dialog(
        &self,
        found: &Found,
        sender: &ComponentSender<Self>,
    ) -> adw::MessageDialog {
        let install = self.updates.install.clone();
        let version = found.version.as_ref().map(|v| v.display());
        // The version leads, in the heading: it is what the dialog is about.
        let (heading, mut body) = match &version {
            Some(v) => (
                i18n_f("Hylki {version} Is Available", &[("version", v)]),
                i18n_f("You have {old}.", &[("old", crate::VERSION)]),
            ),
            None => (i18n("Update Available"), i18n("A newer version of Hylki is available.")),
        };
        let command = install.as_ref().and_then(Install::command);
        if command.is_some() {
            body.push_str("\n\n");
            body.push_str(&i18n("Install it with Software, or in a terminal:"));
        }
        let dialog = crate::ui::dialog::message_dialog(
            Some(&self.window),
            Some(heading.as_str()),
            Some(body.as_str()),
        );
        let extra = gtk::Box::new(gtk::Orientation::Vertical, 12);
        if let Some(command) = command {
            let label = gtk::Label::new(Some(command));
            label.set_selectable(true);
            label.set_wrap(true);
            label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            label.add_css_class("monospace");
            extra.append(&label);
        }
        if let Some(v) = &version {
            let url = release_notes_url(v);
            let link = gtk::Button::with_label(&i18n("Release Notes"));
            link.add_css_class("link");
            link.set_halign(gtk::Align::Center);
            let parent = self.window.clone();
            link.connect_clicked(move |_| {
                crate::ui::launch::open_link(&url, Some(parent.upcast_ref()));
            });
            extra.append(&link);
        }
        if extra.first_child().is_some() {
            dialog.set_extra_child(Some(&extra));
        }
        if version.is_some() {
            dialog.add_response("skip", &i18n("Skip This Version"));
        }
        dialog.add_response("later", &i18n("Later"));
        let main = if command.is_some() { "copy" } else { "update" };
        if command.is_some() {
            dialog.add_response("copy", &i18n("Copy Command"));
        } else {
            dialog.add_response("update", &i18n("Update"));
        }
        dialog.set_response_appearance(main, adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some(main));
        dialog.set_close_response("later");
        let s = sender.clone();
        let window = self.window.clone();
        dialog.connect_response(None, move |_, response| match response {
            "skip" => {
                if let Some(v) = &version {
                    send(&s, UpdateMsg::Skip(v.clone()));
                }
            }
            "update" => send(&s, UpdateMsg::Install),
            "copy" => {
                if let Some(command) = command {
                    WidgetExt::display(&window).clipboard().set_text(command);
                }
            }
            _ => {}
        });
        dialog
    }

    #[allow(deprecated)]
    fn installing_dialog(&mut self) -> adw::MessageDialog {
        let (version, done) = match &self.updates.state {
            State::Installing(found, done) => (found.version.as_ref().map(|v| v.display()), *done),
            _ => (None, 0),
        };
        let heading = match &version {
            Some(v) => i18n_f("Updating to {version}", &[("version", v)]),
            None => i18n("Updating Hylki"),
        };
        let dialog =
            crate::ui::dialog::message_dialog(Some(&self.window), Some(heading.as_str()), None);
        let bar = gtk::ProgressBar::new();
        bar.set_fraction(f64::from(done) / 100.0);
        bar.set_margin_top(6);
        dialog.set_extra_child(Some(&bar));
        self.updates.progress = Some(bar);
        // The AppImage's download can stop; the portal's update cannot.
        // Either goes out of the way, and the sidebar's indicator brings
        // it back.
        if matches!(self.updates.install, Some(Install::AppImage(_))) {
            dialog.add_response("cancel", &i18n("Cancel"));
            let cancel = Arc::clone(&self.updates.cancel);
            dialog.connect_response(Some("cancel"), move |_, _| {
                cancel.store(true, Ordering::Relaxed);
            });
        }
        dialog.add_response("hide", &i18n("Hide"));
        dialog.set_close_response("hide");
        dialog
    }

    #[allow(deprecated)]
    fn ready_dialog(
        &self,
        version: Option<String>,
        sender: &ComponentSender<Self>,
    ) -> adw::MessageDialog {
        let (heading, mut body) = match &version {
            Some(v) => (
                i18n_f("Updated to {version}", &[("version", v)]),
                i18n("Restart to use it."),
            ),
            None => (
                i18n("Restart to Update"),
                i18n("A newer version of Hylki is installed. Restart to use it."),
            ),
        };
        let writing = !self.composers.is_empty();
        if writing {
            body.push_str("\n\n");
            body.push_str(&i18n("Close the messages you are writing first."));
        }
        let dialog = crate::ui::dialog::message_dialog(
            Some(&self.window),
            Some(heading.as_str()),
            Some(body.as_str()),
        );
        dialog.add_responses(&[
            ("later", i18n("Later").as_str()),
            ("restart", i18n("Restart Now").as_str()),
        ]);
        dialog.set_response_appearance("restart", adw::ResponseAppearance::Suggested);
        dialog.set_response_enabled("restart", !writing);
        dialog.set_default_response(Some(if writing { "later" } else { "restart" }));
        dialog.set_close_response("later");
        let s = sender.clone();
        dialog.connect_response(Some("restart"), move |_, _| send(&s, UpdateMsg::Restart));
        dialog
    }

    /// The answer to a Check for Updates that found nothing.
    pub(in crate::app) fn show_up_to_date(&self) {
        self.show_note(
            &i18n("Hylki Is Up to Date"),
            &i18n_f("Version {version} is the newest.", &[("version", crate::VERSION)]),
        );
    }

    pub(in crate::app) fn show_failure(&self, heading: &str, error: &str) {
        self.show_note(heading, error);
    }

    #[allow(deprecated)]
    fn show_note(&self, heading: &str, body: &str) {
        let dialog = crate::ui::dialog::message_dialog(Some(&self.window), Some(heading), Some(body));
        dialog.add_response("ok", &i18n("OK"));
        dialog.present();
    }

    pub(in crate::app) fn close_update_dialog(&mut self) {
        self.updates.progress = None;
        if let Some(dialog) = self.updates.dialog.take() {
            dialog.close();
        }
    }

    /// Update, in the alert: the AppImage downloads its successor, the
    /// Flatpak asks the portal.
    pub(in crate::app) fn install_update(&mut self, install: &Install, sender: &ComponentSender<Self>) {
        let State::Available(found) = self.updates.state.clone() else {
            return;
        };
        match install {
            Install::Flatpak => {
                let Some(monitor) = &self.updates.monitor else {
                    return;
                };
                let s = sender.clone();
                monitor.update(move |e| send(&s, UpdateMsg::Failed(e)));
            }
            Install::AppImage(path) => {
                let Some(bundle) = found.bundle.clone() else {
                    return;
                };
                self.updates.cancel.store(false, Ordering::Relaxed);
                let cancel = Arc::clone(&self.updates.cancel);
                let path = path.clone();
                let s = sender.clone();
                std::thread::spawn(move || {
                    let progress = s.clone();
                    let result = crate::desktop::updates::install_appimage(
                        &path,
                        &bundle,
                        &cancel,
                        move |share| send(&progress, UpdateMsg::Progress(share)),
                    );
                    send(
                        &s,
                        match result {
                            Ok(()) => UpdateMsg::Installed,
                            Err(e) => UpdateMsg::Failed(e),
                        },
                    );
                });
            }
            Install::Rpm | Install::Deb => return,
        }
        self.updates.state = State::Installing(found, 0);
        self.show_update_dialog(sender);
    }

    /// Restart Now: the restart helper starts the newest installed build
    /// once this one is gone (see `desktop::app_icon::restart`).
    pub(in crate::app) fn restart_into_update(&mut self) {
        if !self.composers.is_empty() {
            return;
        }
        match crate::desktop::app_icon::launch_restart_helper() {
            Ok(()) => relm4::main_application().activate_action("quit", None),
            Err(e) => {
                tracing::warn!("updates: restart helper failed: {e}");
                self.notice_error(i18n(
                    "Could not restart automatically. Quit and open Hylki again to use the new version.",
                ));
            }
        }
    }
}
