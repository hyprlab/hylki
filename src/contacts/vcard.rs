//! vCard text: unfolding, splitting a content line, escaping, and reading
//! the display name and the photo.

use std::path::PathBuf;

use super::read::{cache_dir, data_dir};

// vCard's TEXT escapes are iCalendar's (crate::encoding).
pub(super) use crate::encoding::escape_text_value as escape_vcard_value;
pub(crate) use crate::encoding::unescape_text_value as unescape_vcard_text;

/// A vCard with its folded lines whole: a CRLF/LF followed by a space or
/// tab continues the previous line.
pub(crate) fn unfold_vcard(vcard: &str) -> String {
    vcard
        .replace("\r\n ", "")
        .replace("\r\n\t", "")
        .replace("\n ", "")
        .replace("\n\t", "")
}

/// The name in a content line's property part, without its parameters
/// or group prefix: `item1.EMAIL;TYPE=WORK` gives `EMAIL`.
pub(super) fn property_name(property: &str) -> &str {
    property
        .split(';')
        .next()
        .unwrap_or("")
        .rsplit('.')
        .next()
        .unwrap_or("")
}

/// Split a (unfolded) vCard content line into property (name + params) and
/// value at the first colon *outside* double quotes. A naive colon split
/// breaks on quoted parameter values — iCloud's photo lines carry
/// `X-EVOLUTION-WEBDAV-IMG-URL="https://…"` before the real value, and the
/// `https:` inside the quotes swallowed everything after it.
pub(crate) fn split_vcard_line(line: &str) -> Option<(&str, &str)> {
    let mut in_quotes = false;
    for (i, ch) in line.char_indices() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ':' if !in_quotes => return Some((&line[..i], &line[i + 1..])),
            _ => {}
        }
    }
    None
}

/// The lines of a card that name it, gathered as it is read.
///
/// `FN` alone is not enough. Evolution's Microsoft 365 books leave it out,
/// or write it before the middle name and surname are known, so that Ann
/// Marie Lee is `FN:Ann` beside a whole `N` (#902).
#[derive(Debug, Default)]
pub(super) struct CardName {
    shown: String,
    /// `N`: family, given, additional, prefixes, suffixes.
    parts: Option<[String; 5]>,
    pub(super) file_as: String,
}

impl CardName {
    pub(super) fn of(vcard: &str) -> Self {
        let mut name = Self::default();
        for line in unfold_vcard(vcard).lines() {
            if let Some((prop, value)) = split_vcard_line(line) {
                name.read(&property_name(prop).trim().to_ascii_uppercase(), value);
            }
        }
        name
    }

    /// Take in one content line, `prop` in upper case; the others are left.
    pub(super) fn read(&mut self, prop: &str, raw_value: &str) {
        let text = |raw: &str| unescape_vcard_text(raw).trim().to_string();
        match prop {
            "FN" if self.shown.is_empty() => self.shown = text(raw_value),
            "X-EVOLUTION-FILE-AS" if self.file_as.is_empty() => self.file_as = text(raw_value),
            "N" if self.parts.is_none() => {
                let raw = split_unescaped(raw_value, ';');
                self.parts = Some(std::array::from_fn(|i| {
                    let part = raw.get(i).copied().unwrap_or_default();
                    // Several middle names or titles, one after another.
                    let words = split_unescaped(part, ',').into_iter().map(text);
                    joined(words.collect::<Vec<_>>().iter().map(String::as_str))
                }));
            }
            _ => {}
        }
    }

    pub(super) fn has_shown(&self) -> bool {
        !self.shown.is_empty()
    }

    pub(super) fn has_parts(&self) -> bool {
        self.parts.is_some()
    }

    /// The name to show, if the card has one.
    pub(super) fn full(&self) -> Option<String> {
        let whole = self
            .parts
            .as_ref()
            .map(|[family, given, middle, pre, post]| {
                joined([pre, given, middle, family, post].map(String::as_str))
            });
        let name = match whole {
            Some(whole) if self.shown.is_empty() || self.cut_short() => whole,
            _ => self.shown.clone(),
        };
        [name, self.file_as.clone()]
            .into_iter()
            .find(|n| !n.is_empty())
    }

    /// Whether `FN` is what Evolution made of a name it had half of. Only
    /// its own cards say how they are filed; elsewhere a short `FN` is the
    /// name somebody chose.
    fn cut_short(&self) -> bool {
        self.parts
            .as_ref()
            .is_some_and(|[_, given, middle, _, post]| {
                !self.file_as.is_empty()
                    && !middle.is_empty()
                    && self.shown == joined([given, post].map(String::as_str))
            })
    }
}

/// The words that are there, a space between them.
fn joined<'a>(words: impl IntoIterator<Item = &'a str>) -> String {
    let words: Vec<&str> = words.into_iter().filter(|w| !w.is_empty()).collect();
    words.join(" ")
}

/// The name a card goes by, in its own capitalization.
pub(super) fn vcard_display_name(vcard: &str) -> Option<String> {
    CardName::of(vcard).full()
}

/// Decode an embedded vCard PHOTO. Handles both Nextcloud's escaped data URI
/// form and the conventional `PHOTO;ENCODING=b` form. Nothing is fetched here,
/// both for privacy and to avoid tracking: a link is answered from what
/// [`super::online::linked`] fetched from the book's own service.
#[cfg(test)]
pub(super) fn vcard_photo(vcard: &str) -> Option<Vec<u8>> {
    vcard_photo_with(vcard, true)
}

/// [`vcard_photo`], optionally refusing `file://` photos. The local Hylki book
/// holds vCards from arbitrary `.vcf` files, which must not be able to point
/// at files EDS keeps, nor at the photos fetched for EDS's books.
pub(crate) fn vcard_photo_with(vcard: &str, allow_files: bool) -> Option<Vec<u8>> {
    use base64::Engine as _;

    const MAX_PHOTO_BYTES: usize = 2_000_000;
    for line in unfold_vcard(vcard).lines() {
        let Some((property, raw_value)) = split_vcard_line(line) else {
            continue;
        };
        let name = property_name(property).trim();
        if !name.eq_ignore_ascii_case("PHOTO") {
            continue;
        }

        let value = raw_value.replace("\\;", ";").replace("\\,", ",");
        let property_upper = property.to_ascii_uppercase();
        let payload = if value.to_ascii_lowercase().starts_with("data:image/") {
            let Some((metadata, payload)) = value.split_once(',') else {
                continue;
            };
            if !metadata.to_ascii_lowercase().ends_with(";base64") {
                continue;
            }
            payload
        } else if property_upper.contains("ENCODING=B")
            || property_upper.contains("ENCODING=BASE64")
        {
            value.as_str()
        } else if allow_files && value.to_ascii_lowercase().starts_with("file://") {
            if let Some(bytes) = read_eds_photo_file(&value, MAX_PHOTO_BYTES) {
                return Some(bytes);
            }
            continue;
        } else {
            let address = unescape_vcard_text(raw_value.trim());
            if let Some(bytes) = allow_files
                .then(|| super::online::linked::kept(&address))
                .flatten()
            {
                return Some(bytes);
            }
            continue;
        };

        let encoded: String = payload
            .chars()
            .filter(|c| !c.is_ascii_whitespace())
            .collect();
        // Base64 expands data by roughly 4/3. Reject oversized input before
        // allocating the decoded image buffer.
        if encoded.len() > (MAX_PHOTO_BYTES * 4 / 3 + 4) {
            continue;
        }
        if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(encoded) {
            if !bytes.is_empty() && bytes.len() <= MAX_PHOTO_BYTES {
                return Some(bytes);
            }
        }
    }
    None
}

/// Read an EDS-materialized `file://` photo, but only from an address-book data
/// or cache directory. A CardDAV vCard must not be able to make Hylki read an
/// arbitrary local file.
pub(super) fn read_eds_photo_file(uri: &str, max_bytes: usize) -> Option<Vec<u8>> {
    use std::io::Read;

    let (path, host) = gtk::glib::filename_from_uri(uri).ok()?;
    if host.is_some() {
        return None;
    }
    let roots: Vec<PathBuf> = [data_dir(), cache_dir()].into_iter().flatten().collect();
    let path = confine_to_roots(&path, &roots)?;

    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(max_bytes as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (!bytes.is_empty() && bytes.len() <= max_bytes).then_some(bytes)
}

/// Canonicalize `path` and admit it only when it lands inside one of `roots`
/// (also canonicalized) — `..` segments and symlinks are resolved before the
/// containment check, so neither can escape a root. No resolvable roots means
/// nothing is admitted.
pub(super) fn confine_to_roots(path: &std::path::Path, roots: &[PathBuf]) -> Option<PathBuf> {
    let path = path.canonicalize().ok()?;
    roots
        .iter()
        .filter_map(|root| root.canonicalize().ok())
        .any(|root| path.starts_with(&root))
        .then_some(path)
}

/// `s` split at each `sep` not escaped with a backslash; the parts keep
/// their escapes.
pub(super) fn split_unescaped(s: &str, sep: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut start, mut escaped) = (0, false);
    for (i, ch) in s.char_indices() {
        if escaped {
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == sep {
            parts.push(&s[start..i]);
            start = i + ch.len_utf8();
        }
    }
    parts.push(&s[start..]);
    parts
}

/// Whether a stored vCard is a contact group, for the reads that only want
/// people and never parse the whole card.
pub(super) fn is_group_vcard(vcard: &str) -> bool {
    unfold_vcard(vcard).lines().any(|line| {
        let Some((prop, value)) = line.split_once(':') else {
            return false;
        };
        let name = property_name(prop).trim();
        let value = value.trim();
        (name.eq_ignore_ascii_case("X-EVOLUTION-LIST") && value.eq_ignore_ascii_case("true"))
            || ((name.eq_ignore_ascii_case("KIND")
                || name.eq_ignore_ascii_case("X-ADDRESSBOOKSERVER-KIND"))
                && value.eq_ignore_ascii_case("group"))
    })
}

/// `line` put after a card's VERSION line (first, when it has none).
pub(super) fn insert_after_version(card: &str, line: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut put = false;
    for l in card.split("\r\n").flat_map(|l| l.split('\n')) {
        out.push(l.to_string());
        if !put && l.to_ascii_uppercase().starts_with("VERSION:") {
            out.push(line.to_string());
            put = true;
        }
    }
    if !put {
        out.insert(1.min(out.len()), line.to_string());
    }
    out.join("\r\n")
}
