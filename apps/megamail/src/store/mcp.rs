//! `megamail mcp`: a Model Context Protocol server over stdio (2025-06-18).
//!
//! Reads MegaMail's configured accounts directly through `megamail_core` with
//! zero Thunderbird dependencies. Logs go to stderr only; stdout carries
//! newline-delimited JSON-RPC 2.0 responses.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{BufRead, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use megamail_core::cache::Cache;
use megamail_core::config::{self, AccountConfig};
use megamail_core::models::{
    DraftOrigin, Folder, FolderKind, Message, SenderCheck, SenderTrust, preview_is_encrypted,
};
use megamail_core::worker::{self, MailRequest, OutgoingMessage, SendOutcome, WorkerEvent};
use serde_json::{Value, json};

use crate::store::agent_drafts::{AgentDraft, AgentDraftStore};
use crate::store::mass_mail::{
    MassRecipient, lint_campaign, parse_recipients_detailed, render_template, valid_email,
};
use crate::store::rules::RuleStore;
use crate::store::search::{
    BodySource, EvalOutcome, FolderCoverage, MatchTier, MessageLocation, ParsedQuery, ScopeFailure,
    SearchCoverage, SearchDocument, SearchScope, TypoMode, decode_cursor, dedupe_key,
    encode_cursor, evaluate_document, query_fingerprint,
};
use crate::store::signatures::{
    ComposeFont, EmailSignature, QuickSnippet, RichComposeOptions, SignatureStore, SnippetStore,
    TextAlign, apply_merge_vars, compose_body_to_plain, compose_rich_to_html,
    parse_mass_recipients,
};
use crate::store::triage::{readable_text, unix_now};

const PROTOCOL_VERSION: &str = "2025-06-18";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(45);
const OP_TIMEOUT: Duration = Duration::from_secs(60);
const SYNC_GRACE: Duration = Duration::from_secs(12);
const BODY_LIMIT: usize = 60_000;

type WorkerTx = tokio::sync::mpsc::UnboundedSender<MailRequest>;

struct Mailbox {
    id: u32,
    config: AccountConfig,
    tx: Option<WorkerTx>,
    rx: Option<Receiver<WorkerEvent>>,
    folders: Vec<Folder>,
    messages: HashMap<(String, u32), Message>,
    last_error: Option<String>,
}

impl Mailbox {
    fn label(&self) -> String {
        format!("{} <{}>", self.config.name, self.config.email)
    }

    fn connect(&mut self) -> Result<(), String> {
        if self.tx.is_some() && !self.folders.is_empty() {
            return Ok(());
        }
        if self.tx.is_none() {
            let (event_tx, event_rx) = channel();
            let tx = worker::spawn(self.id, Some(self.config.clone()), move |event| {
                let _ = event_tx.send(event);
            });
            self.tx = Some(tx);
            self.rx = Some(event_rx);
        }
        self.wait(CONNECT_TIMEOUT, |_, mb| {
            (!mb.folders.is_empty()).then_some(())
        })
        .map_err(|e| format!("{}: could not load folders ({e})", self.config.email))
    }

    fn send(&self, request: MailRequest) -> Result<(), String> {
        self.tx
            .as_ref()
            .ok_or("account is not connected")?
            .send(request)
            .map_err(|_| "the mail worker stopped".to_owned())
    }

    fn wait<T>(
        &mut self,
        timeout: Duration,
        mut pick: impl FnMut(&WorkerEvent, &Mailbox) -> Option<T>,
    ) -> Result<T, String> {
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(self
                    .last_error
                    .clone()
                    .unwrap_or_else(|| "timed out waiting for the mail server".into()));
            }
            let event = match self.rx.as_ref().ok_or("not connected")?.recv_timeout(left) {
                Ok(event) => event,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return Err("the mail worker stopped".into()),
            };
            self.observe(&event);
            if let Some(value) = pick(&event, self) {
                return Ok(value);
            }
        }
    }

    fn observe(&mut self, event: &WorkerEvent) {
        match event {
            WorkerEvent::Folders(folders) if !folders.is_empty() => self.folders = folders.clone(),
            WorkerEvent::MailboxEpochChanged { path, .. } => {
                self.messages.retain(|(p, _), _| p != path);
            }
            WorkerEvent::Gone { path, uid, .. } => {
                self.messages.remove(&(path.clone(), *uid));
            }
            WorkerEvent::Messages { messages, .. }
            | WorkerEvent::MessagesAppend { messages, .. } => {
                for m in messages {
                    if let Some(path) = self.folder_path(m.folder_id) {
                        self.messages.insert((path, m.uid), m.clone());
                    }
                }
            }
            WorkerEvent::Error { text, .. } => {
                tracing::warn!(account = %self.config.email, "{text}");
                self.last_error = Some(text.clone());
            }
            _ => {}
        }
    }

    fn folder_path(&self, id: u32) -> Option<String> {
        self.folders
            .iter()
            .find(|f| f.id == id)
            .map(|f| f.path.clone())
    }

    fn folder(&self, name: &str) -> Result<Folder, String> {
        let lower = name.to_lowercase();
        let by_kind = match lower.as_str() {
            "inbox" => Some(FolderKind::Inbox),
            "sent" => Some(FolderKind::Sent),
            "drafts" | "draft" => Some(FolderKind::Drafts),
            "archive" | "all mail" => Some(FolderKind::Archive),
            "trash" | "deleted" | "bin" => Some(FolderKind::Trash),
            "spam" | "junk" => Some(FolderKind::Junk),
            "starred" => Some(FolderKind::Starred),
            _ => None,
        };
        self.folders
            .iter()
            .find(|f| f.path == name)
            .or_else(|| by_kind.and_then(|k| self.folders.iter().find(|f| f.kind == k)))
            .or_else(|| {
                self.folders
                    .iter()
                    .find(|f| f.name.to_lowercase() == lower || f.path.to_lowercase() == lower)
            })
            .cloned()
            .ok_or_else(|| format!("no folder named {name:?} in {}", self.config.email))
    }

    fn kind(&self, kind: FolderKind) -> Option<Folder> {
        self.folders.iter().find(|f| f.kind == kind).cloned()
    }

    fn list(&mut self, folder: &Folder) -> Result<Vec<Message>, String> {
        self.connect()?;
        self.last_error = None;
        self.send(MailRequest::LoadMessages {
            folder_id: folder.id,
            path: folder.path.clone(),
        })?;
        let id = folder.id;
        let first = self.wait(OP_TIMEOUT, |e, _| match e {
            WorkerEvent::Messages {
                folder_id,
                messages,
            } if *folder_id == id => Some(messages.clone()),
            _ => None,
        })?;
        let mut got = Some(first);
        let _ = self.wait(SYNC_GRACE, |e, _| match e {
            WorkerEvent::FolderSynced { folder_id } if *folder_id == id => Some(()),
            WorkerEvent::Messages {
                folder_id,
                messages,
            } if *folder_id == id => {
                got.replace(messages.clone());
                None
            }
            _ => None,
        });
        let mut list = got.unwrap_or_default();
        list.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        Ok(list)
    }

    fn message(&mut self, folder: &Folder, uid: u32) -> Result<Message, String> {
        if let Some(m) = self.messages.get(&(folder.path.clone(), uid)) {
            return Ok(m.clone());
        }
        self.list(folder)?;
        self.messages
            .get(&(folder.path.clone(), uid))
            .cloned()
            .ok_or_else(|| format!("no message with uid {uid} in {}", folder.path))
    }

    fn body(&mut self, folder: &Folder, uid: u32) -> Result<(Message, String), String> {
        let message = self.message(folder, uid)?;
        let mid = message.id;
        self.send(MailRequest::LoadBody {
            message_id: mid,
            path: folder.path.clone(),
            uid,
        })?;
        let body = self.wait(OP_TIMEOUT, |e, _| body_response(e, &folder.path, mid, uid))??;
        let current = self.messages.get(&(folder.path.clone(), uid));
        if !current.is_some_and(|m| m.id == mid && m.message_id == message.message_id) {
            return Err("Message changed during fetch. Refresh before replying.".into());
        }
        Ok((message, readable_text(&body)))
    }

    fn mutate(&mut self, request: MailRequest, path: &str, uids: Vec<u32>) -> Result<(), String> {
        self.connect()?;
        self.last_error = None;
        self.send(request)?;
        self.send(MailRequest::Settle {
            path: path.to_owned(),
            uids,
        })?;
        let p = path.to_owned();
        self.wait(OP_TIMEOUT, |e, _| {
            matches!(e, WorkerEvent::MovesSettled { path, .. } if *path == p).then_some(())
        })?;
        match self.last_error.take() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn send_mail(&mut self, message: OutgoingMessage) -> Result<&'static str, String> {
        self.send_mail_outcome(message).map(|d| d.status_text())
    }

    fn send_mail_outcome(&mut self, mut message: OutgoingMessage) -> Result<SendDelivery, String> {
        self.connect()?;
        self.last_error = None;
        message.from_account_id = self.id;
        let request_id = next_request_id();
        let sent_path = self.kind(FolderKind::Sent).map(|f| f.path);
        self.send(MailRequest::Send {
            message: Box::new(message),
            sent_path,
            request_id: Some(request_id),
        })?;
        match self.wait(OP_TIMEOUT * 2, |e, _| match e {
            WorkerEvent::SendFinished {
                request_id: r,
                outcome,
            } if *r == request_id => Some(match outcome {
                SendOutcome::Sent => Ok(SendDelivery::ConfirmedSent),
                SendOutcome::Queued => Ok(SendDelivery::QueuedOutbox),
                SendOutcome::Failed => Err(()),
            }),
            WorkerEvent::SendUnknown {
                request_id: r,
                reason,
            } if *r == request_id => Some(Ok(SendDelivery::UnconfirmedUnknown(reason.clone()))),
            _ => None,
        }) {
            Ok(Ok(outcome)) => Ok(outcome),
            Ok(Err(())) => Err(self
                .last_error
                .clone()
                .unwrap_or_else(|| "send failed".into())),
            Err(err) if self.last_error.is_none() => Ok(SendDelivery::UnconfirmedUnknown(err)),
            Err(err) => Err(err),
        }
    }

    fn save_draft(&mut self, mut message: OutgoingMessage) -> Result<(), String> {
        self.connect()?;
        self.last_error = None;
        message.from_account_id = self.id;
        let drafts = self
            .kind(FolderKind::Drafts)
            .ok_or("this account has no Drafts folder")?;
        self.send(MailRequest::SaveDraft {
            message: Box::new(message),
            folder_id: drafts.id,
            path: drafts.path,
            autosave: None,
            template: false,
        })?;
        self.wait(OP_TIMEOUT, |e, mb| match e {
            WorkerEvent::DraftSaved { .. } => Some(Ok(())),
            WorkerEvent::Error { .. } => Some(Err(mb.last_error.clone().unwrap_or_default())),
            _ => None,
        })?
    }
}

fn body_response(
    e: &WorkerEvent,
    folder: &str,
    id: u32,
    uid: u32,
) -> Option<Result<String, String>> {
    match e {
        WorkerEvent::Body {
            message_id,
            path,
            body,
        } if path == folder && *message_id == id => Some(Ok(body.clone())),
        WorkerEvent::Gone {
            message_id,
            path,
            uid: gone,
        } if path == folder && *message_id == id && *gone == uid => {
            Some(Err("Message is gone from the server.".into()))
        }
        WorkerEvent::MailboxEpochChanged { path, .. } if path == folder => {
            Some(Err("Mailbox changed. Refresh before replying.".into()))
        }
        _ => None,
    }
}

fn next_request_id() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    0x4d43_5000_0000_0000 | NEXT.fetch_add(1, Ordering::Relaxed)
}

fn blank_message() -> OutgoingMessage {
    OutgoingMessage {
        client_message_id: None,
        from_account_id: 0,
        from_alias: None,
        to: String::new(),
        cc: String::new(),
        bcc: String::new(),
        reply_to: String::new(),
        subject: String::new(),
        body: String::new(),
        html: String::new(),
        attachments: Vec::new(),
        in_reply_to: String::new(),
        references: String::new(),
        draft_origin: None,
        outbox_origin: None,
        sign: false,
        encrypt: false,
        send_at: None,
        calendar: None,
    }
}

#[cfg(test)]
fn html_to_text(body: &str) -> String {
    truncate(readable_text(body))
}

fn truncate(mut text: String) -> String {
    if text.len() > BODY_LIMIT {
        let mut cut = BODY_LIMIT;
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        text.truncate(cut);
        text.push_str("\n…[truncated]");
    }
    text
}

fn summary(account: &Mailbox, folder: &str, m: &Message) -> Value {
    json!({
        "account": account.config.email,
        "folder": folder,
        "uid": m.uid,
        "from": if m.from_name.is_empty() {
            m.from_addr.clone()
        } else {
            format!("{} <{}>", m.from_name, m.from_addr)
        },
        "to": m.to,
        "subject": m.subject,
        "date": m.date,
        "timestamp": m.timestamp,
        "unread": m.unread,
        "starred": m.starred,
        "attachments": m.has_attachment,
        "preview": m.preview,
    })
}

struct Server {
    accounts: Vec<Mailbox>,
    read_only: bool,
}

impl Server {
    fn account(&mut self, key: Option<&str>) -> Result<&mut Mailbox, String> {
        let key = match key {
            Some(k) if !k.trim().is_empty() => k.trim().to_lowercase(),
            _ if self.accounts.len() == 1 => return Ok(&mut self.accounts[0]),
            _ => {
                return Err(format!(
                    "several accounts are configured; pass \"account\" (one of: {})",
                    self.emails()
                ));
            }
        };
        let emails = self.emails();
        self.accounts
            .iter_mut()
            .find(|a| {
                a.config.email.to_lowercase() == key
                    || a.config.name.to_lowercase() == key
                    || a.id.to_string() == key
            })
            .ok_or_else(|| format!("unknown account {key:?}; known: {emails}"))
    }

    fn emails(&self) -> String {
        self.accounts
            .iter()
            .map(|a| a.config.email.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn target_account_indices(&mut self, account_key: Option<&str>) -> Result<Vec<usize>, String> {
        match account_key {
            Some(k) if !k.trim().is_empty() => {
                let id = self.account(Some(k))?.id;
                Ok(vec![
                    self.accounts.iter().position(|a| a.id == id).unwrap_or(0),
                ])
            }
            _ => Ok((0..self.accounts.len()).collect()),
        }
    }

    fn account_email_or_first(&mut self, key: Option<&str>) -> Result<String, String> {
        if let Some(k) = key.filter(|s| !s.trim().is_empty()) {
            Ok(self.account(Some(k))?.config.email.clone())
        } else {
            Ok(self
                .accounts
                .first()
                .map(|a| a.config.email.clone())
                .unwrap_or_default())
        }
    }

    fn tools(&self) -> Value {
        let s = |t: &str| json!({ "type": "string", "description": t });
        let account = s("Account email or name. Optional when only one account is configured.");
        let folder = s(
            "Folder path or role: inbox, sent, drafts, archive, trash, spam, or a path from list_folders. Default inbox.",
        );
        let uid = json!({ "type": "integer", "description": "Message UID from a listing." });
        let mut tools = vec![
            json!({ "name": "list_accounts", "description": "List the mail accounts MegaMail has configured.",
                "inputSchema": { "type": "object", "properties": {} },
                "annotations": { "readOnlyHint": true } }),
            json!({ "name": "list_folders", "description": "List an account's folders with unread counts.",
                "inputSchema": { "type": "object", "properties": { "account": account } },
                "annotations": { "readOnlyHint": true } }),
            json!({ "name": "list_messages", "description": "Newest messages in a folder with cursor pagination. Omit account for a unified view.",
                "inputSchema": { "type": "object", "properties": {
                    "account": account, "folder": folder,
                    "limit": { "type": "integer", "description": "Max results per page, default 25, max 200." },
                    "cursor": s("Opaque next_cursor from a previous response."),
                    "unread_only": { "type": "boolean" } } },
                "annotations": { "readOnlyHint": true } }),
            json!({ "name": "search_messages", "description": "Search messages with explicit scope, cursor pagination, explainable coverage, exact IDs/operators, and optional typo matching. Respects encrypted-body exclusions and deduplicates label copies.",
                "inputSchema": { "type": "object", "required": ["query"], "properties": {
                    "query": s("Operators: from:, to:, cc:, subject:, body:, attachment:, id:, uid:, date:/before:/after:YYYY-MM-DD, is:unread|read|starred, has:attachment, \"exact phrase\", -exclusion."),
                    "account": account, "folder": folder,
                    "scope": { "type": "string", "enum": ["folder", "all_folders", "local_cache"], "description": "Explicit scope. Default folder (or all_folders / local_cache for offline indexed mail)." },
                    "limit": { "type": "integer", "description": "Page size, default 25, max 200." },
                    "cursor": s("Opaque next_cursor from a previous search response."),
                    "allow_typos": { "type": "boolean", "description": "Default false. Enable bounded typo matching on plain words >= 5 chars (IDs, emails, dates, quotes, exclusions stay exact)." },
                    "include_bodies": { "type": "boolean", "description": "Default true. Search cached non-encrypted bodies when available." },
                    "include_trash_spam": { "type": "boolean", "description": "Default false. Include Trash/Spam in all_folders or local_cache scope." },
                    "unread_only": { "type": "boolean" } } },
                "annotations": { "readOnlyHint": true } }),
            json!({ "name": "peek_message", "description": "Read full message headers, plain-text body, cached attachment names, and sender trust WITHOUT marking unread mail seen.",
                "inputSchema": { "type": "object", "required": ["uid"], "properties": {
                    "account": account, "folder": folder, "uid": uid,
                    "cache_only": { "type": "boolean", "description": "Default false. Read only from local SQLite cache without network access." } } },
                "annotations": { "readOnlyHint": true } }),
            json!({ "name": "read_message", "description": "Full message: headers and plain-text body. Marks unread mail read unless mark_read=false or running read-only.",
                "inputSchema": { "type": "object", "required": ["uid"], "properties": {
                    "account": account, "folder": folder, "uid": uid,
                    "mark_read": { "type": "boolean", "description": "Default true in read-write mode; pass false to peek without changing unread state." } } },
                "annotations": { "readOnlyHint": false } }),
            json!({ "name": "list_signatures", "description": "List the user's saved reusable HTML email signatures (with id, name, style, full_name, role, company, website) so you can attach or swap them in drafts and sends.",
                "inputSchema": { "type": "object", "properties": {} },
                "annotations": { "readOnlyHint": true } }),
            json!({ "name": "list_agent_drafts", "description": "List review drafts currently staged in MegaMail's Agent Drafts review queue.",
                "inputSchema": { "type": "object", "properties": {} },
                "annotations": { "readOnlyHint": true } }),
            json!({ "name": "list_templates", "description": "List reusable email templates from MegaMail's shared SnippetStore with detected merge variables.",
                "inputSchema": { "type": "object", "properties": {} },
                "annotations": { "readOnlyHint": true } }),
            json!({ "name": "render_template", "description": "Render a saved reusable template with recipient/variable values and report missing or unresolved merge variables.",
                "inputSchema": { "type": "object", "required": ["template_id"], "properties": {
                    "template_id": s("Template id or name from list_templates."),
                    "account": account,
                    "to": s("Optional recipient email address."),
                    "recipient_name": s("Optional recipient full name."),
                    "vars": { "type": "object", "description": "Optional key/value merge variables." },
                    "signature_id": s("Optional signature ID or 'none'.") } },
                "annotations": { "readOnlyHint": true } }),
            json!({ "name": "replay_draft_automation", "description": "Safe draft-only automation using MegaMail's existing RuleStore (or an explicit query) and a SnippetStore template. Defaults to apply=false (read-only replay showing matches and blocked false positives); apply=true stages review drafts only and NEVER sends.",
                "inputSchema": { "type": "object", "required": ["template_id"], "properties": {
                    "account": account, "folder": folder,
                    "rule_id": s("Optional rule ID from RuleStore to match against."),
                    "query": s("Optional strict search query (combined with or instead of rule_id)."),
                    "template_id": s("Template id/name from list_templates to render."),
                    "vars": { "type": "object", "description": "Optional static merge variables." },
                    "require_verified_sender": { "type": "boolean", "description": "Default true. Require verified sender trust (blocks DMARC fail, suspicious, unverified, and Reply-To domain mismatch)." },
                    "max_drafts": { "type": "integer", "description": "Cap staged drafts per run (1..20, default 5)." },
                    "apply": { "type": "boolean", "description": "Default false (replay dry-run). Pass true to stage eligible drafts into Agent Drafts review queue (never sends)." } } },
                "annotations": { "destructiveHint": false, "openWorldHint": false } }),
        ];
        if !self.read_only {
            let align = json!({ "type": "string", "enum": ["left", "center", "right", "justify"], "description": "Optional paragraph alignment for the HTML body (default left)." });
            let font = json!({ "type": "string", "enum": ["sans", "serif", "mono"], "description": "Optional typography family (default sans)." });
            let font_size_px = json!({ "type": "integer", "description": "Optional font size in px (11..24, default 15)." });
            let signature_id =
                s("Optional signature ID from list_signatures (pass 'none' for no signature).");
            let compose = json!({
                "account": account,
                "to": s("Comma-separated recipients."),
                "cc": s("Comma-separated."),
                "bcc": s("Comma-separated."),
                "subject": s("Subject line."),
                "body": s("Rich Markdown/plain body (supports **bold**, *italic*, __underline__, [btn: Label](url), lists)."),
                "align": align,
                "font": font,
                "font_size_px": font_size_px,
                "signature_id": signature_id,
                "send_at": { "type": "integer", "description": "Optional unix time to send later." }
            });
            tools.extend([
                json!({ "name": "save_template", "description": "Create or update a reusable email template in MegaMail's shared SnippetStore.",
                    "inputSchema": { "type": "object", "required": ["id", "name", "subject", "body"], "properties": {
                        "id": s("Stable slug id (e.g. 'support-checklist')."),
                        "name": s("Display name."),
                        "subject": s("Subject template."),
                        "body": s("Markdown/plain body template."),
                        "align": align, "font": font, "font_size_px": font_size_px } },
                    "annotations": { "destructiveHint": false, "openWorldHint": false } }),
                json!({ "name": "delete_template", "description": "Delete a saved reusable email template by id.",
                    "inputSchema": { "type": "object", "required": ["id"], "properties": { "id": s("Template id.") } },
                    "annotations": { "destructiveHint": true, "openWorldHint": false } }),
                json!({ "name": "stage_template_draft", "description": "Render a saved template (single or individualized mass-merge) and stage it into MegaMail's Agent Drafts review queue. Never sends.",
                    "inputSchema": { "type": "object", "required": ["template_id"], "properties": {
                        "template_id": s("Template id or name from list_templates."),
                        "account": account,
                        "to": s("Recipient email (single draft mode)."),
                        "cc": s("Optional Cc."),
                        "bcc": s("Optional Bcc."),
                        "recipient_name": s("Optional recipient full name."),
                        "vars": { "type": "object", "description": "Optional merge variables." },
                        "mass_recipients": s("Optional newline/CSV recipient list for individualized 1:1 merge staging."),
                        "signature_id": signature_id,
                        "note": s("Optional review note."),
                        "allow_incomplete": { "type": "boolean", "description": "Default false. Allow staging even with unresolved template tokens." } } },
                    "annotations": { "destructiveHint": false, "openWorldHint": false } }),
                json!({ "name": "stage_draft_for_review", "description": "Stage a rich HTML email (or individualized mass mail-merge campaign) directly into MegaMail's live Agent Drafts review queue so the user sees it immediately in the desktop Composer, can tweak formatting/signatures/alignment, and click Send.",
                    "inputSchema": { "type": "object", "required": ["subject", "body"], "properties": {
                        "account": account,
                        "to": s("Comma-separated recipients (single/standard email)."),
                        "cc": s("Comma-separated Cc."),
                        "bcc": s("Comma-separated Bcc."),
                        "subject": s("Subject line (supports {{first_name}}, {{name}}, {{email}} in mass mode)."),
                        "body": s("Rich Markdown body (supports **bold**, *italic*, __underline__, [btn: Label](url), lists, {{first_name}})."),
                        "align": align,
                        "font": font,
                        "font_size_px": font_size_px,
                        "signature_id": signature_id,
                        "mass_recipients": s("Optional newline/CSV list of recipients for individualized 1:1 mail-merge ('alice@co.com, Alice' or 'Alice <alice@co.com>')."),
                        "note": s("Short explanation shown to the user above the staged draft."),
                        "save_imap_draft": { "type": "boolean", "description": "Also save a copy to the account's IMAP Drafts folder (single-email only)." } } },
                    "annotations": { "destructiveHint": false, "openWorldHint": false } }),
                json!({ "name": "send_mass_email", "description": "Create or send an individualized 1:1 mail-merge campaign (zero BCC leak) with {{first_name}} / {{name}} / {{email}} variables and rich HTML + signature. Defaults to stage_for_review=true so the user inspects it in MegaMail first; pass stage_for_review=false to send immediately via SMTP.",
                    "inputSchema": { "type": "object", "required": ["recipients", "subject", "body"], "properties": {
                        "account": account,
                        "recipients": s("Newline or CSV list: 'alice@example.com, Alice Chen' or 'Alice Chen <alice@example.com>'."),
                        "subject": s("Subject template (supports {{first_name}}, {{name}}, {{email}})."),
                        "body": s("Rich Markdown body template (supports {{first_name}}, {{name}}, {{email}}, [btn: Label](url))."),
                        "align": align,
                        "font": font,
                        "font_size_px": font_size_px,
                        "signature_id": signature_id,
                        "note": s("Optional note shown in MegaMail when staged for review."),
                        "stage_for_review": { "type": "boolean", "description": "Default true: stage into MegaMail Agent Drafts for user review instead of immediate SMTP delivery." } } },
                    "annotations": { "destructiveHint": false, "openWorldHint": true } }),
                json!({ "name": "send_message", "description": "Send a new multipart HTML+text email from an account. Delivered immediately unless send_at is set.",
                    "inputSchema": { "type": "object", "required": ["to", "subject", "body"], "properties": compose },
                    "annotations": { "destructiveHint": false, "openWorldHint": true } }),
                json!({ "name": "prepare_reply", "description": "Prepare an editable threaded reply with the full quote in the local review queue. Never sends.",
                    "inputSchema": { "type": "object", "required": ["uid"], "properties": {
                        "account": account, "folder": folder, "uid": uid, "body": s("Suggested reply text."),
                        "reply_all": {"type": "boolean"} } } }),
                json!({ "name": "reply", "description": "Save a threaded reply to Drafts by default. Immediate delivery requires draft=false and a verified target.",
                    "inputSchema": { "type": "object", "required": ["uid", "body"], "properties": {
                        "account": account, "folder": folder, "uid": uid, "body": s("Your reply text."),
                        "reply_all": { "type": "boolean" },
                        "confirm_to": s("Exact To for immediate delivery to a redirected or unverified recipient."),
                        "confirm_cc": s("Exact Cc list for immediate Reply All. Use prepare_reply to review all recipients."),
                        "draft": { "type": "boolean", "description": "Default true. Set false only for authorized immediate delivery." } } },
                    "annotations": { "openWorldHint": true } }),
                json!({ "name": "forward", "description": "Forward a message with an optional note.",
                    "inputSchema": { "type": "object", "required": ["uid", "to"], "properties": {
                        "account": account, "folder": folder, "uid": uid, "to": s("Recipients."), "body": s("Note above the forwarded message."),
                        "draft": { "type": "boolean" } } },
                    "annotations": { "openWorldHint": true } }),
                json!({ "name": "save_draft", "description": "Create an IMAP draft with rich HTML + optional signature, or replace an existing draft when draft_uid is given.",
                    "inputSchema": { "type": "object", "properties": {
                        "account": account, "to": s("Recipients."), "cc": s("Cc."), "bcc": s("Bcc."), "subject": s("Subject."), "body": s("Body."),
                        "align": align, "font": font, "font_size_px": font_size_px, "signature_id": signature_id,
                        "draft_uid": { "type": "integer", "description": "UID of a draft in the Drafts folder to replace." } } } }),
                json!({ "name": "update_messages", "description": "Mark read/unread, star/unstar, archive, trash, mark spam, or move/categorize messages.",
                    "inputSchema": { "type": "object", "required": ["uids", "action"], "properties": {
                        "account": account, "folder": folder,
                        "uids": { "type": "array", "items": { "type": "integer" } },
                        "action": { "type": "string", "enum": ["read", "unread", "star", "unstar", "archive", "trash", "spam", "move"] },
                        "destination": s("Folder for action=move.") } },
                    "annotations": { "destructiveHint": true } }),
            ]);
        }
        json!({ "tools": tools })
    }

    fn call(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        let str_arg = |k: &str| args.get(k).and_then(Value::as_str).map(str::to_owned);
        let account_key = str_arg("account");
        let folder_name = str_arg("folder").unwrap_or_else(|| "inbox".into());
        let uid = || {
            args.get("uid")
                .and_then(Value::as_u64)
                .and_then(|u| u32::try_from(u).ok())
                .filter(|u| *u > 0)
                .ok_or("Valid UID is required")
        };
        let writes = [
            "send_message",
            "stage_draft_for_review",
            "send_mass_email",
            "save_template",
            "delete_template",
            "stage_template_draft",
            "reply",
            "prepare_reply",
            "forward",
            "save_draft",
            "update_messages",
        ];
        if self.read_only
            && (writes.contains(&name)
                || (name == "replay_draft_automation"
                    && args.get("apply").and_then(Value::as_bool).unwrap_or(false)))
        {
            return Err("MegaMail MCP is running read-only".into());
        }
        match name {
            "list_signatures" => {
                let sig_store = load_signatures_for_accounts(&self.accounts);
                Ok(json!({
                    "signatures": sig_store.signatures.iter().map(|sig| json!({
                        "id": sig.id,
                        "name": sig.name,
                        "style": sig.style,
                        "full_name": sig.full_name,
                        "role": sig.role,
                        "company": sig.company,
                        "website": sig.website,
                        "tagline": sig.tagline,
                        "accent_hex": sig.accent_hex,
                    })).collect::<Vec<_>>(),
                    "default_for_account": sig_store.default_for_account,
                }))
            }
            "list_agent_drafts" => {
                let store = AgentDraftStore::load();
                Ok(json!({
                    "count": store.drafts.len(),
                    "drafts": store.drafts.iter().map(|d| json!({
                        "id": d.id,
                        "account": d.account,
                        "to": d.to,
                        "subject": d.subject,
                        "align": d.align,
                        "font": d.font,
                        "signature_id": d.signature_id,
                        "mass_recipient_count": d.mass_recipients.len(),
                        "note": d.note,
                        "created_at": d.created_at,
                    })).collect::<Vec<_>>(),
                }))
            }
            "list_templates" => {
                let store = SnippetStore::load_or_seed();
                Ok(json!({
                    "count": store.snippets.len(),
                    "templates": store.snippets.iter().map(|t| {
                        let vars = snippet_vars(t);
                        json!({
                            "id": t.id,
                            "name": t.name,
                            "subject": t.subject,
                            "body": t.body,
                            "align": t.align,
                            "font": t.font,
                            "font_size_px": t.font_size_px,
                            "variables": vars,
                        })
                    }).collect::<Vec<_>>(),
                    "default_for_account": store.default_for_account,
                }))
            }
            "save_template" => {
                let id = str_arg("id").unwrap_or_default().trim().to_owned();
                let tpl_name = str_arg("name").unwrap_or_default().trim().to_owned();
                if id.is_empty()
                    || id.len() > 80
                    || !id
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                {
                    return Err(
                        "template id must be 1..80 ASCII alphanumeric, '-', '_' or '.' chars"
                            .into(),
                    );
                }
                if tpl_name.is_empty() {
                    return Err("template name is required".into());
                }
                let opts = rich_options_from_args(args);
                let tpl = QuickSnippet {
                    id: id.clone(),
                    name: tpl_name,
                    subject: str_arg("subject").unwrap_or_default(),
                    body: str_arg("body").unwrap_or_default(),
                    align: opts.align,
                    font: opts.font,
                    font_size_px: opts.font_size_px,
                    text_color_hex: opts.text_color_hex,
                };
                let vars = snippet_vars(&tpl);
                let mut store = SnippetStore::load_or_seed();
                store.upsert(tpl);
                store.save()?;
                Ok(json!({ "status": "saved", "id": id, "variables": vars }))
            }
            "delete_template" => {
                let id = str_arg("id").ok_or("id is required")?;
                let mut store = SnippetStore::load_or_seed();
                let existed = store.get(id.trim()).is_some();
                if !existed {
                    return Err(format!("unknown template {id:?}"));
                }
                store.delete(id.trim());
                store.save()?;
                Ok(json!({ "status": "deleted", "id": id.trim() }))
            }
            "render_template" => {
                let tpl_key = str_arg("template_id").ok_or("template_id is required")?;
                let store = SnippetStore::load_or_seed();
                let tpl = find_snippet(&store, &tpl_key)
                    .ok_or_else(|| format!("unknown template {tpl_key:?}"))?;
                let recipient = recipient_from_args(args);
                let subj = render_template(&tpl.subject, &recipient);
                let body = render_template(&tpl.body, &recipient);
                let unresolved: Vec<String> = subj
                    .unresolved_raw
                    .into_iter()
                    .chain(body.unresolved_raw)
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect();
                let account_email = self.account_email_or_first(account_key.as_deref())?;
                let sig_store = load_signatures_for_accounts(&self.accounts);
                let requested = args.get("signature_id").and_then(Value::as_str);
                let sig = resolve_signature(&sig_store, requested, &account_email);
                let staged_sig = AgentDraft::staged_signature(requested, sig)?;
                let opts = snippet_rich_options(tpl);
                Ok(json!({
                    "template_id": tpl.id, "template_name": tpl.name,
                    "subject": subj.text, "body": body.text,
                    "plain_text": compose_body_to_plain(&body.text, sig),
                    "html": compose_rich_to_html(&body.text, &opts, sig),
                    "signature_id": staged_sig,
                    "unresolved_tokens": unresolved,
                    "ready_to_stage": unresolved.is_empty(),
                }))
            }
            "stage_template_draft" => {
                let tpl_key = str_arg("template_id").ok_or("template_id is required")?;
                let store = SnippetStore::load_or_seed();
                let tpl = find_snippet(&store, &tpl_key)
                    .ok_or_else(|| format!("unknown template {tpl_key:?}"))?;
                let allow_incomplete = args
                    .get("allow_incomplete")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let account_email = self.account_email_or_first(account_key.as_deref())?;
                let sig_store = load_signatures_for_accounts(&self.accounts);
                let requested = args.get("signature_id").and_then(Value::as_str);
                let sig = resolve_signature(&sig_store, requested, &account_email);
                let signature_id = AgentDraft::staged_signature(requested, sig)?;
                let opts = snippet_rich_options(tpl);
                let mass_raw = str_arg("mass_recipients").unwrap_or_default();

                let (draft, unresolved, skipped_dups, invalid_rows) = if !mass_raw.trim().is_empty()
                {
                    let parsed = parse_recipients_detailed(&mass_raw);
                    if parsed.recipients.is_empty() {
                        return Err(
                            "no valid recipient email addresses found in mass_recipients".into(),
                        );
                    }
                    let unres: Vec<String> =
                        lint_campaign(&tpl.subject, &tpl.body, &parsed.recipients)
                            .unresolved_tokens
                            .into_iter()
                            .collect();
                    if !allow_incomplete && !unres.is_empty() {
                        return Err(format!(
                            "template {:?} has unresolved variables: {}; pass allow_incomplete=true to stage anyway",
                            tpl.id,
                            unres.join(", ")
                        ));
                    }
                    (
                        AgentDraft {
                            id: new_agent_draft_id(),
                            account: account_email.clone(),
                            subject: tpl.subject.clone(),
                            body: tpl.body.clone(),
                            align: opts.align,
                            font: opts.font,
                            font_size_px: opts.font_size_px,
                            text_color_hex: opts.text_color_hex,
                            signature_id: signature_id.clone(),
                            mass_recipients: parsed.recipients,
                            note: str_arg("note").unwrap_or_else(|| {
                                format!("Staged mass draft from template {:?}", tpl.name)
                            }),
                            created_at: unix_now(),
                            ..Default::default()
                        },
                        unres,
                        parsed.diagnostics.duplicate_emails,
                        parsed.diagnostics.invalid_lines,
                    )
                } else {
                    let recipient = recipient_from_args(args);
                    let subj = render_template(&tpl.subject, &recipient);
                    let body = render_template(&tpl.body, &recipient);
                    let unres: Vec<String> = subj
                        .unresolved_raw
                        .into_iter()
                        .chain(body.unresolved_raw)
                        .collect::<BTreeSet<_>>()
                        .into_iter()
                        .collect();
                    if !allow_incomplete && !unres.is_empty() {
                        return Err(format!(
                            "template {:?} has unresolved variables: {}; pass allow_incomplete=true to stage anyway",
                            tpl.id,
                            unres.join(", ")
                        ));
                    }
                    (
                        AgentDraft {
                            id: new_agent_draft_id(),
                            account: account_email.clone(),
                            to: str_arg("to").unwrap_or_default(),
                            cc: str_arg("cc").unwrap_or_default(),
                            bcc: str_arg("bcc").unwrap_or_default(),
                            subject: subj.text,
                            body: body.text,
                            align: opts.align,
                            font: opts.font,
                            font_size_px: opts.font_size_px,
                            text_color_hex: opts.text_color_hex,
                            signature_id: signature_id.clone(),
                            note: str_arg("note")
                                .unwrap_or_else(|| format!("Staged from template {:?}", tpl.name)),
                            created_at: unix_now(),
                            ..Default::default()
                        },
                        unres,
                        Vec::new(),
                        Vec::new(),
                    )
                };
                let (draft_id, mass_count) = (draft.id.clone(), draft.mass_recipients.len());
                stage_into_queue(draft)?;
                Ok(json!({
                    "status": "staged_for_review", "draft_id": draft_id, "template_id": tpl.id,
                    "account": account_email, "signature_id": signature_id,
                    "mass_recipient_count": mass_count, "unresolved_tokens": unresolved,
                    "duplicate_emails": skipped_dups, "invalid_lines": invalid_rows,
                }))
            }
            "replay_draft_automation" => {
                let tpl_key = str_arg("template_id").ok_or("template_id is required")?;
                let snippets = SnippetStore::load_or_seed();
                let tpl = find_snippet(&snippets, &tpl_key)
                    .ok_or_else(|| format!("unknown template {tpl_key:?}"))?
                    .clone();
                let rule_id = str_arg("rule_id");
                let query_raw = str_arg("query").unwrap_or_default();
                if rule_id.as_deref().unwrap_or("").trim().is_empty() && query_raw.trim().is_empty()
                {
                    return Err("pass rule_id (from RuleStore) or query to match messages".into());
                }
                let parsed_query = ParsedQuery::parse_strict(&query_raw)?;
                let matched_rule = if let Some(rid) =
                    rule_id.as_deref().map(str::trim).filter(|s| !s.is_empty())
                {
                    let rules = RuleStore::load_or_seed();
                    Some(
                        rules
                            .rules
                            .into_iter()
                            .find(|r| r.id == rid)
                            .ok_or_else(|| format!("unknown rule_id {rid:?}"))?,
                    )
                } else {
                    None
                };
                let require_verified = args
                    .get("require_verified_sender")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let apply = args.get("apply").and_then(Value::as_bool).unwrap_or(false);
                let max_drafts = args
                    .get("max_drafts")
                    .and_then(Value::as_u64)
                    .unwrap_or(5)
                    .clamp(1, 20) as usize;
                let extra_vars = vars_map_from_args(args);
                let sig_store = load_signatures_for_accounts(&self.accounts);
                let opts = snippet_rich_options(&tpl);
                let cache = Cache::open().ok();

                let mb = self.account(account_key.as_deref())?;
                mb.connect()?;
                let folder = mb.folder(&folder_name)?;
                let list = mb.list(&folder)?;
                let acct_email = mb.config.email.clone();
                let aliases: Vec<String> = mb
                    .config
                    .aliases
                    .iter()
                    .map(|a| a.address().to_owned())
                    .collect();
                let sig = resolve_signature(&sig_store, None, &acct_email);
                let sig_id = AgentDraft::staged_signature(None, sig)?;

                let mut scanned = 0usize;
                let mut matched = 0usize;
                let mut eligible = 0usize;
                let mut staged = 0usize;
                let mut blocked_counts: BTreeMap<&'static str, usize> = BTreeMap::new();
                let mut proposals = Vec::new();
                let mut seen_senders: BTreeSet<String> = BTreeSet::new();

                for m in &list {
                    scanned += 1;
                    if let Some(ref rule) = matched_rule
                        && !rule.matches(&m.from_addr, &m.from_name, &m.subject)
                    {
                        continue;
                    }
                    let check = cache
                        .as_ref()
                        .and_then(|c| c.load_sender_check(mb.id, &folder.path, m.uid));
                    let encrypted = is_encrypted_message(m, check.as_ref());
                    let body_text = if encrypted {
                        None
                    } else {
                        cache
                            .as_ref()
                            .and_then(|c| c.load_body(mb.id, &folder.path, m.uid))
                            .map(|b| readable_text(&b))
                    };
                    let doc = SearchDocument {
                        uid: m.uid,
                        from_name: &m.from_name,
                        from_addr: &m.from_addr,
                        to: &m.to,
                        cc: &m.cc,
                        subject: &m.subject,
                        preview: &m.preview,
                        body: if encrypted {
                            BodySource::Excluded
                        } else if let Some(ref b) = body_text {
                            BodySource::Available(b.as_str())
                        } else {
                            BodySource::NotLoaded
                        },
                        message_id: &m.message_id,
                        references: &m.references,
                        attachment_names: &[],
                        timestamp: m.timestamp,
                        unread: m.unread,
                        starred: m.starred,
                        has_attachment: m.has_attachment,
                        precomputed_sender: None,
                        precomputed_haystack: None,
                    };
                    if !parsed_query.is_empty()
                        && !matches!(
                            evaluate_document(&parsed_query, &doc, TypoMode::Off),
                            EvalOutcome::Matched(_)
                        )
                    {
                        continue;
                    }
                    matched += 1;

                    let (target_to, mut blocks) = draft_automation_blocks(
                        m,
                        check.as_ref(),
                        &acct_email,
                        &aliases,
                        require_verified,
                    );
                    if let Some(ref to_addr) = target_to
                        && !seen_senders.insert(to_addr.to_ascii_lowercase())
                    {
                        blocks.push("duplicate_sender_in_run");
                    }
                    if staged >= max_drafts && blocks.is_empty() {
                        blocks.push("per_run_cap_reached");
                    }

                    let mut vars = extra_vars.clone();
                    vars.entry("original_subject".into())
                        .or_insert_with(|| m.subject.clone());
                    let recip = MassRecipient {
                        email: target_to.clone().unwrap_or_else(|| m.from_addr.clone()),
                        name: m.from_name.clone(),
                        vars,
                        ..Default::default()
                    };
                    let subj_r = render_template(&tpl.subject, &recip);
                    let body_r = render_template(&tpl.body, &recip);
                    if !subj_r.unresolved_raw.is_empty() || !body_r.unresolved_raw.is_empty() {
                        blocks.push("unresolved_template_vars");
                    }

                    let would_stage = blocks.is_empty();
                    let mut draft_id = None;
                    if would_stage {
                        eligible += 1;
                        if apply && let Some(ref to_addr) = target_to {
                            let id = new_agent_draft_id();
                            let draft = AgentDraft {
                                id: id.clone(),
                                account: acct_email.clone(),
                                to: to_addr.clone(),
                                subject: subj_r.text.clone(),
                                body: body_r.text.clone(),
                                align: opts.align,
                                font: opts.font,
                                font_size_px: opts.font_size_px,
                                text_color_hex: opts.text_color_hex.clone(),
                                signature_id: sig_id.clone(),
                                note: format!(
                                    "Draft-only automation ({}) for {} uid {} — review before sending",
                                    tpl.name, folder.path, m.uid
                                ),
                                created_at: unix_now(),
                                ..Default::default()
                            };
                            let mut queue = AgentDraftStore::default();
                            queue.stage(draft);
                            queue.save()?;
                            staged += 1;
                            draft_id = Some(id);
                        }
                    } else {
                        for &b in &blocks {
                            *blocked_counts.entry(b).or_insert(0) += 1;
                        }
                    }
                    proposals.push(json!({
                        "uid": m.uid,
                        "folder": folder.path,
                        "from": m.from_addr,
                        "target_to": target_to,
                        "original_subject": m.subject,
                        "would_stage": would_stage,
                        "staged_draft_id": draft_id,
                        "blocked_reasons": blocks,
                        "rendered_subject": subj_r.text,
                    }));
                }

                Ok(json!({
                    "mode": if apply { "stage_drafts" } else { "replay" },
                    "account": acct_email,
                    "folder": folder.path,
                    "template_id": tpl.id,
                    "scanned": scanned,
                    "matched": matched,
                    "eligible": eligible,
                    "staged": staged,
                    "blocked": matched.saturating_sub(eligible),
                    "blocked_by_reason": blocked_counts,
                    "proposals": proposals,
                }))
            }
            "stage_draft_for_review" => {
                let subject = str_arg("subject").unwrap_or_default();
                let body = str_arg("body").unwrap_or_default();
                let to = str_arg("to").unwrap_or_default();
                let cc = str_arg("cc").unwrap_or_default();
                let bcc = str_arg("bcc").unwrap_or_default();
                let note = str_arg("note").unwrap_or_default();
                let opts = rich_options_from_args(args);
                let mass_raw = str_arg("mass_recipients").unwrap_or_default();
                let mass_recipients = parse_mass_recipients(&mass_raw);

                let account_email = if let Some(key) = account_key.as_deref() {
                    self.account(Some(key))?.config.email.clone()
                } else {
                    self.accounts
                        .first()
                        .map(|a| a.config.email.clone())
                        .unwrap_or_default()
                };
                let sig_store = load_signatures_for_accounts(&self.accounts);
                let requested = args.get("signature_id").and_then(Value::as_str);
                let sig = resolve_signature(&sig_store, requested, &account_email);
                let signature_id = AgentDraft::staged_signature(requested, sig)?;

                let draft = AgentDraft {
                    context: Default::default(),
                    id: new_agent_draft_id(),
                    account: account_email.clone(),
                    to: to.clone(),
                    cc: cc.clone(),
                    bcc: bcc.clone(),
                    subject: subject.clone(),
                    body: body.clone(),
                    align: opts.align,
                    font: opts.font,
                    font_size_px: opts.font_size_px,
                    text_color_hex: opts.text_color_hex.clone(),
                    signature_id: signature_id.clone(),
                    attachments: Vec::new(),
                    mass_recipients: mass_recipients.clone(),
                    note: if note.is_empty() {
                        if mass_recipients.is_empty() {
                            "Staged by AI agent for your review in MegaMail".into()
                        } else {
                            format!(
                                "Staged mass mail-merge campaign ({} recipients) for review",
                                mass_recipients.len()
                            )
                        }
                    } else {
                        note
                    },
                    created_at: unix_now(),
                };
                let draft_id = draft.id.clone();
                let mut queue = AgentDraftStore::default();
                queue.stage(draft);
                queue.save()?;

                let save_imap = args
                    .get("save_imap_draft")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let mut imap_saved = false;
                if save_imap && mass_recipients.is_empty() && !self.accounts.is_empty() {
                    if let Ok(mb) = self.account(account_key.as_deref()) {
                        if mb.connect().is_ok() {
                            let mut out = blank_message();
                            out.to = to;
                            out.cc = cc;
                            out.bcc = bcc;
                            out.subject = subject;
                            out.body = compose_body_to_plain(&body, sig);
                            out.html = compose_rich_to_html(&body, &opts, sig);
                            if mb.save_draft(out).is_ok() {
                                imap_saved = true;
                            }
                        }
                    }
                }

                Ok(json!({
                    "status": "staged_for_review",
                    "draft_id": draft_id,
                    "account": account_email,
                    "signature_id": signature_id,
                    "mass_recipient_count": mass_recipients.len(),
                    "imap_draft_saved": imap_saved,
                    "queue_path": AgentDraftStore::file_path().display().to_string(),
                }))
            }
            "send_mass_email" => {
                let recipients_raw = str_arg("recipients").ok_or("recipients is required")?;
                let parsed = parse_recipients_detailed(&recipients_raw);
                let recipients = parsed.recipients;
                if recipients.is_empty() {
                    return Err("no valid recipient email addresses found in recipients".into());
                }
                let subject_tpl = str_arg("subject").ok_or("subject is required")?;
                let body_tpl = str_arg("body").ok_or("body is required")?;
                let opts = rich_options_from_args(args);
                let stage_for_review = args
                    .get("stage_for_review")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let sig_store = load_signatures_for_accounts(&self.accounts);
                let lint = lint_campaign(&subject_tpl, &body_tpl, &recipients);
                let skipped: Vec<Value> = parsed
                    .diagnostics
                    .duplicate_emails
                    .iter()
                    .map(|e| json!({ "entry": e, "reason": "duplicate" }))
                    .chain(
                        parsed
                            .diagnostics
                            .invalid_lines
                            .iter()
                            .map(|l| json!({ "entry": l, "reason": "invalid_address" })),
                    )
                    .collect();

                if stage_for_review {
                    let account_email = if let Some(key) = account_key.as_deref() {
                        self.account(Some(key))?.config.email.clone()
                    } else {
                        self.accounts
                            .first()
                            .map(|a| a.config.email.clone())
                            .unwrap_or_default()
                    };
                    let requested = args.get("signature_id").and_then(Value::as_str);
                    let sig = resolve_signature(&sig_store, requested, &account_email);
                    let draft = AgentDraft {
                        id: new_agent_draft_id(),
                        account: account_email.clone(),
                        subject: subject_tpl,
                        body: body_tpl,
                        align: opts.align,
                        font: opts.font,
                        font_size_px: opts.font_size_px,
                        text_color_hex: opts.text_color_hex,
                        signature_id: AgentDraft::staged_signature(requested, sig)?,
                        mass_recipients: recipients.clone(),
                        note: str_arg("note").unwrap_or_else(|| {
                            format!(
                                "Individualized mass campaign ({} recipients) staged for your review",
                                recipients.len()
                            )
                        }),
                        created_at: unix_now(),
                        ..Default::default()
                    };
                    let draft_id = draft.id.clone();
                    let mut queue = AgentDraftStore::default();
                    queue.stage(draft);
                    queue.save()?;
                    return Ok(json!({
                        "status": "staged_for_review",
                        "draft_id": draft_id,
                        "account": account_email,
                        "recipient_count": recipients.len(),
                        "skipped_count": skipped.len(),
                        "skipped": skipped,
                        "unresolved_tokens": lint.unresolved_tokens,
                        "preview_first": recipients.first().map(|r| &r.email),
                    }));
                }

                if !lint.unresolved_tokens.is_empty() {
                    let missing: Vec<String> = lint.unresolved_tokens.into_iter().collect();
                    return Err(format!(
                        "refusing immediate mass send with unresolved template variables: {}",
                        missing.join(", ")
                    ));
                }

                let mb = self.account(account_key.as_deref())?;
                mb.connect()?;
                let acct_email = mb.config.email.clone();
                let sig = resolve_signature(
                    &sig_store,
                    args.get("signature_id").and_then(Value::as_str),
                    &acct_email,
                )
                .cloned();
                let mut confirmed_sent = Vec::new();
                let mut queued = Vec::new();
                let mut unknown = Vec::new();
                let mut failed = Vec::new();
                for r in &recipients {
                    let merged_subj = apply_merge_vars(&subject_tpl, r);
                    let merged_body = apply_merge_vars(&body_tpl, r);
                    let mut out = blank_message();
                    out.to = r.email.clone();
                    out.subject = merged_subj;
                    out.body = compose_body_to_plain(&merged_body, sig.as_ref());
                    out.html = compose_rich_to_html(&merged_body, &opts, sig.as_ref());
                    match mb.send_mail_outcome(out) {
                        Ok(SendDelivery::ConfirmedSent) => confirmed_sent.push(r.email.clone()),
                        Ok(SendDelivery::QueuedOutbox) => queued.push(r.email.clone()),
                        Ok(SendDelivery::UnconfirmedUnknown(reason)) => unknown.push(json!({
                            "email": r.email,
                            "reason": reason,
                            "safe_to_retry": false,
                        })),
                        Err(err) => failed.push(json!({ "email": r.email, "error": err })),
                    }
                }
                let status = mass_send_status(
                    confirmed_sent.len(),
                    queued.len(),
                    unknown.len(),
                    failed.len(),
                );
                Ok(json!({
                    "status": status,
                    "from": acct_email,
                    "sent_count": confirmed_sent.len(),
                    "queued_count": queued.len(),
                    "unknown_count": unknown.len(),
                    "failed_count": failed.len(),
                    "skipped_count": skipped.len(),
                    "has_unknown": !unknown.is_empty(),
                    "sent": confirmed_sent,
                    "queued": queued,
                    "unknown": unknown,
                    "failed": failed,
                    "skipped": skipped,
                }))
            }
            "list_accounts" => {
                Ok(json!(self
                .accounts
                .iter()
                .map(|a| json!({
                    "id": a.id,
                    "name": a.config.name,
                    "email": a.config.email,
                    "aliases": a.config.aliases.iter().map(|x| x.address()).collect::<Vec<_>>(),
                }))
                .collect::<Vec<_>>()))
            }
            "list_folders" => {
                let mb = self.account(account_key.as_deref())?;
                mb.connect()?;
                Ok(json!(
                    mb.folders
                        .iter()
                        .map(|f| json!({
                            "path": f.path,
                            "name": f.name,
                            "role": format!("{:?}", f.kind).to_lowercase(),
                            "unread": f.unread,
                        }))
                        .collect::<Vec<_>>()
                ))
            }
            "list_messages" => {
                let limit = args
                    .get("limit")
                    .and_then(Value::as_u64)
                    .unwrap_or(25)
                    .clamp(1, 200) as usize;
                let unread_only = args
                    .get("unread_only")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let fp = query_fingerprint(&[
                    "list",
                    account_key.as_deref().unwrap_or("*"),
                    &folder_name,
                    if unread_only { "1" } else { "0" },
                ]);
                let offset = match str_arg("cursor") {
                    Some(c) if !c.trim().is_empty() => decode_cursor(&c, fp)?,
                    _ => 0,
                };
                let indices = self.target_account_indices(account_key.as_deref())?;
                let mut rows: Vec<(i64, String, u32, Value)> = Vec::new();
                let mut problems = Vec::new();
                for i in indices {
                    let mb = &mut self.accounts[i];
                    let result = mb
                        .connect()
                        .and_then(|_| mb.folder(&folder_name))
                        .and_then(|f| mb.list(&f).map(|l| (f, l)));
                    match result {
                        Ok((folder, list)) => {
                            for m in list {
                                if unread_only && !m.unread {
                                    continue;
                                }
                                rows.push((
                                    m.timestamp,
                                    mb.config.email.clone(),
                                    m.uid,
                                    summary(mb, &folder.path, &m),
                                ));
                            }
                        }
                        Err(e) => problems.push(format!("{}: {e}", mb.label())),
                    }
                }
                rows.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(b.2.cmp(&a.2)));
                let total = rows.len();
                let page: Vec<Value> = rows
                    .into_iter()
                    .skip(offset)
                    .take(limit)
                    .map(|r| r.3)
                    .collect();
                let next_offset = offset + page.len();
                let has_more = next_offset < total;
                Ok(json!({
                    "total_matches": total,
                    "offset": offset,
                    "has_more": has_more,
                    "next_cursor": has_more.then(|| encode_cursor(fp, next_offset)),
                    "messages": page,
                    "coverage": { "complete": false, "status": "incomplete",
                        "warning": "Loaded folder snapshots only. Server sync may still be pending." },
                    "errors": problems,
                }))
            }
            "search_messages" => {
                let query_raw = str_arg("query").ok_or("query is required")?;
                let parsed = ParsedQuery::parse_strict(&query_raw)?;
                let scope = match str_arg("scope") {
                    Some(s) => SearchScope::parse(&s)?,
                    None if folder_name.eq_ignore_ascii_case("all") || folder_name == "*" => {
                        SearchScope::AllFolders
                    }
                    None => SearchScope::Folder,
                };
                let limit = args
                    .get("limit")
                    .and_then(Value::as_u64)
                    .unwrap_or(25)
                    .clamp(1, 200) as usize;
                let unread_only = args
                    .get("unread_only")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let allow_typos = args
                    .get("allow_typos")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let include_bodies = args
                    .get("include_bodies")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let include_trash_spam = args
                    .get("include_trash_spam")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let typo_mode = if allow_typos {
                    TypoMode::Bounded
                } else {
                    TypoMode::Off
                };
                let fp = query_fingerprint(&[
                    "search",
                    &query_raw,
                    account_key.as_deref().unwrap_or("*"),
                    &folder_name,
                    match scope {
                        SearchScope::Folder => "folder",
                        SearchScope::AllFolders => "all_folders",
                        SearchScope::LocalCache => "local_cache",
                    },
                    if unread_only { "1" } else { "0" },
                    if allow_typos { "1" } else { "0" },
                    if include_bodies { "1" } else { "0" },
                    if include_trash_spam { "1" } else { "0" },
                ]);
                let offset = match str_arg("cursor") {
                    Some(c) if !c.trim().is_empty() => decode_cursor(&c, fp)?,
                    _ => 0,
                };
                let indices = self.target_account_indices(account_key.as_deref())?;
                let cache = Cache::open().ok();
                if scope == SearchScope::LocalCache && cache.is_none() {
                    return Err("local SQLite cache is unavailable".into());
                }

                let mut coverage = SearchCoverage {
                    scope,
                    complete: false,
                    status: String::new(),
                    warning: None,
                    accounts_searched: Vec::new(),
                    failures: Vec::new(),
                    folders_searched: Vec::new(),
                    folders_skipped: Vec::new(),
                    body_search_enabled: include_bodies,
                    bodies_checked: 0,
                    bodies_missing: 0,
                    encrypted_bodies_excluded: 0,
                    deduplicated_copies: 0,
                    allow_typos,
                    exact_only_terms: parsed.exact_only_terms(),
                };
                let mut problems = Vec::new();

                struct RankedHit {
                    tier: MatchTier,
                    score: i32,
                    timestamp: i64,
                    account: String,
                    folder: String,
                    uid: u32,
                    locations: Vec<MessageLocation>,
                    payload: Value,
                }
                let mut deduped: HashMap<String, RankedHit> = HashMap::new();

                for i in indices {
                    let mb = &mut self.accounts[i];
                    let acct_email = mb.config.email.clone();
                    coverage.accounts_searched.push(acct_email.clone());

                    let folder_lists: Result<Vec<(Folder, Vec<Message>)>, String> = match scope {
                        SearchScope::LocalCache => {
                            let c = cache.as_ref().ok_or("local cache unavailable")?;
                            let folders = c.load_folders(mb.id);
                            let mut out = Vec::new();
                            for f in folders {
                                if !include_trash_spam
                                    && matches!(f.kind, FolderKind::Trash | FolderKind::Junk)
                                {
                                    coverage
                                        .folders_skipped
                                        .push(format!("{acct_email}:{}", f.path));
                                    continue;
                                }
                                let msgs = c.load_messages(mb.id, &f.path, f.id);
                                out.push((f, msgs));
                            }
                            Ok(out)
                        }
                        SearchScope::Folder => mb
                            .connect()
                            .and_then(|_| mb.folder(&folder_name))
                            .and_then(|f| mb.list(&f).map(|l| vec![(f, l)])),
                        SearchScope::AllFolders => mb.connect().map(|_| {
                            let folders = mb.folders.clone();
                            let mut out = Vec::new();
                            for f in folders {
                                if !include_trash_spam
                                    && matches!(f.kind, FolderKind::Trash | FolderKind::Junk)
                                {
                                    coverage
                                        .folders_skipped
                                        .push(format!("{acct_email}:{}", f.path));
                                    continue;
                                }
                                match mb.list(&f) {
                                    Ok(msgs) => out.push((f, msgs)),
                                    Err(e) => {
                                        problems.push(format!("{}:{}: {e}", mb.label(), f.path));
                                        coverage.failures.push(ScopeFailure {
                                            account: acct_email.clone(),
                                            folder: Some(f.path.clone()),
                                            error: e,
                                        });
                                    }
                                }
                            }
                            out
                        }),
                    };

                    match folder_lists {
                        Ok(lists) => {
                            for (folder, msgs) in lists {
                                let mut fc = FolderCoverage {
                                    account: acct_email.clone(),
                                    folder: folder.path.clone(),
                                    scanned_messages: msgs.len(),
                                    ..Default::default()
                                };
                                for m in &msgs {
                                    if unread_only && !m.unread {
                                        continue;
                                    }
                                    let check = cache.as_ref().and_then(|c| {
                                        c.load_sender_check(mb.id, &folder.path, m.uid)
                                    });
                                    let encrypted = is_encrypted_message(m, check.as_ref());
                                    let cached_body = if !include_bodies {
                                        None
                                    } else if encrypted {
                                        fc.encrypted_excluded += 1;
                                        coverage.encrypted_bodies_excluded += 1;
                                        None
                                    } else {
                                        match cache
                                            .as_ref()
                                            .and_then(|c| c.load_body(mb.id, &folder.path, m.uid))
                                        {
                                            Some(raw) => {
                                                fc.bodies_checked += 1;
                                                coverage.bodies_checked += 1;
                                                Some(readable_text(&raw))
                                            }
                                            None => {
                                                fc.bodies_missing += 1;
                                                coverage.bodies_missing += 1;
                                                None
                                            }
                                        }
                                    };
                                    let att_names: Vec<String> = if m.has_attachment {
                                        cache
                                            .as_ref()
                                            .map(|c| {
                                                c.load_attachments(mb.id, &folder.path, m.uid)
                                                    .into_iter()
                                                    .map(|a| a.name)
                                                    .collect()
                                            })
                                            .unwrap_or_default()
                                    } else {
                                        Vec::new()
                                    };
                                    if m.has_attachment && att_names.is_empty() {
                                        fc.attachment_names_missing += 1;
                                    }
                                    let body = if encrypted {
                                        BodySource::Excluded
                                    } else if let Some(text) = cached_body.as_deref() {
                                        if text.chars().nth(super::search::BODY_CHARS_MAX).is_some()
                                        {
                                            fc.bodies_truncated += 1;
                                        }
                                        BodySource::Available(text)
                                    } else {
                                        BodySource::NotLoaded
                                    };
                                    let doc = SearchDocument::from_message(m, body, &att_names);
                                    let EvalOutcome::Matched(ev) =
                                        evaluate_document(&parsed, &doc, typo_mode)
                                    else {
                                        continue;
                                    };
                                    let dkey = dedupe_key(
                                        &acct_email,
                                        &m.message_id,
                                        &m.from_addr,
                                        m.timestamp,
                                        &folder.path,
                                        m.uid,
                                    );
                                    let loc = MessageLocation {
                                        folder: folder.path.clone(),
                                        uid: m.uid,
                                    };
                                    if let Some(existing) = deduped.get_mut(&dkey) {
                                        coverage.deduplicated_copies += 1;
                                        if !existing.locations.contains(&loc) {
                                            existing.locations.push(loc);
                                        }
                                        continue;
                                    }
                                    let mut payload = summary(mb, &folder.path, m);
                                    payload["message_id"] = json!(m.message_id);
                                    payload["match_tier"] = json!(ev.tier.as_str());
                                    payload["match_reasons"] = json!(ev.reasons);
                                    payload["matched_fields"] = json!(ev.matched_fields);
                                    if let Some(ex) = ev.excerpt {
                                        payload["excerpt"] = json!(ex);
                                    }
                                    deduped.insert(
                                        dkey,
                                        RankedHit {
                                            tier: ev.tier,
                                            score: ev.score,
                                            timestamp: m.timestamp,
                                            account: acct_email.clone(),
                                            folder: folder.path.clone(),
                                            uid: m.uid,
                                            locations: vec![loc],
                                            payload,
                                        },
                                    );
                                }
                                coverage.folders_searched.push(fc);
                            }
                        }
                        Err(e) => {
                            problems.push(format!("{}: {e}", mb.label()));
                            coverage.failures.push(ScopeFailure {
                                account: acct_email,
                                folder: (scope == SearchScope::Folder).then(|| folder_name.clone()),
                                error: e,
                            });
                        }
                    }
                }

                let mut hits: Vec<RankedHit> = deduped.into_values().collect();
                hits.sort_by(|a, b| {
                    b.tier
                        .cmp(&a.tier)
                        .then(b.score.cmp(&a.score))
                        .then(b.timestamp.cmp(&a.timestamp))
                        .then(a.account.cmp(&b.account))
                        .then(a.folder.cmp(&b.folder))
                        .then(b.uid.cmp(&a.uid))
                });
                let total = hits.len();
                coverage.finalize(total);
                let messages: Vec<Value> = hits
                    .into_iter()
                    .skip(offset)
                    .take(limit)
                    .map(|mut h| {
                        h.payload["locations"] = json!(h.locations);
                        h.payload
                    })
                    .collect();
                let next_offset = offset + messages.len();
                let has_more = next_offset < total;
                Ok(json!({
                    "total_matches": total,
                    "offset": offset,
                    "has_more": has_more,
                    "next_cursor": has_more.then(|| encode_cursor(fp, next_offset)),
                    "coverage": coverage,
                    "messages": messages,
                    "errors": problems,
                }))
            }
            "peek_message" | "read_message" => {
                let uid = uid()?;
                let is_peek = name == "peek_message";
                let cache_only = is_peek
                    && args
                        .get("cache_only")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                let mark_read = !is_peek
                    && !self.read_only
                    && args
                        .get("mark_read")
                        .and_then(Value::as_bool)
                        .unwrap_or(true);
                let mb = self.account(account_key.as_deref())?;
                let cache = Cache::open().ok();
                let (folder_path, m, body) = if cache_only {
                    let c = cache.as_ref().ok_or("local SQLite cache is unavailable")?;
                    let folder = c
                        .load_folders(mb.id)
                        .into_iter()
                        .find(|f| {
                            f.path == folder_name
                                || f.name.eq_ignore_ascii_case(&folder_name)
                                || (folder_name.eq_ignore_ascii_case("inbox")
                                    && f.kind == FolderKind::Inbox)
                        })
                        .ok_or_else(|| {
                            format!(
                                "cached folder {folder_name:?} not found in {}",
                                mb.config.email
                            )
                        })?;
                    let msg = c
                        .load_messages(mb.id, &folder.path, folder.id)
                        .into_iter()
                        .find(|x| x.uid == uid)
                        .ok_or_else(|| format!("no cached message uid {uid} in {}", folder.path))?;
                    let body_text = c
                        .load_body(mb.id, &folder.path, uid)
                        .map(|b| readable_text(&b))
                        .unwrap_or_default();
                    (folder.path, msg, body_text)
                } else {
                    mb.connect()?;
                    let folder = mb.folder(&folder_name)?;
                    let (msg, body_text) = mb.body(&folder, uid)?;
                    (folder.path, msg, body_text)
                };
                let marked_read = m.unread
                    && mark_read
                    && mb
                        .mutate(
                            MailRequest::SetSeen {
                                path: folder_path.clone(),
                                uid,
                                seen: true,
                            },
                            &folder_path,
                            vec![uid],
                        )
                        .is_ok();
                let mut value = summary(mb, &folder_path, &m);
                value["cc"] = json!(m.cc);
                value["reply_to"] = json!(m.reply_to);
                value["message_id"] = json!(m.message_id);
                value["references"] = json!(m.references);
                value["marked_read"] = json!(marked_read);
                if let Some(c) = cache.as_ref() {
                    let atts: Vec<String> = c
                        .load_attachments(mb.id, &folder_path, uid)
                        .into_iter()
                        .map(|a| a.name)
                        .collect();
                    if !atts.is_empty() || is_peek {
                        value["attachment_names"] = json!(atts);
                    }
                    if let Some(sc) = c.load_sender_check(mb.id, &folder_path, uid) {
                        value["sender_check"] = json!({
                            "trust": format!("{:?}", sc.trust).to_lowercase(),
                            "summary": sc.summary,
                            "encrypted": sc.pgp.as_ref().is_some_and(|p| p.encrypted),
                            "has_unsubscribe": sc.unsubscribe.is_some(),
                        });
                    }
                }
                value["truncated"] = json!(body.len() > BODY_LIMIT);
                value["body"] = json!(truncate(body));
                Ok(value)
            }
            "send_message" | "save_draft" => {
                let sig_store = load_signatures_for_accounts(&self.accounts);
                let opts = rich_options_from_args(args);
                let sig_arg = args.get("signature_id").and_then(Value::as_str);
                let mb = self.account(account_key.as_deref())?;
                mb.connect()?;
                let acct_email = mb.config.email.clone();
                let sig = resolve_signature(&sig_store, sig_arg, &acct_email);
                let raw_body = str_arg("body").unwrap_or_default();
                let mut out = blank_message();
                out.to = str_arg("to").unwrap_or_default();
                out.cc = str_arg("cc").unwrap_or_default();
                out.bcc = str_arg("bcc").unwrap_or_default();
                out.subject = str_arg("subject").unwrap_or_default();
                out.body = compose_body_to_plain(&raw_body, sig);
                out.html = compose_rich_to_html(&raw_body, &opts, sig);
                out.send_at = args.get("send_at").and_then(Value::as_i64);
                if name == "send_message" {
                    if out.to.trim().is_empty() {
                        return Err("to is required".into());
                    }
                    let combined = format!("{},{},{}", out.to, out.cc, out.bcc)
                        .trim_matches(',')
                        .replace(",,", ",");
                    if let Some(bad) = worker::invalid_recipient(&combined) {
                        return Err(format!("invalid recipient: {bad}"));
                    }
                    let delivery = mb.send_mail_outcome(out)?;
                    let (state, reason) = match &delivery {
                        SendDelivery::ConfirmedSent => ("confirmed_sent", None),
                        SendDelivery::QueuedOutbox => ("queued", None),
                        SendDelivery::UnconfirmedUnknown(r) => ("unknown", Some(r.as_str())),
                    };
                    return Ok(json!({
                        "status": delivery.status_text(),
                        "delivery_state": state,
                        "reason": reason,
                        "from": mb.config.email,
                    }));
                }
                if let Some(draft_uid) = args.get("draft_uid").and_then(Value::as_u64) {
                    let drafts = mb
                        .kind(FolderKind::Drafts)
                        .ok_or("this account has no Drafts folder")?;
                    out.draft_origin = Some(DraftOrigin {
                        account_id: mb.id,
                        folder_id: drafts.id,
                        path: drafts.path,
                        uid: draft_uid as u32,
                    });
                }
                mb.save_draft(out)?;
                Ok(json!({ "status": "draft saved", "account": mb.config.email }))
            }
            "prepare_reply" | "reply" | "forward" => {
                let uid = uid()?;
                let reply = name != "forward";
                let as_draft = name == "prepare_reply"
                    || args.get("draft").and_then(Value::as_bool).unwrap_or(reply);
                let note = str_arg("body").unwrap_or_default();
                let mb = self.account(account_key.as_deref())?;
                mb.connect()?;
                let folder = mb.folder(&folder_name)?;
                let (m, original) = mb.body(&folder, uid)?;
                let own: Vec<String> = std::iter::once(mb.config.email.to_lowercase())
                    .chain(mb.config.aliases.iter().map(|a| a.address().to_lowercase()))
                    .collect();
                let sender = if m.from_name.is_empty() {
                    m.from_addr.clone()
                } else {
                    format!("{} <{}>", m.from_name, m.from_addr)
                };
                let mut out = blank_message();
                let check = Cache::open()
                    .ok()
                    .and_then(|c| c.load_sender_check(mb.id, &folder.path, m.uid));
                if is_encrypted_message(&m, check.as_ref()) {
                    return Err(
                        "Cannot automatically quote encrypted mail into an unencrypted message."
                            .into(),
                    );
                }
                if reply {
                    if note.trim().is_empty() && !as_draft {
                        return Err("A reply needs a message.".into());
                    }
                    if original.trim().is_empty() {
                        return Err("Full message not available to quote.".into());
                    }
                    let targets = super::reply::recipients(
                        &m.from_addr,
                        &m.reply_to,
                        &m.to,
                        &m.cc,
                        &own,
                        args.get("reply_all")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                    )?;
                    let verified = check.as_ref().is_some_and(|c| c.trust == SenderTrust::Pass);
                    if (!verified || targets.redirected)
                        && !as_draft
                        && str_arg("confirm_to").as_deref() != Some(targets.to.as_str())
                    {
                        return Err(format!(
                            "Sender or Reply-To needs review. Verify {} and save a draft or pass its exact address as confirm_to.",
                            targets.to
                        ));
                    }
                    if !as_draft
                        && !targets.cc.is_empty()
                        && str_arg("confirm_cc").as_deref() != Some(&targets.cc)
                    {
                        return Err("Reply All requires the exact copied addresses in confirm_cc. Use prepare_reply to review.".into());
                    }
                    out.to = targets.to;
                    out.cc = targets.cc;
                    out.subject = if m.subject.to_lowercase().starts_with("re:") {
                        m.subject.clone()
                    } else {
                        format!("Re: {}", m.subject)
                    };
                    out.in_reply_to = m.message_id.clone();
                    out.references = super::reply::references(&m.references, &m.message_id);
                    out.body = note + &super::reply::quote(&m.date, &sender, &original);
                    if name == "prepare_reply" {
                        let id = new_agent_draft_id();
                        let mut queue = AgentDraftStore::default();
                        queue.stage(AgentDraft {
                            id: id.clone(),
                            account: mb.id.to_string(),
                            to: out.to.clone(),
                            cc: out.cc.clone(),
                            subject: out.subject,
                            body: out.body,
                            created_at: unix_now(),
                            context: super::agent_drafts::DraftContext {
                                source: Some(super::MessageSource {
                                    account_id: mb.id,
                                    folder: folder.path,
                                    uid,
                                }),
                                in_reply_to: (!m.message_id.is_empty())
                                    .then(|| m.message_id.clone()),
                                references: out.references,
                                reply_target: Some(super::mailbox::thread_key_for_message(
                                    mb.id, &m,
                                )),
                                reply_warning: (!verified || targets.redirected).then(|| {
                                    "Verify sender authentication and reply address.".into()
                                }),
                                ..Default::default()
                            },
                            ..Default::default()
                        });
                        queue.save()?;
                        return Ok(
                            json!({"status":"staged","draft_id":id,"to":out.to,"cc":out.cc,"parent":m.message_id,"verified":verified}),
                        );
                    }
                    out.html =
                        compose_rich_to_html(&out.body, &RichComposeOptions::default(), None);
                } else {
                    out.to = str_arg("to").ok_or("to is required")?;
                    out.subject = if m.subject.to_lowercase().starts_with("fwd:") {
                        m.subject.clone()
                    } else {
                        format!("Fwd: {}", m.subject)
                    };
                    out.body = format!(
                        "{note}\n\n---------- Forwarded message ----------\nFrom: {sender}\nDate: {}\nSubject: {}\nTo: {}\n\n{original}",
                        m.date, m.subject, m.to
                    );
                }
                if as_draft {
                    mb.save_draft(out)?;
                    return Ok(json!({ "status": "draft saved" }));
                }
                let status = mb.send_mail(out)?;
                if name == "reply" {
                    let _ = mb.mutate(
                        MailRequest::SetSeen {
                            path: folder.path.clone(),
                            uid,
                            seen: true,
                        },
                        &folder.path,
                        vec![uid],
                    );
                }
                Ok(json!({ "status": status }))
            }
            "update_messages" => {
                let action = str_arg("action").ok_or("action is required")?;
                let uids: Vec<u32> = args
                    .get("uids")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Value::as_u64)
                            .map(|u| u as u32)
                            .collect()
                    })
                    .unwrap_or_default();
                if uids.is_empty() {
                    return Err("uids is required".into());
                }
                let mb = self.account(account_key.as_deref())?;
                mb.connect()?;
                let folder = mb.folder(&folder_name)?;
                let path = folder.path.clone();
                let dest = match action.as_str() {
                    "archive" => Some(
                        mb.kind(FolderKind::Archive)
                            .ok_or("this account has no Archive folder")?
                            .path,
                    ),
                    "trash" => Some(
                        mb.kind(FolderKind::Trash)
                            .ok_or("this account has no Trash folder")?
                            .path,
                    ),
                    "spam" => Some(
                        mb.kind(FolderKind::Junk)
                            .ok_or("this account has no Spam folder")?
                            .path,
                    ),
                    "move" => Some(
                        mb.folder(
                            &str_arg("destination").ok_or("destination is required for move")?,
                        )?
                        .path,
                    ),
                    _ => None,
                };
                match (action.as_str(), dest) {
                    ("spam", Some(dest)) => {
                        for &uid in &uids {
                            mb.send(MailRequest::MarkSpam {
                                path: path.clone(),
                                uid,
                                dest: dest.clone(),
                            })?;
                        }
                        mb.mutate(MailRequest::RefreshUnread, &path, uids.clone())?;
                    }
                    (_, Some(dest)) => {
                        mb.mutate(
                            MailRequest::MoveMessages {
                                path: path.clone(),
                                uids: uids.clone(),
                                dest,
                            },
                            &path,
                            uids.clone(),
                        )?;
                    }
                    ("read" | "unread", None) => {
                        for &uid in &uids {
                            mb.send(MailRequest::SetSeen {
                                path: path.clone(),
                                uid,
                                seen: action == "read",
                            })?;
                        }
                        mb.mutate(MailRequest::RefreshUnread, &path, uids.clone())?;
                    }
                    ("star" | "unstar", None) => {
                        for &uid in &uids {
                            mb.send(MailRequest::SetFlagged {
                                path: path.clone(),
                                uid,
                                flagged: action == "star",
                            })?;
                        }
                        mb.mutate(MailRequest::RefreshUnread, &path, uids.clone())?;
                    }
                    _ => return Err(format!("unknown action {action:?}")),
                }
                for uid in &uids {
                    mb.messages.remove(&(path.clone(), *uid));
                }
                Ok(json!({ "status": "done", "action": action, "count": uids.len() }))
            }
            other => Err(format!("unknown tool {other:?}")),
        }
    }
}

/// Entry point for `megamail mcp [--read-only]`.
pub fn run_mcp_stdio(read_only: bool) -> i32 {
    let accounts = match config::load_profiles_existing() {
        Ok(list) => list,
        Err(error) => {
            eprintln!("megamail mcp: could not read MegaMail's accounts: {error}");
            return 1;
        }
    };
    let accounts: Vec<Mailbox> = accounts
        .into_iter()
        .filter(|(_, c)| c.enabled)
        .map(|(id, config)| Mailbox {
            id,
            config,
            tx: None,
            rx: None,
            folders: Vec::new(),
            messages: HashMap::new(),
            last_error: None,
        })
        .collect();
    eprintln!(
        "megamail mcp: {} account(s){}",
        accounts.len(),
        if read_only { ", read-only" } else { "" }
    );
    let mut server = Server {
        accounts,
        read_only,
    };
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let request: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                let _ = writeln!(
                    stdout,
                    "{}",
                    json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": e.to_string() } })
                );
                let _ = stdout.flush();
                continue;
            }
        };
        let Some(id) = request.get("id").cloned() else {
            continue;
        };
        let method = request
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let params = request.get("params").cloned().unwrap_or(Value::Null);
        let reply = match method {
            "initialize" => Ok(json!({
                "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL_VERSION),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "megamail", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Email for every account saved in MegaMail. Start with list_accounts or list_messages (no account = unified inbox). Messages are addressed by account + folder + uid.",
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(server.tools()),
            "tools/call" => {
                let name = params
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                Ok(match server.call(&name, &args) {
                    Ok(value) => json!({
                        "content": [{
                            "type": "text",
                            "text": serde_json::to_string_pretty(&value).unwrap_or_default()
                        }],
                        "structuredContent": if value.is_object() {
                            value
                        } else {
                            json!({ "result": value })
                        }
                    }),
                    Err(error) => json!({
                        "content": [{ "type": "text", "text": error }],
                        "isError": true
                    }),
                })
            }
            _ => Err(json!({ "code": -32601, "message": format!("method not found: {method}") })),
        };
        let response = match reply {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err(error) => json!({ "jsonrpc": "2.0", "id": id, "error": error }),
        };
        if writeln!(stdout, "{response}")
            .and_then(|_| stdout.flush())
            .is_err()
        {
            break;
        }
    }
    0
}

fn rich_options_from_args(args: &Value) -> RichComposeOptions {
    let align = args
        .get("align")
        .and_then(Value::as_str)
        .map(TextAlign::parse)
        .unwrap_or_default();
    let font = args
        .get("font")
        .and_then(Value::as_str)
        .map(ComposeFont::parse)
        .unwrap_or_default();
    let font_size_px = args
        .get("font_size_px")
        .and_then(Value::as_u64)
        .map(|n| (n as u16).clamp(11, 24))
        .unwrap_or(15);
    let text_color_hex = args
        .get("text_color_hex")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    RichComposeOptions {
        align,
        font,
        font_size_px,
        text_color_hex,
    }
}

fn load_signatures_for_accounts(accounts: &[Mailbox]) -> SignatureStore {
    let primary_name = accounts
        .first()
        .map(|a| a.config.name.as_str())
        .unwrap_or("Daniel");
    let primary_domain = accounts
        .first()
        .and_then(|a| a.config.email.split('@').nth(1))
        .unwrap_or("");
    SignatureStore::load_or_seed(primary_name, primary_domain)
}

fn resolve_signature<'a>(
    store: &'a SignatureStore,
    sig_arg: Option<&str>,
    account_email: &str,
) -> Option<&'a EmailSignature> {
    match sig_arg.map(str::trim) {
        Some(s) if s.eq_ignore_ascii_case("none") || s.is_empty() => None,
        Some(id) => store.get(id).or_else(|| {
            let needle = id.to_ascii_lowercase();
            store
                .signatures
                .iter()
                .find(|s| s.name.to_ascii_lowercase() == needle)
        }),
        None => store.default_for(account_email),
    }
}

enum SendDelivery {
    ConfirmedSent,
    QueuedOutbox,
    UnconfirmedUnknown(String),
}

impl SendDelivery {
    fn status_text(&self) -> &'static str {
        match self {
            Self::ConfirmedSent => "sent",
            Self::QueuedOutbox => "queued in the Outbox (scheduled or will retry)",
            Self::UnconfirmedUnknown(_) => "handed to the server; delivery unconfirmed",
        }
    }
}

fn mass_send_status(
    confirmed: usize,
    queued: usize,
    unknown: usize,
    failed: usize,
) -> &'static str {
    let attempted = confirmed + queued + unknown + failed;
    if attempted == 0 {
        "none_attempted"
    } else if confirmed == attempted {
        "sent"
    } else if queued == attempted {
        "queued"
    } else if unknown == attempted {
        "unknown"
    } else if failed == attempted {
        "failed"
    } else {
        "partial"
    }
}

fn find_snippet<'a>(store: &'a SnippetStore, key: &str) -> Option<&'a QuickSnippet> {
    let k = key.trim();
    store.get(k).or_else(|| {
        let low = k.to_ascii_lowercase();
        store
            .snippets
            .iter()
            .find(|s| s.name.to_ascii_lowercase() == low)
    })
}

fn snippet_rich_options(t: &QuickSnippet) -> RichComposeOptions {
    RichComposeOptions {
        align: t.align,
        font: t.font,
        font_size_px: t.font_size_px.clamp(11, 24),
        text_color_hex: t.text_color_hex.clone(),
    }
}

fn snippet_vars(t: &QuickSnippet) -> Vec<String> {
    let probe = MassRecipient::default();
    render_template(&t.subject, &probe)
        .tokens
        .into_iter()
        .chain(render_template(&t.body, &probe).tokens)
        .map(|tok| tok.key)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn vars_map_from_args(args: &Value) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Some(obj) = args.get("vars").and_then(Value::as_object) {
        for (k, v) in obj {
            let val = match v {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                Value::Bool(b) => b.to_string(),
                _ => continue,
            };
            let key = k.trim().to_ascii_lowercase().replace(['-', ' '], "_");
            if !key.is_empty() {
                out.insert(key, val);
            }
        }
    }
    out
}

fn recipient_from_args(args: &Value) -> MassRecipient {
    let vars = vars_map_from_args(args);
    let email = args
        .get("to")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or_else(|| vars.get("email").cloned())
        .unwrap_or_default();
    let name = args
        .get("recipient_name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or_else(|| vars.get("full_name").or_else(|| vars.get("name")).cloned())
        .unwrap_or_default();
    MassRecipient {
        email,
        name,
        vars,
        ..Default::default()
    }
}

fn is_encrypted_message(m: &Message, check: Option<&SenderCheck>) -> bool {
    preview_is_encrypted(&m.preview)
        || check
            .and_then(|c| c.pgp.as_ref())
            .is_some_and(|p| p.encrypted)
}

fn parse_single_addr(raw: &str) -> Option<String> {
    let t = raw.trim();
    let candidate = if let (Some(l), Some(r)) = (t.rfind('<'), t.rfind('>'))
        && l < r
    {
        t[l + 1..r].trim()
    } else {
        t
    };
    valid_email(candidate).then(|| candidate.to_ascii_lowercase())
}

/// Evaluate mandatory safety guards for draft-only automation (headers only, never body text).
fn draft_automation_blocks(
    m: &Message,
    check: Option<&SenderCheck>,
    account_email: &str,
    aliases: &[String],
    require_verified: bool,
) -> (Option<String>, Vec<&'static str>) {
    let mut blocks = Vec::new();
    if is_encrypted_message(m, check) {
        blocks.push("encrypted_message");
    }

    let from_clean = parse_single_addr(&m.from_addr);
    let reply_raw = m.reply_to.trim();
    let (target_to, rt_differs) = if !reply_raw.is_empty() {
        let parts: Vec<&str> = reply_raw
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if parts.len() == 1
            && let Some(rt) = parse_single_addr(parts[0])
        {
            let differs = from_clean
                .as_deref()
                .and_then(|a| a.split_once('@').map(|(_, d)| d))
                .zip(rt.split_once('@').map(|(_, d)| d))
                .is_some_and(|(fd, rd)| !fd.eq_ignore_ascii_case(rd));
            (Some(rt), differs)
        } else {
            blocks.push("invalid_reply_target");
            (None, false)
        }
    } else if let Some(ref f) = from_clean {
        (Some(f.clone()), false)
    } else {
        blocks.push("invalid_reply_target");
        (None, false)
    };
    if rt_differs && require_verified {
        blocks.push("reply_to_domain_mismatch");
    }

    let is_self = |addr: &str| {
        parse_single_addr(addr).is_some_and(|c| {
            c.eq_ignore_ascii_case(account_email.trim())
                || aliases.iter().any(|a| a.trim().eq_ignore_ascii_case(&c))
        })
    };
    if is_self(&m.from_addr) || target_to.as_deref().is_some_and(is_self) {
        blocks.push("self_address");
    }

    match check.map(|c| c.trust) {
        Some(SenderTrust::Fail) => blocks.push("dmarc_failed"),
        Some(SenderTrust::Suspicious) => blocks.push("suspicious_sender"),
        Some(SenderTrust::Unverified) | None if require_verified => {
            blocks.push("uncertain_identity")
        }
        _ => {}
    }

    let from_low = m.from_addr.trim().to_ascii_lowercase();
    let local = from_low.split('@').next().unwrap_or("");
    let subj_low = m.subject.trim().to_ascii_lowercase();
    let prev_low = m.preview.trim().to_ascii_lowercase();
    if matches!(local, "mailer-daemon" | "postmaster")
        || local.starts_with("bounce")
        || local.starts_with("bounces+")
        || local.starts_with("srs0=")
        || [
            "undelivered mail",
            "delivery status notification",
            "mail delivery failed",
            "failure notice",
            "returned mail",
            "undeliverable:",
        ]
        .iter()
        .any(|p| subj_low.contains(p))
    {
        blocks.push("bounce_or_dsn");
    }
    if [
        "automatic reply",
        "auto-reply",
        "autoreply",
        "out of office",
        "ooo:",
        "abwesenheitsnotiz",
        "vacation reply",
    ]
    .iter()
    .any(|p| subj_low.contains(p) || prev_low.starts_with(p))
    {
        blocks.push("previous_auto_reply");
    }
    if check.is_some_and(|c| c.unsubscribe.is_some())
        || [
            "noreply",
            "no-reply",
            "donotreply",
            "do-not-reply",
            "newsletter",
            "notifications",
            "digest",
            "list-",
            "daemon",
        ]
        .iter()
        .any(|p| local.contains(p))
    {
        blocks.push("mailing_list_or_automated");
    }

    (target_to, blocks)
}

fn stage_into_queue(draft: AgentDraft) -> Result<(), String> {
    let mut queue = AgentDraftStore::default();
    queue.stage(draft);
    queue.save()
}

fn new_agent_draft_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    format!("agent-{}-{n}", unix_now())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_response_is_bound_to_the_selected_mailbox() {
        let event = WorkerEvent::Body {
            message_id: 42,
            path: "Sent".into(),
            body: "original".into(),
        };
        assert!(body_response(&event, "Inbox", 42, 42).is_none());
        assert_eq!(
            body_response(&event, "Sent", 42, 42).unwrap().unwrap(),
            "original"
        );
        let stale = WorkerEvent::MailboxEpochChanged {
            path: "Sent".into(),
            generation: 2,
            uid_validity: 3,
        };
        assert!(body_response(&stale, "Sent", 42, 42).unwrap().is_err());
        let gone = WorkerEvent::Gone {
            message_id: 42,
            path: "Sent".into(),
            uid: 11,
        };
        assert!(body_response(&gone, "Sent", 42, 42).is_none());
    }

    #[test]
    fn html_becomes_readable_text() {
        let text = html_to_text(
            "<html><head><style>p{}</style></head><body><p>Hi &amp; welcome</p><ul><li>One</li></ul><p><a href=\"https://x.test/a\">link</a></p><script>x()</script></body></html>",
        );
        assert!(text.starts_with("Hi & welcome"), "{text}");
        assert!(text.contains("* One"), "{text}");
        assert!(text.contains("https://x.test/a"), "{text}");
        assert!(!text.contains("x()") && !text.contains("p{}"), "{text}");
    }

    #[test]
    fn mcp_tools_expose_agent_drafts_signatures_and_mass_email() {
        let server = Server {
            accounts: Vec::new(),
            read_only: false,
        };
        let tools_val = server.tools();
        let names: Vec<&str> = tools_val["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        assert!(names.contains(&"list_signatures"));
        assert!(names.contains(&"list_agent_drafts"));
        assert!(names.contains(&"stage_draft_for_review"));
        assert!(names.contains(&"send_mass_email"));
        assert!(names.contains(&"peek_message"));
        assert!(names.contains(&"list_templates"));
        assert!(names.contains(&"save_template"));
        assert!(names.contains(&"delete_template"));
        assert!(names.contains(&"render_template"));
        assert!(names.contains(&"stage_template_draft"));
        assert!(names.contains(&"replay_draft_automation"));

        // Read-only server exposes peek/templates/replay but blocks apply & write tools.
        let mut ro = Server {
            accounts: Vec::new(),
            read_only: true,
        };
        let ro_tools = ro.tools();
        let ro_names: Vec<&str> = ro_tools["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        assert!(ro_names.contains(&"peek_message"));
        assert!(ro_names.contains(&"list_templates"));
        assert!(ro_names.contains(&"render_template"));
        assert!(ro_names.contains(&"replay_draft_automation"));
        assert!(!ro_names.contains(&"save_template"));
        assert!(!ro_names.contains(&"stage_template_draft"));
        assert!(
            ro.call(
                "replay_draft_automation",
                &json!({ "template_id": "x", "apply": true })
            )
            .is_err()
        );
    }

    #[test]
    fn mass_outcomes_and_draft_automation_guards() {
        assert_eq!(mass_send_status(2, 0, 0, 0), "sent");
        assert_eq!(mass_send_status(0, 2, 0, 0), "queued");
        assert_eq!(mass_send_status(0, 0, 1, 0), "unknown");
        assert_eq!(mass_send_status(1, 1, 0, 0), "partial");
        assert_eq!(mass_send_status(1, 0, 1, 0), "partial");
        assert_eq!(mass_send_status(0, 0, 0, 2), "failed");

        let mut msg = Message {
            id: 1,
            account_id: 1,
            folder_id: 1,
            uid: 114,
            from_name: "Sender".into(),
            from_addr: "support@matari-audio.com".into(),
            reply_to: "external@customer.org".into(),
            to: "support@matari-audio.com".into(),
            cc: String::new(),
            subject: "Automatic reply: support".into(),
            preview: "Out of office".into(),
            body: String::new(),
            date: "2026-04-01".into(),
            timestamp: 1_775_001_600,
            unread: true,
            starred: false,
            keywords: Vec::new(),
            has_attachment: false,
            message_id: "<m1@host>".into(),
            references: String::new(),
            importance: megamail_core::models::Importance::Normal,
            due: 0,
        };
        let fail = SenderCheck {
            trust: SenderTrust::Fail,
            ..Default::default()
        };
        let (_, blocks) =
            draft_automation_blocks(&msg, Some(&fail), "support@matari-audio.com", &[], true);
        assert!(blocks.contains(&"dmarc_failed"));
        assert!(blocks.contains(&"self_address"));
        assert!(blocks.contains(&"reply_to_domain_mismatch"));
        assert!(blocks.contains(&"previous_auto_reply"));

        msg.from_addr = "ada@studio.org".into();
        msg.reply_to.clear();
        msg.subject = "Korrelate help".into();
        msg.preview = "Need activation help".into();
        let pass = SenderCheck {
            trust: SenderTrust::Pass,
            ..Default::default()
        };
        let (target, blocks) =
            draft_automation_blocks(&msg, Some(&pass), "support@matari-audio.com", &[], true);
        assert_eq!(target.as_deref(), Some("ada@studio.org"));
        assert!(blocks.is_empty(), "unexpected blocks: {blocks:?}");
    }

    #[test]
    fn mcp_rich_options_and_signature_resolution() {
        let args = json!({
            "align": "center",
            "font": "serif",
            "font_size_px": 17
        });
        let opts = rich_options_from_args(&args);
        assert_eq!(opts.align, TextAlign::Center);
        assert_eq!(opts.font, ComposeFont::Serif);
        assert_eq!(opts.font_size_px, 17);

        let store = SignatureStore::seeded("Daniel", "matari-audio.com");
        assert!(resolve_signature(&store, Some("none"), "daniel@matari-audio.com").is_none());
        assert_eq!(
            resolve_signature(&store, Some("sig-executive"), "daniel@matari-audio.com")
                .map(|s| s.id.as_str()),
            Some("sig-executive")
        );
        assert_eq!(
            resolve_signature(&store, Some("Executive Card"), "daniel@matari-audio.com")
                .map(|s| s.id.as_str()),
            Some("sig-executive")
        );
    }
}
