//! Flatpak: the Flatpak portal watches this app's own install. Its update
//! monitor says when the remote has a newer build than the one installed,
//! or when one is installed already (GNOME Software updates in the
//! background) and only the running instance is old; its Update call
//! installs the newer build with no new permission in the manifest. The
//! restart helper's bus activation then starts the newest installed build.
//! The portal tells commits apart, not versions, so nothing here has a
//! version number to show.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::gio;
use gtk::glib;
use gtk::glib::prelude::*;

const PORTAL: &str = "org.freedesktop.portal.Flatpak";
const PORTAL_PATH: &str = "/org/freedesktop/portal/Flatpak";
const MONITOR: &str = "org.freedesktop.portal.Flatpak.UpdateMonitor";

/// What the monitor reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Event {
    /// The remote has a newer build than the installed one.
    Available,
    /// A newer build is installed; a restart runs it.
    Installed,
    /// An update the app asked for, so far, from 0 to 100.
    Progress(u32),
    /// The update failed, with the portal's message.
    Failed(String),
}

/// A live update monitor. Dropping it closes the monitor.
pub(crate) struct Monitor {
    conn: gio::DBusConnection,
    handle: Rc<RefCell<Option<String>>>,
    subscriptions: Vec<gio::SignalSubscriptionId>,
}

impl Monitor {
    /// Ask the portal for a monitor of this install. `on_event` runs on the
    /// main thread for everything it reports from then on.
    pub(crate) fn start(on_event: impl Fn(Event) + 'static) -> Result<Self, String> {
        let conn = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
            .map_err(|e| e.to_string())?;
        let on_event = Rc::new(on_event);
        let handle: Rc<RefCell<Option<String>>> = Rc::default();
        // Subscribed before the monitor exists, so its first report, which
        // can come at once, is not missed. The sender is left open: the
        // signals come from the portal's unique name, and only a monitor
        // made here sends them to this connection.
        let mut subscriptions = Vec::new();
        for member in ["UpdateAvailable", "Progress"] {
            let on_event = on_event.clone();
            let handle = handle.clone();
            #[allow(deprecated)] // subscribe_to_signal wants a newer gio
            let id = conn.signal_subscribe(
                None,
                Some(MONITOR),
                Some(member),
                None,
                None,
                gio::DBusSignalFlags::NONE,
                move |_, _, path, _, signal, params| {
                    let ours = handle.borrow().as_deref().is_none_or(|h| h == path);
                    if let Some(event) = ours.then(|| read_signal(signal, params)).flatten() {
                        on_event(event);
                    }
                },
            );
            subscriptions.push(id);
        }
        let options = glib::VariantDict::new(None).end();
        let reply = conn
            .call_sync(
                Some(PORTAL),
                PORTAL_PATH,
                PORTAL,
                "CreateUpdateMonitor",
                Some(&glib::Variant::tuple_from_iter([options])),
                Some(glib::VariantTy::new("(o)").expect("valid type")),
                gio::DBusCallFlags::NONE,
                10_000,
                gio::Cancellable::NONE,
            )
            .map_err(|e| e.to_string());
        let monitor = Self { conn, handle: handle.clone(), subscriptions };
        let path = reply?.child_value(0).str().map(str::to_string);
        *handle.borrow_mut() = path;
        Ok(monitor)
    }

    /// Install the newer build. Progress and the end come as events.
    pub(crate) fn update(&self, on_error: impl FnOnce(String) + 'static) {
        let Some(path) = self.handle.borrow().clone() else {
            on_error("The update monitor is gone.".into());
            return;
        };
        let params = glib::Variant::tuple_from_iter([
            "".to_variant(),
            glib::VariantDict::new(None).end(),
        ]);
        self.conn.call(
            Some(PORTAL),
            &path,
            MONITOR,
            "Update",
            Some(&params),
            None,
            gio::DBusCallFlags::NONE,
            -1,
            gio::Cancellable::NONE,
            move |result| {
                if let Err(e) = result {
                    on_error(e.message().to_string());
                }
            },
        );
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        for id in self.subscriptions.drain(..) {
            #[allow(deprecated)]
            self.conn.signal_unsubscribe(id);
        }
        if let Some(path) = self.handle.borrow_mut().take() {
            self.conn.call(
                Some(PORTAL),
                &path,
                MONITOR,
                "Close",
                None,
                None,
                gio::DBusCallFlags::NONE,
                -1,
                gio::Cancellable::NONE,
                |_| {},
            );
        }
    }
}

/// One signal's report, read from its `a{sv}`.
fn read_signal(signal: &str, params: &glib::Variant) -> Option<Event> {
    let info = glib::VariantDict::new(Some(&params.try_child_value(0)?));
    match signal {
        "UpdateAvailable" => {
            let commit = |key: &str| info.lookup::<String>(key).ok().flatten().unwrap_or_default();
            let (running, local, remote) =
                (commit("running-commit"), commit("local-commit"), commit("remote-commit"));
            if !local.is_empty() && local != running {
                Some(Event::Installed)
            } else if !remote.is_empty() && remote != local {
                Some(Event::Available)
            } else {
                None
            }
        }
        "Progress" => {
            let number = |key: &str| info.lookup::<u32>(key).ok().flatten().unwrap_or(0);
            match number("status") {
                // Running: the share of this operation, spread over all.
                0 => {
                    let ops = number("n_ops").max(1);
                    let op = number("op").min(ops - 1);
                    Some(Event::Progress((op * 100 + number("progress")) / ops))
                }
                // Done, or nothing was left to do: the newer build is there.
                1 | 2 => Some(Event::Installed),
                _ => {
                    let text = |key: &str| info.lookup::<String>(key).ok().flatten();
                    Some(Event::Failed(
                        text("error_message").or_else(|| text("error")).unwrap_or_default(),
                    ))
                }
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signal(pairs: &[(&str, glib::Variant)]) -> glib::Variant {
        let dict = glib::VariantDict::new(None);
        for (k, v) in pairs {
            dict.insert_value(k, v);
        }
        glib::Variant::tuple_from_iter([dict.end()])
    }

    #[test]
    fn commits_tell_an_installed_build_from_a_remote_one() {
        let s = |r: &str, l: &str, m: &str| {
            signal(&[
                ("running-commit", r.to_variant()),
                ("local-commit", l.to_variant()),
                ("remote-commit", m.to_variant()),
            ])
        };
        assert_eq!(read_signal("UpdateAvailable", &s("a", "b", "b")), Some(Event::Installed));
        assert_eq!(read_signal("UpdateAvailable", &s("a", "a", "c")), Some(Event::Available));
        assert_eq!(read_signal("UpdateAvailable", &s("a", "a", "a")), None);
    }

    #[test]
    fn progress_runs_across_every_operation() {
        let p = |status: u32, op: u32, n: u32, progress: u32| {
            signal(&[
                ("status", status.to_variant()),
                ("op", op.to_variant()),
                ("n_ops", n.to_variant()),
                ("progress", progress.to_variant()),
            ])
        };
        assert_eq!(read_signal("Progress", &p(0, 1, 2, 50)), Some(Event::Progress(75)));
        assert_eq!(read_signal("Progress", &p(2, 1, 2, 100)), Some(Event::Installed));
        assert_eq!(read_signal("Progress", &p(3, 0, 1, 0)), Some(Event::Failed(String::new())));
    }
}
