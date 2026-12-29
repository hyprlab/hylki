//! Business-owner Catch-up and Paper Trail financial ledger engine.
//!
//! Computes an actionable, strictly read-only overview from already-loaded
//! thread summaries and cached message metadata — zero I/O and zero unread
//! mutations until the user deliberately opens a source thread.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

use chrono::{Local, TimeZone as _};

use crate::store::agent_drafts::AgentDraftSummary;
use crate::store::triage::{
    PaperTrailEvidence, PaperTrailKind, TriageState, extract_deadline_from_text,
    extract_paper_trail_evidence, format_currency_amount, is_auto_reply_message, normalize_email,
};
use crate::store::types::{DmarcStatus, FolderKind, SplitKind};

/// Active filter lens in [`crate::views::catch_up::CatchUpView`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CatchUpFilter {
    #[default]
    All,
    OweReply,
    Waiting,
    Finance,
    Deadlines,
}

impl CatchUpFilter {
    pub fn label(self) -> &'static str {
        match self {
            CatchUpFilter::All => "All",
            CatchUpFilter::OweReply => "Owe reply",
            CatchUpFilter::Waiting => "Waiting",
            CatchUpFilter::Finance => "Finance",
            CatchUpFilter::Deadlines => "Deadlines",
        }
    }
}

/// Per-message input fed into [`build_catch_up_snapshot`].
#[derive(Clone, Debug)]
pub struct CatchUpMessageInput {
    pub message_key: String,
    pub sender_name: String,
    pub sender_email: String,
    pub subject: String,
    pub text: String,
    pub timestamp_secs: i64,
    pub has_attachment: bool,
    pub attachment_names: Vec<String>,
    pub due_ts: Option<i64>,
}

/// Per-thread input fed into [`build_catch_up_snapshot`].
#[derive(Clone, Debug)]
pub struct CatchUpThreadInput {
    pub account_id: String,
    pub thread_id: String,
    pub account_label: String,
    pub folder_kind: FolderKind,
    pub split: SplitKind,
    pub sender_name: String,
    pub sender_email: String,
    pub subject: String,
    pub snippet: String,
    pub timestamp_label: String,
    pub sort_ts: i64,
    pub unread: bool,
    pub starred: bool,
    pub has_attachments: bool,
    pub dmarc: DmarcStatus,
    pub is_noisy_bot: bool,
    pub is_priority_alert: bool,
    pub has_list_hint: bool,
    pub copy_count: usize,
    pub avatar_path: Option<PathBuf>,
    pub messages: Vec<CatchUpMessageInput>,
}

/// Single-currency subtotal (different currencies are never summed together).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurrencyTotal {
    pub currency: String,
    pub minor_total: i64,
    pub formatted: String,
    pub count: usize,
}

/// Structured Paper Trail record indexed from any message in a thread.
#[derive(Clone, Debug)]
pub struct PaperTrailRecord {
    pub document_key: String,
    pub account_id: String,
    pub thread_id: String,
    pub account_label: String,
    pub vendor: String,
    pub kind: PaperTrailKind,
    pub subject: String,
    pub currency: Option<String>,
    pub amount_minor: Option<i64>,
    pub formatted_amount: Option<String>,
    pub date_label: String,
    pub month_key: String,
    pub month_label: String,
    pub due_label: Option<String>,
    pub is_overdue: bool,
    pub failed_charge: bool,
    pub missing_receipt: bool,
    pub duplicate: bool,
    pub evidence: String,
    pub reviewed: bool,
    pub paid: bool,
    pub unread: bool,
    pub sort_ts: i64,
}

impl PaperTrailRecord {
    pub fn needs_attention(&self) -> bool {
        self.failed_charge
            || self.is_overdue
            || (!self.reviewed && !self.paid)
            || (matches!(self.kind, PaperTrailKind::Invoice) && !self.paid)
    }
}

/// Paper Trail records grouped by `(month, vendor)` with per-currency totals.
#[derive(Clone, Debug)]
pub struct PaperTrailVendorGroup {
    pub vendor: String,
    pub month_key: String,
    pub month_label: String,
    pub records: Vec<PaperTrailRecord>,
    pub currency_totals: Vec<CurrencyTotal>,
}

/// Single actionable item in Catch-up (`Needs a decision`, `Owe reply`, `Waiting`, `Deadlines`).
#[derive(Clone, Debug)]
pub struct CatchUpItem {
    pub thread_id: String,
    pub account_label: String,
    pub sender_name: String,
    pub sender_email: String,
    pub subject: String,
    pub timestamp: String,
    pub sort_ts: i64,
    pub unread: bool,
    /// Lower is more urgent: 0 = critical (failed payment / overdue), 1 = high, 2 = standard.
    pub priority: u8,
    pub reason: String,
    pub due_ts: Option<i64>,
    pub is_overdue: bool,
    pub owner: Option<String>,
    pub resolved: bool,
    pub dmarc: DmarcStatus,
    pub has_attachments: bool,
    pub avatar_path: Option<PathBuf>,
}

/// Complete, read-only Catch-up snapshot rendered by [`crate::views::catch_up::CatchUpView`].
#[derive(Clone, Debug, Default)]
pub struct CatchUpSnapshot {
    pub date_heading: String,
    pub needs_decision: Vec<CatchUpItem>,
    pub owe_reply: Vec<CatchUpItem>,
    pub waiting: Vec<CatchUpItem>,
    pub deadlines: Vec<CatchUpItem>,
    pub finance_records: Vec<PaperTrailRecord>,
    pub finance_groups: Vec<PaperTrailVendorGroup>,
    pub currency_totals: Vec<CurrencyTotal>,
    pub review_queue: Vec<AgentDraftSummary>,
    pub active_subscriptions_count: usize,
    pub open_count: usize,
    pub owe_reply_count: usize,
    pub waiting_count: usize,
    pub finance_attention_count: usize,
    pub deadlines_count: usize,
}

fn month_info(ts: i64) -> (String, String) {
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|dt| {
            (
                dt.format("%Y-%m").to_string(),
                dt.format("%B %Y").to_string(),
            )
        })
        .unwrap_or_else(|| ("0000-00".to_owned(), "Undated".to_owned()))
}

fn format_due_short(ts: i64, now: i64) -> String {
    let delta = ts - now;
    if delta < 0 {
        format!("Overdue {}d", ((-delta) / 86_400).max(1))
    } else if delta < 86_400 {
        "Due today".to_owned()
    } else if delta < 2 * 86_400 {
        "Due tomorrow".to_owned()
    } else {
        Local
            .timestamp_opt(ts, 0)
            .single()
            .map(|dt| format!("Due {}", dt.format("%-d %b")))
            .unwrap_or_else(|| "Due soon".to_owned())
    }
}

fn age_label(ts: i64, now: i64) -> String {
    let delta = (now - ts).max(0);
    if delta >= 86_400 {
        format!("{}d", delta / 86_400)
    } else if delta >= 3_600 {
        format!("{}h", delta / 3_600)
    } else {
        format!("{}m", (delta / 60).max(1))
    }
}

fn is_self_email(email: &str, self_emails: &[String]) -> bool {
    let norm = normalize_email(email);
    !norm.is_empty() && self_emails.iter().any(|s| s == &norm)
}

fn is_support_intake(subject_l: &str, snippet_l: &str, account_label_l: &str) -> bool {
    account_label_l.contains("support")
        || [
            "freeze",
            "crash",
            "activation",
            "license",
            "installer",
            "bug",
            "quote",
            "seats",
            "pricing",
        ]
        .iter()
        .any(|h| subject_l.contains(h) || snippet_l.contains(h))
}

/// Inspect all messages in a thread so a later human follow-up never hides an invoice/receipt.
fn paper_trail_documents(
    t: &CatchUpThreadInput,
) -> Vec<(PaperTrailEvidence, Option<&CatchUpMessageInput>)> {
    let mut docs = Vec::new();
    for msg in t.messages.iter().rev() {
        let Some(ev) = extract_paper_trail_evidence(
            &msg.sender_name,
            &msg.sender_email,
            &msg.subject,
            &msg.text,
            &msg.attachment_names,
            msg.has_attachment,
            msg.timestamp_secs,
        ) else {
            continue;
        };
        // A reply inheriting an invoice subject isn't a second document.
        if msg
            .subject
            .trim_start()
            .get(..3)
            .is_some_and(|s| s.eq_ignore_ascii_case("re:"))
            && !msg.has_attachment
            && msg.attachment_names.is_empty()
            && !ev.failed_charge
        {
            continue;
        }
        docs.push((ev, Some(msg)));
    }
    if t.messages.is_empty()
        && let Some(ev) = extract_paper_trail_evidence(
            &t.sender_name,
            &t.sender_email,
            &t.subject,
            &t.snippet,
            &[],
            t.has_attachments,
            t.sort_ts,
        )
    {
        docs.push((ev, None));
    }
    docs
}

fn aggregate_currency_totals<'a>(
    records: impl Iterator<Item = &'a PaperTrailRecord>,
) -> Vec<CurrencyTotal> {
    let mut by_currency: BTreeMap<String, (i64, usize)> = BTreeMap::new();
    for rec in records {
        if !rec.duplicate
            && let (Some(curr), Some(amt)) = (&rec.currency, rec.amount_minor)
        {
            let e = by_currency.entry(curr.clone()).or_insert((0, 0));
            e.0 = e.0.saturating_add(amt);
            e.1 += 1;
        }
    }
    by_currency
        .into_iter()
        .map(|(currency, (minor_total, count))| CurrencyTotal {
            formatted: format_currency_amount(&currency, minor_total),
            currency,
            minor_total,
            count,
        })
        .collect()
}

fn make_item(
    t: &CatchUpThreadInput,
    priority: u8,
    reason: String,
    due_ts: Option<i64>,
    is_overdue: bool,
    owner: Option<String>,
    resolved: bool,
) -> CatchUpItem {
    CatchUpItem {
        thread_id: t.thread_id.clone(),
        account_label: t.account_label.clone(),
        sender_name: t.sender_name.clone(),
        sender_email: t.sender_email.clone(),
        subject: t.subject.clone(),
        timestamp: t.timestamp_label.clone(),
        sort_ts: t.sort_ts,
        unread: t.unread,
        priority,
        reason,
        due_ts,
        is_overdue,
        owner,
        resolved,
        dmarc: t.dmarc,
        has_attachments: t.has_attachments,
        avatar_path: t.avatar_path.clone(),
    }
}

/// Build the complete read-only [`CatchUpSnapshot`] from pre-loaded thread data.
/// Pure function: never mutates read flags or performs I/O.
pub fn build_catch_up_snapshot(
    threads: &[CatchUpThreadInput],
    self_emails: &[String],
    triage: &TriageState,
    review_queue: Vec<AgentDraftSummary>,
    active_subscriptions_count: usize,
    now: i64,
) -> CatchUpSnapshot {
    let norm_self: Vec<String> = self_emails
        .iter()
        .map(|e| normalize_email(e))
        .filter(|e| !e.is_empty())
        .collect();
    let date_heading = Local
        .timestamp_opt(now, 0)
        .single()
        .map(|dt| dt.format("%A, %B %-d").to_string())
        .unwrap_or_else(|| "Today".to_owned());

    let (mut needs_decision, mut owe_reply, mut waiting, mut deadlines, mut finance_records) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());

    let mut seen_documents = HashSet::new();
    for t in threads {
        if matches!(t.folder_kind, FolderKind::Trash | FolderKind::Spam) {
            continue;
        }
        let commitment = triage.commitment(&t.thread_id);
        let resolved = commitment.is_some_and(|c| c.resolved);
        let owner = commitment.and_then(|c| c.owner.clone());
        let reminder_ts = triage.reminders.get(&t.thread_id).copied();

        let (mut failed_charge, mut fin_due, mut fin_summary) = (false, None, None);
        for (ev, message) in paper_trail_documents(t) {
            let doc_ts = message.map_or(t.sort_ts, |m| m.timestamp_secs);
            let from_earlier = doc_ts < t.sort_ts
                || message.is_some_and(|m| {
                    t.messages
                        .last()
                        .is_some_and(|last| last.message_key != m.message_key)
                });
            let has_att = message.map_or(t.has_attachments, |m| {
                m.has_attachment || !m.attachment_names.is_empty()
            });
            let document_key = match message {
                Some(m) => format!("{}:{}", t.account_id, m.message_key),
                None => format!("{}:{}:{}", t.account_id, t.thread_id, t.sort_ts),
            };
            if !seen_documents.insert(document_key.clone()) {
                continue;
            }
            let (month_key, month_label) = month_info(doc_ts);
            let reviewed = triage.is_paper_trail_reviewed(&document_key);
            let paid = triage.is_paper_trail_paid(&document_key)
                || matches!(ev.kind, PaperTrailKind::Receipt);
            let due_ts = commitment.and_then(|c| c.due_at_ts).or(ev.due_ts);
            let is_overdue = due_ts.is_some_and(|ts| ts < now && !paid && !ev.refund);
            let due_label = due_ts
                .map(|ts| format_due_short(ts, now))
                .or_else(|| ev.due_label.clone());
            let formatted_amount = ev
                .currency
                .as_deref()
                .zip(ev.amount_minor)
                .map(|(c, a)| format_currency_amount(c, a));

            let mut evidence = vec![ev.summary.clone()];
            if from_earlier {
                evidence.push("Earlier message in thread".to_owned());
            }
            if t.copy_count > 1 {
                evidence.push(format!("{} folder copies deduplicated", t.copy_count));
            }
            if !failed_charge && fin_summary.is_none() || ev.failed_charge && !paid {
                fin_summary = Some(ev.summary);
            }
            failed_charge |= ev.failed_charge && !paid && !resolved;
            if let Some(ts) = due_ts
                && !paid
                && !resolved
            {
                fin_due = Some(fin_due.map_or(ts, |due: i64| due.min(ts)));
            }

            finance_records.push(PaperTrailRecord {
                document_key,
                account_id: t.account_id.clone(),
                thread_id: t.thread_id.clone(),
                account_label: t.account_label.clone(),
                vendor: ev.vendor,
                kind: ev.kind,
                subject: message.map_or(&t.subject, |m| &m.subject).clone(),
                currency: ev.currency,
                amount_minor: ev.amount_minor,
                formatted_amount,
                date_label: Local.timestamp_opt(doc_ts, 0).single().map_or_else(
                    || t.timestamp_label.clone(),
                    |dt| dt.format("%b %-d, %Y").to_string(),
                ),
                month_key,
                month_label,
                due_label,
                is_overdue,
                failed_charge: ev.failed_charge && !paid,
                missing_receipt: ev.missing_receipt && !has_att,
                duplicate: false,
                evidence: evidence.join(" · "),
                reviewed,
                paid,
                unread: t.unread,
                sort_ts: doc_ts,
            });
        }

        if triage.is_snoozed(&t.thread_id, now) {
            continue;
        }

        let last_human = t.messages.iter().rev().find(|m| {
            !is_auto_reply_message(
                &normalize_email(&m.sender_email),
                &m.subject.to_ascii_lowercase(),
                &m.text.to_ascii_lowercase(),
            )
        });
        let last_sender = last_human.map_or(t.sender_email.as_str(), |m| m.sender_email.as_str());
        let last_from_self =
            is_self_email(last_sender, &norm_self) || t.folder_kind == FolderKind::Sent;
        let last_ts = last_human
            .map(|m| m.timestamp_secs)
            .filter(|&ts| ts > 0)
            .unwrap_or(t.sort_ts);

        let due_ts = commitment
            .and_then(|c| c.due_at_ts)
            .or(reminder_ts)
            .or_else(|| t.messages.iter().rev().find_map(|m| m.due_ts))
            .or(fin_due)
            .or_else(|| {
                extract_deadline_from_text(&t.subject, &t.snippet, t.sort_ts).map(|(ts, _)| ts)
            });
        let due_label = due_ts.map(|ts| format_due_short(ts, now));
        let is_overdue = due_ts.is_some_and(|ts| ts < now);

        let waiting_active = reminder_ts.is_some()
            || commitment.is_some_and(|c| c.waiting)
                && !t.messages.iter().any(|m| {
                    let em = normalize_email(&m.sender_email);
                    m.timestamp_secs > commitment.map_or(0, |c| c.sent_at_ts)
                        && !is_self_email(&em, &norm_self)
                        && !is_auto_reply_message(
                            &em,
                            &m.subject.to_ascii_lowercase(),
                            &m.text.to_ascii_lowercase(),
                        )
                });

        if waiting_active
            || (last_from_self
                && !resolved
                && t.folder_kind == FolderKind::Sent
                && now - last_ts <= 14 * 86_400
                && !t.is_noisy_bot
                && !t.has_list_hint)
        {
            let age = age_label(last_ts, now);
            let reason = match &due_label {
                Some(lbl) => format!("Waiting {age} · {lbl}"),
                None => format!("Waiting {age} for reply"),
            };
            let item = make_item(
                t,
                u8::from(!is_overdue),
                reason,
                due_ts,
                is_overdue,
                owner,
                resolved,
            );
            if due_ts.is_some() {
                deadlines.push(item.clone());
            }
            waiting.push(item);
            continue;
        }

        let subject_l = t.subject.to_ascii_lowercase();
        let snippet_l = t.snippet.to_ascii_lowercase();
        let in_inbox = matches!(t.folder_kind, FolderKind::Inbox | FolderKind::Important);
        let human_inbound = in_inbox
            && fin_summary.is_none()
            && !last_from_self
            && !t.is_noisy_bot
            && !t.has_list_hint
            && !is_auto_reply_message(&normalize_email(&t.sender_email), &subject_l, &snippet_l)
            && matches!(t.split, SplitKind::People | SplitKind::Screener);
        let is_vip = triage.is_vip(&t.sender_email);
        let support = human_inbound
            && is_support_intake(
                &subject_l,
                &snippet_l,
                &t.account_label.to_ascii_lowercase(),
            );
        let owe = human_inbound
            && (t.unread
                || is_vip
                || triage.is_pinned(&t.thread_id)
                || t.starred
                || support
                || due_ts.is_some());
        let reply_overdue = owe && t.unread && now - last_ts >= 48 * 3_600;
        let decision = failed_charge
            || (in_inbox && t.is_priority_alert && !resolved)
            || is_overdue
            || reply_overdue
            || (owe && (is_vip || support || due_ts.is_some_and(|ts| ts <= now + 3 * 86_400)));

        if decision || owe {
            let (priority, reason) = if failed_charge {
                (
                    0,
                    fin_summary.unwrap_or_else(|| "Failed payment · action required".to_owned()),
                )
            } else if is_overdue {
                (
                    0,
                    due_label.unwrap_or_else(|| "Overdue deadline".to_owned()),
                )
            } else if reply_overdue {
                (0, format!("Overdue reply · {}", age_label(last_ts, now)))
            } else if t.is_priority_alert {
                (0, "Priority alert · verify".to_owned())
            } else if let Some(lbl) = due_label {
                (1, format!("Reply needed · {lbl}"))
            } else if is_vip {
                (1, "VIP · reply needed".to_owned())
            } else if support {
                (1, "Customer reply needed".to_owned())
            } else if t.split == SplitKind::Screener {
                (2, "New sender · review".to_owned())
            } else {
                (2, format!("Reply needed · {}", age_label(last_ts, now)))
            };
            let item = make_item(t, priority, reason, due_ts, is_overdue, owner, resolved);
            if due_ts.is_some() {
                deadlines.push(item.clone());
            }
            if owe {
                owe_reply.push(item.clone());
            }
            if decision {
                needs_decision.push(item);
            }
        } else if let Some(ts) = due_ts
            && (in_inbox || fin_summary.is_some())
        {
            let reason = fin_summary
                .unwrap_or_else(|| due_label.unwrap_or_else(|| format_due_short(ts, now)));
            deadlines.push(make_item(
                t,
                u8::from(!is_overdue),
                reason,
                Some(ts),
                is_overdue,
                owner,
                resolved,
            ));
        }
    }

    finance_records.sort_by(|a, b| {
        b.failed_charge
            .cmp(&a.failed_charge)
            .then_with(|| b.is_overdue.cmp(&a.is_overdue))
            .then_with(|| b.sort_ts.cmp(&a.sort_ts))
    });
    // Equal amounts are common. Only suppress repeats with a matching
    // explicit document number within this vendor, currency and account.
    let mut seen = HashSet::new();
    for rec in &mut finance_records {
        if let Some(number) = rec.subject.split_whitespace().find_map(|part| {
            part.strip_prefix('#')
                .filter(|v| v.chars().any(|c| c.is_ascii_digit()))
        }) && let (Some(curr), Some(amt)) = (&rec.currency, rec.amount_minor)
        {
            rec.duplicate = !seen.insert((
                &rec.account_id,
                rec.vendor.to_lowercase(),
                curr,
                amt,
                rec.kind,
                number,
            ));
        }
    }

    let mut grouped: BTreeMap<(String, String), (String, Vec<PaperTrailRecord>)> = BTreeMap::new();
    for rec in &finance_records {
        grouped
            .entry((rec.month_key.clone(), rec.vendor.clone()))
            .or_insert_with(|| (rec.month_label.clone(), Vec::new()))
            .1
            .push(rec.clone());
    }
    let mut finance_groups: Vec<PaperTrailVendorGroup> = grouped
        .into_iter()
        .map(
            |((month_key, vendor), (month_label, records))| PaperTrailVendorGroup {
                currency_totals: aggregate_currency_totals(records.iter()),
                vendor,
                month_key,
                month_label,
                records,
            },
        )
        .collect();
    finance_groups.sort_by(|a, b| {
        b.month_key.cmp(&a.month_key).then_with(|| {
            a.vendor
                .to_ascii_lowercase()
                .cmp(&b.vendor.to_ascii_lowercase())
        })
    });
    let currency_totals = aggregate_currency_totals(finance_records.iter());

    let sort_lane = |items: &mut Vec<CatchUpItem>| {
        items.sort_by(|a, b| {
            a.resolved
                .cmp(&b.resolved)
                .then_with(|| a.priority.cmp(&b.priority))
                .then_with(|| b.is_overdue.cmp(&a.is_overdue))
                .then_with(|| b.sort_ts.cmp(&a.sort_ts))
        });
    };
    sort_lane(&mut needs_decision);
    sort_lane(&mut owe_reply);
    sort_lane(&mut waiting);
    deadlines.sort_by(|a, b| {
        a.resolved
            .cmp(&b.resolved)
            .then_with(|| {
                a.due_ts
                    .unwrap_or(i64::MAX)
                    .cmp(&b.due_ts.unwrap_or(i64::MAX))
            })
            .then_with(|| b.sort_ts.cmp(&a.sort_ts))
    });

    CatchUpSnapshot {
        date_heading,
        open_count: needs_decision
            .iter()
            .chain(&owe_reply)
            .chain(&waiting)
            .chain(&deadlines)
            .filter(|i| !i.resolved)
            .map(|i| &i.thread_id)
            .chain(
                finance_records
                    .iter()
                    .filter(|r| r.needs_attention() && !r.duplicate)
                    .map(|r| &r.thread_id),
            )
            .collect::<HashSet<_>>()
            .len(),
        owe_reply_count: owe_reply.iter().filter(|i| !i.resolved).count(),
        waiting_count: waiting.iter().filter(|i| !i.resolved).count(),
        deadlines_count: deadlines.iter().filter(|i| !i.resolved).count(),
        finance_attention_count: finance_records
            .iter()
            .filter(|r| r.needs_attention() && !r.duplicate)
            .count(),
        needs_decision,
        owe_reply,
        waiting,
        deadlines,
        finance_records,
        finance_groups,
        currency_totals,
        review_queue,
        active_subscriptions_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_thread(id: &str, sender: &str, subject: &str, snippet: &str) -> CatchUpThreadInput {
        CatchUpThreadInput {
            account_id: "support".into(),
            thread_id: id.into(),
            account_label: "Matari Support".into(),
            folder_kind: FolderKind::Inbox,
            split: SplitKind::People,
            sender_name: "Sender".into(),
            sender_email: sender.into(),
            subject: subject.into(),
            snippet: snippet.into(),
            timestamp_label: "Today".into(),
            sort_ts: 1_767_000_000,
            unread: true,
            starred: false,
            has_attachments: false,
            dmarc: DmarcStatus::Pass,
            is_noisy_bot: false,
            is_priority_alert: false,
            has_list_hint: false,
            copy_count: 1,
            avatar_path: None,
            messages: Vec::new(),
        }
    }

    #[test]
    fn paper_trail_retains_invoice_after_human_followup_and_never_mixes_currencies() {
        let now = 1_767_050_000;
        let mut inv = sample_thread(
            "t-eur",
            "alex@matari.audio",
            "December invoice #1204",
            "Paying Friday!",
        );
        inv.copy_count = 2;
        inv.messages = vec![
            CatchUpMessageInput {
                message_key: "m0".into(),
                sender_name: "Northwind".into(),
                sender_email: "billing@northwind.example".into(),
                subject: "December invoice #1204 · €240".into(),
                text: "Your invoice is ready. Payment is due on 8 January.".into(),
                timestamp_secs: now - 7_200,
                has_attachment: true,
                attachment_names: vec!["invoice-1204.pdf".into()],
                due_ts: None,
            },
            CatchUpMessageInput {
                message_key: "m1".into(),
                sender_name: "Alex".into(),
                sender_email: "alex@matari.audio".into(),
                subject: "Re: December invoice #1204".into(),
                text: "Paying Friday!".into(),
                timestamp_secs: now - 1_800,
                has_attachment: false,
                attachment_names: Vec::new(),
                due_ts: None,
            },
        ];
        let mut recurring = inv.clone();
        let mut next = inv.messages[0].clone();
        next.subject = "January invoice #1321 · €240".into();
        next.message_key = "next".into();
        recurring.messages.push(next);
        let mut triage = TriageState::default();
        triage.toggle_paper_trail_paid("support:m0");
        triage.toggle_paper_trail_reviewed("support:m0");
        let ledger = build_catch_up_snapshot(&[recurring], &[], &triage, Vec::new(), 0, now);
        assert_eq!(ledger.finance_records.len(), 2);
        assert_eq!(ledger.currency_totals[0].minor_total, 48000);
        for record in ledger.finance_records {
            assert_eq!(record.paid, record.document_key == "support:m0");
            assert_eq!(record.reviewed, record.paid);
        }
        let usd = sample_thread(
            "t-usd",
            "billing@stripe.com",
            "Payment failed · $49.00",
            "Card declined.",
        );
        let mut promo = sample_thread(
            "t-promo",
            "billing@stripe.com",
            "Black Friday: 50% off",
            "Shop now!",
        );
        promo.unread = false;

        let snap = build_catch_up_snapshot(
            &[inv, usd, promo],
            &["alex@matari.audio".into()],
            &TriageState::default(),
            Vec::new(),
            0,
            now,
        );
        assert_eq!(snap.finance_records.len(), 2);
        let eur = snap
            .finance_records
            .iter()
            .find(|r| r.thread_id == "t-eur")
            .unwrap();
        assert_eq!(eur.currency.as_deref(), Some("EUR"));
        assert_eq!(eur.amount_minor, Some(24_000));
        assert!(eur.evidence.contains("Earlier message in thread"));
        assert!(eur.evidence.contains("2 folder copies"));
        assert_eq!(snap.currency_totals.len(), 2);
        assert!(snap.needs_decision.iter().any(|i| i.thread_id == "t-usd"));
    }

    #[test]
    fn recurring_equal_charges_and_other_accounts_are_distinct() {
        let a = sample_thread(
            "a",
            "billing@vendor.example",
            "Invoice #100 · €240",
            "Due 8 January",
        );
        let mut b = sample_thread(
            "b",
            "billing@vendor.example",
            "Invoice #101 · €240",
            "Due 8 January",
        );
        let mut c = a.clone();
        c.account_id = "other".into();
        c.thread_id = "c".into();
        b.account_label = c.account_label.clone();
        let snap = build_catch_up_snapshot(
            &[a, b, c],
            &[],
            &Default::default(),
            vec![],
            0,
            1_767_050_000,
        );
        assert_eq!(snap.currency_totals[0].minor_total, 72_000);
    }

    #[test]
    fn duplicate_invoices_are_flagged_and_waiting_survives_ooo() {
        let now = 1_767_050_000;
        let a = sample_thread(
            "t-dup-1",
            "billing@northwind.example",
            "Invoice #1204 · €240",
            "Due 8 January",
        );
        let b = sample_thread(
            "t-dup-2",
            "billing@northwind.example",
            "Reminder Invoice #1204 · €240",
            "Due 8 January",
        );
        let mut triage = TriageState::default();
        triage.mark_waiting(
            "t-wait",
            Some("<s1@matari.audio>".into()),
            now - 7_200,
            Some(now + 86_400),
        );
        let mut wait = sample_thread(
            "t-wait",
            "theo@example.com",
            "Automatic reply: Out of office",
            "I am out of office.",
        );
        wait.messages = vec![
            CatchUpMessageInput {
                message_key: "m2".into(),
                sender_name: "Alex".into(),
                sender_email: "alex@matari.audio".into(),
                subject: "Mix".into(),
                text: "Confirm?".into(),
                timestamp_secs: now - 7_200,
                has_attachment: false,
                attachment_names: Vec::new(),
                due_ts: None,
            },
            CatchUpMessageInput {
                message_key: "m3".into(),
                sender_name: "Theo".into(),
                sender_email: "theo@example.com".into(),
                subject: "Automatic reply: Out of office".into(),
                text: "I am out of office.".into(),
                timestamp_secs: now - 3_600,
                has_attachment: false,
                attachment_names: Vec::new(),
                due_ts: None,
            },
        ];

        let snap = build_catch_up_snapshot(
            &[a, b, wait],
            &["alex@matari.audio".into()],
            &triage,
            Vec::new(),
            0,
            now,
        );
        assert_eq!(
            snap.finance_records.iter().filter(|r| r.duplicate).count(),
            1
        );
        assert_eq!(snap.currency_totals[0].minor_total, 24_000);
        assert_eq!(snap.waiting.len(), 1);
        assert!(snap.owe_reply.is_empty());
    }
}
