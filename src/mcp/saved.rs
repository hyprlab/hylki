//! Files an agent asked to have as they were sent (#848): written to a folder
//! of Hylki's own, never to a place the agent names, and taken away after a
//! day. The folder is in the cache, which a Flatpak and the rest of the
//! computer see at the same path; `/tmp` is not.

use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a file is kept: enough to finish what it was asked for.
const KEPT_FOR: Duration = Duration::from_secs(24 * 60 * 60);
/// How often the running app looks for files past that.
const LOOK_EVERY_SECS: u32 = 60 * 60;
/// The most kept at once, so an agent gone wrong cannot fill the disk.
const TOTAL_MAX: u64 = 1024 * 1024 * 1024;
/// The longest a file's name is kept to, in bytes: the most a file system
/// takes is 255.
const NAME_MAX: usize = 200;

/// Where the files go.
pub(super) fn folder() -> Option<PathBuf> {
    Some(
        crate::config::cache_base()?
            .join("hylki")
            .join("agent-files"),
    )
}

/// Write `data` under `name` made safe, in a folder of its own in `dir`, so
/// it keeps its name however many others share it. Gives its path.
pub(super) fn save(dir: &Path, name: &str, data: &[u8]) -> Result<PathBuf, String> {
    let failed = |e: std::io::Error| format!("the file could not be saved: {e}");
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .map_err(failed)?;
    remove_older(dir, KEPT_FOR);
    if size_of(dir) + data.len() as u64 > TOTAL_MAX {
        return Err(format!(
            "the files saved so far take up all the room there is for them. Move them out of {} \
             first, or wait: each is deleted a day after it was saved.",
            dir.display()
        ));
    }
    let own = own_folder(dir).map_err(failed)?;
    let path = own.join(safe_name(name));
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .and_then(|mut file| file.write_all(data));
    if let Err(e) = written {
        let _ = std::fs::remove_dir_all(&own);
        return Err(failed(e));
    }
    Ok(path)
}

/// Delete files past their day, now and each hour while the app runs.
pub(crate) fn keep_tidy() {
    let tidy = || {
        std::thread::spawn(|| {
            if let Some(dir) = folder() {
                remove_older(&dir, KEPT_FOR);
            }
        });
    };
    tidy();
    gtk::glib::timeout_add_seconds_local(LOOK_EVERY_SECS, move || {
        tidy();
        gtk::glib::ControlFlow::Continue
    });
}

/// A new folder in `dir`.
fn own_folder(dir: &Path) -> std::io::Result<PathBuf> {
    let now = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let mut n = 1;
    loop {
        let own = dir.join(format!("{now}-{n}"));
        match std::fs::DirBuilder::new().mode(0o700).create(&own) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
            made => return made.map(|()| own),
        }
    }
}

/// The folders in `dir`, one for each file saved. A link is none of them.
fn saves(dir: &Path) -> impl Iterator<Item = std::fs::DirEntry> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
}

fn remove_older(dir: &Path, age: Duration) {
    for save in saves(dir) {
        let old = save
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|at| at.elapsed().is_ok_and(|for_| for_ >= age));
        if old {
            if let Err(e) = std::fs::remove_dir_all(save.path()) {
                tracing::warn!("mcp: could not delete a saved file: {e}");
            }
        }
    }
}

fn size_of(dir: &Path) -> u64 {
    saves(dir)
        .filter_map(|save| std::fs::read_dir(save.path()).ok())
        .flatten()
        .flatten()
        .filter_map(|file| file.metadata().ok())
        .map(|m| m.len())
        .sum()
}

/// A file's name, which its sender chose, as one that names a plain file and
/// nothing else: no way out of its folder, not hidden, not a command's option,
/// and with no character that makes it read as another name.
fn safe_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            // Marks that turn or hide the text around them.
            '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{2069}'
            | '\u{feff}' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .collect();
    let clean = clean
        .trim_start_matches(|c: char| c == '.' || c == '-' || c.is_whitespace())
        .trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    if clean.is_empty() {
        return "attachment".to_string();
    }
    if clean.len() <= NAME_MAX {
        return clean.to_string();
    }
    // The ending says what the file is, so the rest is what gets cut.
    let (stem, ending) = match clean.rsplit_once('.') {
        Some((stem, ext)) if ext.len() <= 16 => (stem, format!(".{ext}")),
        _ => (clean, String::new()),
    };
    let mut cut = NAME_MAX - ending.len();
    while !stem.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}{ending}", &stem[..cut])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn scratch(what: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hylki-saved-{what}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_name_is_made_into_one_plain_file_name() {
        for (sent, kept) in [
            ("Invoice May.pdf", "Invoice May.pdf"),
            ("../../.bashrc", "bashrc"),
            ("/etc/passwd", "etc-passwd"),
            ("..\\up.txt", "up.txt"),
            ("--delete.txt", "delete.txt"),
            ("a\nb\0c.txt", "a-b-c.txt"),
            ("invoice\u{202e}fdp.exe", "invoice-fdp.exe"),
            ("Reçu n° 5.pdf", "Reçu n° 5.pdf"),
            ("...", "attachment"),
            ("", "attachment"),
        ] {
            assert_eq!(safe_name(sent), kept, "{sent:?}");
        }
    }

    #[test]
    fn a_long_name_keeps_its_ending() {
        let kept = safe_name(&format!("{}.pdf", "é".repeat(300)));
        assert!(kept.len() <= NAME_MAX && kept.ends_with("é.pdf"), "{kept}");
        assert!(safe_name(&"x".repeat(300)).len() <= NAME_MAX);
        assert!(safe_name(&format!("a.{}", "é".repeat(300))).len() <= NAME_MAX);
    }

    #[test]
    fn each_file_is_whole_private_and_keeps_its_name() {
        let dir = scratch("each");
        let first = save(&dir, "../invoice.pdf", b"one").unwrap();
        let second = save(&dir, "invoice.pdf", b"two").unwrap();
        assert_ne!(first, second);
        for (path, holds) in [(&first, b"one"), (&second, b"two")] {
            assert!(path.starts_with(&dir));
            assert_eq!(path.file_name().unwrap(), "invoice.pdf");
            assert_eq!(std::fs::read(path).unwrap(), holds);
            assert_eq!(mode_of(path), 0o600);
            assert_eq!(mode_of(path.parent().unwrap()), 0o700);
        }
        assert_eq!(mode_of(&dir), 0o700);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn mode_of(p: &Path) -> u32 {
        std::fs::metadata(p).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn only_files_past_their_time_go() {
        let dir = scratch("old");
        let path = save(&dir, "a.txt", b"a").unwrap();
        let outside = scratch("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, dir.join("link")).unwrap();
        remove_older(&dir, KEPT_FOR);
        assert!(path.exists());
        assert_eq!(size_of(&dir), 1);
        remove_older(&dir, Duration::ZERO);
        assert!(!path.exists());
        assert!(outside.exists(), "a link is not followed");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&outside);
    }
}
