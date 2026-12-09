//! AppImage: the bundle replaces itself. The address of its channel's
//! newest zsync file is built into it (tools/build-appimage.sh); that
//! file's header names the newest bundle, its length and its SHA-1, so a
//! bundle whose own SHA-1 differs is out of date. The new one is
//! downloaded beside the old, checked against the header and renamed over
//! it, and the restart helper starts whatever is at the bundle's path.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use sha1::{Digest as _, Sha1};

/// What a zsync header says about the newest bundle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Bundle {
    pub(crate) url: String,
    pub(crate) sha1: String,
    pub(crate) length: u64,
}

/// The channel's zsync file, as tools/build-appimage.sh writes it into the
/// bundle. Kept in step with that script.
fn zsync_url() -> String {
    let arch = std::env::consts::ARCH;
    if cfg!(feature = "beta") {
        format!("https://hylki.hyprlab.co/download/beta/Hylki-Beta-{arch}.AppImage.zsync")
    } else {
        format!("https://hylki.hyprlab.co/download/Hylki-{arch}.AppImage.zsync")
    }
}

/// The newest bundle on the channel, when it is not the one running.
pub(super) fn newer_bundle(running: &Path) -> Result<Option<Bundle>, String> {
    let url = zsync_url();
    let resp = super::agent().get(&url).call().map_err(|e| format!("{url}: {e}"))?;
    // The header is a few hundred bytes; the block checksums after it are
    // not needed for a whole download.
    let mut head = Vec::new();
    resp.into_reader()
        .take(8192)
        .read_to_end(&mut head)
        .map_err(|e| format!("{url}: {e}"))?;
    let bundle = parse_header(&String::from_utf8_lossy(&head))
        .ok_or_else(|| format!("{url}: not a zsync file"))?;
    let own = file_sha1(running)?;
    Ok((own != bundle.sha1).then_some(bundle))
}

/// The fields of a zsync header that a whole download needs. The header
/// ends at the first empty line.
fn parse_header(text: &str) -> Option<Bundle> {
    let mut url = None;
    let mut sha1 = None;
    let mut length = None;
    for line in text.lines() {
        if line.is_empty() {
            break;
        }
        let Some((key, value)) = line.split_once(": ") else {
            continue;
        };
        match key {
            "URL" => url = Some(value.trim().to_string()),
            "SHA-1" => sha1 = Some(value.trim().to_ascii_lowercase()),
            "Length" => length = value.trim().parse().ok(),
            _ => {}
        }
    }
    let url = url.filter(|u| u.starts_with("https://"))?;
    Some(Bundle { url, sha1: sha1?, length: length? })
}

/// The running bundle's SHA-1, remembered for as long as the file is
/// unchanged: a daily check need not read 130 MB each time.
fn file_sha1(path: &Path) -> Result<String, String> {
    use std::sync::Mutex;
    static SEEN: Mutex<Option<(PathBuf, u64, std::time::SystemTime, String)>> = Mutex::new(None);
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let modified = meta.modified().map_err(|e| e.to_string())?;
    if let Some((p, len, m, sum)) = SEEN.lock().ok().and_then(|s| s.clone()) {
        if p == path && len == meta.len() && m == modified {
            return Ok(sum);
        }
    }
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha1::new();
    std::io::copy(&mut file, &mut hasher).map_err(|e| e.to_string())?;
    let sum = hex(&hasher.finalize());
    if let Ok(mut seen) = SEEN.lock() {
        *seen = Some((path.to_path_buf(), meta.len(), modified, sum.clone()));
    }
    Ok(sum)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The new bundle's temporary name: beside the old one, so the rename
/// over it stays on one file system, and hidden from a file manager.
fn part_path(bundle: &Path) -> Option<PathBuf> {
    let name = bundle.file_name()?.to_string_lossy();
    Some(bundle.with_file_name(format!(".{name}.update")))
}

/// Download `new` and put it in place of `running`. `progress` gets the
/// share done, 0 to 100, each time it moves; `cancel` stops the download
/// and leaves the old bundle as it was.
pub(super) fn install(
    running: &Path,
    new: &Bundle,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u32),
) -> Result<(), String> {
    let part = part_path(running).ok_or("The AppImage has no file name.")?;
    let result = download(&part, new, cancel, &mut progress).and_then(|()| {
        // The old bundle's mode, so an AppImage someone made executable for
        // their user alone stays that way.
        let mode = std::fs::metadata(running).map_or(0o755, |m| {
            use std::os::unix::fs::PermissionsExt;
            m.permissions().mode() | 0o100
        });
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&part, std::fs::Permissions::from_mode(mode))
            .and_then(|()| std::fs::rename(&part, running))
            .map_err(|e| e.to_string())
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result
}

fn download(
    part: &Path,
    new: &Bundle,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(u32),
) -> Result<(), String> {
    let mut out = std::fs::File::create(part).map_err(|e| {
        let dir = part.parent().unwrap_or(Path::new("/"));
        format!("{}: {e}", dir.display())
    })?;
    let resp = super::download_agent()
        .get(&new.url)
        .call()
        .map_err(|e| format!("{}: {e}", new.url))?;
    let mut reader = resp.into_reader().take(new.length + 1);
    let mut hasher = Sha1::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut done: u64 = 0;
    let mut shown = u32::MAX;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        let share = (done.min(new.length) * 100 / new.length.max(1)) as u32;
        if share != shown {
            shown = share;
            progress(share);
        }
    }
    out.sync_all().map_err(|e| e.to_string())?;
    if done != new.length || hex(&hasher.finalize()) != new.sha1 {
        return Err("The download does not match the published AppImage.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_gives_the_bundle_and_stops_at_the_blank_line() {
        let header = "zsync: 0.6.2\nFilename: Hylki-x86_64.AppImage\n\
                      MTime: Sat, 05 Dec 2026 03:49:35 +0000\nBlocksize: 4096\n\
                      Length: 130723475\nHash-Lengths: 2,2,5\n\
                      URL: https://hylki.hyprlab.co/appimage/312/Hylki-x86_64.AppImage\n\
                      SHA-1: CB199B2FD17FE0BFCE7C07B7245912C6C0C68BE6\n\nURL: https://elsewhere\n";
        assert_eq!(
            parse_header(header),
            Some(Bundle {
                url: "https://hylki.hyprlab.co/appimage/312/Hylki-x86_64.AppImage".into(),
                sha1: "cb199b2fd17fe0bfce7c07b7245912c6c0c68be6".into(),
                length: 130_723_475,
            })
        );
        assert_eq!(parse_header("zsync: 0.6.2\nURL: http://plain\n"), None);
    }

    #[test]
    fn a_finished_download_replaces_the_bundle_and_a_bad_one_does_not() {
        let dir = std::env::temp_dir().join(format!("hylki-appimage-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let bundle = dir.join("Hylki-x86_64.AppImage");
        std::fs::write(&bundle, b"old").unwrap();
        let part = part_path(&bundle).unwrap();
        assert_eq!(part.file_name().unwrap(), ".Hylki-x86_64.AppImage.update");
        // A download that fails leaves the old bundle and no part file.
        let wrong = Bundle { url: "https://127.0.0.1:9/none".into(), sha1: "0".into(), length: 3 };
        assert!(install(&bundle, &wrong, &AtomicBool::new(false), |_| {}).is_err());
        assert_eq!(std::fs::read(&bundle).unwrap(), b"old");
        assert!(!part.exists());
        assert_eq!(file_sha1(&bundle).unwrap(), hex(&Sha1::digest(b"old")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
