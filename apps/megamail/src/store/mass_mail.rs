//! Personalized one-to-one mail. Preview, preflight and delivery use the same renderer.
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::{ComposeDraft, EmailSignature, avatars};

mod journal;
pub(crate) use journal::{CampaignJournal, Progress};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MassRecipient {
    pub email: String,
    pub name: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub vars: BTreeMap<String, String>,
    pub subject_override: Option<String>,
    pub body_override: Option<String>,
    pub excluded: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VarSource {
    Explicit,
    Derived,
    Fallback,
    Missing,
}

#[derive(Clone, Debug)]
pub struct ResolvedToken {
    pub raw: String,
    pub key: String,
    pub value: String,
    pub source: VarSource,
}

#[derive(Default, Debug)]
pub struct RenderReport {
    pub text: String,
    pub tokens: Vec<ResolvedToken>,
    pub unresolved_raw: Vec<String>,
}

#[derive(Default, Debug)]
pub struct MergeDiagnostics {
    pub used_vars: BTreeSet<String>,
    pub detected_columns: BTreeSet<String>,
    pub missing_by_recipient: BTreeMap<usize, BTreeSet<String>>,
    pub unresolved_tokens: BTreeSet<String>,
    pub duplicate_emails: Vec<String>,
    pub invalid_lines: Vec<String>,
}

fn canonical(key: &str) -> String {
    let key = key.trim().to_lowercase().replace(['-', ' '], "_");
    match key.as_str() {
        "name" | "full_name" | "fullname" => "full_name",
        "first" | "first_name" | "firstname" | "fname" => "first_name",
        "last" | "last_name" | "lastname" | "lname" => "last_name",
        "mail" | "email" | "email_address" => "email",
        "org" | "organization" | "company" | "company_name" => "company",
        "website" | "url" | "site" => "site",
        "title" | "role" | "position" => "role",
        _ => return key,
    }
    .into()
}

fn title(value: &str) -> String {
    value
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            let Some(first) = chars.next() else {
                return String::new();
            };
            format!("{}{}", first.to_uppercase(), chars.as_str().to_lowercase())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl MassRecipient {
    pub fn first_name(&self) -> String {
        self.resolve_var("first_name").0
    }

    pub fn resolve_var(&self, key: &str) -> (String, VarSource) {
        let key = canonical(key);
        let field = |k: &str| self.vars.get(k).map(|v| v.trim()).filter(|v| !v.is_empty());
        let name = self.name.trim();
        let explicit = match key.as_str() {
            "email" => Some(self.email.trim()),
            "full_name" if !name.is_empty() => Some(name),
            _ => field(&key),
        };
        if let Some(value) = explicit.filter(|v| !v.is_empty()) {
            return (value.into(), VarSource::Explicit);
        }
        let mut parts = field("full_name")
            .filter(|_| name.is_empty())
            .unwrap_or(name)
            .split_whitespace()
            .skip_while(|v| {
                matches!(
                    v.to_ascii_lowercase().as_str(),
                    "mr." | "ms." | "mrs." | "dr."
                )
            });
        let first = parts.next();
        let derived = match key.as_str() {
            "first_name" => first.map(str::to_owned).or_else(|| {
                let local = self
                    .email
                    .split_once('@')?
                    .0
                    .split(['.', '_', '-', '+'])
                    .next()?
                    .to_lowercase();
                if local.is_empty()
                    || !local.chars().all(char::is_alphabetic)
                    || matches!(
                        local.as_str(),
                        "info"
                            | "hello"
                            | "support"
                            | "sales"
                            | "contact"
                            | "team"
                            | "admin"
                            | "hi"
                            | "press"
                            | "billing"
                            | "noreply"
                            | "editor"
                            | "editors"
                            | "news"
                            | "redaktion"
                    )
                {
                    None
                } else {
                    Some(title(&local))
                }
            }),
            "last_name" => Some(parts.collect::<Vec<_>>().join(" ")),
            "full_name" => Some(
                format!(
                    "{} {}",
                    self.first_name(),
                    field("last_name").unwrap_or_default()
                )
                .trim()
                .to_owned(),
            ),
            "domain" => avatars::organization_domain(&self.email),
            "company" | "site" => avatars::organization_domain(&self.email)
                .filter(|domain| !avatars::is_shared_domain(domain))
                .map(|domain| {
                    if key == "site" {
                        format!("https://{domain}")
                    } else {
                        title(
                            &domain
                                .split('.')
                                .next()
                                .unwrap_or_default()
                                .replace('-', " "),
                        )
                    }
                }),
            _ => None,
        };
        derived
            .filter(|v| !v.is_empty())
            .map_or((String::new(), VarSource::Missing), |v| {
                (v, VarSource::Derived)
            })
    }

    pub fn render(&self, subject: &str, body: &str) -> (RenderReport, RenderReport) {
        (
            render_template(self.subject_override.as_deref().unwrap_or(subject), self),
            render_template(self.body_override.as_deref().unwrap_or(body), self),
        )
    }
}

/// Scan once, never treating a substituted value as template syntax. Unknown transforms
/// are literal text (in particular, CSS declarations are not merge expressions).
pub fn render_template(template: &str, recipient: &MassRecipient) -> RenderReport {
    let mut report = RenderReport::default();
    let mut condition: Option<(String, bool, String)> = None;
    let mut rest = template;
    while !rest.is_empty() {
        let visible = condition.as_ref().is_none_or(|(_, show, _)| *show);
        if rest.starts_with("\\{") || rest.starts_with("\\}") {
            if visible {
                report.text.push_str(&rest[1..2]);
            }
            rest = &rest[2..];
            continue;
        }
        let double = rest.starts_with("{{");
        let start = 1 + usize::from(double);
        if rest.starts_with('{')
            && rest
                .as_bytes()
                .get(1)
                .is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, b'?' | b'/' | b'{'))
            && let Some(end) = rest[start..]
                .find(['{', '}', '\n', '\r'])
                .map(|i| i + start)
            && rest[end..].starts_with(if double { "}}" } else { "}" })
        {
            let raw = &rest[..end + start];
            let expr = &rest[start..end];
            rest = &rest[raw.len()..];
            let (head, fallback) = expr
                .split_once('|')
                .map_or((expr, None), |(h, f)| (h, Some(f.trim())));
            let (key, transform) = head
                .split_once(':')
                .map_or((head, ""), |(k, t)| (k, t.trim()));
            let marker = key.starts_with(['?', '/']);
            let key = key[usize::from(marker)..].trim();
            if !key.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
                || !key
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' '))
                || !matches!(transform, "" | "upper" | "lower" | "title" | "trim")
            {
                if visible {
                    report.text.push_str(raw);
                }
                continue;
            }
            let key = canonical(key);
            if marker {
                if expr.starts_with('?') && condition.is_none() {
                    let (value, source) = recipient.resolve_var(&key);
                    report.tokens.push(ResolvedToken {
                        raw: raw.into(),
                        key: key.clone(),
                        value,
                        source,
                    });
                    condition = Some((key, source != VarSource::Missing, raw.into()));
                } else if expr.starts_with('/')
                    && condition.as_ref().is_some_and(|(k, _, _)| k == &key)
                {
                    condition = None;
                    if !visible {
                        let after = rest.trim_start_matches([' ', '\t']);
                        let before = report.text.trim_end_matches([' ', '\t']);
                        if (before.is_empty() || before.ends_with('\n'))
                            && (after.starts_with(['\n', '\r']) || after.is_empty())
                        {
                            report.text.truncate(before.len());
                            rest = after
                                .strip_prefix("\r\n")
                                .or_else(|| after.strip_prefix('\n'))
                                .unwrap_or(after);
                        } else if before.len() < report.text.len() {
                            if after.starts_with([',', '.', '!', '?', ';', ':', '\n', '\r'])
                                || after.is_empty()
                            {
                                report.text.truncate(before.len());
                            } else if after.len() < rest.len() {
                                report.text.truncate(before.len());
                                report.text.push(' ');
                            }
                            rest = after;
                        }
                    }
                } else {
                    report.unresolved_raw.push(raw.into());
                }
                continue;
            }
            if !visible {
                continue;
            }
            let (mut value, mut source) = recipient.resolve_var(&key);
            if source == VarSource::Missing {
                if let Some(f) = fallback {
                    source = VarSource::Fallback;
                    value = f.into();
                } else {
                    report.unresolved_raw.push(raw.into());
                }
            }
            value = match transform {
                "upper" => value.to_uppercase(),
                "lower" => value.to_lowercase(),
                "title" => title(&value),
                "trim" => value.trim().to_owned(),
                _ => value,
            };
            report.text.push_str(&value);
            report.tokens.push(ResolvedToken {
                raw: raw.into(),
                key,
                value,
                source,
            });
        } else {
            // Fast path for long literal runs. Skip the first character even if
            // it is a brace that didn't match the grammar.
            let Some(ch) = rest.chars().next() else { break };
            let next = rest[ch.len_utf8()..]
                .find(['{', '\\'])
                .map_or(rest.len(), |i| i + ch.len_utf8());
            if visible {
                report.text.push_str(&rest[..next]);
            }
            rest = &rest[next..];
        }
    }
    if let Some((_, _, raw)) = condition {
        report.unresolved_raw.push(raw);
    }
    report
}

pub fn apply_merge_vars(template: &str, recipient: &MassRecipient) -> String {
    render_template(template, recipient).text
}

pub fn lint_campaign(subject: &str, body: &str, recipients: &[MassRecipient]) -> MergeDiagnostics {
    let mut diag = MergeDiagnostics::default();
    let mut seen = HashSet::new();
    for (idx, r) in recipients.iter().enumerate().filter(|(_, r)| !r.excluded) {
        diag.detected_columns.extend(r.vars.keys().cloned());
        diag.detected_columns.insert("email".into());
        if !r.name.is_empty() {
            diag.detected_columns.insert("full_name".into());
        }
        if !valid_email(&r.email) {
            diag.invalid_lines.push(r.email.clone());
        }
        if !seen.insert(r.email.to_lowercase()) {
            diag.duplicate_emails.push(r.email.clone());
        }
        let (subject, body) = r.render(subject, body);
        for report in [subject, body] {
            diag.used_vars
                .extend(report.tokens.into_iter().map(|t| t.key));
            for raw in report.unresolved_raw {
                diag.unresolved_tokens.insert(raw.clone());
                diag.missing_by_recipient
                    .entry(idx)
                    .or_default()
                    .insert(raw);
            }
        }
    }
    diag
}

pub fn valid_email(email: &str) -> bool {
    let Some((local, host)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && local.len() <= 64
        && email.len() <= 254
        && !local.starts_with('.')
        && !local.ends_with('.')
        && !local.contains("..")
        && local
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".!#$%&'*+-/=?^_`{|}~".contains(c))
        && host.contains('.')
        && host.split('.').all(|part| {
            !part.is_empty()
                && part.len() <= 63
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

#[derive(Default, Debug)]
pub struct ParsedRecipients {
    pub recipients: Vec<MassRecipient>,
    pub diagnostics: MergeDiagnostics,
}

pub fn parse_recipients_detailed(raw: &str) -> ParsedRecipients {
    let mut parsed = ParsedRecipients::default();
    let diag = &mut parsed.diagnostics;
    let mut seen = HashSet::new();
    let mut header = Vec::new();
    let mut delimiter = None;
    let mut first = true;
    let mut rest = raw.trim_start_matches('\u{feff}');
    while !rest.is_empty() {
        // Record boundaries and delimiter detection ignore separators inside quoted cells.
        let mut quoted = false;
        let mut end = rest.len();
        let mut separators = Vec::new();
        for (i, ch) in rest.char_indices() {
            match ch {
                '"' => quoted = !quoted,
                '\n' | '\r' | ';' if !quoted => {
                    end = i;
                    break;
                }
                ',' | '|' | '\t' if !quoted => separators.push((i, ch)),
                _ => {}
            }
        }
        let row = &rest[..end];
        rest = rest.get(end + 1..).unwrap_or_default();
        if row.trim().is_empty() || row.trim_start().starts_with('#') {
            continue;
        }
        if quoted {
            diag.invalid_lines.push(row.into());
            continue;
        }
        let sep = delimiter.unwrap_or_else(|| {
            if separators.iter().any(|(_, c)| *c == '\t') {
                '\t'
            } else if separators.iter().any(|(_, c)| *c == '|') {
                '|'
            } else {
                ','
            }
        });
        let mut start = 0;
        let cells: Vec<_> = separators
            .into_iter()
            .filter_map(|(i, c)| (c == sep).then_some(i))
            .chain([row.len()])
            .map(|i| {
                let cell = row[start..i].trim();
                start = i + 1;
                cell.strip_prefix('"')
                    .and_then(|v| v.strip_suffix('"'))
                    .unwrap_or(cell)
                    .replace("\"\"", "\"")
            })
            .collect();
        if std::mem::take(&mut first) && !row.contains('@') {
            let columns: Vec<_> = cells.iter().map(|v| canonical(v)).collect();
            if columns.iter().any(|k| {
                matches!(
                    k.as_str(),
                    "email"
                        | "first_name"
                        | "last_name"
                        | "full_name"
                        | "company"
                        | "domain"
                        | "note"
                        | "role"
                        | "site"
                )
            }) {
                header = columns;
                delimiter = Some(sep);
                diag.detected_columns
                    .extend(header.iter().filter(|s| !s.is_empty()).cloned());
                continue;
            }
        }
        // A comma-only address list is also common when copying a To field.
        if header.is_empty() && cells.len() > 1 && cells.iter().all(|c| valid_email(c)) {
            for email in cells {
                if seen.insert(email.to_ascii_lowercase()) {
                    parsed.recipients.push(MassRecipient {
                        email,
                        ..Default::default()
                    });
                } else {
                    diag.duplicate_emails.push(email);
                }
            }
            continue;
        }
        let mut recipient = MassRecipient::default();
        let mut fields = ["full_name", "company", "note", "site"].into_iter();
        let email_idx = if header.is_empty() {
            cells.iter().position(|v| v.contains('@'))
        } else {
            header.iter().position(|k| k == "email")
        };
        let Some(address) = email_idx.and_then(|i| cells.get(i)) else {
            diag.invalid_lines.push(row.into());
            continue;
        };
        recipient.email = if let Some((name, email)) =
            address.strip_suffix('>').and_then(|v| v.rsplit_once('<'))
        {
            recipient.name = name.trim().trim_matches('"').to_owned();
            email.trim().to_owned()
        } else {
            address.trim().to_owned()
        };
        if !valid_email(&recipient.email)
            || (header.is_empty() && cells.iter().filter(|v| v.contains('@')).count() > 1)
        {
            diag.invalid_lines.push(row.into());
            continue;
        }
        if !seen.insert(recipient.email.to_ascii_lowercase()) {
            diag.duplicate_emails.push(recipient.email);
            continue;
        }
        for (idx, value) in cells.into_iter().enumerate() {
            if Some(idx) == email_idx {
                continue;
            }
            let key = if header.is_empty() {
                fields.next()
            } else {
                header.get(idx).map(String::as_str)
            };
            match key {
                Some("full_name") => recipient.name = value,
                Some(k) if !k.is_empty() => {
                    diag.detected_columns.insert(k.into());
                    recipient.vars.insert(k.into(), value);
                }
                _ => {}
            }
        }
        parsed.recipients.push(recipient);
    }
    parsed
}

pub fn parse_mass_recipients(raw: &str) -> Vec<MassRecipient> {
    parse_recipients_detailed(raw).recipients
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MassPacing {
    Instant,
    #[default]
    Gentle,
    Careful,
}

impl MassPacing {
    pub fn delay(self) -> Duration {
        let min = match self {
            Self::Instant => return Duration::ZERO,
            Self::Gentle => 2000,
            Self::Careful => 5000,
        };
        let jitter = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos() as u64;
        Duration::from_millis(min + jitter % (min + 1))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecipientSendState {
    Queued,
    Sending {
        request_id: u64,
    },
    Sent,
    Failed(String),
    Skipped,
    /// Handed to durable outbox or delivery ambiguous. Neither is safe to retry.
    Outbox,
    Unconfirmed(String),
}

#[derive(Serialize, Deserialize)]
pub struct MassCampaignRun {
    pub nonce: String,
    pub started_at: i64,
    pub sender: String,
    pub id: u64,
    pub account_id: u32,
    pub draft: ComposeDraft,
    pub signature: Option<EmailSignature>,
    pub statuses: Vec<RecipientSendState>,
    pub paused: bool,
    pub cancelled: bool,
    #[serde(skip)]
    pub next_idx: usize,
}

impl MassCampaignRun {
    // Stable across restarts and explicit retries, including before any row is sent.
    pub fn message_id(&self, idx: usize) -> String {
        let host = self
            .sender
            .rsplit_once('@')
            .map_or("localhost", |(_, host)| host);
        format!("megamail-campaign-{}-{idx}@{host}", self.nonce)
    }

    pub fn pending(&self) -> bool {
        self.statuses.iter().any(|s| {
            matches!(
                s,
                RecipientSendState::Queued | RecipientSendState::Sending { .. }
            )
        })
    }
    pub fn count(&self, predicate: impl Fn(&RecipientSendState) -> bool) -> usize {
        self.statuses.iter().filter(|s| predicate(s)).count()
    }
    pub fn summary(&self) -> String {
        use RecipientSendState::*;
        let total = self.count(|s| !matches!(s, Skipped));
        let sent = self.count(|s| matches!(s, Sent));
        let failed = self.count(|s| matches!(s, Failed(_)));
        let outbox = self.count(|s| matches!(s, Outbox));
        let unknown = self.count(|s| matches!(s, Unconfirmed(_)));
        let mut summary = format!("Campaign: {sent}/{total} sent ({failed} failed)");
        if outbox > 0 {
            summary += &format!(" · {outbox} in Outbox");
        }
        if unknown > 0 {
            summary += &format!(" · {unknown} unconfirmed");
        }
        if self.cancelled {
            summary += " · Cancelled";
        } else if self.paused {
            summary += " · Paused";
        }
        summary
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_rows_aliases_and_single_pass_values() {
        let mut r: MassRecipient = serde_json::from_str(
            r#"{"name":"Dr. Ada de Silva","email":"ada@news.matari-audio.com"}"#,
        )
        .unwrap();
        assert!(serde_json::to_value(&r).unwrap().get("vars").is_none());
        assert_eq!(
            apply_merge_vars(
                "{{name}} · {fname} · {lastname} · {{email}} · {org} · {url}",
                &r
            ),
            "Dr. Ada de Silva · Ada · de Silva · ada@news.matari-audio.com · Matari Audio · https://matari-audio.com"
        );
        r.vars.insert("first_name".into(), "Jo".into());
        r.vars.insert("plugin".into(), "{fname}".into());
        let report = render_template("{first-name:upper} {plugin} {domain} {site}", &r);
        assert_eq!(
            report.text,
            "JO {fname} matari-audio.com https://matari-audio.com"
        );
        assert_eq!(report.tokens[0].source, VarSource::Explicit);
        assert_eq!(report.tokens[2].source, VarSource::Derived);
    }

    #[test]
    fn role_inboxes_freemail_and_fallbacks() {
        for local in [
            "info",
            "HELLO",
            "support",
            "sales",
            "contact",
            "team",
            "admin",
            "hi",
            "press",
            "billing",
            "noreply",
            "editor",
            "editors",
            "news",
            "redaktion",
            "123",
            "j0e",
        ] {
            let r = MassRecipient {
                email: format!("{local}+tag@gmail.com"),
                ..Default::default()
            };
            let report = render_template("Hi {first-name | there}, {company}{site}", &r);
            assert_eq!(report.text, "Hi there, ");
            assert_eq!(report.tokens[0].source, VarSource::Fallback);
            assert_eq!(report.tokens[1].source, VarSource::Missing);
            assert_eq!(report.unresolved_raw, ["{company}", "{site}"]);
        }
        assert_eq!(
            parse_mass_recipients("jANE_doe@org.com")[0].first_name(),
            "Jane"
        );
    }

    #[test]
    fn conditionals_whitespace_escapes_and_literal_code() {
        let mut r = parse_mass_recipients("hi@gmail.com").remove(0);
        let tpl = "Hi {?company}from {company}{/company} there\n  {?role}{missing}{/role} \nEnd.";
        assert_eq!(apply_merge_vars(tpl, &r), "Hi there\nEnd.");
        assert!(render_template(tpl, &r).unresolved_raw.is_empty());
        r.vars.insert("company".into(), "  HELLO world  ".into());
        assert_eq!(
            apply_merge_vars(
                "{?org}{company:title}{/org} · {company:lower} · {company:trim}",
                &r
            ),
            "Hello World · hello world · HELLO world"
        );
        let css = r#"<style>.a{color:red} .b { width: 4px; }</style>{"a": 1}"#;
        assert_eq!(apply_merge_vars(css, &r), css);
        assert_eq!(
            apply_merge_vars(r"é \{first-name\} 🚀", &r),
            "é {first-name} 🚀"
        );
        assert_eq!(apply_merge_vars("{foo\nbar}", &r), "{foo\nbar}");
    }

    #[test]
    fn spreadsheet_csv_pipe_and_unlabelled_rows() {
        let rows = parse_recipients_detailed(
            "Email Address\tFirst\tLname\tOrganization\tmy-col\tPosition\nada@ok.org\tAda\tLovelace\tOne, Two\tKIK\tLead",
        );
        assert_eq!(
            apply_merge_vars(
                "{fullname} @ {company_name}: {my col} ({title})",
                &rows.recipients[0]
            ),
            "Ada Lovelace @ One, Two: KIK (Lead)"
        );
        let csv = parse_recipients_detailed(
            "name,email,note\r\n\"Doe, Jane\",j@ok.org,\"a \"\"quote\"\"\nand more\"",
        );
        assert_eq!(csv.recipients[0].name, "Doe, Jane");
        assert_eq!(csv.recipients[0].vars["note"], "a \"quote\"\nand more");
        let rows = parse_mass_recipients("mail|name|plugin\nuser@ok.org|A B|Bass");
        assert_eq!(rows[0].vars["plugin"], "Bass");
        let rows = parse_mass_recipients(
            "Jane,j@ok.org,Test Inc,hello,https://ok.org\nB <b@ok.org>; c@ok.org",
        );
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].vars["site"], "https://ok.org");
        assert_eq!(rows[1].name, "B");
        assert_eq!(parse_mass_recipients("a@ok.org, b@ok.org").len(), 2);
        let quoted = parse_mass_recipients("\"Doe, Jane\" <jane@ok.org>; \"A; B\" <ab@ok.org>");
        assert_eq!(quoted[0].name, "Doe, Jane");
        assert_eq!(quoted[1].name, "A; B");
    }

    #[test]
    fn diagnostics_follow_overrides_and_exclusions() {
        let mut result = parse_recipients_detailed(
            "a@ok.org;A@OK.ORG;bad@local;b@ok.org;bad..dot@test.io;c@ok.org",
        );
        assert_eq!(result.diagnostics.duplicate_emails, ["A@OK.ORG"]);
        assert_eq!(
            result.diagnostics.invalid_lines,
            ["bad@local", "bad..dot@test.io"]
        );
        result.recipients[0].body_override = Some("{plugin}".into());
        result.recipients[0].subject_override = Some("VIP".into());
        result.recipients[2].excluded = true;
        let diag = lint_campaign("{role}", "{missing|ok}", &result.recipients);
        assert_eq!(diag.missing_by_recipient.len(), 2);
        assert!(diag.missing_by_recipient[&0].contains("{plugin}"));
        assert!(diag.missing_by_recipient[&1].contains("{role}"));
        assert_eq!(diag.unresolved_tokens.len(), 2);
    }
}
