//! Shared persisted review-drafts queue (`~/.config/megamail/agent-drafts.json`)
//! linking `megamail mcp` (AI agents) and the live MegaMail desktop composer.
//!
//! When an AI agent drafts an email or mass mail-merge campaign for the user to inspect,
//! it stages an [`AgentDraft`] here. The running MegaMail desktop window notices the
//! file mtime change immediately, shows an `Agent Drafts (N)` badge, and opens the
//! draft directly inside the rich Composer (with alignment, signature, attachments,
//! and Blitz live preview) so the user can review, tweak, and click Send.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{ErrorKind, Read as _};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::store::signatures::{ComposeFont, MassRecipient, TextAlign};

const FILE: &str = "agent-drafts.json";
const MAX_BYTES: u64 = 2 * 1024 * 1024;
const MAX_DRAFTS: usize = 50;

fn lock_queue(path: &Path) -> Result<File, String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("Cannot create review queue: {e}"))?;
    }
    // A lock on the JSON inode would stop protecting the queue after rename.
    let mut options = File::options();
    options.write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let lock = options
        .open(path.with_added_extension("lock"))
        .map_err(|e| format!("Cannot open review queue lock: {e}"))?;
    lock.lock()
        .map_err(|e| format!("Cannot lock review queue: {e}"))?;
    Ok(lock)
}

fn last_valid_snapshots() -> &'static Mutex<HashMap<PathBuf, Vec<AgentDraft>>> {
    static SNAPSHOTS: OnceLock<Mutex<HashMap<PathBuf, Vec<AgentDraft>>>> = OnceLock::new();
    SNAPSHOTS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cache_valid_snapshot(path: &Path, drafts: &[AgentDraft]) {
    if let Ok(mut map) = last_valid_snapshots().lock() {
        map.insert(path.to_path_buf(), drafts.to_vec());
    }
}

fn clear_valid_snapshot(path: &Path) {
    if let Ok(mut map) = last_valid_snapshots().lock() {
        map.remove(path);
    }
}

fn last_valid_snapshot(path: &Path) -> Option<Vec<AgentDraft>> {
    last_valid_snapshots()
        .lock()
        .ok()
        .and_then(|map| map.get(path).cloned())
}

/// Editor settings and immutable reply provenance retained when a draft is parked.
#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DraftContext {
    pub source: Option<super::MessageSource>,
    pub in_reply_to: Option<String>,
    pub references: String,
    pub reply_target: Option<String>,
    pub reply_warning: Option<String>,
    pub message_signature: Option<super::EmailSignature>,
    pub send_later: Option<super::SendLaterPreset>,
    pub remind_if_no_reply: bool,
    pub remind_at_ts: Option<i64>,
    pub pacing: super::mass_mail::MassPacing,
}

impl From<&super::ComposeDraft> for DraftContext {
    fn from(d: &super::ComposeDraft) -> Self {
        Self {
            source: d.source.clone(),
            in_reply_to: d.in_reply_to.clone(),
            references: d.references.clone(),
            reply_target: d.reply_target.clone(),
            reply_warning: d.reply_warning.clone(),
            message_signature: d.message_signature.clone(),
            send_later: d.send_later,
            remind_if_no_reply: d.remind_if_no_reply,
            remind_at_ts: d.remind_at_ts,
            pacing: d.pacing,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentDraft {
    pub context: DraftContext,
    pub id: String,
    /// Account email or label (optional; defaults to primary account).
    pub account: String,
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub body: String,
    pub align: TextAlign,
    pub font: ComposeFont,
    pub font_size_px: u16,
    pub text_color_hex: Option<String>,
    /// Missing/null uses the account default. The MCP value "none" disables it.
    pub signature_id: Option<String>,
    pub attachments: Vec<String>,
    /// Non-empty when staged as an individualized mass mail-merge campaign.
    pub mass_recipients: Vec<MassRecipient>,
    /// Optional agent explanation shown as a subtle banner above the composer.
    pub note: String,
    pub created_at: i64,
}

impl Default for AgentDraft {
    fn default() -> Self {
        Self {
            context: DraftContext::default(),
            id: String::new(),
            account: String::new(),
            to: String::new(),
            cc: String::new(),
            bcc: String::new(),
            subject: String::new(),
            body: String::new(),
            align: TextAlign::Left,
            font: ComposeFont::Sans,
            font_size_px: 15,
            text_color_hex: None,
            signature_id: None,
            attachments: Vec::new(),
            mass_recipients: Vec::new(),
            note: String::new(),
            created_at: 0,
        }
    }
}

impl AgentDraft {
    pub fn sender_id(&self, accounts: &[super::AccountSummary]) -> String {
        let key = self.account.trim();
        if key.is_empty() {
            return accounts.first().map(|a| a.id.clone()).unwrap_or_default();
        }
        // A saved stable ID must never turn into another account's display name.
        if accounts.iter().any(|a| a.id == key) || key.parse::<u32>().is_ok() {
            return key.to_owned();
        }
        let mut matches = accounts.iter().filter(|a| {
            a.email.eq_ignore_ascii_case(key)
                || (!key.contains('@') && a.label.eq_ignore_ascii_case(key))
        });
        match (matches.next(), matches.next()) {
            (Some(account), None) => account.id.clone(),
            _ => key.to_owned(), // Keep "Choose sender" and let validate_sender block delivery.
        }
    }

    pub fn signature_for(&self, default: impl FnOnce() -> Option<String>) -> Option<String> {
        match self.signature_id.as_deref() {
            None => default(),
            Some(id) if id.is_empty() || id.eq_ignore_ascii_case("none") => None,
            Some(id) => Some(id.to_owned()),
        }
    }

    pub fn staged_signature(
        requested: Option<&str>,
        resolved: Option<&super::EmailSignature>,
    ) -> Result<Option<String>, String> {
        match requested.map(str::trim) {
            None => Ok(None),
            Some(id) if id.is_empty() || id.eq_ignore_ascii_case("none") => Ok(Some("none".into())),
            Some(_) => resolved
                .map(|s| Some(s.id.clone()))
                .ok_or_else(|| "Unknown signature".into()),
        }
    }

    /// Project a lightweight navigation-rail summary without cloning multi-KB bodies or lists.
    #[must_use]
    pub fn summary(&self) -> AgentDraftSummary {
        AgentDraftSummary {
            id: self.id.clone(),
            to: self.to.clone(),
            subject: self.subject.clone(),
            account: self.account.clone(),
            note: self.note.clone(),
            updated_at: self.created_at,
            mass_recipient_count: self.mass_recipients.len(),
        }
    }
}

/// Lightweight cloneable projection of an [`AgentDraft`] for sidebar/nav rendering
/// without cloning multi-KB body, HTML, attachment paths, or mass recipient arrays.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentDraftSummary {
    pub id: String,
    pub to: String,
    pub subject: String,
    pub account: String,
    pub note: String,
    pub updated_at: i64,
    pub mass_recipient_count: usize,
}

/// Partial patch of editable [`AgentDraft`] fields for atomic write-back on composer
/// tab switch or close. Any `None` field leaves the existing draft value untouched.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentDraftFields {
    pub context: Option<DraftContext>,
    pub account: Option<String>,
    pub to: Option<String>,
    pub cc: Option<String>,
    pub bcc: Option<String>,
    pub subject: Option<String>,
    pub body: Option<String>,
    pub align: Option<TextAlign>,
    pub font: Option<ComposeFont>,
    pub font_size_px: Option<u16>,
    pub text_color_hex: Option<Option<String>>,
    pub signature_id: Option<Option<String>>,
    pub attachments: Option<Vec<String>>,
    pub mass_recipients: Option<Vec<MassRecipient>>,
    pub note: Option<String>,
}

impl AgentDraftFields {
    /// Apply all specified fields onto `draft` in place.
    pub fn apply_to(&self, draft: &mut AgentDraft) {
        if let Some(context) = &self.context {
            draft.context.clone_from(context);
        }
        if let Some(v) = &self.account {
            draft.account.clone_from(v);
        }
        if let Some(v) = &self.to {
            draft.to.clone_from(v);
        }
        if let Some(v) = &self.cc {
            draft.cc.clone_from(v);
        }
        if let Some(v) = &self.bcc {
            draft.bcc.clone_from(v);
        }
        if let Some(v) = &self.subject {
            draft.subject.clone_from(v);
        }
        if let Some(v) = &self.body {
            draft.body.clone_from(v);
        }
        if let Some(v) = self.align {
            draft.align = v;
        }
        if let Some(v) = self.font {
            draft.font = v;
        }
        if let Some(v) = self.font_size_px {
            draft.font_size_px = v;
        }
        if let Some(v) = &self.text_color_hex {
            draft.text_color_hex.clone_from(v);
        }
        if let Some(v) = &self.signature_id {
            draft.signature_id = Some(v.clone().unwrap_or_else(|| "none".into()));
        }
        if let Some(v) = &self.attachments {
            draft.attachments.clone_from(v);
        }
        if let Some(v) = &self.mass_recipients {
            draft.mass_recipients.clone_from(v);
        }
        if let Some(v) = &self.note {
            draft.note.clone_from(v);
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
enum QueueSource {
    #[default]
    New,
    Loaded(String),
    Cached,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AgentDraftStore {
    pub drafts: Vec<AgentDraft>,
    /// Original bytes for compare-and-save of a whole snapshot.
    #[serde(skip)]
    original: RefCell<QueueSource>,
    /// Live reloads must not move the baseline of an already open editor.
    #[serde(skip)]
    opened: HashMap<String, AgentDraft>,
}

impl AgentDraftStore {
    fn queue_path() -> Result<PathBuf, String> {
        megamail_core::config::config_base()
            .map(|base| base.join(FILE))
            .ok_or_else(|| "Private review queue directory unavailable".into())
    }

    pub fn file_path() -> PathBuf {
        Self::queue_path().unwrap_or_else(|err| {
            tracing::warn!("{err}");
            PathBuf::new()
        })
    }

    /// Cheap mtime fingerprint (nanoseconds since epoch) for live change detection.
    pub fn mtime_token() -> u128 {
        std::fs::metadata(Self::file_path())
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    }

    /// Load the agent draft queue, preserving the last valid snapshot on transient read or
    /// JSON parse failures (e.g., mid-write by an external tool/agent).
    pub fn load() -> Self {
        Self::load_from(&Self::file_path())
    }

    /// Fallible loader distinguishing a legitimately missing file (`Ok(empty)`) from a
    /// transient read or malformed JSON error (`Err`).
    pub fn try_load_from(path: &Path) -> Result<Self, String> {
        let file = match std::fs::File::open(path) {
            Ok(file) => file,
            Err(err) if err.kind() == ErrorKind::NotFound => {
                clear_valid_snapshot(path);
                return Ok(Self::default());
            }
            Err(err) => return Err(format!("Could not open agent drafts: {err}")),
        };
        let mut raw = String::new();
        file.take(MAX_BYTES + 1)
            .read_to_string(&mut raw)
            .map_err(|err| format!("Could not read agent drafts: {err}"))?;
        if raw.len() as u64 > MAX_BYTES {
            return Err("Review queue exceeds the 2 MiB limit. No drafts were changed.".into());
        }
        let mut parsed: Self = serde_json::from_str(&raw)
            .map_err(|err| format!("Could not parse agent drafts JSON: {err}"))?;
        parsed.validate_ids()?;
        *parsed.original.get_mut() = QueueSource::Loaded(raw);
        cache_valid_snapshot(path, &parsed.drafts);
        Ok(parsed)
    }

    /// Load from `path`, preserving the last valid `Vec<AgentDraft>` snapshot if `path`
    /// encounters a transient I/O or JSON parse error instead of wiping the queue.
    pub fn load_from(path: &Path) -> Self {
        match Self::try_load_from(path) {
            Ok(store) => store,
            Err(err) => {
                tracing::warn!(
                    path = %path.display(),
                    error = %err,
                    "Transient error reading agent drafts; preserving last valid snapshot"
                );
                Self {
                    drafts: last_valid_snapshot(path).unwrap_or_default(),
                    original: RefCell::new(QueueSource::Cached),
                    ..Self::default()
                }
            }
        }
    }

    /// Reload in place from the default `agent-drafts.json`, keeping existing `self.drafts`
    /// intact if a transient read or JSON parse error occurs. Returns `true` on clean load.
    pub fn reload(&mut self) -> bool {
        Self::queue_path().is_ok_and(|path| self.reload_from(&path))
    }

    /// Reload in place from `path`, keeping existing `self.drafts` intact on transient error.
    pub fn reload_from(&mut self, path: &Path) -> bool {
        match Self::try_load_from(path) {
            Ok(fresh) => {
                self.original = fresh.original;
                self.drafts = fresh.drafts;
                true
            }
            Err(err) => {
                tracing::warn!(
                    path = %path.display(),
                    error = %err,
                    "Transient error reloading agent drafts; preserving in-memory snapshot"
                );
                false
            }
        }
    }

    fn validate_ids(&self) -> Result<(), String> {
        let mut ids = HashSet::new();
        if self
            .drafts
            .iter()
            .any(|d| d.id.trim().is_empty() || !ids.insert(&d.id))
        {
            return Err("Review queue contains missing or duplicate draft IDs".into());
        }
        Ok(())
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&Self::queue_path()?)
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        let _lock = lock_queue(path)?;
        let mut latest = Self::try_load_from(path)?;
        if *self.original.borrow() == QueueSource::New {
            if latest.drafts.is_empty() {
                return self.commit(path);
            }
            // A fresh staging batch can only add new IDs, never replace another writer's draft.
            if self.drafts.iter().any(|d| latest.get(&d.id).is_some()) {
                return Err("Review draft ID already exists. Retry staging.".into());
            }
            latest.drafts.splice(..0, self.drafts.iter().cloned());
            return latest.commit(path);
        }
        if self.original != latest.original {
            return Err("Review queue changed. Reload before saving.".into());
        }
        self.commit(path)
    }

    /// Caller holds the sidecar lock from before the read until after the rename.
    fn commit(&self, path: &Path) -> Result<(), String> {
        self.validate_ids()?;
        if self.drafts.len() > MAX_DRAFTS {
            return Err(format!(
                "Review queue is full ({MAX_DRAFTS} drafts). Remove a draft first."
            ));
        }
        let body = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Could not encode agent drafts: {e}"))?;
        if body.len() as u64 > MAX_BYTES {
            return Err("Review queue exceeds 2 MiB. Shorten or remove a draft first.".into());
        }
        megamail_core::config::write_private_file(path, &body)
            .map_err(|e| format!("Could not save review queue: {e}"))?;
        *self.original.borrow_mut() = QueueSource::Loaded(body);
        cache_valid_snapshot(path, &self.drafts);
        Ok(())
    }

    pub fn stage(&mut self, draft: AgentDraft) {
        if let Some(existing) = self.drafts.iter_mut().find(|d| d.id == draft.id) {
            *existing = draft;
        } else {
            self.drafts.insert(0, draft);
        }
    }

    pub fn open_for_review(&mut self, id: &str) -> Option<AgentDraft> {
        let draft = self.get(id)?.clone();
        self.opened.insert(id.to_owned(), draft.clone());
        Some(draft)
    }

    #[cfg(test)]
    pub fn upsert_draft_to(&mut self, path: &Path, draft: AgentDraft) -> Result<(), String> {
        let _lock = lock_queue(path)?;
        let mut latest = Self::try_load_from(path)?;
        if latest.get(&draft.id) != self.get(&draft.id) {
            return Err("Review draft changed".into());
        }
        latest.stage(draft);
        latest.commit(path)?;
        self.drafts = latest.drafts;
        self.original = latest.original;
        Ok(())
    }

    pub fn update_draft_fields(
        &mut self,
        id: &str,
        fields: &AgentDraftFields,
    ) -> Result<bool, String> {
        self.update_draft_fields_to(&Self::queue_path()?, id, fields)
    }

    pub fn update_draft_fields_to(
        &mut self,
        path: &Path,
        id: &str,
        fields: &AgentDraftFields,
    ) -> Result<bool, String> {
        self.edit_to(path, id, Some(fields))
    }

    pub fn remove_saved(&mut self, id: &str) -> Result<bool, String> {
        self.edit_to(&Self::queue_path()?, id, None)
    }

    fn edit_to(
        &mut self,
        path: &Path,
        id: &str,
        fields: Option<&AgentDraftFields>,
    ) -> Result<bool, String> {
        let _lock = lock_queue(path)?;
        let mut latest = Self::try_load_from(path)?;
        let Some(existing) = latest.drafts.iter_mut().find(|d| d.id == id) else {
            return Ok(false);
        };
        if self.opened.get(id).or_else(|| self.get(id)) != Some(&*existing) {
            return Err(
                "Review draft changed elsewhere. Reopen it before editing or discarding.".into(),
            );
        }
        if let Some(fields) = fields {
            fields.apply_to(existing);
        } else {
            latest.remove(id);
        }
        latest.commit(path)?;
        if let Some(saved) = latest.get(id) {
            self.opened.insert(id.to_owned(), saved.clone());
        } else {
            self.opened.remove(id);
        }
        self.drafts = latest.drafts;
        self.original = latest.original;
        Ok(true)
    }

    /// Borrow-based lightweight summary iterator for sidebar / nav-rail rendering.
    pub fn iter_summaries(&self) -> impl Iterator<Item = AgentDraftSummary> + '_ {
        self.drafts.iter().map(AgentDraft::summary)
    }

    /// Collect lightweight [`AgentDraftSummary`] entries without cloning draft bodies.
    #[must_use]
    pub fn summaries(&self) -> Vec<AgentDraftSummary> {
        self.iter_summaries().collect()
    }

    pub fn remove(&mut self, id: &str) -> bool {
        self.opened.remove(id);
        let before = self.drafts.len();
        self.drafts.retain(|d| d.id != id);
        self.drafts.len() != before
    }

    pub fn get(&self, id: &str) -> Option<&AgentDraft> {
        self.drafts.iter().find(|d| d.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

    fn unique_test_dir(tag: &str) -> PathBuf {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "megamail_agent_drafts_{tag}_{}_{seq}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    fn draft(id: &str) -> AgentDraft {
        AgentDraft {
            id: id.into(),
            ..Default::default()
        }
    }

    #[test]
    fn concurrent_staging_preserves_all_new_ids_and_rejects_collisions() {
        let dir = unique_test_dir("concurrent");
        let path = dir.join(FILE);
        // Removing the last draft leaves a valid, empty queue on disk.
        AgentDraftStore::default().save_to(&path).unwrap();
        let start = std::sync::Barrier::new(4);
        std::thread::scope(|scope| {
            for id in ["a", "b", "c", "d"] {
                let (path, start) = (&path, &start);
                scope.spawn(move || {
                    let mut batch = AgentDraftStore::default();
                    batch.stage(draft(id));
                    start.wait();
                    batch.save_to(path).unwrap();
                });
            }
        });
        let mut collision = AgentDraftStore::default();
        collision.stage(AgentDraft {
            body: "replacement".into(),
            ..draft("a")
        });
        assert!(collision.save_to(&path).is_err());
        let saved = AgentDraftStore::try_load_from(&path).unwrap();
        assert_eq!(saved.drafts.len(), 4);
        assert_eq!(saved.get("a"), Some(&draft("a")));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn capacity_and_byte_limits_never_evict_or_commit_unreadable_drafts() {
        let dir = unique_test_dir("limits");
        let path = dir.join(FILE);
        let mut queue = AgentDraftStore::default();
        for n in 0..MAX_DRAFTS {
            queue.stage(draft(&n.to_string()));
        }
        queue.save_to(&path).unwrap();
        let saved = std::fs::read(&path).unwrap();
        let mut extra = AgentDraftStore::default();
        extra.stage(draft("extra"));
        assert!(extra.save_to(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), saved);
        let large = AgentDraftFields {
            body: Some("x".repeat(MAX_BYTES as usize)),
            ..Default::default()
        };
        assert!(queue.update_draft_fields_to(&path, "0", &large).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), saved);
        assert_eq!(queue.get("0"), Some(&draft("0")));
        let mut oversized = saved;
        oversized.resize(MAX_BYTES as usize + 1, b' ');
        std::fs::write(&path, &oversized).unwrap();
        assert!(AgentDraftStore::try_load_from(&path).is_err());
        assert!(queue.edit_to(&path, "0", None).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), oversized);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn live_reload_does_not_authorize_stale_edits_or_deletion() {
        let dir = unique_test_dir("conflict");
        let path = dir.join(FILE);
        let mut editor = AgentDraftStore::default();
        editor.stage(draft("one"));
        editor.save_to(&path).unwrap();
        editor.open_for_review("one").unwrap();
        let mut other = AgentDraftStore::try_load_from(&path).unwrap();
        other.drafts[0].body = "newer".into();
        other.save_to(&path).unwrap();
        assert!(editor.save_to(&path).is_err());
        assert!(editor.reload_from(&path));
        let patch = AgentDraftFields {
            body: Some("stale".into()),
            ..Default::default()
        };
        assert!(editor.update_draft_fields_to(&path, "one", &patch).is_err());
        assert!(editor.edit_to(&path, "one", None).is_err());
        assert_eq!(
            AgentDraftStore::try_load_from(&path).unwrap().drafts,
            other.drafts
        );
        editor.open_for_review("one").unwrap();
        other.stage(draft("sibling"));
        other.save_to(&path).unwrap();
        assert!(editor.edit_to(&path, "one", None).unwrap());
        assert_eq!(
            AgentDraftStore::try_load_from(&path).unwrap().drafts,
            [draft("sibling")]
        );
        std::fs::remove_file(&path).unwrap();
        assert!(
            !editor
                .update_draft_fields_to(&path, "sibling", &patch)
                .unwrap()
        );
        assert!(!path.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unavailable_or_ambiguous_senders_never_select_another_account() {
        let account = |id: &str, label: &str| crate::store::AccountSummary {
            id: id.into(),
            label: label.into(),
            email: format!("{id}@example.org"),
            aliases: vec![],
            unread: 0,
            connected: true,
            syncing: false,
        };
        let accounts = [
            account("1", "2"),
            account("3", "Team"),
            account("4", "Team"),
        ];
        let sender = |key: &str| {
            AgentDraft {
                account: key.into(),
                ..draft("one")
            }
            .sender_id(&accounts)
        };
        assert_eq!(sender(""), "1");
        assert_eq!(sender("3@EXAMPLE.ORG"), "3");
        assert_eq!(sender("2"), "2");
        assert_eq!(sender("missing@example.org"), "missing@example.org");
        assert_eq!(sender("Team"), "Team");
    }

    #[test]
    fn default_and_explicit_no_signature_survive_review_roundtrip() {
        let default = || Some("account-default".to_owned());
        let mut ad = draft("one");
        ad.signature_id = AgentDraft::staged_signature(None, None).unwrap();
        assert_eq!(ad.signature_for(default), default());
        ad.signature_id = AgentDraft::staged_signature(Some(" None "), None).unwrap();
        assert_eq!(ad.signature_for(default), None);
        ad.signature_id = Some("named".into());
        assert_eq!(ad.signature_for(default).as_deref(), Some("named"));
        AgentDraftFields {
            signature_id: Some(None),
            ..Default::default()
        }
        .apply_to(&mut ad);
        let reopened: AgentDraft =
            serde_json::from_slice(&serde_json::to_vec(&ad).unwrap()).unwrap();
        assert_eq!(reopened.signature_for(default), None);
        assert!(AgentDraft::staged_signature(Some("missing"), None).is_err());
    }

    #[test]
    fn agent_draft_store_roundtrip_and_remove() {
        let dir = unique_test_dir("roundtrip");
        let path = dir.join("drafts.json");
        let mut store = AgentDraftStore::default();
        store.stage(AgentDraft {
            id: "ad-1".into(),
            account: "daniel@matari-audio.com".into(),
            to: "alice@example.com".into(),
            subject: "Release Schedule".into(),
            body: "Hi Alice,\n\n[btn: Listen Now](https://example.com)".into(),
            align: TextAlign::Center,
            font: ComposeFont::Serif,
            font_size_px: 15,
            signature_id: Some("sig-accent".into()),
            note: "Drafted follow-up per user request".into(),
            ..Default::default()
        });
        store.save_to(&path).unwrap();

        let reloaded = AgentDraftStore::load_from(&path);
        assert_eq!(reloaded.drafts.len(), 1);
        assert_eq!(reloaded.drafts[0].align, TextAlign::Center);
        assert_eq!(reloaded.drafts[0].font, ComposeFont::Serif);

        let mut store2 = reloaded;
        assert!(store2.remove("ad-1"));
        assert!(store2.drafts.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn transient_malformed_json_preserves_last_valid_snapshot() {
        let dir = unique_test_dir("resilient");
        let path = dir.join("agent-drafts.json");

        let mut store = AgentDraftStore::default();
        store.stage(AgentDraft {
            id: "ad-keep".into(),
            account: "daniel@matari-audio.com".into(),
            to: "bob@example.com".into(),
            subject: "Important Launch Note".into(),
            body: "Full draft body".into(),
            created_at: 1_700_000_123,
            ..Default::default()
        });
        store.save_to(&path).unwrap();

        // Simulate a mid-write truncated / malformed file on disk.
        std::fs::write(&path, r#"{"drafts": [{"id": "ad-keep", "subject": "#).unwrap();

        // Static `load_from` must preserve the last valid snapshot rather than wiping to empty.
        let loaded = AgentDraftStore::load_from(&path);
        assert_eq!(loaded.drafts.len(), 1);
        assert_eq!(loaded.drafts[0].id, "ad-keep");
        assert_eq!(loaded.drafts[0].subject, "Important Launch Note");

        // Instance `reload_from` must return false and preserve in-memory drafts.
        assert!(!store.reload_from(&path));
        assert_eq!(store.drafts.len(), 1);
        assert_eq!(store.drafts[0].id, "ad-keep");
        let broken = std::fs::read(&path).unwrap();
        assert!(store.save_to(&path).is_err());
        assert!(store.edit_to(&path, "ad-keep", None).is_err());
        assert!(
            store
                .update_draft_fields_to(&path, "ad-keep", &AgentDraftFields::default())
                .is_err()
        );
        assert_eq!(std::fs::read(&path).unwrap(), broken);

        // Once valid JSON is restored, reload succeeds and picks up new data.
        let mut recovered = AgentDraftStore::default();
        recovered.stage(AgentDraft {
            id: "ad-fresh".into(),
            subject: "Recovered".into(),
            ..Default::default()
        });
        std::fs::write(&path, serde_json::to_vec(&recovered).unwrap()).unwrap();
        assert!(store.reload_from(&path));
        assert_eq!(store.drafts.len(), 1);
        assert_eq!(store.drafts[0].id, "ad-fresh");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_update_and_upsert_preserve_sibling_drafts() {
        let dir = unique_test_dir("atomic");
        let path = dir.join("agent-drafts.json");

        let mut writer_a = AgentDraftStore::default();
        writer_a.stage(AgentDraft {
            id: "ad-1".into(),
            to: "one@example.com".into(),
            subject: "Original Subject".into(),
            body: "Original Body".into(),
            ..Default::default()
        });
        writer_a.save_to(&path).unwrap();

        // External agent concurrently stages sibling `ad-2` directly onto disk.
        let mut external = AgentDraftStore::load_from(&path);
        external.stage(AgentDraft {
            id: "ad-2".into(),
            to: "two@example.com".into(),
            subject: "Sibling Draft".into(),
            body: "Keep me intact".into(),
            ..Default::default()
        });
        external.save_to(&path).unwrap();

        // Desktop composer (`writer_a`, which only knew about `ad-1`) updates `ad-1` fields.
        let updated = writer_a
            .update_draft_fields_to(
                &path,
                "ad-1",
                &AgentDraftFields {
                    subject: Some("Edited Subject".into()),
                    body: Some("Edited Body".into()),
                    signature_id: Some(Some("sig-matari".into())),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(updated);

        // Reload from disk: `ad-1` has edited fields AND sibling `ad-2` was not clobbered.
        let on_disk = AgentDraftStore::load_from(&path);
        assert_eq!(on_disk.drafts.len(), 2);
        let d1 = on_disk.get("ad-1").expect("ad-1 present");
        assert_eq!(d1.subject, "Edited Subject");
        assert_eq!(d1.body, "Edited Body");
        assert_eq!(d1.to, "one@example.com");
        assert_eq!(d1.signature_id.as_deref(), Some("sig-matari"));
        let d2 = on_disk.get("ad-2").expect("sibling ad-2 preserved");
        assert_eq!(d2.subject, "Sibling Draft");
        assert_eq!(d2.body, "Keep me intact");

        // Updating a non-existent ID returns Ok(false) without altering disk.
        assert!(
            !writer_a
                .update_draft_fields_to(&path, "ad-missing", &AgentDraftFields::default())
                .unwrap()
        );

        // `upsert_draft_to` inserts a third draft while keeping both existing siblings.
        writer_a
            .upsert_draft_to(
                &path,
                AgentDraft {
                    id: "ad-3".into(),
                    subject: "Third".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        let final_disk = AgentDraftStore::load_from(&path);
        assert_eq!(final_disk.drafts.len(), 3);
        assert!(final_disk.get("ad-1").is_some());
        assert!(final_disk.get("ad-2").is_some());
        assert!(final_disk.get("ad-3").is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn summary_projection_copies_lightweight_metadata() {
        let mut store = AgentDraftStore::default();
        store.stage(AgentDraft {
            id: "ad-sum".into(),
            account: "daniel@matari-audio.com".into(),
            to: "press@example.com".into(),
            subject: "KONTRA Launch".into(),
            body: "x".repeat(64 * 1024),
            note: "Ready for review".into(),
            created_at: 1_735_000_000,
            mass_recipients: vec![
                MassRecipient {
                    email: "a@example.com".into(),
                    name: "Alice".into(),
                    ..Default::default()
                },
                MassRecipient {
                    email: "b@example.com".into(),
                    name: "Bob".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        });

        let summaries = store.summaries();
        assert_eq!(summaries.len(), 1);
        assert_eq!(
            summaries[0],
            AgentDraftSummary {
                id: "ad-sum".into(),
                to: "press@example.com".into(),
                subject: "KONTRA Launch".into(),
                account: "daniel@matari-audio.com".into(),
                note: "Ready for review".into(),
                updated_at: 1_735_000_000,
                mass_recipient_count: 2,
            }
        );
    }
}
