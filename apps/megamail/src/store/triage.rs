//! Splits, Screener, image trust, snooze/remind-if-no-reply, subscriptions,
//! app-password guides, and HTML-to-readable-text helpers.

use std::collections::{HashMap, HashSet};
use std::io::Read as _;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{Datelike, Duration, Local, TimeZone, Timelike};
use megamail_core::models::Unsubscribe;
use serde::{Deserialize, Serialize};

use crate::store::types::{
    DmarcStatus, SendLaterPreset, SnoozePreset, SplitKind, SubscriptionItem, TimeRange,
};

const FILE: &str = "triage.json";
const MAX_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_WEB_OPEN_BATCH: usize = 3;

const NEWSLETTER_LOCAL: &[&str] = &[
    "news",
    "newsletter",
    "newsletters",
    "digest",
    "weekly",
    "daily",
    "marketing",
    "promo",
    "promotions",
    "offers",
    "deals",
    "hello",
    "editor",
    "editors",
    "letters",
    "mailing",
    "campaign",
    "community",
    "info",
    "updates",
    "update",
    "events",
    "learn",
];
const AUTOMATED_LOCAL: &[&str] = &[
    "noreply",
    "no-reply",
    "no_reply",
    "donotreply",
    "do-not-reply",
    "do_not_reply",
    "notifications",
    "notification",
    "notify",
    "alerts",
    "alert",
    "mailer",
    "mailer-daemon",
    "postmaster",
    "bounce",
    "bounces",
    "automated",
    "robot",
    "bot",
    "ci",
    "builds",
    "deploy",
    "deployments",
    "actions",
    "coderabbit",
    "dependabot",
    "renovate",
    "system",
    "support",
    "billing",
    "receipts",
    "receipt",
    "invoice",
    "invoices",
    "orders",
    "order",
    "shipping",
    "security",
    "account",
    "accounts",
    "verify",
    "verification",
    "calendar",
    "reminders",
    "reminder",
    "service",
    "services",
    "admin",
    "team",
    "help",
    "status",
    "jobs",
    "careers",
];

/// Domains whose automated/transactional traffic belongs in `Updates` even when they
/// include a `List-Unsubscribe` header (e.g. GitHub Actions, CodeRabbit, Cloudflare, Stripe).
const UPDATE_DOMAINS: &[&str] = &[
    "github.com",
    "coderabbit.ai",
    "cloudflare.com",
    "vercel.com",
    "netlify.com",
    "supabase.io",
    "supabase.com",
    "stripe.com",
    "paypal.com",
    "linear.app",
    "sentry.io",
    "gitlab.com",
    "bitbucket.org",
    "npmjs.com",
    "crates.io",
    "amazonaws.com",
    "accounts.google.com",
    "paddle.com",
    "lemonsqueezy.com",
    "gumroad.com",
    "wise.com",
];

const NEWSLETTER_DOMAINS: &[&str] = &[
    "substack.com",
    "beehiiv.com",
    "convertkit.com",
    "buttondown.email",
    "revue.email",
    "mailchimp.com",
    "ghost.io",
];

pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn normalize_email(email: &str) -> String {
    email.trim().to_ascii_lowercase()
}

pub fn domain_of(email: &str) -> String {
    email
        .trim()
        .rsplit_once('@')
        .map(|(_, d)| d.trim_end_matches('>').to_ascii_lowercase())
        .unwrap_or_default()
}

fn local_part(address: &str) -> String {
    address
        .rsplit_once('@')
        .map_or(address, |(local, _)| local)
        .to_ascii_lowercase()
}

fn matches_word(local: &str, words: &[&str]) -> bool {
    let local = local.split('+').next().unwrap_or(local);
    words.iter().any(|&word| {
        local == word
            || local.split(['.', '-', '_']).any(|part| part == word)
            || local
                .strip_prefix(word)
                .is_some_and(|rest| rest.starts_with('-') || rest.starts_with('_'))
    })
}

/// Persisted triage state: screener decisions, image trust, snoozes, reminders,
/// and subscription choices.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TriageState {
    pub allowed: HashSet<String>,
    pub blocked: HashSet<String>,
    pub trusted_images: HashSet<String>,
    pub snoozed: HashMap<String, i64>,
    pub reminders: HashMap<String, i64>,
    pub unsubscribed: HashMap<String, i64>,
    pub kept_subscriptions: HashSet<String>,
    pub pinned_threads: HashSet<String>,
    pub vip_senders: HashSet<String>,
    /// Remembered Calendar RSVP responses (`invite.key() -> "ACCEPTED" | "TENTATIVE" | "DECLINED"`).
    pub rsvp_responses: HashMap<String, String>,
}

impl TriageState {
    pub fn load() -> Self {
        let Some(path) = megamail_core::config::config_base().map(|dir| dir.join(FILE)) else {
            return Self::default();
        };
        Self::load_from(&path)
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = megamail_core::config::config_base()
            .ok_or_else(|| "Triage storage is unavailable.".to_owned())?;
        self.save_to(&dir.join(FILE))
    }

    pub fn load_from(path: &Path) -> Self {
        let mut bytes = Vec::new();
        let ok = std::fs::File::open(path)
            .and_then(|file| file.take(MAX_BYTES).read_to_end(&mut bytes))
            .is_ok();
        if !ok {
            return Self::default();
        }
        serde_json::from_slice(&bytes).unwrap_or_default()
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Could not encode triage state: {e}"))?;
        megamail_core::config::write_private_file(path, &json)
            .map_err(|e| format!("Could not save triage state: {e}"))
    }

    /// Classify a sender into a split. Returns `None` for blocked senders
    /// (they remain visible in `SplitKind::All` only).
    pub fn classify_split(
        &self,
        address: &str,
        name: &str,
        known: bool,
        has_list_hint: bool,
    ) -> Option<SplitKind> {
        let key = normalize_email(address);
        if self.blocked.contains(&key) {
            return None;
        }
        if known || self.allowed.contains(&key) {
            return Some(SplitKind::People);
        }
        let local = local_part(&key);
        let domain = domain_of(&key);
        let lower_name = name.to_ascii_lowercase();
        let is_domain_match = |list: &[&str]| {
            list.iter()
                .any(|&d| domain == d || domain.ends_with(&format!(".{d}")))
        };

        // Transactional/CI/dev bots (GitHub Actions, CodeRabbit, Cloudflare, Stripe, etc.)
        // always belong in Updates even when they carry a List-Unsubscribe header.
        if is_domain_match(UPDATE_DOMAINS)
            || lower_name.contains("coderabbit")
            || lower_name.contains("github actions")
            || lower_name.contains("dependabot")
            || lower_name.contains("[bot]")
        {
            return Some(SplitKind::Updates);
        }
        if is_domain_match(NEWSLETTER_DOMAINS)
            || has_list_hint
            || matches_word(&local, NEWSLETTER_LOCAL)
            || ["newsletter", "digest", "weekly", "roundup"]
                .iter()
                .any(|w| lower_name.contains(w))
        {
            return Some(SplitKind::Newsletters);
        }
        if matches_word(&local, AUTOMATED_LOCAL)
            || lower_name.contains("no-reply")
            || lower_name.contains("noreply")
        {
            return Some(SplitKind::Updates);
        }
        Some(SplitKind::Screener)
    }

    pub fn decide_screener(&mut self, address: &str, allow: bool) {
        let key = normalize_email(address);
        if key.is_empty() {
            return;
        }
        if allow {
            self.blocked.remove(&key);
            self.allowed.insert(key);
        } else {
            self.allowed.remove(&key);
            self.blocked.insert(key);
        }
    }

    /// Auto-load remote images for ALL senders when `auto_load_pref` is enabled.
    /// When set to manual-only (`auto_load_pref == false`), only explicitly trusted
    /// senders load remote images automatically.
    pub fn images_allowed(
        &self,
        sender_email: &str,
        _dmarc: DmarcStatus,
        _is_junk: bool,
        auto_load_pref: bool,
    ) -> bool {
        if auto_load_pref {
            return true;
        }
        let key = normalize_email(sender_email);
        self.trusted_images.contains(&key)
    }

    pub fn trust_images_for(&mut self, sender_email: &str) {
        let key = normalize_email(sender_email);
        if !key.is_empty() {
            self.trusted_images.insert(key);
        }
    }

    pub fn set_snooze(&mut self, thread_id: &str, until_ts: i64) {
        self.snoozed.insert(thread_id.to_owned(), until_ts);
    }

    pub fn clear_snooze(&mut self, thread_id: &str) -> bool {
        self.snoozed.remove(thread_id).is_some()
    }

    pub fn is_snoozed(&self, thread_id: &str, now_ts: i64) -> bool {
        self.snoozed
            .get(thread_id)
            .is_some_and(|until| *until > now_ts)
    }

    pub fn snoozed_label(&self, thread_id: &str, now_ts: i64) -> Option<String> {
        let until = *self.snoozed.get(thread_id)?;
        if until <= now_ts {
            return None;
        }
        Some(megamail_core::datefmt::date_time(until))
    }

    /// Drops elapsed snoozes and returns the thread IDs that woke up.
    pub fn expire_due_snoozes(&mut self, now_ts: i64) -> Vec<String> {
        let due: Vec<String> = self
            .snoozed
            .iter()
            .filter_map(|(id, until)| (*until <= now_ts).then(|| id.clone()))
            .collect();
        for id in &due {
            self.snoozed.remove(id);
        }
        due
    }

    pub fn set_reminder(&mut self, thread_id: &str, remind_at_ts: i64) {
        self.reminders.insert(thread_id.to_owned(), remind_at_ts);
    }

    pub fn clear_reminder(&mut self, thread_id: &str) -> bool {
        self.reminders.remove(thread_id).is_some()
    }

    /// Cancels snooze and remind-if-no-reply state when a new inbound reply
    /// arrives on a thread. Returns `true` if either entry was cleared.
    pub fn on_inbound_reply(&mut self, thread_id: &str) -> bool {
        let cleared_snooze = self.snoozed.remove(thread_id).is_some();
        let cleared_reminder = self.reminders.remove(thread_id).is_some();
        cleared_snooze || cleared_reminder
    }

    pub fn due_reminders(&self, now_ts: i64) -> Vec<String> {
        self.reminders
            .iter()
            .filter_map(|(id, at)| (*at <= now_ts).then(|| id.clone()))
            .collect()
    }

    pub fn mark_unsubscribed(&mut self, sender_email: &str, at_ts: i64) {
        let key = normalize_email(sender_email);
        if !key.is_empty() {
            self.unsubscribed.insert(key, at_ts);
        }
    }

    pub fn is_unsubscribed(&self, sender_email: &str) -> bool {
        self.unsubscribed
            .contains_key(&normalize_email(sender_email))
    }

    pub fn toggle_pin(&mut self, thread_id: &str) -> bool {
        if !self.pinned_threads.remove(thread_id) {
            self.pinned_threads.insert(thread_id.to_owned());
            true
        } else {
            false
        }
    }

    pub fn is_pinned(&self, thread_id: &str) -> bool {
        self.pinned_threads.contains(thread_id)
    }

    pub fn toggle_vip(&mut self, sender_email: &str) -> bool {
        let key = normalize_email(sender_email);
        if key.is_empty() {
            return false;
        }
        if !self.vip_senders.remove(&key) {
            self.vip_senders.insert(key);
            true
        } else {
            false
        }
    }

    pub fn is_vip(&self, sender_email: &str) -> bool {
        self.vip_senders.contains(&normalize_email(sender_email))
    }

    pub fn set_rsvp(&mut self, invite_key: &str, partstat: &str) {
        if !invite_key.is_empty() {
            self.rsvp_responses
                .insert(invite_key.to_owned(), partstat.to_ascii_uppercase());
        }
    }

    pub fn get_rsvp(&self, invite_key: &str) -> Option<&str> {
        self.rsvp_responses.get(invite_key).map(String::as_str)
    }
}

/// Precomputed local-midnight epoch cutoffs so classifying thousands of thread rows into
/// `Today` / `Yesterday` / `This Week` / `Earlier` takes 3 integer comparisons (zero libc
/// `localtime` syscalls per row — ~600x faster than calling `Local.timestamp_opt` per row).
#[derive(Clone, Copy, Debug)]
pub struct DateGroupCutoffs {
    pub today_start: i64,
    pub yesterday_start: i64,
    pub week_start: i64,
}

impl DateGroupCutoffs {
    pub fn from_now(now: i64) -> Self {
        let Some(now_dt) = Local.timestamp_opt(now, 0).single() else {
            return Self {
                today_start: now - 86_400,
                yesterday_start: now - 2 * 86_400,
                week_start: now - 7 * 86_400,
            };
        };
        let midnight = |days_ago: i64| -> i64 {
            let d = now_dt.date_naive() - Duration::days(days_ago);
            d.and_hms_opt(0, 0, 0)
                .and_then(|t| Local.from_local_datetime(&t).earliest())
                .map(|t| t.timestamp())
                .unwrap_or(now - days_ago * 86_400)
        };
        Self {
            today_start: midnight(0),
            yesterday_start: midnight(1),
            week_start: midnight(6),
        }
    }

    #[inline]
    pub fn label(self, ts: i64) -> &'static str {
        if ts <= 0 {
            "Earlier"
        } else if ts >= self.today_start {
            "Today"
        } else if ts >= self.yesterday_start {
            "Yesterday"
        } else if ts >= self.week_start {
            "This Week"
        } else {
            "Earlier"
        }
    }
}

/// Superhuman-style smart natural-language date/time parser for Snooze & Remind-if-no-reply.
///
/// Understands:
/// - Relative durations: `"in 20m"`, `"in 2 hours"`, `"in 3 days"`, `"in 2 weeks"`, `"2h"`, `"3d"`, `"1w"`
/// - Named days + optional times: `"today 6pm"`, `"tomorrow 8am"`, `"tomorrow afternoon"`,
///   `"next tuesday 9am"`, `"friday 14:30"`, `"monday morning"`, `"tonight"`, `"next week"`, `"weekend"`
/// - Explicit ISO dates: `"2026-12-28"`, `"2026-12-28 09:30"`
pub fn parse_natural_datetime(input: &str, now_ts: i64) -> Option<(i64, String)> {
    let raw = input.trim().to_ascii_lowercase();
    if raw.is_empty() {
        return None;
    }
    let cleaned = raw
        .trim_start_matches("snooze ")
        .trim_start_matches("remind ")
        .trim_start_matches("remind me ")
        .trim_start_matches("until ")
        .trim_start_matches("at ")
        .trim();
    if cleaned.is_empty() {
        return None;
    }

    let now = Local.timestamp_opt(now_ts, 0).single()?;
    let make_ts = |day: chrono::NaiveDate, hour: u32, min: u32| -> Option<i64> {
        let dt = day.and_hms_opt(hour.min(23), min.min(59), 0)?;
        Local
            .from_local_datetime(&dt)
            .earliest()
            .map(|t| t.timestamp())
    };
    let fmt = |ts: i64| -> (i64, String) { (ts, megamail_core::datefmt::date_time(ts)) };

    // 1. Relative durations: "in 2 hours", "in 3d", "45m", "2w"
    let rel = cleaned.strip_prefix("in ").unwrap_or(cleaned).trim();
    let rel_tokens: Vec<&str> = rel.split_whitespace().collect();
    if let Some((num, unit)) = parse_relative_pair(&rel_tokens) {
        let secs = match unit {
            "m" | "min" | "mins" | "minute" | "minutes" => num * 60,
            "h" | "hr" | "hrs" | "hour" | "hours" => num * 3600,
            "d" | "day" | "days" => num * 86_400,
            "w" | "wk" | "wks" | "week" | "weeks" => num * 7 * 86_400,
            _ => 0,
        };
        if secs > 0 {
            return Some(fmt(now_ts + secs));
        }
    }

    // 2. Explicit ISO date: YYYY-MM-DD [HH:MM | 9am]
    let tokens: Vec<&str> = cleaned.split_whitespace().collect();
    if let Some(first) = tokens.first()
        && first.len() == 10
        && let Ok(date) = chrono::NaiveDate::parse_from_str(first, "%Y-%m-%d")
    {
        let (h, m) = tokens
            .get(1..)
            .and_then(parse_time_tokens)
            .unwrap_or((9, 0));
        return make_ts(date, h, m).map(fmt);
    }

    // 3. Extract optional time component from any token (e.g. "9am", "14:30", "afternoon", "evening")
    let parsed_time = parse_time_tokens(&tokens);
    let (hour, min) = parsed_time.unwrap_or((9, 0));

    // 4. Named days / phrases
    if cleaned.contains("tonight") {
        let (h, m) = parsed_time.unwrap_or((20, 0));
        return make_ts(now.date_naive(), h, m).map(fmt);
    }
    if cleaned.contains("later today") {
        return Some(fmt(snooze_until_ts(SnoozePreset::LaterToday, now_ts)));
    }
    if cleaned.starts_with("today") {
        let (h, m) = parsed_time.unwrap_or((18, 0));
        let ts = make_ts(now.date_naive(), h, m)?;
        let ts = if ts <= now_ts { now_ts + 3600 } else { ts };
        return Some(fmt(ts));
    }
    if cleaned.contains("tomorrow") || cleaned.starts_with("tmrw") || cleaned.starts_with("tmw") {
        let (h, m) = parsed_time.unwrap_or((8, 0));
        let day = now.date_naive() + Duration::days(1);
        return make_ts(day, h, m).map(fmt);
    }
    if cleaned.contains("weekend") {
        let cur = now.weekday().num_days_from_monday() as i64; // Mon=0..Sun=6
        let to_sat = (5 - cur + 7) % 7;
        let days = if to_sat == 0 { 7 } else { to_sat };
        let (h, m) = parsed_time.unwrap_or((9, 0));
        return make_ts(now.date_naive() + Duration::days(days), h, m).map(fmt);
    }
    if cleaned.contains("next week") {
        let cur = now.weekday().num_days_from_monday() as i64;
        let to_mon = (7 - cur) % 7;
        let days = if to_mon == 0 { 7 } else { to_mon };
        let (h, m) = parsed_time.unwrap_or((8, 0));
        return make_ts(now.date_naive() + Duration::days(days), h, m).map(fmt);
    }

    // 5. Weekday names ("monday", "next tuesday 9am", "fri 3pm")
    if let Some(target_wd) = tokens.iter().find_map(|t| parse_weekday(t)) {
        let cur = now.weekday().num_days_from_monday() as i64;
        let target = target_wd.num_days_from_monday() as i64;
        let mut delta = (target - cur + 7) % 7;
        if delta == 0 || (cleaned.starts_with("next ") && delta <= 2) {
            delta += 7;
        }
        return make_ts(now.date_naive() + Duration::days(delta), hour, min).map(fmt);
    }

    // 6. Bare time like "5pm" or "14:30" -> today if still ahead, else tomorrow
    if let Some((h, m)) = parsed_time {
        let mut ts = make_ts(now.date_naive(), h, m)?;
        if ts <= now_ts {
            ts = make_ts(now.date_naive() + Duration::days(1), h, m)?;
        }
        return Some(fmt(ts));
    }

    None
}

fn parse_relative_pair<'a>(tokens: &[&'a str]) -> Option<(i64, &'a str)> {
    if tokens.len() == 1 {
        let s = tokens[0];
        let split_at = s.find(|c: char| !c.is_ascii_digit())?;
        if split_at == 0 {
            return None;
        }
        let n: i64 = s[..split_at].parse().ok()?;
        let unit = &s[split_at..];
        return (n > 0 && n <= 3650).then_some((n, unit));
    }
    if tokens.len() == 2 {
        let n: i64 = tokens[0].parse().ok()?;
        return (n > 0 && n <= 3650).then_some((n, tokens[1]));
    }
    None
}

fn parse_weekday(tok: &str) -> Option<chrono::Weekday> {
    use chrono::Weekday::*;
    match tok.trim_end_matches([',', '.']) {
        "mon" | "monday" => Some(Mon),
        "tue" | "tues" | "tuesday" => Some(Tue),
        "wed" | "weds" | "wednesday" => Some(Wed),
        "thu" | "thur" | "thurs" | "thursday" => Some(Thu),
        "fri" | "friday" => Some(Fri),
        "sat" | "saturday" => Some(Sat),
        "sun" | "sunday" => Some(Sun),
        _ => None,
    }
}

fn parse_time_tokens(tokens: &[&str]) -> Option<(u32, u32)> {
    for &tok in tokens {
        let t = tok.trim_end_matches([',', '.']);
        match t {
            "morning" => return Some((8, 0)),
            "noon" | "midday" => return Some((12, 0)),
            "afternoon" => return Some((14, 0)),
            "evening" => return Some((18, 0)),
            "night" => return Some((20, 0)),
            _ => {}
        }
        if let Some(body) = t.strip_suffix("am").or_else(|| t.strip_suffix("pm")) {
            let is_pm = t.ends_with("pm");
            let (h_str, m_str) = body.split_once(':').unwrap_or((body, "0"));
            if let (Ok(mut h), Ok(m)) = (h_str.parse::<u32>(), m_str.parse::<u32>())
                && (1..=12).contains(&h)
                && m < 60
            {
                if is_pm && h != 12 {
                    h += 12;
                } else if !is_pm && h == 12 {
                    h = 0;
                }
                return Some((h, m));
            }
        }
        if let Some((h_str, m_str)) = t.split_once(':')
            && let (Ok(h), Ok(m)) = (h_str.parse::<u32>(), m_str.parse::<u32>())
            && h < 24
            && m < 60
        {
            return Some((h, m));
        }
    }
    None
}

/// Hey-style "Paper Trail" detector: identifies receipts, invoices, order confirmations,
/// shipping/tracking notices, billing statements, and tax/banking documents.
pub fn is_paper_trail_email(
    sender_email_lower: &str,
    subject_lower: &str,
    snippet_lower: &str,
) -> bool {
    const SENDER_HINTS: &[&str] = &[
        "receipt",
        "receipts",
        "invoice",
        "invoices",
        "billing",
        "orders",
        "order",
        "shipping",
        "shipment",
        "payments",
        "payment",
        "stripe.com",
        "paypal.com",
        "paddle.com",
        "polar.sh",
        "mercury.com",
        "doola.com",
        "wise.com",
        "btl.gov.il",
        "taxes.gov.il",
        "zohobooks.com",
        "fourthwall.com",
        "gumroad.com",
        "tello.com",
        "aliexpress.com",
        "postil.co.il",
        "wolt.com",
        "fedex.com",
        "ups.com",
        "usps.com",
        "dhl.com",
        "amazon.",
    ];
    if SENDER_HINTS.iter().any(|h| sender_email_lower.contains(h)) {
        return true;
    }
    const SUBJECT_HINTS: &[&str] = &[
        "receipt",
        "invoice",
        "order #",
        "order confirmation",
        "your order",
        "has shipped",
        "out for delivery",
        "tracking number",
        "payment received",
        "payment confirmation",
        "statement ready",
        "tax document",
        "1099",
        "w-8ben",
        "booking confirmation",
        "boarding pass",
        "itinerary",
        "payout",
        "wire transfer",
        "refund",
    ];
    SUBJECT_HINTS
        .iter()
        .any(|h| subject_lower.contains(h) || snippet_lower.contains(h))
}

pub fn snooze_until_ts(preset: SnoozePreset, now_ts: i64) -> i64 {
    let Some(now) = Local.timestamp_opt(now_ts, 0).single() else {
        return now_ts + 3 * 3600;
    };
    let at_hour = |days: i64, hour: u32| {
        let day = now.date_naive() + Duration::days(days);
        day.and_hms_opt(hour, 0, 0)
            .and_then(|t| Local.from_local_datetime(&t).earliest())
            .map(|t| t.timestamp())
            .unwrap_or(now_ts + days * 86_400)
    };
    match preset {
        SnoozePreset::LaterToday => {
            if now.hour() < 17 {
                at_hour(0, 18)
            } else {
                now_ts + 3 * 3600
            }
        }
        SnoozePreset::TomorrowMorning => at_hour(1, 8),
        SnoozePreset::NextWeek => {
            let to_monday = (7 - now.weekday().num_days_from_monday() as i64) % 7;
            at_hour(if to_monday == 0 { 7 } else { to_monday }, 8)
        }
        SnoozePreset::ThreeDays => now_ts + 3 * 86_400,
    }
}

pub fn send_later_ts(preset: SendLaterPreset, now_ts: i64) -> i64 {
    let Some(now) = Local.timestamp_opt(now_ts, 0).single() else {
        return now_ts + 3600;
    };
    let at_hour = |days: i64, hour: u32| {
        let day = now.date_naive() + Duration::days(days);
        day.and_hms_opt(hour, 0, 0)
            .and_then(|t| Local.from_local_datetime(&t).earliest())
            .map(|t| t.timestamp())
            .unwrap_or(now_ts + days * 86_400)
    };
    match preset {
        SendLaterPreset::InOneHour => now_ts + 3600,
        SendLaterPreset::TomorrowMorning => at_hour(1, 8),
        SendLaterPreset::NextMonday => {
            let to_monday = (7 - now.weekday().num_days_from_monday() as i64) % 7;
            at_hour(if to_monday == 0 { 7 } else { to_monday }, 8)
        }
    }
}

/// Convert a `megamail_core::cache::SubscriptionSender` list into sorted
/// `SubscriptionItem` entries (unsubscribable first, then loudest).
pub fn subscriptions_from_cache(
    rows: Vec<megamail_core::cache::SubscriptionSender>,
    triage: &TriageState,
) -> Vec<SubscriptionItem> {
    let mut items: Vec<SubscriptionItem> = rows
        .into_iter()
        .filter(|row| {
            !triage
                .kept_subscriptions
                .contains(&normalize_email(&row.address))
        })
        .map(|row| {
            let route: Option<Unsubscribe> = row
                .unsubscribe
                .as_deref()
                .and_then(|json| serde_json::from_str(json).ok());
            let one_click_url = route
                .as_ref()
                .and_then(|r| {
                    r.one_click
                        .as_deref()
                        .filter(|u| r.in_headers && u.starts_with("https://") && safe_web_url(u))
                })
                .map(str::to_owned);
            let mailto = route.as_ref().and_then(|r| r.mailto.clone());
            let web_url = route
                .as_ref()
                .and_then(|r| r.web.as_deref().filter(|u| safe_web_url(u)))
                .map(str::to_owned);
            let unsubscribed = triage.is_unsubscribed(&row.address);
            SubscriptionItem {
                domain: domain_of(&row.address),
                sender_name: if row.name.trim().is_empty() {
                    row.address.clone()
                } else {
                    row.name
                },
                sender_email: row.address,
                count: row.count as usize,
                one_click_url,
                mailto,
                web_url,
                selected: false,
                unsubscribed,
            }
        })
        .collect();
    items.sort_by(|a, b| {
        let a_has = a.one_click_url.is_some() || a.mailto.is_some() || a.web_url.is_some();
        let b_has = b.one_click_url.is_some() || b.mailto.is_some() || b.web_url.is_some();
        b_has.cmp(&a_has).then(b.count.cmp(&a.count))
    });
    items
}

pub fn safe_web_url(url: &str) -> bool {
    megamail_core::mail_text::safe_browser_url(url)
}

pub fn safe_mailto_url(url: &str) -> bool {
    url.len() <= 4096
        && !url.chars().any(char::is_control)
        && megamail_core::unsubscribe::parse_mailto(url).is_some()
}

/// Execute unsubscribe for a single item in live mode:
/// RFC 8058 one-click HTTPS POST -> real mailto callback -> safe web fallback.
pub fn unsubscribe_one_live(
    one_click_url: Option<&str>,
    mailto: Option<&str>,
    web_url: Option<&str>,
    web_opened: &mut usize,
    mut send_mailto: impl FnMut(&str) -> Result<&'static str, String>,
) -> Result<&'static str, String> {
    if let Some(url) = one_click_url.filter(|u| u.starts_with("https://") && safe_web_url(u)) {
        megamail_core::unsubscribe::one_click_post(url)?;
        return Ok("one-click");
    }
    if let Some(uri) = mailto
        && megamail_core::unsubscribe::parse_mailto(uri).is_some()
    {
        return send_mailto(uri);
    }
    if let Some(url) = web_url.filter(|u| safe_web_url(u)) {
        if *web_opened >= MAX_WEB_OPEN_BATCH {
            return Err(format!(
                "Stopped after {MAX_WEB_OPEN_BATCH} browser tabs; unsubscribe the remaining web senders next."
            ));
        }
        open_external_url(url)?;
        *web_opened += 1;
        return Ok("web");
    }
    Err("No supported unsubscribe method found for this sender.".into())
}

pub fn open_external_url(url: &str) -> Result<(), String> {
    if !safe_web_url(url) && !safe_mailto_url(url) {
        return Err("Refused unsafe unsubscribe URL.".into());
    }
    std::process::Command::new("xdg-open")
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open browser: {e}"))
}

/// Bucket label for date-grouped thread lists (`Today`, `Yesterday`, `This Week`, `Earlier`).
pub fn date_group_label(ts: i64, now: i64) -> String {
    if ts <= 0 {
        return "Earlier".to_owned();
    }
    let (Some(msg_dt), Some(now_dt)) = (
        Local.timestamp_opt(ts, 0).single(),
        Local.timestamp_opt(now, 0).single(),
    ) else {
        return "Earlier".to_owned();
    };
    let days = (now_dt.date_naive() - msg_dt.date_naive()).num_days();
    if days <= 0 {
        "Today".to_owned()
    } else if days == 1 {
        "Yesterday".to_owned()
    } else if days < 7 {
        "This Week".to_owned()
    } else {
        "Earlier".to_owned()
    }
}

/// Resolve an inclusive `[start_ts, end_ts]` Unix timestamp window for [`TimeRange`].
/// Returns `None` for [`TimeRange::AllTime`].
pub fn time_range_bounds(range: &TimeRange, now: i64) -> Option<(i64, i64)> {
    let midnight_days_ago = |days_ago: i64| -> i64 {
        Local
            .timestamp_opt(now, 0)
            .single()
            .and_then(|dt| {
                let d = dt.date_naive() - Duration::days(days_ago);
                d.and_hms_opt(0, 0, 0)
                    .and_then(|t| Local.from_local_datetime(&t).earliest())
                    .map(|t| t.timestamp())
            })
            .unwrap_or(now - days_ago * 86_400)
    };
    match range {
        TimeRange::AllTime => None,
        TimeRange::Today => Some((midnight_days_ago(0), i64::MAX)),
        TimeRange::Last24Hours => Some((now - 86_400, i64::MAX)),
        TimeRange::Last7Days => Some((now - 7 * 86_400, i64::MAX)),
        TimeRange::Last30Days => Some((now - 30 * 86_400, i64::MAX)),
        TimeRange::ThisMonth => {
            let start = Local
                .timestamp_opt(now, 0)
                .single()
                .and_then(|dt| {
                    dt.date_naive()
                        .with_day(1)
                        .and_then(|d| d.and_hms_opt(0, 0, 0))
                        .and_then(|t| Local.from_local_datetime(&t).earliest())
                        .map(|t| t.timestamp())
                })
                .unwrap_or(now - 30 * 86_400);
            Some((start, i64::MAX))
        }
        TimeRange::Custom {
            start_ts, end_ts, ..
        } => Some((*start_ts, *end_ts)),
    }
}

/// Parse a user-entered date boundary (`YYYY-MM-DD`, `today`, `yesterday`, `7d`, `3 days ago`,
/// `Dec 20`, etc.) into a local Unix timestamp at start (`00:00:00`) or end (`23:59:59`) of day.
pub fn parse_date_range_bound(input: &str, now_ts: i64, end_of_day: bool) -> Option<i64> {
    let raw = input.trim();
    if raw.is_empty() {
        return None;
    }
    let now_dt = Local.timestamp_opt(now_ts, 0).single()?;
    let to_bound = |date: chrono::NaiveDate| -> Option<i64> {
        let (h, m, s) = if end_of_day { (23, 59, 59) } else { (0, 0, 0) };
        let naive = date.and_hms_opt(h, m, s)?;
        Local
            .from_local_datetime(&naive)
            .earliest()
            .map(|dt| dt.timestamp())
    };

    if let Ok(date) = chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d") {
        return to_bound(date);
    }

    let lower = raw.to_ascii_lowercase();
    if lower == "today" || lower == "now" {
        return to_bound(now_dt.date_naive());
    }
    if lower == "yesterday" {
        return to_bound(now_dt.date_naive() - Duration::days(1));
    }
    if lower == "this month" {
        return to_bound(now_dt.date_naive().with_day(1)?);
    }

    // Relative past shorthand: "7d", "2w", "3 days ago", "2 weeks ago", "1 month ago"
    let stripped = lower.strip_suffix(" ago").unwrap_or(&lower).trim();
    if let Some(num) = stripped
        .strip_suffix('d')
        .or_else(|| stripped.strip_suffix(" days"))
        .or_else(|| stripped.strip_suffix(" day"))
        .and_then(|s| s.trim().parse::<i64>().ok())
        && (0..=3650).contains(&num)
    {
        return to_bound(now_dt.date_naive() - Duration::days(num));
    }
    if let Some(num) = stripped
        .strip_suffix('w')
        .or_else(|| stripped.strip_suffix(" weeks"))
        .or_else(|| stripped.strip_suffix(" week"))
        .and_then(|s| s.trim().parse::<i64>().ok())
        && (0..=520).contains(&num)
    {
        return to_bound(now_dt.date_naive() - Duration::days(num * 7));
    }
    if let Some(num) = stripped
        .strip_suffix(" months")
        .or_else(|| stripped.strip_suffix(" month"))
        .and_then(|s| s.trim().parse::<i64>().ok())
        && (0..=120).contains(&num)
    {
        return to_bound(now_dt.date_naive() - Duration::days(num * 30));
    }

    // Month + day ("Dec 20", "December 20", "Dec 20 2026")
    let parts: Vec<&str> = lower.split_whitespace().collect();
    if (parts.len() == 2 || parts.len() == 3)
        && let Some(month) = parse_month_name(parts[0])
        && let Ok(day) = parts[1].trim_end_matches(',').parse::<u32>()
    {
        let year = parts
            .get(2)
            .and_then(|y| y.parse::<i32>().ok())
            .unwrap_or_else(|| now_dt.year());
        if let Some(date) = chrono::NaiveDate::from_ymd_opt(year, month, day) {
            return to_bound(date);
        }
    }

    parse_natural_datetime(raw, now_ts).and_then(|(ts, _)| {
        Local
            .timestamp_opt(ts, 0)
            .single()
            .and_then(|dt| to_bound(dt.date_naive()))
    })
}

fn parse_month_name(tok: &str) -> Option<u32> {
    match tok {
        "jan" | "january" => Some(1),
        "feb" | "february" => Some(2),
        "mar" | "march" => Some(3),
        "apr" | "april" => Some(4),
        "may" => Some(5),
        "jun" | "june" => Some(6),
        "jul" | "july" => Some(7),
        "aug" | "august" => Some(8),
        "sep" | "sept" | "september" => Some(9),
        "oct" | "october" => Some(10),
        "nov" | "november" => Some(11),
        "dec" | "december" => Some(12),
        _ => None,
    }
}

fn is_month_word(tok: &str) -> bool {
    parse_month_name(&tok.to_ascii_lowercase()).is_some()
}

fn is_currency_symbol(ch: char) -> bool {
    matches!(ch, '$' | '€' | '£' | '¥' | '₪')
}

fn normalize_currency_token(core: &str) -> Option<String> {
    let mut chars = core.chars();
    let sym = chars.next()?;
    if !is_currency_symbol(sym) {
        return None;
    }
    let rest = chars.as_str();
    if rest.is_empty()
        || !rest.chars().any(|c| c.is_ascii_digit())
        || !rest
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | ','))
    {
        return None;
    }
    // Preserve zero-dollar / free amounts (e.g. "$0.00") distinctly from paid amounts ("$…")
    // so free downloads never bury real paid sales in the same bundle.
    let is_zero = rest
        .chars()
        .filter(|c| c.is_ascii_digit())
        .all(|c| c == '0');
    if is_zero {
        Some(core.to_owned())
    } else {
        Some(format!("{sym}…"))
    }
}

fn is_numeric_date_token(core: &str) -> bool {
    let sep = if core.contains('-') {
        '-'
    } else if core.contains('/') {
        '/'
    } else {
        return false;
    };
    let parts: Vec<&str> = core.split(sep).collect();
    if parts.len() != 2 && parts.len() != 3 {
        return false;
    }
    parts
        .iter()
        .all(|p| !p.is_empty() && p.len() <= 4 && p.chars().all(|c| c.is_ascii_digit()))
}

fn is_variable_code_token(core: &str) -> bool {
    if core.contains('@') {
        return false;
    }
    if let Some(rest) = core.strip_prefix('#') {
        return !rest.is_empty() && rest.chars().any(|c| c.is_ascii_digit());
    }
    let digits = core.chars().filter(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        return false;
    }
    // Long numeric IDs (order numbers, verification codes, ticket IDs)
    if core.chars().all(|c| c.is_ascii_digit()) && digits >= 4 {
        return true;
    }
    // Alphanumeric tracking/reference codes (e.g. "RS1363032946Y", "ORD-982341", UUIDs)
    let letters = core.chars().filter(|c| c.is_ascii_alphabetic()).count();
    let allowed = core
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':'));
    allowed && core.len() >= 5 && digits >= 3 && (letters >= 1 || core.contains('-'))
}

fn split_token_affixes(token: &str) -> (&str, &str, &str) {
    let lead_trim = |c: char| matches!(c, '(' | '[' | '{' | '"' | '\'' | '«' | '“');
    let trail_trim = |c: char| {
        matches!(
            c,
            ')' | ']' | '}' | '"' | '\'' | '»' | '”' | '!' | '?' | '.' | ',' | ':' | ';'
        )
    };
    let start = token
        .char_indices()
        .find(|&(_, c)| !lead_trim(c))
        .map(|(i, _)| i)
        .unwrap_or(token.len());
    let rest = &token[start..];
    let end = rest
        .char_indices()
        .rev()
        .find(|&(_, c)| !trail_trim(c))
        .map(|(i, c)| i + c.len_utf8())
        .unwrap_or(0);
    (&token[..start], &rest[..end], &rest[end..])
}

/// Normalize an email subject into a reusable semantic template by replacing variable
/// tokens (non-zero currency amounts, tracking/order IDs, dates) while preserving
/// `$0.00` free amounts and human-readable wording.
pub fn normalize_subject_template(subject: &str) -> String {
    let mut s = subject.trim();
    loop {
        let lower = s.to_ascii_lowercase();
        let next =
            if lower.starts_with("re:") || lower.starts_with("fw:") || lower.starts_with("aw:") {
                Some(&s[3..])
            } else if lower.starts_with("fwd:") {
                Some(&s[4..])
            } else {
                None
            };
        match next {
            Some(rest) => s = rest.trim_start(),
            None => break,
        }
    }
    if s.is_empty() {
        return "(no subject)".to_owned();
    }

    let tokens: Vec<&str> = s.split_whitespace().collect();
    let mut out: Vec<String> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let (pre, core, post) = split_token_affixes(tokens[i]);
        if core.is_empty() {
            out.push(tokens[i].to_owned());
            i += 1;
            continue;
        }

        // Collapse "Dec 18-24", "January 8", "Dec 20, 2026" -> "…"
        if is_month_word(core) && i + 1 < tokens.len() && {
            let (_, next_core, _) = split_token_affixes(tokens[i + 1]);
            !next_core.is_empty()
                && next_core
                    .chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, '-' | '–'))
                && next_core.chars().any(|c| c.is_ascii_digit())
        } {
            let (_, _, next_post) = split_token_affixes(tokens[i + 1]);
            let mut consumed = 2;
            let mut tail = next_post;
            if i + 2 < tokens.len() {
                let (_, yr_core, yr_post) = split_token_affixes(tokens[i + 2]);
                if yr_core.len() == 4 && yr_core.chars().all(|c| c.is_ascii_digit()) {
                    consumed = 3;
                    tail = yr_post;
                }
            }
            if out.last().map(String::as_str) != Some("…") {
                out.push(format!("{pre}…{tail}"));
            }
            i += consumed;
            continue;
        }

        if let Some(norm_cur) = normalize_currency_token(core) {
            out.push(format!("{pre}{norm_cur}{post}"));
        } else if is_numeric_date_token(core) {
            out.push(format!("{pre}…{post}"));
        } else if is_variable_code_token(core) {
            out.push(format!("{pre}#…{post}"));
        } else {
            out.push(tokens[i].to_owned());
        }
        i += 1;
    }

    let result = out.join(" ");
    if result.trim().is_empty() {
        "(no subject)".to_owned()
    } else {
        result
    }
}

/// Derive a stable `(group_key, display_template)` pair representing an email's semantic type
/// from its sender and normalized subject template.
pub fn classify_email_type(
    sender_email: &str,
    sender_name: &str,
    subject: &str,
) -> (String, String) {
    let sender_key = {
        let norm = normalize_email(sender_email);
        if norm.is_empty() {
            sender_name.trim().to_ascii_lowercase()
        } else {
            norm
        }
    };
    let template = normalize_subject_template(subject);
    let key = format!("{sender_key}::{}", template.to_ascii_lowercase());
    (key, template)
}

/// Convert HTML mail to readable plain text with link URLs (used by MCP).
pub fn readable_text(html: &str) -> String {
    if !html.contains('<') {
        return html.trim().to_owned();
    }
    html2text::config::plain_no_decorate()
        .use_doc_css()
        .no_table_borders()
        .no_link_wrapping()
        .allow_width_overflow()
        .link_footnotes(true)
        .string_from_read(html.as_bytes(), 400)
        .map(|text| collapse_blank_lines(&text))
        .unwrap_or_else(|_| html.trim().to_owned())
}

/// Convert HTML mail to clean human-readable plain text for Text mode
/// (strips hidden preheaders/styles and suppresses `[1]` link footnote clutter).
pub fn plain_reader_text(html: &str) -> String {
    if !html.contains('<') {
        return collapse_blank_lines(html);
    }
    let cleaned = strip_html_noise(html);
    if !cleaned.contains('<') {
        return collapse_blank_lines(&cleaned);
    }
    html2text::config::plain_no_decorate()
        .use_doc_css()
        .no_table_borders()
        .no_link_wrapping()
        .allow_width_overflow()
        .link_footnotes(false)
        .string_from_read(cleaned.as_bytes(), 400)
        .map(|text| {
            let tidy = text.replace("[ [", "[").replace("] ]", "]");
            collapse_blank_lines(&tidy)
        })
        .unwrap_or_else(|_| collapse_blank_lines(&cleaned))
}

/// Convert HTML mail into crisp, readable Markdown for Clean mode:
/// strips `<head>`, `<style>`, `<script>`, comments, and hidden preheader blocks,
/// keeps headings/lists/bold/italic/inline links without `[1]` reference footnotes,
/// and drops excessively long tracking redirect URLs (> 180 chars).
pub fn clean_markdown_from_html(html: &str) -> String {
    if !html.contains('<') {
        return collapse_blank_lines(html);
    }
    let cleaned = strip_html_noise(html);
    if !cleaned.contains('<') {
        return collapse_blank_lines(&cleaned);
    }
    let rendered = html2text::config::rich()
        .use_doc_css()
        .no_table_borders()
        .no_link_wrapping()
        .allow_width_overflow()
        .link_footnotes(false)
        .coloured(cleaned.as_bytes(), 400, |tags, text| {
            format_markdown_span(tags, text)
        })
        .unwrap_or_else(|_| readable_text(&cleaned));
    clean_markdown_lines(&rendered)
}

fn format_markdown_span(tags: &[html2text::render::RichAnnotation], raw: &str) -> String {
    use html2text::render::RichAnnotation;
    if raw.is_empty() {
        return String::new();
    }
    if tags.iter().any(|t| matches!(t, RichAnnotation::Image(_))) {
        let trimmed = raw.trim();
        // Drop empty/pixel/boilerplate image alt text in Clean reader mode.
        if trimmed.is_empty() || trimmed.len() <= 2 {
            return String::new();
        }
    }
    let link = tags.iter().find_map(|t| match t {
        RichAnnotation::Link(url) => Some(url.as_str()),
        _ => None,
    });
    let is_code = tags.iter().any(|t| matches!(t, RichAnnotation::Code));
    let is_strong = tags.iter().any(|t| matches!(t, RichAnnotation::Strong));
    let is_em = tags.iter().any(|t| matches!(t, RichAnnotation::Emphasis));
    let is_strike = tags.iter().any(|t| matches!(t, RichAnnotation::Strikeout));

    let lead_ws_len = raw.len() - raw.trim_start().len();
    let trail_ws_len = raw.len() - raw.trim_end().len();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return raw.to_owned();
    }
    let lead = &raw[..lead_ws_len];
    let trail = &raw[raw.len() - trail_ws_len..];

    let mut out = trimmed.to_owned();
    if is_code {
        out = format!("`{out}`");
    } else if is_strong {
        out = format!("**{out}**");
    } else if is_em {
        out = format!("*{out}*");
    } else if is_strike {
        out = format!("~~{out}~~");
    }

    if let Some(url) = link {
        let url = url.trim();
        let usable_url = url.len() <= 180
            && (url.starts_with("https://")
                || url.starts_with("http://")
                || url.starts_with("mailto:"));
        if usable_url && trimmed != url && !trimmed.contains("](") {
            out = format!("[{out}]({url})");
        }
    }

    format!("{lead}{out}{trail}")
}

fn strip_html_noise(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let bytes = html.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'<' {
            // HTML comments <!-- ... -->
            if html[i..].starts_with("<!--") {
                if let Some(end) = html[i + 4..].find("-->") {
                    i += 4 + end + 3;
                    continue;
                }
                break;
            }
            if let Some(tag_end_rel) = html[i..].find('>') {
                let tag_end = i + tag_end_rel;
                let tag_inner = html[i + 1..tag_end].trim();
                let is_closing = tag_inner.starts_with('/');
                let is_self_closing = tag_inner.ends_with('/');
                let tag_name = tag_inner
                    .trim_start_matches('/')
                    .split(|c: char| c.is_ascii_whitespace() || c == '/')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();

                if !is_closing
                    && matches!(
                        tag_name.as_str(),
                        "head" | "style" | "script" | "noscript" | "svg"
                    )
                {
                    if !is_self_closing {
                        i = skip_until_close_tag(html, tag_end + 1, &tag_name);
                    } else {
                        i = tag_end + 1;
                    }
                    continue;
                }

                // Skip hidden preheader elements (display:none, visibility:hidden, mso-hide:all).
                if !is_closing
                    && !is_self_closing
                    && matches!(tag_name.as_str(), "div" | "span" | "p" | "td" | "table")
                    && is_hidden_inline_style(tag_inner)
                {
                    i = skip_until_close_tag(html, tag_end + 1, &tag_name);
                    continue;
                }

                out.push_str(&html[i..=tag_end]);
                i = tag_end + 1;
                continue;
            }
        }
        let ch = html[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn is_hidden_inline_style(tag_inner: &str) -> bool {
    let lower = tag_inner.to_ascii_lowercase();
    let compact: String = lower.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    compact.contains("display:none")
        || compact.contains("visibility:hidden")
        || compact.contains("mso-hide:all")
        || compact.contains("max-height:0;")
        || compact.contains("max-height:0px")
}

fn skip_until_close_tag(html: &str, mut i: usize, target: &str) -> usize {
    let lower = html.to_ascii_lowercase();
    let open_prefix = format!("<{target}");
    let close_prefix = format!("</{target}");
    let mut depth = 1usize;

    while i < lower.len() && depth > 0 {
        let next_lt = match lower[i..].find('<') {
            Some(rel) => i + rel,
            None => return html.len(),
        };
        let rest = &lower[next_lt..];
        if rest.starts_with(&close_prefix) {
            let after = rest.as_bytes().get(close_prefix.len()).copied();
            if matches!(after, Some(b'>' | b' ' | b'\t' | b'\n' | b'\r')) {
                depth = depth.saturating_sub(1);
                if let Some(gt) = rest.find('>') {
                    i = next_lt + gt + 1;
                    continue;
                }
                return html.len();
            }
        } else if rest.starts_with(&open_prefix) {
            let after = rest.as_bytes().get(open_prefix.len()).copied();
            if matches!(after, Some(b'>' | b' ' | b'\t' | b'\n' | b'\r' | b'/'))
                && let Some(gt) = rest.find('>')
            {
                let self_close = rest[..gt].trim_end().ends_with('/');
                if !self_close {
                    depth += 1;
                }
                i = next_lt + gt + 1;
                continue;
            }
        }
        i = next_lt + 1;
    }
    i
}

fn collapse_blank_lines(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut blank = 0;
    for line in text.lines().map(str::trim_end) {
        blank = if line.is_empty() { blank + 1 } else { 0 };
        if blank <= 1 {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.trim().to_owned()
}

fn is_zero_width_only(line: &str) -> bool {
    line.chars().all(|c| {
        c.is_whitespace()
            || matches!(
                c,
                '\u{200b}'
                    | '\u{200c}'
                    | '\u{200d}'
                    | '\u{200e}'
                    | '\u{200f}'
                    | '\u{feff}'
                    | '\u{034f}'
            )
    })
}

fn is_footnote_def_line(trimmed: &str) -> bool {
    let Some(rest) = trimmed.strip_prefix('[') else {
        return false;
    };
    let Some((num, after)) = rest.split_once("]:") else {
        return false;
    };
    !num.is_empty()
        && num.chars().all(|c| c.is_ascii_digit())
        && (after.trim().starts_with("http://")
            || after.trim().starts_with("https://")
            || after.trim().starts_with("mailto:"))
}

fn clean_markdown_lines(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut blank = 0;
    for raw in text.lines() {
        let line = raw.trim_end();
        if is_zero_width_only(line) {
            blank += 1;
            if blank <= 1 && !out.is_empty() {
                out.push('\n');
            }
            continue;
        }
        let trimmed = line.trim_start();
        if is_footnote_def_line(trimmed) {
            continue;
        }
        // Normalize html2text `* item` bullets to `- item` for consistent Markdown rendering.
        let normalized = if let Some(rest) = trimmed.strip_prefix("* ") {
            let indent = &line[..line.len() - trimmed.len()];
            format!("{indent}- {rest}")
        } else {
            line.to_owned()
        };
        blank = 0;
        out.push_str(&normalized);
        out.push('\n');
    }
    out.trim().to_owned()
}

/// App-password provider metadata: `(provider_name, help_url, blocked_reason)`.
pub fn app_password_guide(
    imap_host: &str,
    email: &str,
) -> Option<(&'static str, &'static str, Option<&'static str>)> {
    let host_matches = |suffixes: &[&str]| {
        let host = imap_host.trim().trim_end_matches('.').to_ascii_lowercase();
        suffixes
            .iter()
            .any(|s| host == *s || host.ends_with(&format!(".{s}")))
    };
    let domain = domain_of(email);
    let either = |hosts: &[&str], domains: &[&str]| {
        host_matches(hosts) || domains.contains(&domain.as_str())
    };

    if either(
        &["gmail.com", "googlemail.com"],
        &["gmail.com", "googlemail.com"],
    ) {
        return Some(("Google", "https://myaccount.google.com/apppasswords", None));
    }
    if either(
        &["mail.yahoo.com", "yahoo.com"],
        &["yahoo.com", "ymail.com", "rocketmail.com"],
    ) {
        return Some((
            "Yahoo",
            "https://login.yahoo.com/account/security/app-passwords",
            None,
        ));
    }
    if either(&["aol.com"], &["aol.com"]) {
        return Some((
            "AOL",
            "https://login.aol.com/account/security/app-passwords",
            None,
        ));
    }
    if either(&["mail.me.com"], &["icloud.com", "me.com", "mac.com"]) {
        return Some(("iCloud", "https://account.apple.com/account/manage", None));
    }
    if either(&["fastmail.com"], &["fastmail.com", "fastmail.fm"]) {
        return Some((
            "Fastmail",
            "https://app.fastmail.com/settings/security/tokens",
            None,
        ));
    }
    if either(
        &["zoho.com", "zoho.eu", "zoho.in"],
        &["zoho.com", "zohomail.com"],
    ) {
        return Some((
            "Zoho",
            "https://accounts.zoho.com/home#security/app_password",
            None,
        ));
    }
    if either(
        &[
            "outlook.office365.com",
            "imap-mail.outlook.com",
            "outlook.com",
        ],
        &["outlook.com", "hotmail.com", "live.com", "msn.com"],
    ) {
        return Some((
            "Microsoft",
            "https://account.live.com/proofs/AppPassword",
            Some(
                "Microsoft no longer accepts app passwords for Outlook.com/Hotmail IMAP; OAuth2 browser sign-in is required.",
            ),
        ));
    }
    None
}

/// Strip grouping spaces pasted from providers that display passwords in groups.
pub fn clean_app_password(imap_host: &str, email: &str, password: &str) -> String {
    match app_password_guide(imap_host, email).map(|g| g.0) {
        Some("Google" | "Yahoo" | "AOL" | "Fastmail" | "Zoho") => {
            password.chars().filter(|c| !c.is_whitespace()).collect()
        }
        _ => password.trim_matches(['\n', '\r']).to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_and_screener_decisions() {
        let mut triage = TriageState::default();
        assert_eq!(
            triage.classify_split("noreply@github.com", "GitHub", false, false),
            Some(SplitKind::Updates)
        );
        assert_eq!(
            triage.classify_split("notifications+abc@svc.test", "", false, false),
            Some(SplitKind::Updates)
        );
        assert_eq!(
            triage.classify_split("news@brand.test", "Brand", false, false),
            Some(SplitKind::Newsletters)
        );
        assert_eq!(
            triage.classify_split("hello@startup.test", "Startup Weekly", false, false),
            Some(SplitKind::Newsletters)
        );
        assert_eq!(
            triage.classify_split("someone@example.com", "Someone", false, true),
            Some(SplitKind::Newsletters)
        );
        assert_eq!(
            triage.classify_split("dana@company.test", "Dana", false, false),
            Some(SplitKind::Screener)
        );
        assert_eq!(
            triage.classify_split("teamwork-lead@company.test", "Lead", false, false),
            Some(SplitKind::Screener)
        );
        assert_eq!(
            triage.classify_split("dana@company.test", "Dana", true, false),
            Some(SplitKind::People)
        );

        triage.decide_screener("Dana@Company.test", true);
        assert_eq!(
            triage.classify_split("dana@company.test", "Dana", false, false),
            Some(SplitKind::People)
        );
        triage.decide_screener("dana@company.test", false);
        assert_eq!(
            triage.classify_split("dana@company.test", "Dana", true, false),
            None
        );
    }

    #[test]
    fn image_trust_policy_auto_allows_all_and_supports_manual_mode() {
        let mut triage = TriageState::default();
        // When auto_load_pref is enabled, ALL emails auto-allow remote images.
        assert!(triage.images_allowed("alice@good.test", DmarcStatus::Pass, false, true));
        assert!(triage.images_allowed("alice@good.test", DmarcStatus::Neutral, false, true));
        assert!(triage.images_allowed("spoof@bad.test", DmarcStatus::Fail, false, true));
        assert!(triage.images_allowed("odd@warn.test", DmarcStatus::Suspicious, false, true));
        assert!(triage.images_allowed("spam@junk.test", DmarcStatus::Pass, true, true));

        // When auto_load_pref is disabled (manual mode), only explicitly trusted senders load.
        assert!(!triage.images_allowed("spoof@bad.test", DmarcStatus::Fail, false, false));
        triage.trust_images_for("spoof@bad.test");
        assert!(triage.images_allowed("spoof@bad.test", DmarcStatus::Fail, false, false));
    }

    #[test]
    fn snooze_and_reminder_cancel_on_inbound_reply() {
        let mut triage = TriageState::default();
        let now = 1_700_000_000;
        triage.set_snooze("t1", now + 3600);
        triage.set_reminder("t1", now + 7200);
        assert!(triage.is_snoozed("t1", now));
        assert!(triage.snoozed_label("t1", now).is_some());
        assert!(triage.on_inbound_reply("t1"));
        assert!(!triage.is_snoozed("t1", now));
        assert!(triage.due_reminders(now + 10_000).is_empty());

        triage.set_snooze("t2", now - 10);
        let woke = triage.expire_due_snoozes(now);
        assert_eq!(woke, vec!["t2".to_owned()]);
        assert!(!triage.is_snoozed("t2", now));
    }

    #[test]
    fn app_password_cleaning() {
        assert_eq!(
            clean_app_password("imap.gmail.com", "a@gmail.com", " abcd efgh ijkl mnop\n"),
            "abcdefghijklmnop"
        );
        assert_eq!(
            clean_app_password("mail.example.org", "a@example.org", "pass word\n"),
            "pass word"
        );
        assert!(
            app_password_guide("outlook.office365.com", "a@hotmail.com")
                .unwrap()
                .2
                .is_some()
        );
    }

    #[test]
    fn triage_persists_cleanly() {
        let dir = std::env::temp_dir().join(format!("megamail-triage-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(FILE);
        let mut t = TriageState::default();
        t.decide_screener("friend@example.com", true);
        t.trust_images_for("shop@example.com");
        t.set_snooze("thread-9", 1_900_000_000);
        t.save_to(&path).expect("save triage");
        let loaded = TriageState::load_from(&path);
        assert!(loaded.allowed.contains("friend@example.com"));
        assert!(loaded.trusted_images.contains("shop@example.com"));
        assert_eq!(loaded.snoozed.get("thread-9"), Some(&1_900_000_000));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn date_group_buckets() {
        let now = Local
            .with_ymd_and_hms(2026, 12, 21, 15, 0, 0)
            .single()
            .unwrap()
            .timestamp();
        assert_eq!(date_group_label(now - 60, now), "Today");
        assert_eq!(date_group_label(now - 24 * 3600, now), "Yesterday");
        assert_eq!(date_group_label(now - 3 * 86_400, now), "This Week");
        assert_eq!(date_group_label(now - 8 * 86_400, now), "Earlier");
        assert_eq!(date_group_label(0, now), "Earlier");
    }

    #[test]
    fn clean_markdown_strips_noise_and_keeps_links() {
        let tracking = format!("https://track.example.com/{}", "a".repeat(220));
        let html = format!(
            "<html><head><style>body{{color:red}}</style></head><body>\
             <div style=\"display:none\">hidden preheader</div>\
             <script>alert(1)</script>\
             <h2>Hello World</h2>\
             <p>Read <strong>important</strong> <a href=\"https://example.com/post\">notes</a> \
             or <a href=\"{tracking}\">click here</a>.</p>\
             <ul><li>First item</li><li>Second item</li></ul>\
             </body></html>"
        );
        let md = clean_markdown_from_html(&html);
        assert!(md.contains("Hello World"), "md was: {md}");
        assert!(md.contains("**important**"), "md was: {md}");
        assert!(
            md.contains("[notes](https://example.com/post)"),
            "md was: {md}"
        );
        assert!(md.contains("click here"), "md was: {md}");
        assert!(!md.contains(&tracking), "tracking URL leaked: {md}");
        assert!(!md.contains("hidden preheader"), "preheader leaked: {md}");
        assert!(!md.contains("color:red"), "style leaked: {md}");
        assert!(!md.contains("alert(1)"), "script leaked: {md}");
        assert!(md.contains("- First item"), "md was: {md}");
    }

    #[test]
    fn semantic_email_type_groups_templates_and_separates_free_vs_paid_sales() {
        let (k_free_1, lbl_free_1) = classify_email_type(
            "mail@notifications.polar.sh",
            "Polar",
            "You've made a new sale ($0.00)!",
        );
        let (k_free_2, _) = classify_email_type(
            "mail@notifications.polar.sh",
            "Polar",
            "You've made a new sale ($0.00)!",
        );
        let (k_paid_1, lbl_paid_1) = classify_email_type(
            "mail@notifications.polar.sh",
            "Polar",
            "You've made a new sale ($69.00)!",
        );
        let (k_paid_2, lbl_paid_2) = classify_email_type(
            "mail@notifications.polar.sh",
            "Polar",
            "You've made a new sale ($24.90)!",
        );
        let (k_webhook, _) = classify_email_type(
            "mail@notifications.polar.sh",
            "Polar",
            "Webhook endpoint disabled for Matari Audio",
        );

        assert_eq!(k_free_1, k_free_2);
        assert_eq!(lbl_free_1, "You've made a new sale ($0.00)!");
        assert_eq!(k_paid_1, k_paid_2);
        assert_eq!(lbl_paid_1, "You've made a new sale ($…)!");
        assert_eq!(lbl_paid_1, lbl_paid_2);
        assert_ne!(
            k_free_1, k_paid_1,
            "free $0.00 sales stay separate from paid sales"
        );
        assert_ne!(
            k_paid_1, k_webhook,
            "critical webhook alerts stay separate from sales"
        );

        // Tracking numbers (including Hebrew subjects) collapse cleanly
        let (k_post_1, lbl_post_1) = classify_email_type(
            "noreply@postil.co.il",
            "Israel Post",
            "הודעה על משלוח שמספרו RS1363032946Y",
        );
        let (k_post_2, lbl_post_2) = classify_email_type(
            "noreply@postil.co.il",
            "Israel Post",
            "הודעה על משלוח שמספרו RS1363032906Y",
        );
        assert_eq!(k_post_1, k_post_2);
        assert_eq!(lbl_post_1, "הודעה על משלוח שמספרו #…");
        assert_eq!(lbl_post_1, lbl_post_2);

        // Date ranges in weekly recaps collapse cleanly
        let (k_recap_1, lbl_recap_1) = classify_email_type(
            "artists@apple.com",
            "Apple Music for Artists",
            "Derpcat: Weekly Recap Dec 18-24",
        );
        let (k_recap_2, _) = classify_email_type(
            "artists@apple.com",
            "Apple Music for Artists",
            "Derpcat: Weekly Recap Dec 11-17",
        );
        assert_eq!(k_recap_1, k_recap_2);
        assert_eq!(lbl_recap_1, "Derpcat: Weekly Recap …");
    }

    #[test]
    fn time_range_bounds_and_custom_date_parser_work() {
        let now = Local
            .with_ymd_and_hms(2026, 12, 27, 17, 30, 0)
            .single()
            .unwrap()
            .timestamp();
        assert!(time_range_bounds(&TimeRange::AllTime, now).is_none());
        let (t_start, _) = time_range_bounds(&TimeRange::Today, now).unwrap();
        let (w_start, _) = time_range_bounds(&TimeRange::Last7Days, now).unwrap();
        let (m_start, _) = time_range_bounds(&TimeRange::ThisMonth, now).unwrap();
        assert!(t_start <= now && now - t_start < 86_400);
        assert_eq!(now - w_start, 7 * 86_400);
        assert!(m_start <= t_start);

        let from = parse_date_range_bound("2026-12-20", now, false).unwrap();
        let to = parse_date_range_bound("2026-12-27", now, true).unwrap();
        assert!(from < to);
        assert!(to >= now);
        assert!(parse_date_range_bound("7d", now, false).is_some());
        assert!(parse_date_range_bound("Dec 20", now, false).is_some());
    }
}
