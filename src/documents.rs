//! One untrusted file per sandbox. Only the bytes in and words out cross
//! the pipes. No mail directory, session bus, network or credentials.

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::LazyLock;

use crate::mcp::pdf;

pub(crate) const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_TEXT: usize = 64 * 1024;
const MAX_PAGES: i32 = 20;
const MAX_SCANS: usize = 5;

fn languages() -> Option<String> {
    // Probe in the same sandbox. An installation with user namespaces
    // disabled must not advertise a reader it cannot launch.
    let list = sandbox()?
        .args(["/reader", "--read-document", "--list-langs"])
        .output()
        .ok()?;
    if !list.status.success() {
        return None;
    }
    let names = String::from_utf8(list.stdout).ok()?;
    let mut packs: Vec<_> = names
        .lines()
        .skip(1)
        .filter(|s| {
            !matches!(*s, "" | "osd" | "equ")
                && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
        .collect();
    let locale = crate::i18n::locale_env(true).next().unwrap_or_default();
    let language = locale
        .split(['_', '-', '.', ':'])
        .next()
        .unwrap_or_default();
    packs.sort_by_key(|&pack| {
        let code = match pack {
            "chi_sim" | "chi_tra" => "zh",
            "fas" => "fa",
            _ => crate::services::translate::language_code(pack),
        };
        (code != language, pack != "eng")
    });
    packs.truncate(4);
    Some(packs.join("+"))
}

static LANGUAGES: LazyLock<Option<String>> = LazyLock::new(languages);

pub(crate) fn available() -> bool {
    LANGUAGES.is_some()
}

pub(crate) fn has_ocr() -> bool {
    LANGUAGES.as_ref().is_some_and(|packs| !packs.is_empty())
}

pub(crate) fn supported(data: &[u8]) -> bool {
    const IMAGES: &[&[u8]] = &[
        b"\xff\xd8\xff",
        b"\x89PNG",
        b"GIF8",
        b"BM",
        b"II*\0",
        b"MM\0*",
    ];
    IMAGES.iter().any(|magic| data.starts_with(magic))
        || (data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP"))
        || pdf::is_pdf(data)
}

fn pipe(command: &mut Command, data: &[u8]) -> Option<String> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut words = Vec::new();
    let mut stdin = child.stdin.take()?;
    let mut stdout = child.stdout.take()?;
    let result = std::thread::scope(|scope| {
        let sent = scope.spawn(move || stdin.write_all(data));
        stdout
            .by_ref()
            .take(MAX_TEXT as u64)
            .read_to_end(&mut words)?;
        // Discard the tail without closing the pipe on a busy writer.
        std::io::copy(&mut stdout, &mut std::io::sink())?;
        sent.join().unwrap()
    });
    let status = child.wait().ok()?;
    result.ok()?;
    status
        .success()
        .then(|| String::from_utf8_lossy(&words).into_owned())
}

/// A timeout kills the namespace, including any Tesseract process inside it.
fn sandbox() -> Option<Command> {
    let mut cmd = Command::new("/usr/bin/timeout");
    cmd.env_clear()
        .args(["-s", "KILL", "25", "/usr/bin/bwrap"])
        .args([
            "--unshare-all",
            "--die-with-parent",
            "--new-session",
            "--clearenv",
        ])
        .args(["--ro-bind", "/usr", "/usr"]);
    for dir in ["/lib", "/lib64", "/etc/fonts", "/etc/ld.so.cache"] {
        cmd.args(["--ro-bind-try", dir, dir]);
    }
    cmd.args(["--dev", "/dev", "--tmpfs", "/tmp", "--chdir", "/tmp"])
        .args(["--setenv", "HOME", "/tmp"])
        .args(["--setenv", "OMP_THREAD_LIMIT", "1"])
        .arg("--ro-bind")
        .arg(std::env::current_exe().ok()?)
        .arg("/reader")
        .args(["/usr/bin/prlimit", "--as=1610612736", "--cpu=20"])
        .args(["--fsize=16777216", "--core=0"]);
    Some(cmd)
}

pub(crate) fn extract(data: &[u8]) -> Option<(String, bool)> {
    if !pdf::is_pdf(data) && !has_ocr() {
        return None;
    }
    let mut cmd = sandbox()?;
    cmd.args(["/reader", "--read-document"])
        .arg(LANGUAGES.as_ref()?);
    if let Some(text) = pipe(&mut cmd, data) {
        return Some((text, has_ocr()));
    }
    // A failed scan or a timeout must not discard the digital pages.
    // Record a native-only result so a later scan can replace it.
    if !has_ocr() || !pdf::is_pdf(data) {
        return None;
    }
    let mut native = sandbox()?;
    native.args(["/reader", "--read-document", ""]);
    pipe(&mut native, data).map(|text| (text, false))
}

fn scan(data: &[u8]) -> Option<String> {
    let languages = std::env::args_os().nth(2).filter(|s| !s.is_empty())?;
    let mut cmd = Command::new("/usr/bin/tesseract");
    cmd.args(["stdin", "stdout", "-l"]).arg(languages);
    pipe(&mut cmd, data)
}

/// Inside the sandbox. A short header is worth keeping even if it is
/// all the text Poppler could read above a scanned page.
pub(crate) fn read() -> Option<String> {
    if std::env::args_os().nth(2).as_deref() == Some(std::ffi::OsStr::new("--list-langs")) {
        let list = Command::new("/usr/bin/tesseract")
            .arg("--list-langs")
            .output();
        // An empty list still permits native PDF extraction.
        return Some(match list {
            Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).into_owned(),
            _ => String::new(),
        });
    }
    let mut data = Vec::new();
    if std::io::stdin()
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut data)
        .is_err()
        || data.len() > MAX_BYTES
        || !supported(&data)
    {
        return None;
    }
    if !pdf::is_pdf(&data) {
        return scan(&data);
    }
    let bytes = gtk::glib::Bytes::from_owned(data);
    let doc = poppler::Document::from_bytes(&bytes, None).ok()?;
    let ocr = std::env::args_os().nth(2).is_some_and(|s| !s.is_empty());
    let mut scans = Vec::new();
    let mut out = String::new();
    for i in 0..doc.n_pages().min(MAX_PAGES) {
        let page = doc.page(i)?;
        let text = page.text().unwrap_or_default();
        out.push_str(&text);
        out.push('\n');
        if ocr
            && scans.len() < MAX_SCANS
            && text.chars().filter(|c| !c.is_whitespace()).count() < pdf::PAGE_TEXT_MIN
        {
            scans.push(page);
        }
        if out.len() >= MAX_TEXT {
            break;
        }
    }
    // Spend the text budget on native text before OCR.
    for page in scans {
        if out.len() >= MAX_TEXT {
            break;
        }
        if let Some(png) = pdf::page_picture(&page) {
            out.push_str(&scan(&png)?);
            out.push('\n');
        }
    }
    out.truncate(out.floor_char_boundary(MAX_TEXT));
    Some(out)
}
