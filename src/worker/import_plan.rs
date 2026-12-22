//! What an import of mail (#552) holds: message files (`.eml`, Outlook's
//! `.msg`), mbox files such as Thunderbird's, and Maildir trees such as
//! Evolution's own local folders or Dovecot's. Planned whole, so the import
//! can be counted before it starts; each message is read when its turn
//! comes. Used for every account an import can go to.

use std::io::{BufRead, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) use super::local::maildir::INBOX;
use super::local::maildir::{decode_name, keywords_of, read_keywords, split_name};
use crate::i18n::i18n;
use crate::mail::{message_file, outlook_msg};

/// Where one message comes from.
#[derive(Debug, Clone)]
pub(crate) enum MailSource {
    /// A Maildir file, with the flags and tags its name gives.
    File {
        path: PathBuf,
        flags: String,
        keywords: Vec<String>,
    },
    /// A stretch of an mbox file, after its `From ` line.
    Mbox {
        file: Arc<PathBuf>,
        start: u64,
        end: u64,
    },
    /// A `.eml`, or an Outlook `.msg`.
    Message(PathBuf),
    /// A message open in a window of its own (#398).
    Open { raw: Arc<Vec<u8>>, flags: String },
}

/// One message to import.
#[derive(Debug, Clone)]
pub(crate) struct ImportItem {
    pub(crate) source: MailSource,
    /// The folder it was kept in, its levels between slashes and the Inbox
    /// as [`INBOX`]; `None` for a message file of its own.
    pub(crate) folder: Option<String>,
}

/// Every message of a file or a folder: a Maildir tree, or the message and
/// mbox files straight in a folder that is none.
pub(crate) fn plan(source: &Path) -> Result<Vec<ImportItem>, String> {
    if !source.is_dir() {
        return plan_file(source);
    }
    let mut items = plan_maildir(source).map_err(|e| e.to_string())?;
    if items.is_empty() {
        plan_files_in(source, &mut items);
    }
    Ok(items)
}

/// The message files and mbox files in a folder, and those in the
/// `Name.sbd` directories Thunderbird keeps its nested folders in.
fn plan_files_in(dir: &Path, items: &mut Vec<ImportItem>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if !path.is_dir() {
            items.extend(plan_file(&path).unwrap_or_default());
        } else if path.extension().is_some_and(|e| e == "sbd") {
            plan_files_in(&path, items);
        }
    }
}

/// The messages of one file.
fn plan_file(file: &Path) -> Result<Vec<ImportItem>, String> {
    let mut head = Vec::new();
    std::fs::File::open(file)
        .and_then(|f| f.take(16 * 1024).read_to_end(&mut head))
        .map_err(|e| e.to_string())?;
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    // A folder with no mail in it, as Thunderbird keeps one.
    if head.is_empty() {
        return Ok(Vec::new());
    }
    let one = message_file::has_message_suffix(&name);
    if message_file::is_mbox(&head) {
        let mut items = plan_mbox(file).map_err(|e| e.to_string())?;
        // Evolution saves a message as an `.eml` that starts as an mbox
        // does: its name is a subject, not a folder.
        if one {
            items.iter_mut().for_each(|i| i.folder = None);
        }
        return Ok(items);
    }
    if message_file::is_message(&name, &head) {
        return Ok(vec![ImportItem {
            source: MailSource::Message(file.to_path_buf()),
            folder: None,
        }]);
    }
    Err(i18n("it holds no messages"))
}

/// Every message of the Maildir tree at `root`: the root itself is the
/// Inbox when it is a Maildir, `.Name` directories are Maildir++ folders
/// (Evolution's local folders, Dovecot), and other directories with a
/// `cur` are folders nested on disk, level by level.
fn plan_maildir(root: &Path) -> std::io::Result<Vec<ImportItem>> {
    if !root.is_dir() {
        return Err(std::io::Error::from(std::io::ErrorKind::NotFound));
    }
    let mut items = Vec::new();
    walk(root, "", &mut items)?;
    Ok(items)
}

fn walk(dir: &Path, prefix: &str, items: &mut Vec<ImportItem>) -> std::io::Result<()> {
    if dir.join("cur").is_dir() {
        let dest = if prefix.is_empty() { INBOX } else { prefix };
        add_folder(dir, dest, items);
    }
    let mut children: Vec<(String, PathBuf)> = std::fs::read_dir(dir)?
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.path())))
        .filter(|(name, _)| !matches!(name.as_str(), "cur" | "new" | "tmp"))
        .collect();
    children.sort();
    for (name, path) in children {
        let join = |rest: &str| {
            if prefix.is_empty() {
                rest.to_string()
            } else {
                format!("{prefix}/{rest}")
            }
        };
        match name.strip_prefix('.') {
            // Maildir++ keeps every level flat beside the Inbox.
            Some(rest) if !rest.is_empty() && !rest.starts_with(['.', '#']) => {
                if path.join("cur").is_dir() {
                    let levels: Vec<String> = rest.split('.').map(folder_name).collect();
                    add_folder(&path, &join(&levels.join("/")), items);
                }
            }
            Some(_) => {}
            None => walk(&path, &join(&folder_name(&name)), items)?,
        }
    }
    Ok(())
}

/// A folder name as a Maildir tree spells it: Evolution's `_2E` codes,
/// and Dovecot's modified UTF-7.
fn folder_name(name: &str) -> String {
    let name = decode_name(name);
    let name = if name.contains('&') {
        crate::mail::mutf7::decode(&name)
    } else {
        name
    };
    name.replace('/', "∕")
}

/// The messages of one Maildir folder, into `dest`. A message marked
/// deleted (`T`, waiting to be expunged) is left out.
fn add_folder(dir: &Path, dest: &str, items: &mut Vec<ImportItem>) {
    let letters = read_keywords(dir);
    for sub in ["cur", "new"] {
        let Ok(entries) = std::fs::read_dir(dir.join(sub)) else {
            continue;
        };
        let mut names: Vec<String> = entries
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| !n.starts_with('.'))
            .collect();
        names.sort();
        for name in names {
            let flags = if sub == "cur" {
                split_name(&name).1
            } else {
                ""
            };
            if flags.contains('T') {
                continue;
            }
            items.push(ImportItem {
                source: MailSource::File {
                    path: dir.join(sub).join(&name),
                    flags: flags.chars().filter(|c| c.is_ascii_uppercase()).collect(),
                    keywords: keywords_of(flags, &letters),
                },
                folder: Some(dest.to_string()),
            });
        }
    }
}

/// Every message of an mbox file, into a folder named after it: Inbox
/// for one called Inbox, and Thunderbird's `Name.sbd` directories as the
/// folders above.
fn plan_mbox(file: &Path) -> std::io::Result<Vec<ImportItem>> {
    let folder = mbox_folder(file);
    let mut reader = std::io::BufReader::new(std::fs::File::open(file)?);
    let mut line = Vec::new();
    let mut offset = 0u64;
    let mut blank_before = true;
    // (where the message starts, where its `From ` line starts)
    let mut starts: Vec<(u64, u64)> = Vec::new();
    loop {
        line.clear();
        let n = reader.read_until(b'\n', &mut line)? as u64;
        if n == 0 {
            break;
        }
        if blank_before && line.starts_with(b"From ") {
            starts.push((offset + n, offset));
        }
        blank_before = line == b"\n" || line == b"\r\n";
        offset += n;
    }
    let file = Arc::new(file.to_path_buf());
    Ok(starts
        .iter()
        .enumerate()
        .map(|(i, (start, _))| ImportItem {
            source: MailSource::Mbox {
                file: file.clone(),
                start: *start,
                end: starts.get(i + 1).map_or(offset, |next| next.1),
            },
            folder: Some(folder.clone()),
        })
        .collect())
}

fn mbox_folder(file: &Path) -> String {
    let stem = file
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Imported");
    let stem = stem
        .rsplit_once('.')
        .filter(|(_, ext)| message_file::MBOX_SUFFIXES.contains(ext))
        .map_or(stem, |(stem, _)| stem);
    let mut levels = vec![stem.replace('/', "∕")];
    let mut parent = file.parent();
    while let Some(dir) = parent {
        let Some(name) = dir.file_name().and_then(|n| n.to_str()) else {
            break;
        };
        let Some(above) = name.strip_suffix(".sbd") else {
            break;
        };
        levels.insert(0, above.to_string());
        parent = dir.parent();
    }
    if levels.len() == 1 && levels[0].eq_ignore_ascii_case("inbox") {
        return INBOX.to_string();
    }
    levels.join("/")
}

/// One message of an import as it is stored.
#[derive(Debug)]
pub(crate) struct ImportMail {
    pub(crate) raw: Vec<u8>,
    /// Maildir's letters: `S` read, `F` starred, `R` answered.
    pub(crate) flags: String,
    pub(crate) keywords: Vec<String>,
}

/// Read one message; `None` for one its mbox marks as deleted.
pub(crate) fn read_mail(source: &MailSource) -> std::io::Result<Option<ImportMail>> {
    let mail = |raw, flags: &str| ImportMail {
        raw,
        flags: flags.to_string(),
        keywords: Vec::new(),
    };
    match source {
        MailSource::File {
            path,
            flags,
            keywords,
        } => Ok(Some(ImportMail {
            keywords: keywords.clone(),
            ..mail(std::fs::read(path)?, flags)
        })),
        MailSource::Mbox { file, start, end } => {
            let mut f = std::fs::File::open(file.as_path())?;
            f.seek(std::io::SeekFrom::Start(*start))?;
            let mut raw = vec![0; end.saturating_sub(*start) as usize];
            f.read_exact(&mut raw)?;
            let raw = message_file::mbox_entry(&raw);
            Ok(message_file::mbox_flags(&raw).map(|flags| mail(raw, &flags)))
        }
        // Nothing in the file says whether it was read: it is imported
        // read, as a message somebody chose to keep.
        MailSource::Message(path) => {
            let raw = std::fs::read(path)?;
            let raw = if outlook_msg::is_msg(&raw) {
                outlook_msg::to_eml(&raw).map_err(|e| std::io::Error::other(e.to_string()))?
            } else {
                raw
            };
            Ok(Some(mail(raw, "S")))
        }
        MailSource::Open { raw, flags } => Ok(Some(mail(raw.to_vec(), flags))),
    }
}

/// When a message was sent, for the date the server files it under; `None`
/// for a date no server would take, or none.
pub(crate) fn sent_at(raw: &[u8]) -> Option<i64> {
    let parsed = mail_parser::MessageParser::default().parse_headers(raw)?;
    let at = parsed.date()?.to_timestamp();
    (at > 0 && at <= crate::datefmt::now() + 86_400).then_some(at)
}

/// A message's Message-ID as it spells it, without its brackets.
pub(crate) fn exact_message_id(raw: &[u8]) -> Option<String> {
    let parsed = mail_parser::MessageParser::default().parse_headers(raw)?;
    let id = parsed
        .message_id()?
        .trim()
        .trim_start_matches('<')
        .trim_end_matches('>')
        .to_string();
    (!id.is_empty()).then_some(id)
}

/// A message's Message-ID as the cache keys it: no brackets, lower case.
pub(crate) fn message_id_of(raw: &[u8]) -> Option<String> {
    exact_message_id(raw).map(|id| id.to_ascii_lowercase())
}

#[cfg(test)]
#[path = "import_plan_tests.rs"]
pub(in crate::worker) mod tests;
