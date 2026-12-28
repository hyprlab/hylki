//! Shared persisted review-drafts queue (`~/.config/megamail/agent-drafts.json`)
//! linking `megamail mcp` (AI agents) and the live MegaMail desktop composer.
//!
//! When an AI agent drafts an email or mass mail-merge campaign for the user to inspect,
//! it stages an [`AgentDraft`] here. The running MegaMail desktop window notices the
//! file mtime change immediately, shows an `Agent Drafts (N)` badge, and opens the
//! draft directly inside the rich Composer (with alignment, signature, attachments,
//! and Blitz live preview) so the user can review, tweak, and click Send.

use std::collections::HashMap;
use std::io::{ErrorKind, Read as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::store::signatures::{ComposeFont, MassRecipient, TextAlign};

const FILE: &str = "agent-drafts.json";
const MAX_BYTES: u64 = 2 * 1024 * 1024;
const MAX_DRAFTS: usize = 50;

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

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

fn atomic_temp_path(path: &Path) -> PathBuf {
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("agent-drafts.json");
    let tmp_name = format!(".{file_name}.{pid}.{seq}.tmp");
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(tmp_name),
        _ => PathBuf::from(tmp_name),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentDraft {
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
            draft.signature_id.clone_from(v);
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

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentDraftStore {
    pub drafts: Vec<AgentDraft>,
}

impl AgentDraftStore {
    pub fn file_path() -> std::path::PathBuf {
        megamail_core::config::config_base()
            .unwrap_or_else(|| std::env::temp_dir().join("megamail"))
            .join(FILE)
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
        file.take(MAX_BYTES)
            .read_to_string(&mut raw)
            .map_err(|err| format!("Could not read agent drafts: {err}"))?;
        let parsed: Self = serde_json::from_str(&raw)
            .map_err(|err| format!("Could not parse agent drafts JSON: {err}"))?;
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
                }
            }
        }
    }

    /// Reload in place from the default `agent-drafts.json`, keeping existing `self.drafts`
    /// intact if a transient read or JSON parse error occurs. Returns `true` on clean load.
    pub fn reload(&mut self) -> bool {
        self.reload_from(&Self::file_path())
    }

    /// Reload in place from `path`, keeping existing `self.drafts` intact on transient error.
    pub fn reload_from(&mut self, path: &Path) -> bool {
        match Self::try_load_from(path) {
            Ok(fresh) => {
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

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&Self::file_path())
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }
        let body = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Could not encode agent drafts: {e}"))?;
        let tmp = atomic_temp_path(path);
        if let Err(e) = std::fs::write(&tmp, body) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("Could not write agent drafts: {e}"));
        }
        if let Err(e) = std::fs::rename(&tmp, path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("Could not commit agent drafts: {e}"));
        }
        cache_valid_snapshot(path, &self.drafts);
        Ok(())
    }

    pub fn stage(&mut self, draft: AgentDraft) {
        if let Some(existing) = self.drafts.iter_mut().find(|d| d.id == draft.id) {
            *existing = draft;
        } else {
            self.drafts.insert(0, draft);
        }
        if self.drafts.len() > MAX_DRAFTS {
            self.drafts.truncate(MAX_DRAFTS);
        }
    }

    /// Atomically upsert `draft` into `path` (temp file + rename) without clobbering sibling
    /// drafts already persisted on disk.
    #[cfg(test)]
    pub fn upsert_draft_to(&mut self, path: &Path, draft: AgentDraft) -> Result<(), String> {
        let mut base = if path.exists() {
            Self::try_load_from(path).unwrap_or_else(|_| self.clone())
        } else {
            self.clone()
        };
        base.stage(draft);
        base.save_to(path)?;
        self.drafts = base.drafts;
        Ok(())
    }

    /// Atomically persist edited fields for draft `id` into the default `agent-drafts.json`.
    /// Returns `Ok(true)` if the draft existed and was updated, `Ok(false)` if not found.
    pub fn update_draft_fields(
        &mut self,
        id: &str,
        fields: &AgentDraftFields,
    ) -> Result<bool, String> {
        self.update_draft_fields_to(&Self::file_path(), id, fields)
    }

    /// Atomically persist edited fields for draft `id` into `path` (temp file + rename)
    /// without clobbering sibling drafts already persisted on disk.
    pub fn update_draft_fields_to(
        &mut self,
        path: &Path,
        id: &str,
        fields: &AgentDraftFields,
    ) -> Result<bool, String> {
        let mut base = if path.exists() {
            Self::try_load_from(path).unwrap_or_else(|_| self.clone())
        } else {
            self.clone()
        };
        let Some(existing) = base.drafts.iter_mut().find(|d| d.id == id) else {
            return Ok(false);
        };
        fields.apply_to(existing);
        base.save_to(path)?;
        self.drafts = base.drafts;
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

    fn unique_test_dir(tag: &str) -> PathBuf {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "megamail_agent_drafts_{tag}_{}_{seq}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        dir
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

        // Once valid JSON is restored, reload succeeds and picks up new data.
        let mut recovered = AgentDraftStore::default();
        recovered.stage(AgentDraft {
            id: "ad-fresh".into(),
            subject: "Recovered".into(),
            ..Default::default()
        });
        recovered.save_to(&path).unwrap();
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
