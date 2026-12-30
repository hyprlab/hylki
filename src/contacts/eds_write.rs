//! Writing through Evolution Data Server over D-Bus: finding the address
//! book factory, opening a book, and adding an address.

// ---------------------------------------------------------------------------
// Writing (EDS D-Bus)
// ---------------------------------------------------------------------------

/// One of the session bus's own lists of names, `None` when it gives no
/// answer. Read as plain text: a bus lists the name in any service file as
/// it is, and zbus's own call fails for all of them over one that is not a
/// valid bus name (#882).
fn bus_names(list: &str) -> Option<Vec<String>> {
    const BUS: &str = "org.freedesktop.DBus";
    let conn = zbus::blocking::Connection::session().ok()?;
    let reply = conn
        .call_method(Some(BUS), "/org/freedesktop/DBus", Some(BUS), list, &())
        .ok()?;
    reply.body().deserialize().ok()
}

const STARTABLE: &str = "ListActivatableNames";
const RUNNING: &str = "ListNames";

/// The newest of `names` that is `prefix` and an interface version.
fn newest(names: &[String], prefix: &str) -> Option<String> {
    names
        .iter()
        .filter_map(|n| Some((n.strip_prefix(prefix)?.parse::<u32>().ok()?, n)))
        .max_by_key(|(version, _)| *version)
        .map(|(_, n)| n.clone())
}

/// Find a versioned EDS bus name (`<prefix><digits>`, e.g. `…AddressBook10`)
/// by asking the session bus itself.
///
/// Inside Flatpak, `/usr/share/dbus-1/services` is the *runtime's* directory
/// and holds none of the host's EDS service files, so the file scan below
/// finds nothing there. The bus, however, lists the host's EDS names (the
/// `--talk-name=org.gnome.evolution.dataserver.*` grant makes them visible),
/// so query it first and keep the file scan as a fallback. `None` when the
/// bus could not be asked; a name it does not list is one it cannot start.
fn bus_dest(prefix: &str) -> Option<Option<String>> {
    let mut names = bus_names(STARTABLE)?;
    names.extend(bus_names(RUNNING)?);
    Some(newest(&names, prefix))
}

/// Whether the bus can start an EDS name; `None` when it gives no answer.
/// One that only runs does not count: EDS goes on running after its package
/// is removed, until the user logs out, and syncs nothing for Hylki (#882).
pub(super) fn can_start(prefix: &str) -> Option<bool> {
    Some(newest(&bus_names(STARTABLE)?, prefix).is_some())
}

/// Whether an EDS name runs; `None` when the bus gives no answer.
pub(super) fn runs(prefix: &str) -> Option<bool> {
    Some(newest(&bus_names(RUNNING)?, prefix).is_some())
}

/// The EDS name for `prefix`, from the bus or else the service files, looked
/// up once per run: callers ask on every contact write and directory search,
/// some of them on the UI thread, and the name does not change under a
/// running session. Only a name found is kept, so EDS starting late is
/// still picked up. `None` once EDS is not installed (any more).
pub(super) fn remembered(
    prefix: &'static str,
    from_files: fn() -> Option<String>,
) -> Option<String> {
    static FOUND: std::sync::Mutex<Vec<(&'static str, String)>> = std::sync::Mutex::new(Vec::new());
    if !super::presence::eds_present() {
        return None;
    }
    if let Some((_, name)) = FOUND.lock().ok()?.iter().find(|(p, _)| *p == prefix) {
        return Some(name.clone());
    }
    let name = bus_dest(prefix).unwrap_or_else(from_files)?;
    tracing::debug!("EDS: {prefix} is {name}");
    if let Ok(mut found) = FOUND.lock() {
        found.push((prefix, name.clone()));
    }
    Some(name)
}

/// Whether Hylki is told to do without EDS though it is installed
/// (`HYLKI_NO_EDS=1`), to try what someone without it gets.
pub(super) fn left_out() -> bool {
    static LEFT_OUT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *LEFT_OUT.get_or_init(|| std::env::var_os("HYLKI_NO_EDS").is_some_and(|v| v != "0"))
}

/// Discover the versioned AddressBook factory bus name (e.g. `…AddressBook10`).
pub(crate) fn factory_dest() -> Option<String> {
    remembered(
        "org.gnome.evolution.dataserver.AddressBook",
        factory_dest_from_files,
    )
}

/// Discover the versioned Calendar factory bus name (e.g. `…Calendar8`),
/// which serves task lists too: where events and tasks made from mail are
/// written (#564).
pub(crate) fn calendar_factory_dest() -> Option<String> {
    remembered("org.gnome.evolution.dataserver.Calendar", || {
        dest_from_service_files("evolution.dataserver.Calendar", |_| true)
    })
}

/// Fallback: read the name from the host's D-Bus service files (works outside
/// Flatpak only).
fn factory_dest_from_files() -> Option<String> {
    dest_from_service_files("AddressBook", |name| name.contains("AddressBook"))
}

/// The bus name in the first of the host's D-Bus service files whose file
/// name holds `file_needle` and whose name `accept` takes.
pub(super) fn dest_from_service_files(
    file_needle: &str,
    accept: impl Fn(&str) -> bool,
) -> Option<String> {
    let dir = std::path::Path::new("/usr/share/dbus-1/services");
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.contains(file_needle) && name.ends_with(".service") {
            if let Ok(text) = std::fs::read_to_string(entry.path()) {
                if let Some(n) =
                    crate::desktop::platform::keyfile_value(&text, "D-BUS Service", "Name")
                {
                    if accept(&n) {
                        return Some(n);
                    }
                }
            }
        }
    }
    None
}

const FACTORY_PATH: &str = "/org/gnome/evolution/dataserver/AddressBookFactory";
const FACTORY_IFACE: &str = "org.gnome.evolution.dataserver.AddressBookFactory";
pub(crate) const BOOK_IFACE: &str = "org.gnome.evolution.dataserver.AddressBook";

/// Open a book by source UID; returns (bus_name, object_path) for the book.
pub(crate) fn open_book(
    conn: &zbus::blocking::Connection,
    dest: &str,
    uid: &str,
) -> Result<(String, String), String> {
    let reply = conn
        .call_method(
            Some(dest),
            FACTORY_PATH,
            Some(FACTORY_IFACE),
            "OpenAddressBook",
            &(uid,),
        )
        .map_err(|e| e.to_string())?;
    // Returns (object_path, bus_name).
    let (object_path, bus_name): (String, String) =
        reply.body().deserialize().map_err(|e| e.to_string())?;
    conn.call_method(
        Some(bus_name.as_str()),
        object_path.as_str(),
        Some(BOOK_IFACE),
        "Open",
        &(),
    )
    .map_err(|e| e.to_string())?;
    Ok((bus_name, object_path))
}

/// The calls that change a book.
const WRITES: [&str; 3] = ["CreateContacts", "ModifyContacts", "RemoveContacts"];

/// How long a write waits for its book to become writable.
const WRITE_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

pub(super) fn book_call<B>(
    conn: &zbus::blocking::Connection,
    bus: &str,
    path: &str,
    method: &str,
    body: &B,
) -> Result<zbus::Message, String>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
{
    if WRITES.contains(&method) {
        wait_writable(conn, bus, path, WRITE_WAIT);
    }
    conn.call_method(Some(bus), path, Some(BOOK_IFACE), method, body)
        .map_err(|e| e.to_string())
}

/// The book's `Writable` property, `None` when it cannot be read.
fn book_writable(conn: &zbus::blocking::Connection, bus: &str, path: &str) -> Option<bool> {
    let reply = conn
        .call_method(
            Some(bus),
            path,
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(BOOK_IFACE, "Writable"),
        )
        .ok()?;
    let (value,): (zbus::zvariant::OwnedValue,) = reply.body().deserialize().ok()?;
    value.downcast_ref::<bool>().ok()
}

/// Wait up to `limit` for an open book to say it can be written, and answer
/// whether it did. A server's book starts read-only and turns writable once
/// EDS has connected and read the server's privileges, about two seconds
/// for Nextcloud; until then every write is refused as "Permission denied",
/// and a book nothing else holds open starts over at each open (#652). A
/// property that cannot be read counts as writable, so a write goes ahead
/// and reports EDS's own answer.
pub(super) fn wait_writable(
    conn: &zbus::blocking::Connection,
    bus: &str,
    path: &str,
    limit: std::time::Duration,
) -> bool {
    let start = std::time::Instant::now();
    loop {
        match book_writable(conn, bus, path) {
            Some(false) if start.elapsed() < limit => {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Some(false) => return false,
            _ => return true,
        }
    }
}

pub(super) fn book_get_uids(
    conn: &zbus::blocking::Connection,
    bus: &str,
    path: &str,
    query: &str,
) -> Result<Vec<String>, String> {
    let reply = book_call(conn, bus, path, "GetContactListUids", &(query,))?;
    let (uids,): (Vec<String>,) = reply.body().deserialize().map_err(|e| e.to_string())?;
    Ok(uids)
}

pub(super) fn book_get_contact(
    conn: &zbus::blocking::Connection,
    bus: &str,
    path: &str,
    uid: &str,
) -> Result<String, String> {
    let reply = book_call(conn, bus, path, "GetContact", &(uid,))?;
    let (vcard,): (String,) = reply.body().deserialize().map_err(|e| e.to_string())?;
    Ok(vcard)
}

/// Escape a value for an EDS S-expression string literal.
pub(super) fn sexpr_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod bus_name_tests {
    use super::newest;

    #[test]
    fn the_newest_version_of_a_name_wins() {
        let names = [
            "org.example.Sources5",
            "org.example.Sources12",
            "org.example.SourcesOther",
            "org.example.Calendar8",
        ]
        .map(String::from);
        assert_eq!(
            newest(&names, "org.example.Sources").as_deref(),
            Some("org.example.Sources12")
        );
        assert_eq!(newest(&names, "org.example.AddressBook"), None);
    }
}
