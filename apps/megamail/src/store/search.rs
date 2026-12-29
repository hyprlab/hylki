//! Shared mail search parser, evaluator, ranking, deduplication, pagination, and coverage
//! reused by both `megamail mcp` and desktop [`super::MailStore`].

use chrono::NaiveDate;
use megamail_core::{models::Message, worker::parse_recipients};
use serde::{Deserialize, Serialize};

const QUERY_BYTES_MAX: usize = 4096;
const TERMS_MAX: usize = 32;
pub(super) const BODY_CHARS_MAX: usize = 200_000;
const TYPO_WORDS_MAX: usize = 2_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchScope {
    #[default]
    Folder,
    AllFolders,
    LocalCache,
}

impl SearchScope {
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "" | "folder" | "single_folder" => Ok(Self::Folder),
            "all_folders" | "all" | "mailbox" => Ok(Self::AllFolders),
            "local_cache" | "local" | "cache" | "indexed" => Ok(Self::LocalCache),
            other => Err(format!(
                "unsupported scope {other:?}; expected folder, all_folders, or local_cache"
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TypoMode {
    #[default]
    Off,
    Bounded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchTier {
    Typo = 1,
    Normalized = 2,
    ExactTerm = 3,
    ExactPhrase = 4,
    ExactId = 5,
}

impl MatchTier {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ExactId => "exact_id",
            Self::ExactPhrase => "exact_phrase",
            Self::ExactTerm => "exact_term",
            Self::Normalized => "normalized",
            Self::Typo => "typo",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodySource<'a> {
    Available(&'a str),
    NotLoaded,
    Excluded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Any,
    From,
    To,
    Cc,
    Subject,
    Body,
    Attachment,
    MessageId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Cond {
    Text {
        field: Field,
        raw: String,
        lower: String,
        folded: String,
        exact_only: bool,
        quoted: bool,
    },
    Uid(u32),
    Date {
        start: Option<i64>,
        end: Option<i64>,
        raw: String,
    },
    Unread(bool),
    Starred(bool),
    HasAttachment(bool),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Term {
    negated: bool,
    cond: Cond,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedQuery {
    terms: Vec<Term>,
}

impl ParsedQuery {
    /// Strict parser for MCP tools: rejects malformed quotes, unknown operators, and bad dates.
    pub fn parse_strict(input: &str) -> Result<Self, String> {
        let s = input.trim();
        if s.len() > QUERY_BYTES_MAX {
            return Err(format!("search query exceeds {QUERY_BYTES_MAX} bytes"));
        }
        if s.is_empty() {
            return Ok(Self::default());
        }
        let tokens = tokenize(s, true)?;
        if tokens.len() > TERMS_MAX {
            return Err(format!("search query exceeds {TERMS_MAX} terms"));
        }
        let terms = tokens
            .into_iter()
            .map(|t| parse_token(t, true))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { terms })
    }

    /// Forgiving parser for interactive desktop search boxes (handles partial mid-typing input).
    pub fn parse_desktop(input: &str) -> Self {
        let tokens =
            tokenize(input.trim(), false).expect("interactive tokenizer accepts partial terms");
        let mut terms = Vec::with_capacity(tokens.len().min(TERMS_MAX));
        let mut it = tokens.into_iter();
        while let Some(mut tok) = it.next() {
            if terms.len() >= TERMS_MAX {
                break;
            }
            if !tok.quoted && tok.text.eq_ignore_ascii_case("from:") {
                let Some(next) = it.next() else { continue };
                tok.text = format!("from:{}", next.text);
                tok.value_quoted = next.quoted;
            }
            if let Ok(t) = parse_token(tok, false) {
                terms.push(t);
            }
        }
        Self { terms }
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    pub fn exact_only_terms(&self) -> Vec<String> {
        self.terms
            .iter()
            .filter_map(|t| match &t.cond {
                Cond::Text {
                    raw, exact_only, ..
                } if *exact_only || t.negated => Some(if t.negated {
                    format!("-{raw}")
                } else {
                    raw.clone()
                }),
                Cond::Uid(u) => Some(format!("uid:{u}")),
                Cond::Date { raw, .. } => Some(raw.clone()),
                _ => None,
            })
            .collect()
    }
}

pub struct SearchDocument<'a> {
    pub uid: u32,
    pub from_name: &'a str,
    pub from_addr: &'a str,
    pub to: &'a str,
    pub cc: &'a str,
    pub subject: &'a str,
    pub preview: &'a str,
    pub body: BodySource<'a>,
    pub message_id: &'a str,
    pub references: &'a str,
    pub attachment_names: &'a [String],
    pub timestamp: i64,
    pub unread: bool,
    pub starred: bool,
    pub has_attachment: bool,
    pub precomputed_sender: Option<&'a str>,
    pub precomputed_haystack: Option<&'a str>,
}

impl<'a> SearchDocument<'a> {
    pub fn from_message(m: &'a Message, body: BodySource<'a>, names: &'a [String]) -> Self {
        Self {
            uid: m.uid,
            from_name: &m.from_name,
            from_addr: &m.from_addr,
            to: &m.to,
            cc: &m.cc,
            subject: &m.subject,
            preview: &m.preview,
            body,
            message_id: &m.message_id,
            references: &m.references,
            attachment_names: names,
            timestamp: m.timestamp,
            unread: m.unread,
            starred: m.starred,
            has_attachment: m.has_attachment || !names.is_empty(),
            precomputed_sender: None,
            precomputed_haystack: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchEvaluation {
    pub tier: MatchTier,
    pub score: i32,
    pub matched_fields: Vec<&'static str>,
    pub reasons: Vec<String>,
    pub excerpt: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EvalOutcome {
    Matched(MatchEvaluation),
    NoMatch,
    Unknown,
}

pub fn evaluate_document(
    query: &ParsedQuery,
    doc: &SearchDocument<'_>,
    typo: TypoMode,
) -> EvalOutcome {
    let mut result = MatchEvaluation {
        tier: MatchTier::ExactTerm,
        score: 0,
        matched_fields: Vec::new(),
        reasons: Vec::new(),
        excerpt: None,
    };
    let mut unknown = false;
    for term in &query.terms {
        match eval_term(doc, term, typo, true) {
            TermMatch::Hit(_) if term.negated => return EvalOutcome::NoMatch,
            TermMatch::Hit(h) => {
                // A typo or normalized term limits the entire result's rank.
                result.tier = if result.tier.min(h.tier) < MatchTier::ExactTerm {
                    result.tier.min(h.tier)
                } else {
                    result.tier.max(h.tier)
                };
                result.score += h.score;
                push_unique(&mut result.matched_fields, h.field);
                if !h.reason.is_empty() {
                    result.reasons.push(h.reason);
                }
                if h.excerpt.is_some() && (result.excerpt.is_none() || h.field == "body") {
                    result.excerpt = h.excerpt;
                }
            }
            TermMatch::Miss if !term.negated => return EvalOutcome::NoMatch,
            TermMatch::Miss => {}
            TermMatch::Unknown => unknown = true,
        }
    }
    if unknown {
        EvalOutcome::Unknown
    } else {
        EvalOutcome::Matched(result)
    }
}

/// Share the evaluator, skipping rank aggregation and excerpt generation on the desktop.
pub fn matches_desktop(query: &ParsedQuery, doc: &SearchDocument<'_>) -> bool {
    query.terms.iter().all(
        |term| match eval_term(doc, term, TypoMode::Bounded, false) {
            TermMatch::Hit(_) => !term.negated,
            TermMatch::Miss => term.negated,
            TermMatch::Unknown => false,
        },
    )
}

/// Collapse Gmail/IMAP label copies only when account, Message-ID, sender, and timestamp agree.
pub fn dedupe_key(
    account: &str,
    message_id: &str,
    from_addr: &str,
    timestamp: i64,
    folder: &str,
    uid: u32,
) -> String {
    let acct = account.trim().to_ascii_lowercase();
    let mid = norm_mid(message_id);
    if !mid.is_empty() && timestamp != 0 {
        format!(
            "m:{acct}|{mid}|{}|{timestamp}",
            from_addr.trim().to_ascii_lowercase()
        )
    } else {
        format!("u:{acct}|{folder}|{uid}")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageLocation {
    pub folder: String,
    pub uid: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderCoverage {
    pub account: String,
    pub folder: String,
    pub scanned_messages: usize,
    pub bodies_checked: usize,
    pub bodies_missing: usize,
    pub encrypted_excluded: usize,
    pub attachment_names_missing: usize,
    pub bodies_truncated: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScopeFailure {
    pub account: String,
    pub folder: Option<String>,
    pub error: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchCoverage {
    pub scope: SearchScope,
    pub complete: bool,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
    pub accounts_searched: Vec<String>,
    pub failures: Vec<ScopeFailure>,
    pub folders_searched: Vec<FolderCoverage>,
    pub folders_skipped: Vec<String>,
    pub body_search_enabled: bool,
    pub bodies_checked: usize,
    pub bodies_missing: usize,
    pub encrypted_bodies_excluded: usize,
    pub deduplicated_copies: usize,
    pub allow_typos: bool,
    pub exact_only_terms: Vec<String>,
}

impl SearchCoverage {
    pub fn finalize(&mut self, total_matches: usize) {
        let mut r = Vec::new();
        match self.scope {
            SearchScope::Folder => r.push("single folder only (use scope=\"all_folders\" or \"local_cache\" for wider coverage)".into()),
            SearchScope::LocalCache => r.push("locally indexed cache only (unsynced server mail excluded)".into()),
            SearchScope::AllFolders => r.push("loaded folder snapshots only (server sync may still be pending)".into()),
        }
        if !self.failures.is_empty() {
            r.push(format!("{} account/folder failure(s)", self.failures.len()));
        }
        if !self.folders_skipped.is_empty() {
            r.push(format!("{} folder(s) skipped", self.folders_skipped.len()));
        }
        if !self.body_search_enabled {
            r.push("bodies not searched".into());
        } else if self.bodies_missing > 0 {
            r.push(format!(
                "{} body(ies) not cached locally",
                self.bodies_missing
            ));
        }
        if self.encrypted_bodies_excluded > 0 {
            r.push(format!(
                "{} encrypted body(ies) excluded",
                self.encrypted_bodies_excluded
            ));
        }
        let missing: usize = self
            .folders_searched
            .iter()
            .map(|f| f.attachment_names_missing)
            .sum();
        let truncated: usize = self
            .folders_searched
            .iter()
            .map(|f| f.bodies_truncated)
            .sum();
        if missing > 0 {
            r.push(format!("{missing} message(s) missing attachment names"));
        }
        if truncated > 0 {
            r.push(format!(
                "{truncated} body search(es) limited to {BODY_CHARS_MAX} characters"
            ));
        }
        self.complete = r.is_empty();
        self.status = if self.complete {
            "complete_within_scope"
        } else {
            "incomplete"
        }
        .into();
        self.warning = (!self.complete).then(|| {
            let detail = r.join("; ");
            if total_matches == 0 {
                format!("Incomplete search: {detail}")
            } else {
                detail
            }
        });
    }
}

pub fn query_fingerprint(parts: &[&str]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for &b in p.as_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        h = (h ^ 0xff).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

pub fn encode_cursor(fp: u64, offset: usize) -> String {
    format!("c1:{fp:016x}:{offset}")
}

pub fn decode_cursor(cursor: &str, expected_fp: u64) -> Result<usize, String> {
    let mut p = cursor.trim().split(':');
    let (Some("c1"), Some(hex), Some(off), None) = (p.next(), p.next(), p.next(), p.next()) else {
        return Err("invalid pagination cursor format".into());
    };
    if u64::from_str_radix(hex, 16).ok() != Some(expected_fp) {
        return Err("pagination cursor does not match current query/scope".into());
    }
    off.parse::<usize>()
        .map_err(|_| "invalid pagination cursor offset".into())
}

// --- Internal helpers ---

struct TermHit {
    tier: MatchTier,
    score: i32,
    field: &'static str,
    reason: String,
    excerpt: Option<String>,
}
enum TermMatch {
    Hit(TermHit),
    Miss,
    Unknown,
}

fn eval_term(doc: &SearchDocument<'_>, term: &Term, typo: TypoMode, explain: bool) -> TermMatch {
    let flag = |hit, field, score| {
        if hit {
            TermMatch::Hit(TermHit {
                tier: MatchTier::ExactTerm,
                score,
                field,
                reason: String::new(),
                excerpt: None,
            })
        } else {
            TermMatch::Miss
        }
    };
    let (field, raw, lower, folded, exact_only, quoted) = match &term.cond {
        Cond::Unread(w) => return flag(doc.unread == *w, "unread", 10),
        Cond::Starred(w) => return flag(doc.starred == *w, "starred", 10),
        Cond::HasAttachment(w) => return flag(doc.has_attachment == *w, "attachments", 10),
        Cond::Uid(uid) => {
            return if doc.uid != *uid {
                TermMatch::Miss
            } else {
                TermMatch::Hit(TermHit {
                    tier: MatchTier::ExactId,
                    field: "uid",
                    score: 120,
                    reason: format!("uid: exact {uid}"),
                    excerpt: None,
                })
            };
        }
        Cond::Date { start, end, raw } => {
            if doc.timestamp == 0 {
                return TermMatch::Unknown;
            }
            if start.is_some_and(|s| doc.timestamp < s) || end.is_some_and(|e| doc.timestamp >= e) {
                return TermMatch::Miss;
            }
            return TermMatch::Hit(TermHit {
                tier: MatchTier::ExactTerm,
                field: "date",
                score: 20,
                reason: raw.clone(),
                excerpt: None,
            });
        }
        Cond::Text {
            field,
            raw,
            lower,
            folded,
            exact_only,
            quoted,
        } => (*field, raw, lower, folded, *exact_only, *quoted),
    };
    if !explain && !exact_only && !lower.contains(char::is_whitespace) {
        let index = match field {
            Field::From => doc.precomputed_sender,
            Field::Any => doc.precomputed_haystack,
            _ => None,
        };
        if index.is_some_and(|s| s.contains(lower)) {
            return flag(true, "header", 0);
        }
    }
    let any = field == Field::Any;
    let needle = lower.trim_matches(['<', '>']);
    if field == Field::MessageId || (any && exact_only) {
        if needle.is_empty() {
            return TermMatch::Miss;
        }
        let same = |id: &str| {
            id.trim()
                .trim_matches(['<', '>'])
                .eq_ignore_ascii_case(needle)
        };
        let id = if same(doc.message_id) {
            Some(("message_id", 140))
        } else if doc.references.split_whitespace().any(same) {
            Some(("references", 120))
        } else {
            None
        };
        if let Some((name, score)) = id {
            return TermMatch::Hit(TermHit {
                tier: MatchTier::ExactId,
                score,
                field: name,
                reason: if explain {
                    format!("{name}: exact \"{raw}\"")
                } else {
                    String::new()
                },
                excerpt: None,
            });
        }
        if !any {
            return TermMatch::Miss;
        }
    }

    let address = needle.contains('@') && !needle.contains(char::is_whitespace);
    let mut fields = smallvec::SmallVec::<[(&'static str, &str, i32); 8]>::new();
    if any || field == Field::Subject {
        fields.push(("subject", doc.subject, 90));
    }
    if any || field == Field::From {
        fields.push(("from", doc.from_addr, if any { 80 } else { 85 }));
        if !address {
            fields.push(("from", doc.from_name, 75));
        }
    }
    if any || field == Field::To {
        fields.push(("to", doc.to, 65));
    }
    if any || field == Field::Cc {
        fields.push(("cc", doc.cc, 55));
    }
    if any && doc.body != BodySource::Excluded {
        fields.push(("preview", doc.preview, 50));
    }
    if any || field == Field::Attachment {
        if !any && doc.has_attachment && doc.attachment_names.is_empty() {
            return TermMatch::Unknown;
        }
        fields.extend(
            doc.attachment_names
                .iter()
                .map(|n| ("attachment", n.as_str(), 70)),
        );
    }
    let mut truncated = false;
    if any || field == Field::Body {
        if let BodySource::Available(s) = doc.body {
            let text = slice_chars(s, BODY_CHARS_MAX);
            truncated = text.len() != s.len();
            fields.push(("body", text, if any { 45 } else { 50 }));
        } else if !any {
            return TermMatch::Unknown;
        }
    }
    let identifier = exact_only && is_exact_identifier(raw) && !raw.contains(char::is_whitespace);
    for &(name, text, weight) in &fields {
        if text.is_empty() {
            continue;
        }
        let pos = if address && matches!(name, "from" | "to" | "cc") {
            parse_recipients(text)
                .iter()
                .any(|(_, a)| a.eq_ignore_ascii_case(needle))
                .then_some(0)
        } else {
            find_ci(text, lower, identifier)
        };
        if let Some(pos) = pos {
            let tier = if identifier {
                MatchTier::ExactId
            } else if quoted {
                MatchTier::ExactPhrase
            } else {
                MatchTier::ExactTerm
            };
            let bonus = match tier {
                MatchTier::ExactId => 35,
                MatchTier::ExactPhrase => 25,
                _ => 0,
            };
            let excerpt = (explain && matches!(name, "body" | "preview" | "subject"))
                .then(|| make_excerpt(text, pos, lower.len()));
            return TermMatch::Hit(TermHit {
                tier,
                score: weight + bonus,
                field: name,
                reason: if explain {
                    format!("{name}: exact \"{raw}\"")
                } else {
                    String::new()
                },
                excerpt,
            });
        }
    }
    if !exact_only {
        for &(name, text, weight) in &fields {
            if !text.is_empty()
                && (!text.is_ascii() || folded != lower)
                && fold_text(text).contains(folded)
            {
                let excerpt = (explain && matches!(name, "body" | "preview" | "subject"))
                    .then(|| make_excerpt(text, 0, text.len().min(120)));
                return TermMatch::Hit(TermHit {
                    tier: MatchTier::Normalized,
                    score: weight.saturating_sub(10),
                    field: name,
                    reason: format!("{name}: normalized \"{raw}\""),
                    excerpt,
                });
            }
        }
    }
    if typo == TypoMode::Bounded
        && !term.negated
        && !exact_only
        && folded.chars().count() >= 5
        && folded.chars().all(char::is_alphabetic)
    {
        let mut best: Option<(usize, &'static str, &str, usize, usize, i32)> = None;
        for &(name, text, weight) in &fields {
            if !text.is_empty()
                && let Some((d, off, len)) = find_typo_word(text, folded)
                && best.is_none_or(|(bd, _, _, _, _, bw)| d < bd || (d == bd && weight > bw))
            {
                best = Some((d, name, text, off, len, weight));
                if d == 1 && weight >= 80 {
                    break;
                }
            }
        }
        if let Some((d, name, text, off, len, weight)) = best {
            let w = &text[off..off + len];
            return TermMatch::Hit(TermHit {
                tier: MatchTier::Typo,
                score: (weight - 25 - (d as i32 * 10)).max(5),
                field: name,
                reason: format!("{name}: typo \"{raw}\" -> \"{w}\" (edit {d})"),
                excerpt: explain.then(|| make_excerpt(text, off, len)),
            });
        }
    }
    if truncated {
        TermMatch::Unknown
    } else {
        TermMatch::Miss
    }
}

fn is_exact_identifier(raw: &str) -> bool {
    let t = raw.trim();
    t.chars().any(|c| {
        c.is_ascii_digit()
            || matches!(
                c,
                '@' | '<' | '>' | '/' | '\\' | ':' | '.' | '#' | '_' | '-' | '+' | '='
            )
    })
}

fn bounded_osa(a: &str, b: &str, max_d: usize) -> Option<usize> {
    let (ac, bc): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (n, m) = (ac.len(), bc.len());
    if n.abs_diff(m) > max_d || n == 0 || m == 0 {
        return None;
    }
    if ac[0] != bc[0] && !(n >= 2 && m >= 2 && ac[0] == bc[1] && ac[1] == bc[0]) {
        return None;
    }
    let (mut p2, mut p1, mut cur) = (vec![0; m + 1], (0..=m).collect::<Vec<_>>(), vec![0; m + 1]);
    for i in 1..=n {
        cur[0] = i;
        let mut rmin = i;
        for j in 1..=m {
            let mut v = (p1[j] + 1)
                .min(cur[j - 1] + 1)
                .min(p1[j - 1] + usize::from(ac[i - 1] != bc[j - 1]));
            if i > 1 && j > 1 && ac[i - 1] == bc[j - 2] && ac[i - 2] == bc[j - 1] {
                v = v.min(p2[j - 2] + 1);
            }
            cur[j] = v;
            rmin = rmin.min(v);
        }
        if rmin > max_d {
            return None;
        }
        std::mem::swap(&mut p2, &mut p1);
        std::mem::swap(&mut p1, &mut cur);
    }
    (p1[m] <= max_d).then_some(p1[m])
}

fn find_typo_word(text: &str, needle: &str) -> Option<(usize, usize, usize)> {
    let nlen = needle.chars().count();
    let max_d = if nlen >= 9 { 2 } else { 1 };
    let (mut best, mut checked, mut start) = (None, 0usize, None);
    for (idx, ch) in text
        .char_indices()
        .chain(std::iter::once((text.len(), ' ')))
    {
        if ch.is_alphabetic() {
            start.get_or_insert(idx);
        } else if let Some(s) = start.take() {
            checked += 1;
            if checked > TYPO_WORDS_MAX {
                break;
            }
            let w = &text[s..idx];
            if w.chars().count() >= 4
                && w.chars().count().abs_diff(nlen) <= max_d
                && let Some(d) = bounded_osa(needle, &fold_text(w), max_d)
                && best.is_none_or(|(bd, _, _)| d < bd)
            {
                best = Some((d, s, idx - s));
                if d == 1 {
                    break;
                }
            }
        }
    }
    best
}

fn find_ci(hay: &str, lower: &str, identifier: bool) -> Option<usize> {
    let text = hay.to_lowercase();
    let part = |c: char| {
        c.is_alphanumeric()
            || "@_-+/#=.%".contains(c)
            || (lower.contains('@') && "!$&'*?^\x60{|}~".contains(c))
    };
    let pos = text
        .match_indices(lower)
        .find(|(i, _)| {
            if !identifier {
                return true;
            }
            let rest = &text[*i + lower.len()..];
            let suffix = rest.strip_prefix('.').unwrap_or(rest);
            !text[..*i].ends_with(part) && !suffix.starts_with(part)
        })?
        .0;
    if text.len() == hay.len() {
        return Some(pos);
    }
    let mut bytes = 0;
    hay.char_indices().find_map(|(i, c)| {
        bytes += c.to_lowercase().map(char::len_utf8).sum::<usize>();
        (bytes > pos).then_some(i)
    })
}

fn make_excerpt(text: &str, off: usize, len: usize) -> String {
    let mut s = off.saturating_sub(70).min(text.len());
    while s > 0 && !text.is_char_boundary(s) {
        s -= 1;
    }
    let mut e = off.saturating_add(len).saturating_add(70).min(text.len());
    while e < text.len() && !text.is_char_boundary(e) {
        e += 1;
    }
    let body = text[s..e].split_whitespace().collect::<Vec<_>>().join(" ");
    format!(
        "{}{body}{}",
        if s > 0 { "…" } else { "" },
        if e < text.len() { "…" } else { "" }
    )
}

fn slice_chars(s: &str, max: usize) -> &str {
    if s.len() <= max {
        s
    } else {
        s.char_indices().nth(max).map_or(s, |(i, _)| &s[..i])
    }
}
fn norm_mid(s: &str) -> String {
    s.trim()
        .trim_start_matches('<')
        .trim_end_matches('>')
        .trim()
        .to_ascii_lowercase()
}
fn push_unique(v: &mut Vec<&'static str>, x: &'static str) {
    if !v.contains(&x) {
        v.push(x);
    }
}

fn fold_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars().flat_map(char::to_lowercase) {
        match ch {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ā' | 'ą' => out.push('a'),
            'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' => out.push('e'),
            'í' | 'ì' | 'î' | 'ï' | 'ī' | 'ı' => out.push('i'),
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'ō' => out.push('o'),
            'ú' | 'ù' | 'û' | 'ü' | 'ū' | 'ů' => out.push('u'),
            'ç' | 'ć' | 'č' => out.push('c'),
            'ñ' | 'ń' | 'ň' => out.push('n'),
            'ý' | 'ÿ' => out.push('y'),
            'ž' | 'ź' | 'ż' => out.push('z'),
            'š' | 'ś' | 'ş' => out.push('s'),
            'ř' | 'ŕ' => out.push('r'),
            'ł' | 'ľ' => out.push('l'),
            'ď' | 'đ' => out.push('d'),
            'ť' | 'ţ' => out.push('t'),
            'ğ' => out.push('g'),
            'ß' => out.push_str("ss"),
            '\0' => out.push(' '),
            other => out.push(other),
        }
    }
    out
}

struct RawTok {
    text: String,
    quoted: bool,
    value_quoted: bool,
    excluded: bool,
}

fn tokenize(input: &str, strict: bool) -> Result<Vec<RawTok>, String> {
    let (mut out, mut cur) = (Vec::new(), String::new());
    let (mut in_q, mut esc, mut q_tok, mut value_quoted, mut excl) =
        (false, false, false, false, false);
    for ch in input.chars() {
        if esc {
            if strict && !matches!(ch, '"' | '\\') {
                return Err("invalid escape in search query".into());
            }
            cur.push(ch);
            esc = false;
        } else if ch == '\\' {
            esc = true;
        } else if ch == '"' {
            if !in_q {
                q_tok |= cur.is_empty() || cur == "-";
                value_quoted |= cur.ends_with(':');
            }
            in_q = !in_q;
        } else if ch.is_control() && (in_q || !ch.is_whitespace()) {
            if strict {
                return Err("control characters not allowed in search query".into());
            }
        } else if !in_q && matches!(ch, '(' | ')') {
            if strict {
                return Err(
                    "parentheses not supported; use space-separated AND terms and -exclusions"
                        .into(),
                );
            }
        } else if !in_q && ch.is_whitespace() {
            if q_tok && cur.is_empty() && strict {
                return Err("empty quoted term".into());
            }
            if !cur.is_empty() {
                out.push(RawTok {
                    text: std::mem::take(&mut cur),
                    quoted: q_tok,
                    value_quoted,
                    excluded: excl,
                });
            }
            (q_tok, value_quoted, excl) = (false, false, false);
        } else {
            if !in_q && cur.is_empty() && ch == '-' {
                excl = true;
            }
            cur.push(ch);
        }
    }
    if strict && (esc || in_q) {
        return Err("unclosed quote or trailing escape".into());
    }
    if !cur.is_empty() && cur != "-" {
        out.push(RawTok {
            text: cur,
            quoted: q_tok,
            value_quoted,
            excluded: excl,
        });
    } else if strict && (q_tok || excl) {
        return Err("empty search term".into());
    }
    Ok(out)
}

fn parse_token(tok: RawTok, strict: bool) -> Result<Term, String> {
    let neg = tok.excluded;
    let raw = if neg {
        tok.text.strip_prefix('-').unwrap_or(&tok.text)
    } else {
        &tok.text
    };
    if raw.trim().is_empty() {
        return Err("empty search term".into());
    }
    if strict
        && !tok.quoted
        && ["AND", "OR", "NOT"]
            .iter()
            .any(|op| raw.eq_ignore_ascii_case(op))
    {
        return Err(
            "AND/OR/NOT keywords not supported; use space-separated terms and -term".into(),
        );
    }
    if tok.quoted {
        return Ok(text_term(Field::Any, raw, true, neg));
    }
    if let Some((op, val)) = raw.split_once(':') {
        let v = val.trim();
        if v.is_empty() {
            return if strict {
                Err(format!("operator {op}: requires a value"))
            } else {
                Ok(text_term(Field::Any, raw, false, neg))
            };
        }
        let fallback = |e: String| {
            if strict {
                Err(e)
            } else {
                Ok(text_cond(Field::Any, raw, false))
            }
        };
        let cond = match op.to_ascii_lowercase().as_str() {
            "from" => text_cond(Field::From, v, tok.value_quoted),
            "to" => text_cond(Field::To, v, tok.value_quoted),
            "cc" => text_cond(Field::Cc, v, tok.value_quoted),
            "subject" => text_cond(Field::Subject, v, tok.value_quoted),
            "body" => text_cond(Field::Body, v, tok.value_quoted),
            "attachment" | "filename" | "file" => text_cond(Field::Attachment, v, tok.value_quoted),
            "id" | "message_id" | "msgid" => text_cond(Field::MessageId, v, true),
            "uid" => v
                .parse::<u32>()
                .map(Cond::Uid)
                .or_else(|_| fallback(format!("invalid uid {v:?}")))?,
            "date" => utc_day(v)
                .map(|s| Cond::Date {
                    start: Some(s),
                    end: Some(s + 86_400),
                    raw: format!("date:{v}"),
                })
                .or_else(fallback)?,
            "before" => utc_day(v)
                .map(|e| Cond::Date {
                    start: None,
                    end: Some(e),
                    raw: format!("before:{v}"),
                })
                .or_else(fallback)?,
            "after" => utc_day(v)
                .map(|d| Cond::Date {
                    start: Some(d + 86_400),
                    end: None,
                    raw: format!("after:{v}"),
                })
                .or_else(fallback)?,
            "unread" => parse_bool(v).map(Cond::Unread).or_else(fallback)?,
            "starred" => parse_bool(v).map(Cond::Starred).or_else(fallback)?,
            "attachments" => parse_bool(v).map(Cond::HasAttachment).or_else(fallback)?,
            "has"
                if v.eq_ignore_ascii_case("attachment")
                    || v.eq_ignore_ascii_case("attachments") =>
            {
                Cond::HasAttachment(true)
            }
            "is" if v.eq_ignore_ascii_case("unread") => Cond::Unread(true),
            "is" if v.eq_ignore_ascii_case("read") => Cond::Unread(false),
            "is" if v.eq_ignore_ascii_case("starred") => Cond::Starred(true),
            _ => {
                if strict
                    && !v.starts_with("//")
                    && !op
                        .chars()
                        .any(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
                {
                    return Err(format!("unknown search operator {op:?}"));
                }
                text_cond(Field::Any, raw, false)
            }
        };
        return Ok(Term { negated: neg, cond });
    }
    Ok(text_term(Field::Any, raw, false, neg))
}

fn text_term(field: Field, raw: &str, quoted: bool, negated: bool) -> Term {
    Term {
        negated,
        cond: text_cond(field, raw, quoted),
    }
}

fn text_cond(field: Field, raw: &str, quoted: bool) -> Cond {
    Cond::Text {
        exact_only: quoted || field == Field::MessageId || is_exact_identifier(raw),
        field,
        raw: raw.to_owned(),
        lower: raw.to_lowercase(),
        folded: fold_text(raw),
        quoted,
    }
}

fn utc_day(raw: &str) -> Result<i64, String> {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .ok()
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .map(|dt| dt.and_utc().timestamp())
        .ok_or_else(|| format!("invalid date {raw:?}; expected YYYY-MM-DD"))
}

fn parse_bool(raw: &str) -> Result<bool, String> {
    match raw.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => Ok(true),
        "false" | "0" | "no" => Ok(false),
        _ => Err(format!("invalid boolean {raw:?}; expected true or false")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc<'a>(body: BodySource<'a>, atts: &'a [String]) -> SearchDocument<'a> {
        SearchDocument {
            uid: 114,
            from_name: "Ada Café",
            from_addr: "ada@matari-audio.com",
            to: "support@matari-audio.com",
            cc: "",
            subject: "Korrelate activation key for INV-490",
            preview: "Receipt for INV-490",
            body,
            message_id: "<msg-114@matari-audio.com>",
            references: "<root@matari-audio.com>",
            attachment_names: atts,
            timestamp: 1_775_001_600,
            unread: true,
            starred: false,
            has_attachment: !atts.is_empty(),
            precomputed_sender: None,
            precomputed_haystack: None,
        }
    }

    #[test]
    fn address_and_identifier_boundaries_apply_to_desktop_and_mcp() {
        let mut d = doc(BodySource::Available("Ref INV-4900, INV-490."), &[]);
        d.from_name = "bob@example.org";
        d.to = r#""bob@example.org" <notbob@example.org>, Sue <sue@example.org>"#;
        d.precomputed_haystack = Some("notbob@example.org inv-4900");
        for (q, expected) in [
            ("from:bob@example.org", false),
            ("to:bob@example.org", false),
            ("bob@example.org", false),
            ("to:SUE@example.org", true),
            ("from:ada@matari-audio.co", false),
            ("msg-114@matari-audio.co", false),
            ("INV-49", false),
            ("body:INV-490", true),
            ("-INV-49", true),
            ("id:<root@matari-audio.com>", true),
            ("id:root", false),
            ("subject:\"Korrelatte\"", false),
            ("subject:\"activation key\"", true),
        ] {
            let query = ParsedQuery::parse_strict(q).unwrap();
            assert_eq!(
                matches_desktop(&ParsedQuery::parse_desktop(q), &d),
                expected,
                "{q}"
            );
            assert_eq!(
                matches!(
                    evaluate_document(&query, &d, TypoMode::Bounded),
                    EvalOutcome::Matched(_)
                ),
                expected,
                "{q}"
            );
        }
        d.has_attachment = true;
        let q = ParsedQuery::parse_strict("-attachment:private.pdf").unwrap();
        assert_eq!(
            evaluate_document(&q, &d, TypoMode::Off),
            EvalOutcome::Unknown
        );
    }

    #[test]
    fn exact_ids_typos_exclusions_encrypted_and_coverage() {
        let atts = vec!["invoice-april.pdf".to_owned()];
        let d = doc(
            BodySource::Available("My Korrelate activation failed on Linux. Report RPT-8831."),
            &atts,
        );

        let q_id =
            ParsedQuery::parse_strict("INV-490 uid:114 id:msg-114@matari-audio.com").unwrap();
        assert!(
            matches!(evaluate_document(&q_id, &d, TypoMode::Bounded), EvalOutcome::Matched(m) if m.tier == MatchTier::ExactId)
        );
        assert_eq!(
            evaluate_document(
                &ParsedQuery::parse_strict("INV-491").unwrap(),
                &d,
                TypoMode::Bounded
            ),
            EvalOutcome::NoMatch
        );

        let q_typo = ParsedQuery::parse_strict("Korrelatte activaton").unwrap();
        assert_eq!(
            evaluate_document(&q_typo, &d, TypoMode::Off),
            EvalOutcome::NoMatch
        );
        let EvalOutcome::Matched(ev) = evaluate_document(&q_typo, &d, TypoMode::Bounded) else {
            panic!("expected typo hit")
        };
        assert_eq!(ev.tier, MatchTier::Typo);
        assert!(
            ev.excerpt
                .as_deref()
                .is_some_and(|e| e.contains("Korrelate"))
        );

        assert!(matches!(
            evaluate_document(
                &ParsedQuery::parse_strict("activation -Korrelatte").unwrap(),
                &d,
                TypoMode::Bounded
            ),
            EvalOutcome::Matched(_)
        ));
        assert_eq!(
            evaluate_document(
                &ParsedQuery::parse_strict("activation -Korrelate").unwrap(),
                &d,
                TypoMode::Bounded
            ),
            EvalOutcome::NoMatch
        );
        assert!(matches!(
            evaluate_document(
                &ParsedQuery::parse_strict("from:cafe attachment:invoice-april.pdf").unwrap(),
                &d,
                TypoMode::Off
            ),
            EvalOutcome::Matched(_)
        ));

        let enc = doc(BodySource::Excluded, &[]);
        assert_eq!(
            evaluate_document(
                &ParsedQuery::parse_strict("body:secret").unwrap(),
                &enc,
                TypoMode::Bounded
            ),
            EvalOutcome::Unknown
        );
        assert_eq!(
            evaluate_document(
                &ParsedQuery::parse_strict("-body:secret").unwrap(),
                &enc,
                TypoMode::Bounded
            ),
            EvalOutcome::Unknown
        );

        let fp = query_fingerprint(&["q", "folder"]);
        assert_eq!(decode_cursor(&encode_cursor(fp, 200), fp).unwrap(), 200);
        assert!(decode_cursor(&encode_cursor(fp, 200), fp ^ 1).is_err());

        let mut cov = SearchCoverage {
            scope: SearchScope::Folder,
            complete: false,
            status: String::new(),
            warning: None,
            accounts_searched: vec!["support@matari-audio.com".into()],
            failures: Vec::new(),
            folders_searched: Vec::new(),
            folders_skipped: Vec::new(),
            body_search_enabled: true,
            bodies_checked: 0,
            bodies_missing: 5,
            encrypted_bodies_excluded: 1,
            deduplicated_copies: 0,
            allow_typos: false,
            exact_only_terms: Vec::new(),
        };
        cov.finalize(0);
        assert!(
            cov.warning
                .as_deref()
                .is_some_and(|w| w.starts_with("Incomplete search:"))
        );
    }
}
