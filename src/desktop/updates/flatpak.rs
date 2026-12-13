//! Flatpak: the Flatpak portal watches this app's own install. Its update
//! monitor says when the remote has a newer build than the one installed,
//! or when one is installed already (GNOME Software updates in the
//! background) and only the running instance is old; its Update call
//! installs the newer build with no new permission in the manifest. The
//! restart helper's bus activation then starts the newest installed build.
//! The portal tells commits apart, not versions: the dialog's version
//! comes from the channel's apt suites (`updates::newer_on_channel`).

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
    /// A newer build is installed; a restart runs it. `newest` when it is
    /// the remote's build too, so the channel's newest version is its own.
    Installed { newest: bool },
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

/// Where the official builds are published.
const REPO: &str = "https://hylki.hyprlab.co/flatpak";

/// Whether the repository has another build of this app than the one
/// running. Check for Updates asks this itself: the portal's monitor only
/// looks every 30 minutes, and cannot be told to look now. Blocks on the
/// network: run it off the main thread.
pub(crate) fn remote_differs() -> Result<bool, String> {
    let (app_ref, running) = running_build()?;
    let summary = super::packages::fetch_bytes(&format!("{REPO}/summary"))?;
    let remote = summary_commit(&summary, &app_ref)
        .ok_or_else(|| format!("{REPO}: no {app_ref}"))?;
    Ok(remote != running)
}

/// This build's ref (`app/NAME/ARCH/BRANCH`) and commit, from `/.flatpak-info`.
fn running_build() -> Result<(String, String), String> {
    // A debug build outside the sandbox passes for one, to try it by hand.
    if cfg!(debug_assertions) {
        if let Ok(commit) = std::env::var("HYLKI_UPDATES_COMMIT") {
            let branch = if cfg!(feature = "beta") { "beta" } else { "stable" };
            let arch = std::env::consts::ARCH;
            return Ok((format!("app/{}/{arch}/{branch}", crate::APP_ID), commit));
        }
    }
    let info = std::fs::read_to_string("/.flatpak-info").map_err(|e| e.to_string())?;
    let value = |group, key| {
        crate::desktop::platform::keyfile_value(&info, group, key)
            .ok_or_else(|| format!("/.flatpak-info has no {key}"))
    };
    let app_ref = format!(
        "app/{}/{}/{}",
        value("Application", "name")?,
        value("Instance", "arch")?,
        value("Instance", "branch")?
    );
    Ok((app_ref, value("Instance", "app-commit")?))
}

/// The commit an OSTree summary lists for `app_ref`, in hex.
fn summary_commit(summary: &[u8], app_ref: &str) -> Option<String> {
    let ty = glib::VariantTy::new("(a(s(taya{sv}))a{sv})").ok()?;
    let summary = glib::Variant::from_bytes_with_type(&glib::Bytes::from(summary), ty);
    // GLib reads malformed data as empty values, so a bad summary has no ref.
    let entry = summary
        .child_value(0)
        .iter()
        .find(|entry| entry.child_value(0).str() == Some(app_ref))?;
    let checksum = entry.child_value(1).child_value(1);
    let hex: String =
        checksum.fixed_array::<u8>().ok()?.iter().map(|b| format!("{b:02x}")).collect();
    (!hex.is_empty()).then_some(hex)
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
                Some(Event::Installed { newest: remote.is_empty() || remote == local })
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
                1 | 2 => Some(Event::Installed { newest: true }),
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
        let installed = |newest| Some(Event::Installed { newest });
        assert_eq!(read_signal("UpdateAvailable", &s("a", "b", "b")), installed(true));
        assert_eq!(read_signal("UpdateAvailable", &s("a", "b", "c")), installed(false));
        assert_eq!(read_signal("UpdateAvailable", &s("a", "a", "c")), Some(Event::Available));
        assert_eq!(read_signal("UpdateAvailable", &s("a", "a", "a")), None);
    }

    #[test]
    fn a_summary_gives_the_commit_of_its_ref() {
        let entry = |name: &str, checksum: &[u8]| {
            let meta = glib::VariantDict::new(None).end();
            glib::Variant::tuple_from_iter([
                name.to_variant(),
                glib::Variant::tuple_from_iter([
                    0u64.to_variant(),
                    glib::Variant::array_from_fixed_array(checksum),
                    meta,
                ]),
            ])
        };
        let refs = glib::Variant::array_from_iter_with_type(
            glib::VariantTy::new("(s(taya{sv}))").unwrap(),
            [entry("app/co.hyprlab.Hylki/x86_64/stable", &[0xab, 0x01])],
        );
        let summary =
            glib::Variant::tuple_from_iter([refs, glib::VariantDict::new(None).end()]);
        let bytes = summary.data_as_bytes();
        assert_eq!(
            summary_commit(&bytes, "app/co.hyprlab.Hylki/x86_64/stable").as_deref(),
            Some("ab01")
        );
        assert_eq!(summary_commit(&bytes, "app/co.hyprlab.Hylki.Beta/x86_64/beta"), None);
        assert_eq!(summary_commit(b"not a summary", "app/co.hyprlab.Hylki/x86_64/stable"), None);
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
        assert_eq!(read_signal("Progress", &p(2, 1, 2, 100)), Some(Event::Installed { newest: true }));
        assert_eq!(read_signal("Progress", &p(3, 0, 1, 0)), Some(Event::Failed(String::new())));
    }
}
