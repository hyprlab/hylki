//! Why WebKit's processes failed to start, from the Flatpak's stand-in for
//! `flatpak-spawn` (src/bin/hylki-flatpak-spawn.rs). It sends each failure
//! here as it happens, so the line is in the log, and in the crash report if
//! WebKit then aborts the app (#774).

use std::os::unix::net::UnixDatagram;
use std::path::PathBuf;

/// Longer than any line the stand-in sends.
const LINE_BYTES: usize = 4096;

/// In the directory Flatpak gives each app under the runtime directory. The
/// stand-in builds the same path.
fn path() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let dir = PathBuf::from(var("XDG_RUNTIME_DIR")?).join("app");
    Some(dir.join(var("FLATPAK_ID")?).join("hylki-spawn-log"))
}

/// Listen for the rest of the session. Nothing outside a Flatpak, where
/// WebKit starts its processes itself.
pub(crate) fn listen() {
    if !crate::desktop::platform::is_flatpak() {
        return;
    }
    let Some(path) = path() else { return };
    // A session that ended left its socket file behind.
    let _ = std::fs::remove_file(&path);
    let socket = match UnixDatagram::bind(&path) {
        Ok(s) => s,
        Err(e) => {
            tracing::debug!("spawn log: {}: {e}", path.display());
            return;
        }
    };
    let receive = move || {
        let mut buf = [0u8; LINE_BYTES];
        while let Ok(n) = socket.recv(&mut buf) {
            tracing::warn!("WebKit: {}", String::from_utf8_lossy(&buf[..n]));
        }
    };
    if let Err(e) = std::thread::Builder::new().name("spawn-log".into()).spawn(receive) {
        tracing::debug!("spawn log: {e}");
    }
}
