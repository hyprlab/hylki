//! Sender picture / brand logo cache lookups and DMARC-gated background fetching.
//!
//! Zero image decoding dependencies are needed here: GPUI Kit's `Avatar::src`
//! decodes cached PNGs natively on the GPU. Reads are purely path lookups and
//! one-shot directory scans (cached in memory inside `MailStore`), and background
//! fetches run strictly off the UI thread for DMARC-`Pass` non-shared domains.
//!
//! Cached logos use content-hashed filenames (`<hex(domain)>-<sha256[..16]>.png`)
//! paired with a tiny JSON freshness sidecar (`<hex(domain)>.meta.json`) so:
//! - Positive cache hits expire cleanly and revalidate via `If-None-Match` / `If-Modified-Since`.
//! - Updated logos land at a new path, automatically evicting GPUI's decoded texture cache.
//! - Failed refreshes retain the last-known-good PNG and back off exponentially.

use std::collections::HashMap;
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use megamail_core::config;
use serde::{Deserialize, Serialize};

const LOGO_FETCH_MAX: usize = 512 * 1024;
const MIN_PNG_BYTES: u64 = 64;
const MAX_PNG_DIM: u32 = 4096;
const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// Default positive cache lifetime before background conditional revalidation.
pub const LOGO_POSITIVE_TTL: Duration = Duration::from_secs(7 * 24 * 3600);
const LOGO_MIN_TTL_SECS: u64 = 3600;
const LOGO_MAX_TTL_SECS: u64 = 14 * 24 * 3600;
const NEGATIVE_BACKOFF_INITIAL_SECS: u64 = 6 * 3600;
const RETRY_AFTER: Duration = Duration::from_secs(7 * 24 * 3600);

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Mailbox providers whose domain says nothing about the sender organization.
const SHARED_DOMAINS: &[&str] = &[
    "gmail.com",
    "googlemail.com",
    "outlook.com",
    "hotmail.com",
    "live.com",
    "msn.com",
    "yahoo.com",
    "ymail.com",
    "icloud.com",
    "me.com",
    "mac.com",
    "aol.com",
    "proton.me",
    "protonmail.com",
    "pm.me",
    "gmx.com",
    "gmx.de",
    "gmx.net",
    "web.de",
    "mail.com",
    "zoho.com",
    "yandex.com",
    "yandex.ru",
    "fastmail.com",
    "tutanota.com",
    "tuta.io",
    "hey.com",
    "walla.co.il",
    "walla.com",
    "bezeqint.net",
    "012.net.il",
    "netvision.net.il",
    "qq.com",
    "163.com",
    "naver.com",
    "seznam.cz",
    "libero.it",
    "orange.fr",
    "free.fr",
    "t-online.de",
    "comcast.net",
    "verizon.net",
    "att.net",
    "btinternet.com",
];

/// Refresh policy for a background domain logo lookup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogoRefreshMode {
    /// Fetch if missing, or conditionally revalidate if positive expiry has elapsed.
    IfStale,
    /// Force an unconditional network fetch, bypassing positive expiry and negative backoff.
    Force,
}

/// Snapshot of a domain's cached logo state from a one-shot disk scan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CachedLogoState {
    pub path: Option<PathBuf>,
    pub needs_refresh: bool,
}

/// Result returned from the background logo worker to the UI store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogoFetchOutcome {
    pub domain: String,
    /// Active PNG path (updated content-hashed path or retained last-known-good path).
    pub path: Option<PathBuf>,
    /// True when the active path changed (new or updated bytes -> fresh GPU decode).
    pub updated: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
struct LogoMeta {
    #[serde(default)]
    content_hash: Option<String>,
    #[serde(default)]
    active_file: Option<String>,
    #[serde(default)]
    source_url: Option<String>,
    #[serde(default)]
    etag: Option<String>,
    #[serde(default)]
    last_modified: Option<String>,
    #[serde(default)]
    checked_at_secs: u64,
    #[serde(default)]
    expires_at_secs: u64,
    #[serde(default)]
    miss_count: u32,
    #[serde(default)]
    retry_after_secs: u64,
}

enum FetchReply {
    Ok {
        bytes: Vec<u8>,
        final_url: String,
        etag: Option<String>,
        last_modified: Option<String>,
        cache_control: Option<String>,
    },
    NotModified {
        etag: Option<String>,
        last_modified: Option<String>,
        cache_control: Option<String>,
    },
    Miss,
}

/// The organisation's domain for a sender subdomain (`em.github.com` → `github.com`,
/// `mail.bbc.co.uk` → `bbc.co.uk`).
pub fn organization_domain(email_or_domain: &str) -> Option<String> {
    let domain = email_or_domain
        .rsplit_once('@')
        .map_or(email_or_domain, |(_, d)| d)
        .trim()
        .trim_end_matches('>')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if domain.is_empty()
        || domain.len() > 253
        || !domain.contains('.')
        || !domain
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
    {
        return None;
    }
    let labels: Vec<&str> = domain.split('.').filter(|l| !l.is_empty()).collect();
    if labels.len() < 2 {
        return None;
    }
    let second = labels[labels.len() - 2];
    let tld = labels[labels.len() - 1];
    let keep = if labels.len() >= 3
        && tld.len() == 2
        && matches!(
            second,
            "co" | "com"
                | "org"
                | "net"
                | "ac"
                | "gov"
                | "edu"
                | "ltd"
                | "plc"
                | "or"
                | "ne"
                | "go"
                | "gv"
        ) {
        3
    } else {
        2
    };
    Some(labels[labels.len() - keep..].join("."))
}

/// True for shared mailbox providers where a domain logo would misrepresent the person.
pub fn is_shared_domain(domain: &str) -> bool {
    let lower = domain.trim().to_ascii_lowercase();
    SHARED_DOMAINS.contains(&lower.as_str())
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn decode_hex_domain(stem: &str) -> Option<String> {
    if stem.is_empty() || !stem.len().is_multiple_of(2) || !stem.is_ascii() {
        return None;
    }
    let bytes = stem.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        let hi = hex_nibble(pair[0])?;
        let lo = hex_nibble(pair[1])?;
        out.push((hi << 4) | lo);
    }
    let domain = String::from_utf8(out).ok()?;
    if domain.is_empty() {
        None
    } else {
        Some(domain)
    }
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn mtime_unix_secs(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

fn logos_dir() -> Option<PathBuf> {
    Some(config::data_base()?.join("avatars.v2").join("logos"))
}

/// Legacy disk path for a domain's cached brand logo PNG (`avatars.v2/logos/<hex(domain)>.png`).
#[cfg(test)]
pub fn logo_cache_path(domain: &str) -> Option<PathBuf> {
    let normalized = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    if normalized.is_empty() {
        return None;
    }
    Some(logos_dir()?.join(format!("{}.png", hex(normalized.as_bytes()))))
}

/// Disk path for an email's cached Gravatar PNG (`avatars.v2/gravatar/<sha256(email)>.png`).
pub fn gravatar_cache_path(email: &str) -> Option<PathBuf> {
    let normalized = email.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return None;
    }
    Some(
        config::data_base()?
            .join("avatars.v2")
            .join("gravatar")
            .join(format!("{}.png", sha256_hex(normalized.as_bytes()))),
    )
}

fn logo_meta_path(dir: &Path, stem: &str) -> PathBuf {
    dir.join(format!("{stem}.meta.json"))
}

fn logo_hashed_filename(stem: &str, content_hash: &str) -> String {
    let short = &content_hash[..content_hash.len().min(16)];
    format!("{stem}-{short}.png")
}

fn is_safe_logo_filename(name: &str) -> bool {
    !name.is_empty()
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
        && name.ends_with(".png")
}

fn parse_logo_png_stem(file_name: &str) -> Option<(&str, bool)> {
    let base = file_name.strip_suffix(".png")?;
    if let Some((stem, hash)) = base.split_once('-') {
        if !stem.is_empty()
            && !hash.is_empty()
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && stem.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some((stem, true));
        }
        return None;
    }
    if !base.is_empty() && base.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some((base, false))
    } else {
        None
    }
}

fn is_valid_cached_file(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() > MIN_PNG_BYTES)
}

fn is_valid_png_bytes(bytes: &[u8]) -> bool {
    if bytes.len() > LOGO_FETCH_MAX
        || (bytes.len() as u64) <= MIN_PNG_BYTES
        || !bytes.starts_with(PNG_MAGIC)
        || bytes.len() < 24
    {
        return false;
    }
    // Validate the mandatory leading IHDR chunk header and bounded dimensions.
    if &bytes[12..16] != b"IHDR" {
        return false;
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    (1..=MAX_PNG_DIM).contains(&width) && (1..=MAX_PNG_DIM).contains(&height)
}

fn negative_backoff_secs(miss_count: u32) -> u64 {
    let shift = miss_count.saturating_sub(1).min(5);
    NEGATIVE_BACKOFF_INITIAL_SECS
        .saturating_mul(1u64 << shift)
        .min(RETRY_AFTER.as_secs())
}

fn parse_max_age_secs(cache_control: &str) -> Option<u64> {
    let mut parsed_max_age: Option<u64> = None;
    for part in cache_control.split(',') {
        let token = part.trim().to_ascii_lowercase();
        if token == "no-store" || token == "no-cache" {
            return Some(LOGO_MIN_TTL_SECS);
        }
        if let Some(val) = token.strip_prefix("max-age=") {
            let digits = val.trim().trim_matches('"');
            if let Ok(secs) = digits.parse::<u64>() {
                parsed_max_age = Some(secs.clamp(LOGO_MIN_TTL_SECS, LOGO_MAX_TTL_SECS));
            }
        }
    }
    parsed_max_age
}

fn read_meta(dir: &Path, stem: &str) -> Option<LogoMeta> {
    let bytes = fs::read(logo_meta_path(dir, stem)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn write_atomic(path: &Path, bytes: &[u8]) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    if fs::create_dir_all(parent).is_err() {
        return false;
    }
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_extension(format!("{}.{seq}.tmp", std::process::id()));
    if fs::write(&tmp, bytes).is_err() {
        let _ = fs::remove_file(&tmp);
        return false;
    }
    if fs::rename(&tmp, path).is_ok() {
        true
    } else {
        let _ = fs::remove_file(&tmp);
        false
    }
}

fn write_meta(dir: &Path, stem: &str, meta: &LogoMeta) -> bool {
    let Ok(bytes) = serde_json::to_vec(meta) else {
        return false;
    };
    write_atomic(&logo_meta_path(dir, stem), &bytes)
}

fn cleanup_superseded_logos(dir: &Path, stem: &str, keep_file: &str) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let legacy_name = format!("{stem}.png");
    let hashed_prefix = format!("{stem}-");
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if name_str == keep_file {
            continue;
        }
        let is_same_stem_png = name_str == legacy_name
            || (name_str.starts_with(&hashed_prefix) && name_str.ends_with(".png"));
        if is_same_stem_png {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// One-shot scan of `avatars.v2/logos/` returning every cached domain's active PNG path
/// and whether positive expiry or legacy migration requires a background refresh.
pub fn scan_cached_logos() -> HashMap<String, CachedLogoState> {
    let Some(dir) = logos_dir() else {
        return HashMap::new();
    };
    scan_cached_logos_in(&dir, now_unix_secs())
}

/// Testable one-shot scan of a logo cache directory at a specific Unix timestamp.
pub fn scan_cached_logos_in(dir: &Path, now_secs: u64) -> HashMap<String, CachedLogoState> {
    #[derive(Default)]
    struct StemScan {
        meta: Option<LogoMeta>,
        valid_files: HashMap<String, (PathBuf, u64, bool)>,
        legacy_zero_mtime: Option<u64>,
    }

    let Ok(entries) = fs::read_dir(dir) else {
        return HashMap::new();
    };

    let mut by_stem: HashMap<String, StemScan> = HashMap::new();
    for entry in entries.flatten() {
        let Ok(file_meta) = entry.metadata() else {
            continue;
        };
        if !file_meta.is_file() {
            continue;
        }
        let file_name = entry.file_name();
        let Some(name_str) = file_name.to_str() else {
            continue;
        };

        if let Some(stem) = name_str.strip_suffix(".meta.json") {
            if let Ok(bytes) = fs::read(entry.path())
                && let Ok(parsed) = serde_json::from_slice::<LogoMeta>(&bytes)
            {
                by_stem.entry(stem.to_owned()).or_default().meta = Some(parsed);
            }
            continue;
        }

        let Some((stem, is_hashed)) = parse_logo_png_stem(name_str) else {
            continue;
        };
        let mtime = mtime_unix_secs(&file_meta);
        let slot = by_stem.entry(stem.to_owned()).or_default();
        if file_meta.len() > MIN_PNG_BYTES {
            slot.valid_files
                .insert(name_str.to_owned(), (entry.path(), mtime, is_hashed));
        } else if !is_hashed && file_meta.len() == 0 {
            slot.legacy_zero_mtime = Some(mtime);
        }
    }

    let mut out = HashMap::with_capacity(by_stem.len());
    for (stem, scan) in by_stem {
        let Some(domain) = decode_hex_domain(&stem) else {
            continue;
        };

        // Pick active PNG: metadata pointer first, else newest hashed PNG, else legacy PNG.
        let active_path = scan
            .meta
            .as_ref()
            .and_then(|m| m.active_file.as_deref())
            .filter(|name| is_safe_logo_filename(name))
            .and_then(|name| scan.valid_files.get(name).map(|(p, _, _)| p.clone()))
            .or_else(|| {
                scan.valid_files
                    .values()
                    .max_by_key(|(_, mtime, is_hashed)| (*is_hashed, *mtime))
                    .map(|(p, _, _)| p.clone())
            });

        let needs_refresh = match &scan.meta {
            Some(meta) => {
                if active_path.is_some() {
                    now_secs >= meta.expires_at_secs && now_secs >= meta.retry_after_secs
                } else {
                    now_secs >= meta.retry_after_secs
                }
            }
            None => {
                if active_path.is_some() {
                    // Legacy PNG without freshness metadata: display immediately, revalidate once
                    // in background to record content hash, ETag, and positive expiry.
                    true
                } else if let Some(zero_mtime) = scan.legacy_zero_mtime {
                    now_secs >= zero_mtime.saturating_add(RETRY_AFTER.as_secs())
                } else {
                    true
                }
            }
        };

        out.insert(
            domain,
            CachedLogoState {
                path: active_path,
                needs_refresh,
            },
        );
    }

    out
}

fn find_existing_logo_on_disk(dir: &Path, stem: &str, meta: Option<&LogoMeta>) -> Option<PathBuf> {
    if let Some(active_name) = meta
        .and_then(|m| m.active_file.as_deref())
        .filter(|name| is_safe_logo_filename(name))
    {
        let candidate = dir.join(active_name);
        if is_valid_cached_file(&candidate) {
            return Some(candidate);
        }
    }
    // Check newest hashed file for this stem, then legacy `<stem>.png`.
    let hashed_prefix = format!("{stem}-");
    let mut best_hashed: Option<(u64, PathBuf)> = None;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name_str) = name.to_str() else {
                continue;
            };
            if name_str.starts_with(&hashed_prefix)
                && name_str.ends_with(".png")
                && let Ok(fmeta) = entry.metadata()
                && fmeta.is_file()
                && fmeta.len() > MIN_PNG_BYTES
            {
                let mtime = mtime_unix_secs(&fmeta);
                if best_hashed
                    .as_ref()
                    .is_none_or(|(best_m, _)| mtime > *best_m)
                {
                    best_hashed = Some((mtime, entry.path()));
                }
            }
        }
    }
    if let Some((_, path)) = best_hashed {
        return Some(path);
    }
    let legacy = dir.join(format!("{stem}.png"));
    if is_valid_cached_file(&legacy) {
        Some(legacy)
    } else {
        None
    }
}

fn legacy_recently_missed(dir: &Path, stem: &str, now_secs: u64) -> bool {
    let legacy = dir.join(format!("{stem}.png"));
    fs::metadata(&legacy).is_ok_and(|meta| {
        meta.is_file()
            && meta.len() == 0
            && now_secs < mtime_unix_secs(&meta).saturating_add(RETRY_AFTER.as_secs())
    })
}

fn reconcile_logo_cache_in(
    dir: &Path,
    org: &str,
    mode: LogoRefreshMode,
    now_secs: u64,
    mut fetch: impl FnMut(&str, Option<&str>, Option<&str>) -> FetchReply,
) -> LogoFetchOutcome {
    let stem = hex(org.as_bytes());
    let prev_meta = read_meta(dir, &stem);
    let existing_path = find_existing_logo_on_disk(dir, &stem, prev_meta.as_ref());

    if mode == LogoRefreshMode::IfStale {
        if let Some(ref meta) = prev_meta {
            if existing_path.is_some() {
                if now_secs < meta.expires_at_secs || now_secs < meta.retry_after_secs {
                    return LogoFetchOutcome {
                        domain: org.to_owned(),
                        path: existing_path,
                        updated: false,
                    };
                }
            } else if now_secs < meta.retry_after_secs {
                return LogoFetchOutcome {
                    domain: org.to_owned(),
                    path: None,
                    updated: false,
                };
            }
        } else if existing_path.is_none() && legacy_recently_missed(dir, &stem, now_secs) {
            return LogoFetchOutcome {
                domain: org.to_owned(),
                path: None,
                updated: false,
            };
        }
    }

    let mut urls: Vec<String> = Vec::with_capacity(3);
    if mode == LogoRefreshMode::IfStale
        && let Some(prev_url) = prev_meta
            .as_ref()
            .and_then(|m| m.source_url.as_deref())
            .filter(|u| u.starts_with("https://"))
    {
        urls.push(prev_url.to_owned());
    }
    for candidate in [
        format!("https://{org}/apple-touch-icon.png"),
        format!("https://www.{org}/apple-touch-icon.png"),
    ] {
        if !urls.contains(&candidate) {
            urls.push(candidate);
        }
    }

    for url in urls {
        let send_validators = mode == LogoRefreshMode::IfStale
            && existing_path.is_some()
            && prev_meta.as_ref().and_then(|m| m.source_url.as_deref()) == Some(url.as_str());
        let if_none_match = if send_validators {
            prev_meta.as_ref().and_then(|m| m.etag.as_deref())
        } else {
            None
        };
        let if_modified_since = if send_validators {
            prev_meta.as_ref().and_then(|m| m.last_modified.as_deref())
        } else {
            None
        };

        match fetch(&url, if_none_match, if_modified_since) {
            FetchReply::NotModified {
                etag,
                last_modified,
                cache_control,
            } => {
                if let Some(ref existing) = existing_path {
                    let ttl = cache_control
                        .as_deref()
                        .and_then(parse_max_age_secs)
                        .unwrap_or(LOGO_POSITIVE_TTL.as_secs());
                    let mut next = prev_meta.clone().unwrap_or_default();
                    next.source_url = Some(url);
                    if etag.is_some() {
                        next.etag = etag;
                    }
                    if last_modified.is_some() {
                        next.last_modified = last_modified;
                    }
                    next.checked_at_secs = now_secs;
                    next.expires_at_secs = now_secs.saturating_add(ttl);
                    next.miss_count = 0;
                    next.retry_after_secs = 0;
                    let _ = write_meta(dir, &stem, &next);
                    return LogoFetchOutcome {
                        domain: org.to_owned(),
                        path: Some(existing.clone()),
                        updated: false,
                    };
                }
            }
            FetchReply::Ok {
                bytes,
                final_url,
                etag,
                last_modified,
                cache_control,
            } => {
                if !final_url.starts_with("https://") || !is_valid_png_bytes(&bytes) {
                    continue;
                }
                let new_hash = sha256_hex(&bytes);
                let target_name = logo_hashed_filename(&stem, &new_hash);
                let target_path = dir.join(&target_name);
                let ttl = cache_control
                    .as_deref()
                    .and_then(parse_max_age_secs)
                    .unwrap_or(LOGO_POSITIVE_TTL.as_secs());

                let already_identical = existing_path.as_ref() == Some(&target_path)
                    && prev_meta.as_ref().and_then(|m| m.content_hash.as_deref())
                        == Some(new_hash.as_str())
                    && is_valid_cached_file(&target_path)
                    && (mode == LogoRefreshMode::IfStale
                        || fs::read(&target_path)
                            .ok()
                            .is_some_and(|disk| sha256_hex(&disk) == new_hash));

                if !already_identical && !write_atomic(&target_path, &bytes) {
                    continue;
                }

                let next = LogoMeta {
                    content_hash: Some(new_hash),
                    active_file: Some(target_name.clone()),
                    source_url: Some(url),
                    etag,
                    last_modified,
                    checked_at_secs: now_secs,
                    expires_at_secs: now_secs.saturating_add(ttl),
                    miss_count: 0,
                    retry_after_secs: 0,
                };
                let _ = write_meta(dir, &stem, &next);
                cleanup_superseded_logos(dir, &stem, &target_name);

                let updated = !already_identical;
                return LogoFetchOutcome {
                    domain: org.to_owned(),
                    path: Some(target_path),
                    updated,
                };
            }
            FetchReply::Miss => continue,
        }
    }

    // All candidates failed or missed: retain last-known-good PNG intact and back off.
    let mut next = prev_meta.unwrap_or_default();
    next.miss_count = next.miss_count.saturating_add(1);
    next.checked_at_secs = now_secs;
    next.retry_after_secs = now_secs.saturating_add(negative_backoff_secs(next.miss_count));
    if next.active_file.is_none()
        && let Some(ref existing) = existing_path
        && let Some(name) = existing.file_name().and_then(|n| n.to_str())
    {
        next.active_file = Some(name.to_owned());
    }
    let _ = write_meta(dir, &stem, &next);

    LogoFetchOutcome {
        domain: org.to_owned(),
        path: existing_path,
        updated: false,
    }
}

fn fetch_url_with_agent(
    agent: &ureq::Agent,
    url: &str,
    if_none_match: Option<&str>,
    if_modified_since: Option<&str>,
) -> FetchReply {
    let mut req = agent.get(url);
    if let Some(etag) = if_none_match {
        req = req.set("If-None-Match", etag);
    }
    if let Some(lm) = if_modified_since {
        req = req.set("If-Modified-Since", lm);
    }
    let resp = match req.call() {
        Ok(resp) => resp,
        Err(ureq::Error::Status(304, resp)) => resp,
        Err(_) => return FetchReply::Miss,
    };
    let status = resp.status();
    let etag = resp.header("etag").map(str::to_owned);
    let last_modified = resp.header("last-modified").map(str::to_owned);
    let cache_control = resp.header("cache-control").map(str::to_owned);
    if status == 304 {
        return FetchReply::NotModified {
            etag,
            last_modified,
            cache_control,
        };
    }
    if status != 200 {
        return FetchReply::Miss;
    }
    let final_url = resp.get_url().to_owned();
    let mut bytes = Vec::new();
    if resp
        .into_reader()
        .take((LOGO_FETCH_MAX + 1) as u64)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return FetchReply::Miss;
    }
    FetchReply::Ok {
        bytes,
        final_url,
        etag,
        last_modified,
        cache_control,
    }
}

/// Fetch or refresh a domain's `apple-touch-icon.png` with positive expiry, conditional
/// validation, content-hashed filenames, and last-known-good retention.
/// **Blocking:** call ONLY from a background thread for DMARC-`Pass` non-shared senders.
pub fn fetch_or_refresh_brand_logo(email: &str, mode: LogoRefreshMode) -> Option<LogoFetchOutcome> {
    let org = organization_domain(email)?;
    if is_shared_domain(&org) {
        return None;
    }
    let dir = logos_dir()?;
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(3))
        .redirects(3)
        .user_agent("MegaMail/0.1 (sender pictures)")
        .build();

    Some(reconcile_logo_cache_in(
        &dir,
        &org,
        mode,
        now_unix_secs(),
        |url, inm, ims| fetch_url_with_agent(&agent, url, inm, ims),
    ))
}

fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(data))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_png(seed: u8) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(96);
        bytes.extend_from_slice(PNG_MAGIC);
        bytes.extend_from_slice(&13u32.to_be_bytes());
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&180u32.to_be_bytes());
        bytes.extend_from_slice(&180u32.to_be_bytes());
        bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
        bytes.resize(96, seed);
        bytes
    }

    fn temp_logo_dir(label: &str) -> PathBuf {
        let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "megamail-avatars-test-{label}-{}-{seq}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn org_domain_and_shared_domain_rules() {
        assert_eq!(
            organization_domain("news@em.github.com"),
            Some("github.com".into())
        );
        assert_eq!(
            organization_domain("editor@mail.bbc.co.uk"),
            Some("bbc.co.uk".into())
        );
        assert_eq!(
            organization_domain("user@sub.example.org."),
            Some("example.org".into())
        );
        assert_eq!(organization_domain("localhost"), None);
        assert_eq!(organization_domain("bad domain!.com"), None);
        assert!(is_shared_domain("gmail.com"));
        assert!(is_shared_domain("Outlook.COM"));
        assert!(!is_shared_domain("github.com"));
    }

    #[test]
    fn logo_and_gravatar_cache_paths() {
        let logo = logo_cache_path("github.com").expect("data base");
        assert!(
            logo.ends_with("avatars.v2/logos/6769746875622e636f6d.png"),
            "unexpected path: {}",
            logo.display()
        );
        let g1 = gravatar_cache_path("  Alice@Example.COM ").expect("data base");
        let g2 = gravatar_cache_path("alice@example.com").expect("data base");
        assert_eq!(g1, g2);
        assert!(g1.to_string_lossy().contains("avatars.v2/gravatar/"));
        assert!(g1.to_string_lossy().ends_with(".png"));
    }

    #[test]
    fn sha256_matches_fips_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn positive_expiry_conditional_304_and_content_hash_rotation() {
        let dir = temp_logo_dir("expiry");
        let png_v1 = synthetic_png(1);
        let png_v2 = synthetic_png(2);
        let t0 = 1_700_000_000u64;

        // 1. Initial miss -> fetches v1 and writes content-hashed filename + metadata.
        let mut calls = 0usize;
        let out1 = reconcile_logo_cache_in(
            &dir,
            "matari-audio.com",
            LogoRefreshMode::IfStale,
            t0,
            |url, inm, ims| {
                calls += 1;
                assert!(inm.is_none() && ims.is_none());
                FetchReply::Ok {
                    bytes: png_v1.clone(),
                    final_url: url.to_owned(),
                    etag: Some("\"v1\"".into()),
                    last_modified: Some("Mon, 01 Jan 2026 00:00:00 GMT".into()),
                    cache_control: Some("public, max-age=86400".into()),
                }
            },
        );
        assert_eq!(calls, 1);
        assert!(out1.updated);
        let path_v1 = out1.path.expect("v1 cached");
        assert!(path_v1.exists());

        // 2. Before positive expiry -> zero network calls.
        let scanned_fresh = scan_cached_logos_in(&dir, t0 + 3600);
        assert_eq!(
            scanned_fresh.get("matari-audio.com"),
            Some(&CachedLogoState {
                path: Some(path_v1.clone()),
                needs_refresh: false,
            })
        );
        let out_fresh = reconcile_logo_cache_in(
            &dir,
            "matari-audio.com",
            LogoRefreshMode::IfStale,
            t0 + 3600,
            |_, _, _| panic!("fresh hit must not hit network"),
        );
        assert!(!out_fresh.updated);
        assert_eq!(out_fresh.path.as_ref(), Some(&path_v1));

        // 3. After positive expiry -> conditional request receives 304 Not Modified.
        let t1 = t0 + 86401;
        let scanned_stale = scan_cached_logos_in(&dir, t1);
        assert!(scanned_stale["matari-audio.com"].needs_refresh);
        let mut saw_etag = None;
        let out_304 = reconcile_logo_cache_in(
            &dir,
            "matari-audio.com",
            LogoRefreshMode::IfStale,
            t1,
            |_, inm, _| {
                saw_etag = inm.map(str::to_owned);
                FetchReply::NotModified {
                    etag: Some("\"v1\"".into()),
                    last_modified: None,
                    cache_control: Some("max-age=86400".into()),
                }
            },
        );
        assert_eq!(saw_etag.as_deref(), Some("\"v1\""));
        assert!(!out_304.updated);
        assert_eq!(out_304.path.as_ref(), Some(&path_v1));

        // 4. After next expiry -> server serves updated v2 PNG -> new content-hashed path + cleanup.
        let t2 = t1 + 86401;
        let out_v2 = reconcile_logo_cache_in(
            &dir,
            "matari-audio.com",
            LogoRefreshMode::IfStale,
            t2,
            |url, _, _| FetchReply::Ok {
                bytes: png_v2.clone(),
                final_url: url.to_owned(),
                etag: Some("\"v2\"".into()),
                last_modified: None,
                cache_control: None,
            },
        );
        assert!(out_v2.updated);
        let path_v2 = out_v2.path.expect("v2 cached");
        assert_ne!(
            path_v1, path_v2,
            "updated bytes must rotate path for GPU cache eviction"
        );
        assert!(path_v2.exists());
        assert!(
            !path_v1.exists(),
            "superseded logo file should be cleaned up"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_refresh_retains_last_known_good_and_backs_off() {
        let dir = temp_logo_dir("lkg");
        let png_v1 = synthetic_png(7);
        let t0 = 1_700_100_000u64;

        let out1 = reconcile_logo_cache_in(
            &dir,
            "example.com",
            LogoRefreshMode::IfStale,
            t0,
            |url, _, _| FetchReply::Ok {
                bytes: png_v1.clone(),
                final_url: url.to_owned(),
                etag: None,
                last_modified: None,
                cache_control: Some("max-age=3600".into()),
            },
        );
        let path_v1 = out1.path.expect("v1 cached");

        // Expired + server fails -> keeps last-known-good PNG intact and backs off.
        let t1 = t0 + 3601;
        let out_fail = reconcile_logo_cache_in(
            &dir,
            "example.com",
            LogoRefreshMode::IfStale,
            t1,
            |_, _, _| FetchReply::Miss,
        );
        assert!(!out_fail.updated);
        assert_eq!(out_fail.path.as_ref(), Some(&path_v1));
        assert!(
            path_v1.exists(),
            "last-known-good PNG must never be clobbered"
        );

        // During negative backoff, IfStale skips network; Force bypasses backoff.
        let out_backoff = reconcile_logo_cache_in(
            &dir,
            "example.com",
            LogoRefreshMode::IfStale,
            t1 + 60,
            |_, _, _| panic!("backoff should suppress immediate retry"),
        );
        assert_eq!(out_backoff.path.as_ref(), Some(&path_v1));

        let png_v2 = synthetic_png(9);
        let out_force = reconcile_logo_cache_in(
            &dir,
            "example.com",
            LogoRefreshMode::Force,
            t1 + 60,
            |url, inm, ims| {
                assert!(
                    inm.is_none() && ims.is_none(),
                    "Force sends unconditional request"
                );
                FetchReply::Ok {
                    bytes: png_v2.clone(),
                    final_url: url.to_owned(),
                    etag: None,
                    last_modified: None,
                    cache_control: None,
                }
            },
        );
        assert!(out_force.updated);
        assert_ne!(out_force.path.as_ref(), Some(&path_v1));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_unhashed_logo_displays_immediately_and_migrates_on_refresh() {
        let dir = temp_logo_dir("legacy");
        let stem = hex(b"legacy.example");
        let legacy_path = dir.join(format!("{stem}.png"));
        let old_png = synthetic_png(3);
        fs::write(&legacy_path, &old_png).expect("write legacy png");

        let scanned = scan_cached_logos_in(&dir, 1_700_200_000);
        assert_eq!(
            scanned.get("legacy.example"),
            Some(&CachedLogoState {
                path: Some(legacy_path.clone()),
                needs_refresh: true,
            })
        );

        let new_png = synthetic_png(4);
        let out = reconcile_logo_cache_in(
            &dir,
            "legacy.example",
            LogoRefreshMode::IfStale,
            1_700_200_000,
            |url, _, _| FetchReply::Ok {
                bytes: new_png.clone(),
                final_url: url.to_owned(),
                etag: None,
                last_modified: None,
                cache_control: None,
            },
        );
        assert!(out.updated);
        let migrated = out.path.expect("migrated path");
        assert_ne!(migrated, legacy_path);
        assert!(migrated.exists());
        assert!(!legacy_path.exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
