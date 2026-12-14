//! Updates of Hylki itself, from the app's side: when to look, the
//! sidebar's indicator and the burger menu's entry that say what was found,
//! the dialog they open, and the update and restart that follow. What is looked at, and how an install is updated,
//! is `desktop::updates`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use relm4::ComponentSender;

use super::{AppModel, AppMsg};
use crate::desktop::updates::{flatpak, Found, Install, Version};
use crate::i18n::i18n;
use crate::ui::sidebar::SidebarInput;

mod alert;

/// The first look comes a minute after the start, out of its way.
const FIRST_CHECK: Duration = Duration::from_secs(60);
/// Then once a day, for an app that runs for days in the background.
const EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// Where an update stands.
#[derive(Debug, Clone, Default, PartialEq)]
enum State {
    #[default]
    Idle,
    /// A check the person asked for is on its way.
    Checking,
    /// A newer version can be installed.
    Available(Found),
    /// It is being installed, this far (0 to 100).
    Installing(Found, u32),
    /// It is installed; a restart runs it.
    Ready(Option<Version>),
}

/// The update state the app model keeps.
#[derive(Default)]
pub(super) struct Updates {
    install: Option<Install>,
    state: State,
    monitor: Option<flatpak::Monitor>,
    cancel: Arc<AtomicBool>,
    #[allow(deprecated)]
    dialog: Option<adw::MessageDialog>,
    progress: Option<gtk::ProgressBar>,
}

/// The messages for updates.
#[derive(Debug)]
pub(crate) enum UpdateMsg {
    /// Look for a newer version; `asked` when the person chose Check for
    /// Updates, which also reports finding nothing.
    Check { asked: bool },
    Checked {
        asked: bool,
        result: Result<Option<Found>, String>,
    },
    Flatpak(flatpak::Event),
    /// The sidebar's indicator, or the burger menu's entry.
    ShowAlert,
    /// Skip This Version, in the dialog: the indicator goes.
    Skip(String),
    /// Update, in the alert.
    Install,
    /// The AppImage's download, so far.
    Progress(u32),
    Installed,
    Failed(String),
    Restart,
    /// The version of what the Flatpak's portal found, looked up after.
    Version(Version),
}

fn send(sender: &ComponentSender<AppModel>, msg: UpdateMsg) {
    sender.input(AppMsg::Updates(msg));
}

impl AppModel {
    /// Called once the window is built: start looking, if this install is
    /// one the app can look for.
    pub(super) fn start_update_checks(&mut self, sender: &ComponentSender<Self>) {
        self.updates.install = Install::detect();
        if self.updates.install.is_none() {
            return;
        }
        // The Flatpak's monitor reports by itself once the first look has
        // started it; the daily look only starts it again if Settings
        // turned the checks back on.
        let s = sender.clone();
        gtk::glib::timeout_add_local_once(FIRST_CHECK, move || {
            send(&s, UpdateMsg::Check { asked: false });
            gtk::glib::timeout_add_local(EVERY, move || {
                send(&s, UpdateMsg::Check { asked: false });
                gtk::glib::ControlFlow::Continue
            });
        });
        self.rebuild_help_menu();
    }

    /// The portal's monitor, which reports by itself from then on and is
    /// what installs the update. A check the person asked for starts it
    /// even with the checks turned off in Settings, since Update needs it.
    fn start_flatpak_monitor(&mut self, asked: bool, sender: &ComponentSender<Self>) {
        if self.updates.monitor.is_some() || !(asked || crate::config::update_checks_on()) {
            return;
        }
        let s = sender.clone();
        match flatpak::Monitor::start(move |event| send(&s, UpdateMsg::Flatpak(event))) {
            Ok(monitor) => self.updates.monitor = Some(monitor),
            Err(e) => tracing::warn!("updates: no Flatpak update monitor: {e}"),
        }
    }

    /// The burger menu's entry for updates, when this install has them:
    /// its label for where the update stands.
    pub(super) fn update_menu_label(&self) -> Option<String> {
        self.updates.install.as_ref()?;
        match &self.updates.state {
            State::Available(_) => Some(i18n("Update Available…")),
            State::Installing(..) => Some(i18n("Updating…")),
            State::Ready(_) => Some(i18n("Restart to Update…")),
            State::Idle | State::Checking => Some(i18n("Check for Updates…")),
        }
    }

    /// The sidebar's indicator for where the update stands: its tooltip,
    /// or None while there is nothing to say. Settings turns it off for
    /// news, as Skip This Version does for that version; an update the
    /// person started keeps it.
    fn update_indicator(&self) -> Option<String> {
        match &self.updates.state {
            State::Available(_) if !crate::config::update_checks_on() => None,
            State::Available(Found { version: Some(v), .. })
                if crate::config::skipped_update() == v.display() =>
            {
                None
            }
            State::Available(_) => Some(i18n("Update Available")),
            State::Installing(..) => Some(i18n("Updating Hylki")),
            State::Ready(_) => Some(i18n("Restart to Update")),
            State::Idle | State::Checking => None,
        }
    }

    /// The messages the router sends here (see `AppModel::route`).
    pub(super) fn on_updates(&mut self, msg: UpdateMsg, sender: ComponentSender<Self>) {
        let Some(install) = self.updates.install.clone() else {
            return;
        };
        match msg {
            UpdateMsg::Check { asked } => self.check_for_updates(&install, asked, &sender),
            UpdateMsg::Checked { asked, result } => {
                if self.updates.state == State::Checking {
                    self.updates.state = State::Idle;
                }
                match result {
                    // A check that ends after an update has started says
                    // nothing new.
                    Ok(Some(found))
                        if matches!(self.updates.state, State::Idle | State::Available(_)) =>
                    {
                        tracing::info!(
                            "updates: {} available",
                            found.version.as_ref().map_or("a newer version".into(), |v| v.display())
                        );
                        self.updates.state = State::Available(found);
                        // Found by itself, it only shows the indicator.
                        if asked {
                            self.show_update_dialog(&sender);
                        }
                    }
                    // The portal's monitor got there first: say where it stands.
                    Ok(Some(_)) if asked => self.show_update_dialog(&sender),
                    Ok(None) if asked => self.show_up_to_date(),
                    Ok(_) => {}
                    Err(e) => {
                        tracing::warn!("updates: check failed: {e}");
                        if asked {
                            self.show_failure(&i18n("Could Not Check for Updates"), &e);
                        }
                    }
                }
            }
            UpdateMsg::Flatpak(event) => self.on_flatpak_event(event, &sender),
            UpdateMsg::ShowAlert => match self.updates.state {
                State::Idle => self.check_for_updates(&install, true, &sender),
                State::Checking => {}
                _ => self.show_update_dialog(&sender),
            },
            UpdateMsg::Skip(version) => crate::config::save_skipped_update(&version),
            UpdateMsg::Install => self.install_update(&install, &sender),
            UpdateMsg::Progress(share) => {
                if let State::Installing(_, done) = &mut self.updates.state {
                    *done = share;
                }
                if let Some(bar) = &self.updates.progress {
                    bar.set_fraction(f64::from(share) / 100.0);
                }
            }
            UpdateMsg::Installed => {
                let version = match &self.updates.state {
                    State::Installing(found, _) => found.version.clone(),
                    _ => None,
                };
                self.updates.state = State::Ready(version);
                // The person started it and waits on it: the restart is
                // the next step, not news.
                self.show_update_dialog(&sender);
            }
            UpdateMsg::Failed(e) => {
                tracing::warn!("updates: install failed: {e}");
                let found = match &self.updates.state {
                    State::Installing(found, _) => Some(found.clone()),
                    _ => None,
                };
                // Read before the dialog goes, and cleared for the next try.
                let cancelled = self.updates.cancel.load(Ordering::Relaxed);
                self.close_update_dialog();
                self.updates.cancel.store(false, Ordering::Relaxed);
                if cancelled {
                    // Cancelled: the update is still there to install.
                    if let Some(found) = found {
                        self.updates.state = State::Available(found);
                    }
                } else {
                    self.updates.state = State::Idle;
                    let mut text = e;
                    if install == Install::Flatpak {
                        text.push_str("\n\n");
                        text.push_str(&i18n(
                            "Software, or flatpak update in a terminal, can install it instead.",
                        ));
                    }
                    self.show_failure(&i18n("Could Not Update"), &text);
                }
            }
            UpdateMsg::Restart => self.restart_into_update(),
            UpdateMsg::Version(version) => self.fill_in_version(version, &sender),
        }
        self.rebuild_help_menu();
        self.sidebars_emit(SidebarInput::SetUpdate(self.update_indicator()));
    }

    fn check_for_updates(&mut self, install: &Install, asked: bool, sender: &ComponentSender<Self>) {
        if *install == Install::Flatpak {
            self.start_flatpak_monitor(asked, sender);
            // The monitor's first look is 30 minutes away, so Check for
            // Updates looks at the repository itself.
            if !asked {
                return;
            }
        }
        let busy = !matches!(self.updates.state, State::Idle | State::Available(_));
        if busy || (!asked && !crate::config::update_checks_on()) {
            return;
        }
        if asked {
            self.updates.state = State::Checking;
        }
        let install = install.clone();
        let s = sender.clone();
        std::thread::spawn(move || {
            let result = crate::desktop::updates::check(&install);
            send(&s, UpdateMsg::Checked { asked, result });
        });
    }

    /// The portal knows commits, not versions: the channel says which
    /// version it found.
    fn look_up_version(&self, sender: &ComponentSender<Self>) {
        let s = sender.clone();
        std::thread::spawn(move || {
            if let Some(version) = crate::desktop::updates::newer_on_channel() {
                send(&s, UpdateMsg::Version(version));
            }
        });
    }

    /// The looked-up version, where the update has none yet; an open dialog
    /// is shown again to say it.
    fn fill_in_version(&mut self, version: Version, sender: &ComponentSender<Self>) {
        let slot = match &mut self.updates.state {
            State::Available(found) => &mut found.version,
            State::Ready(v) => v,
            _ => return,
        };
        if slot.is_some() {
            return;
        }
        *slot = Some(version);
        // A dialog the person closed stays closed.
        if self.updates.dialog.as_ref().is_some_and(gtk::prelude::WidgetExt::is_visible) {
            self.show_update_dialog(sender);
        }
    }

    fn on_flatpak_event(&mut self, event: flatpak::Event, sender: &ComponentSender<Self>) {
        match event {
            flatpak::Event::Available => {
                if matches!(self.updates.state, State::Idle | State::Checking) {
                    self.updates.state =
                        State::Available(Found { version: None, bundle: None });
                    self.look_up_version(sender);
                }
            }
            flatpak::Event::Installed { newest } => {
                if matches!(self.updates.state, State::Ready(_)) {
                    return;
                }
                // After Update, the restart is the next step; after
                // Software updated it in the background, only news.
                let asked = matches!(self.updates.state, State::Installing(..));
                let version = match &self.updates.state {
                    State::Available(found) | State::Installing(found, _) if newest => {
                        found.version.clone()
                    }
                    _ => None,
                };
                let unknown = version.is_none();
                self.updates.state = State::Ready(version);
                if asked {
                    self.show_update_dialog(sender);
                }
                // An older build than the remote's has a version the
                // channel no longer says.
                if unknown && newest {
                    self.look_up_version(sender);
                }
            }
            flatpak::Event::Progress(share) => {
                self.on_updates(UpdateMsg::Progress(share), sender.clone());
            }
            flatpak::Event::Failed(e) => {
                if matches!(self.updates.state, State::Installing(..)) {
                    self.on_updates(UpdateMsg::Failed(e), sender.clone());
                }
            }
        }
    }
}
