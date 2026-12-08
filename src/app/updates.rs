//! Updates of Hylki itself, from the app's side: when to look, the alert
//! that says what was found, the burger menu's entry, and the update and
//! restart that follow. What is looked at, and how an install is updated,
//! is `desktop::updates`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use adw::prelude::*;
use relm4::ComponentSender;

use super::{AppModel, AppMsg};
use crate::desktop::updates::{flatpak, Found, Install, Version};
use crate::i18n::i18n;

mod alert;

/// The first look comes a minute after the start, out of its way.
const FIRST_CHECK: Duration = Duration::from_secs(60);
/// Then once a day, for an app that runs for days in the background.
const EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// An alert put off with Later comes back after this, at the earliest.
const LATER: Duration = Duration::from_secs(24 * 60 * 60);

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
    /// What the last alert was about, and when, so the same news is not
    /// shown again before Later has run out.
    alerted: Option<(String, Instant)>,
    /// An alert waits for the window to be on screen.
    waiting: bool,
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
    /// The burger menu's entry.
    ShowAlert,
    /// Update, in the alert.
    Install,
    /// The AppImage's download, so far.
    Progress(u32),
    Installed,
    Failed(String),
    Restart,
    /// The window came on screen: an alert held back can show now.
    WindowShown,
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
        let action = gtk::gio::SimpleAction::new("updates", None);
        let s = sender.clone();
        action.connect_activate(move |_, _| send(&s, UpdateMsg::ShowAlert));
        self.window.add_action(&action);
        let s = sender.clone();
        self.window.connect_visible_notify(move |w| {
            if w.is_visible() {
                send(&s, UpdateMsg::WindowShown);
            }
        });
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

    fn start_flatpak_monitor(&mut self, sender: &ComponentSender<Self>) {
        if self.updates.monitor.is_some() || !crate::config::update_checks_on() {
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
        let install = self.updates.install.as_ref()?;
        match &self.updates.state {
            State::Available(_) => Some(i18n("Update Available…")),
            State::Installing(..) => Some(i18n("Updating…")),
            State::Ready(_) => Some(i18n("Restart to Update…")),
            // The portal says when there is something; it cannot be asked.
            State::Idle | State::Checking if *install == Install::Flatpak => None,
            State::Idle | State::Checking => Some(i18n("Check for Updates…")),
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
                        self.alert(asked, &sender);
                    }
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
                _ => self.alert(true, &sender),
            },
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
                // Asked for, so shown whether or not the window has the focus.
                self.alert(true, &sender);
            }
            UpdateMsg::Failed(e) => {
                tracing::warn!("updates: install failed: {e}");
                let found = match &self.updates.state {
                    State::Installing(found, _) => Some(found.clone()),
                    _ => None,
                };
                // Read before the dialog goes: closing it answers Cancel.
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
            UpdateMsg::WindowShown => {
                if std::mem::take(&mut self.updates.waiting) {
                    self.alert(false, &sender);
                }
            }
        }
        self.rebuild_help_menu();
    }

    fn check_for_updates(&mut self, install: &Install, asked: bool, sender: &ComponentSender<Self>) {
        if *install == Install::Flatpak {
            self.start_flatpak_monitor(sender);
            return;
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

    fn on_flatpak_event(&mut self, event: flatpak::Event, sender: &ComponentSender<Self>) {
        match event {
            flatpak::Event::Available => {
                if matches!(self.updates.state, State::Idle | State::Checking) {
                    self.updates.state =
                        State::Available(Found { version: None, bundle: None });
                    self.alert(false, sender);
                }
            }
            flatpak::Event::Installed => {
                let asked = matches!(self.updates.state, State::Installing(..));
                if self.updates.state != State::Ready(None) {
                    self.updates.state = State::Ready(None);
                    self.alert(asked, sender);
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
