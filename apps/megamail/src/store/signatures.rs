//! Reusable fancy email signatures & rich Markdown-to-HTML email composer serializer.
//!
//! Persists signatures in `~/.config/megamail/signatures.json` with per-account defaults,
//! tasteful email-client-safe inline CSS templates, and clean plain-text fallbacks.

use std::collections::HashMap;
use std::io::Read as _;
use std::path::Path;

use serde::{Deserialize, Serialize};

const FILE: &str = "signatures.json";
const SNIPPETS_FILE: &str = "snippets.json";
const MAX_BYTES: u64 = 2 * 1024 * 1024;

/// Paragraph alignment for composed HTML emails.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

impl TextAlign {
    pub const ALL: [TextAlign; 4] = [
        TextAlign::Left,
        TextAlign::Center,
        TextAlign::Right,
        TextAlign::Justify,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TextAlign::Left => "Left",
            TextAlign::Center => "Center",
            TextAlign::Right => "Right",
            TextAlign::Justify => "Justify",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            TextAlign::Left => "L",
            TextAlign::Center => "C",
            TextAlign::Right => "R",
            TextAlign::Justify => "J",
        }
    }

    pub fn css(self) -> &'static str {
        match self {
            TextAlign::Left => "left",
            TextAlign::Center => "center",
            TextAlign::Right => "right",
            TextAlign::Justify => "justify",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "center" | "centre" => TextAlign::Center,
            "right" => TextAlign::Right,
            "justify" | "justified" => TextAlign::Justify,
            _ => TextAlign::Left,
        }
    }
}

/// Email-safe typography presets for composed HTML emails.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ComposeFont {
    #[default]
    Sans,
    Serif,
    Mono,
}

impl ComposeFont {
    pub fn label(self) -> &'static str {
        match self {
            ComposeFont::Sans => "Sans",
            ComposeFont::Serif => "Serif",
            ComposeFont::Mono => "Mono",
        }
    }

    pub fn css_family(self) -> &'static str {
        match self {
            ComposeFont::Sans => {
                "-apple-system,BlinkMacSystemFont,'Inter','Segoe UI',Roboto,Helvetica,Arial,sans-serif"
            }
            ComposeFont::Serif => "Georgia,'Iowan Old Style','Times New Roman',serif",
            ComposeFont::Mono => "'JetBrains Mono','SFMono-Regular',Menlo,Consolas,monospace",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "serif" => ComposeFont::Serif,
            "mono" | "monospace" => ComposeFont::Mono,
            _ => ComposeFont::Sans,
        }
    }
}

/// Typography, alignment, and color options for rich HTML email serialization.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RichComposeOptions {
    pub align: TextAlign,
    pub font: ComposeFont,
    pub font_size_px: u16,
    pub text_color_hex: Option<String>,
}

impl Default for RichComposeOptions {
    fn default() -> Self {
        Self {
            align: TextAlign::Left,
            font: ComposeFont::Sans,
            font_size_px: 15,
            text_color_hex: None,
        }
    }
}

pub use super::mass_mail::{MassRecipient, apply_merge_vars, parse_mass_recipients};

/// Reusable email body template / quick reply snippet (Superhuman + Spark style).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuickSnippet {
    pub id: String,
    pub name: String,
    pub subject: String,
    pub body: String,
    pub align: TextAlign,
    pub font: ComposeFont,
    pub font_size_px: u16,
    pub text_color_hex: Option<String>,
}

impl Default for QuickSnippet {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            subject: String::new(),
            body: String::new(),
            align: TextAlign::Left,
            font: ComposeFont::Sans,
            font_size_px: 15,
            text_color_hex: None,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SnippetStore {
    pub snippets: Vec<QuickSnippet>,
    /// Optional per-account default reusable body template pre-filled on every new Compose.
    pub default_for_account: HashMap<String, String>,
}

impl SnippetStore {
    pub fn load_or_seed() -> Self {
        let path = megamail_core::config::config_base()
            .unwrap_or_else(|| std::env::temp_dir().join("megamail"))
            .join(SNIPPETS_FILE);
        if let Ok(file) = std::fs::File::open(&path) {
            let mut raw = String::new();
            if file.take(MAX_BYTES).read_to_string(&mut raw).is_ok()
                && let Ok(parsed) = serde_json::from_str::<Self>(&raw)
            {
                return parsed;
            }
        }
        Self {
            snippets: vec![
                QuickSnippet {
                    id: "snip-followup".into(),
                    name: "Quick Follow-Up".into(),
                    subject: "Following up".into(),
                    body: "Hi {{first_name}},\n\nJust floating this back to the top of your inbox — let me know if you had a chance to take a look.\n\nBest,".into(),
                    ..QuickSnippet::default()
                },
                QuickSnippet {
                    id: "snip-call".into(),
                    name: "Schedule Call".into(),
                    subject: "Quick 15-min chat?".into(),
                    body: "Hi {{first_name}},\n\nWould love to jump on a quick 15-minute call this week to align on next steps. What times work best for you?\n\nBest,".into(),
                    ..QuickSnippet::default()
                },
                QuickSnippet {
                    id: "snip-cta".into(),
                    name: "Announcement + CTA".into(),
                    subject: "New update".into(),
                    body: "Hi {{first_name}},\n\n## Exciting News\n\nWe just shipped our latest update and wanted you to be the first to check it out.\n\n:::center\n[btn: View Update](https://example.com)\n:::\n\nLet me know what you think!".into(),
                    ..QuickSnippet::default()
                },
                QuickSnippet {
                    id: "snip-support".into(),
                    name: "Support Ack".into(),
                    subject: "Re: Support Request".into(),
                    body: "Hi {{first_name}},\n\nThanks for reaching out! We've received your message and are looking into it now — we'll get back to you shortly.\n\nBest,".into(),
                    ..QuickSnippet::default()
                },
            ],
            default_for_account: HashMap::new(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = megamail_core::config::config_base()
            .ok_or_else(|| "Template config directory unavailable.".to_owned())?;
        self.save_to(&dir.join(SNIPPETS_FILE))
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Could not encode templates: {e}"))?;
        if json.len() as u64 > MAX_BYTES {
            return Err("Template library exceeds 2 MiB.".into());
        }
        megamail_core::config::write_private_file(path, &json)
            .map_err(|e| format!("Could not save templates: {e}"))
    }

    pub fn get(&self, id: &str) -> Option<&QuickSnippet> {
        self.snippets.iter().find(|s| s.id == id)
    }

    pub fn default_for(&self, account_id: &str) -> Option<&QuickSnippet> {
        let id = self.default_for_account.get(account_id)?;
        if id.is_empty() {
            return None;
        }
        self.get(id)
    }

    pub fn upsert(&mut self, snippet: QuickSnippet) {
        if let Some(existing) = self.snippets.iter_mut().find(|s| s.id == snippet.id) {
            *existing = snippet;
        } else {
            self.snippets.push(snippet);
        }
    }

    pub fn delete(&mut self, id: &str) {
        self.snippets.retain(|s| s.id != id);
        self.default_for_account.retain(|_, v| v != id);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SignatureStyle {
    Minimal,
    #[default]
    AccentBar,
    ExecutiveCard,
    CustomHtml,
}

impl SignatureStyle {
    pub const ALL: [SignatureStyle; 4] = [
        SignatureStyle::Minimal,
        SignatureStyle::AccentBar,
        SignatureStyle::ExecutiveCard,
        SignatureStyle::CustomHtml,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SignatureStyle::Minimal => "Minimal",
            SignatureStyle::AccentBar => "Accent Bar",
            SignatureStyle::ExecutiveCard => "Executive Card",
            SignatureStyle::CustomHtml => "Custom HTML",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmailSignature {
    pub id: String,
    pub name: String,
    pub style: SignatureStyle,
    pub full_name: String,
    pub role: String,
    pub company: String,
    pub website: String,
    pub tagline: String,
    pub accent_hex: String,
    /// Optional raw HTML/CSS footer used verbatim when `style == SignatureStyle::CustomHtml`.
    pub raw_html: String,
}

impl Default for EmailSignature {
    fn default() -> Self {
        Self {
            id: "sig-accent".into(),
            name: "Studio Accent".into(),
            style: SignatureStyle::AccentBar,
            full_name: String::new(),
            role: String::new(),
            company: String::new(),
            website: String::new(),
            tagline: String::new(),
            accent_hex: "#4F46E5".into(),
            raw_html: String::new(),
        }
    }
}

impl EmailSignature {
    /// Clean email-client-safe inline-CSS HTML signature block.
    pub fn to_html(&self) -> String {
        let name = escape_html(self.full_name.trim());
        let role = escape_html(self.role.trim());
        let company = escape_html(self.company.trim());
        let website = self.website.trim();
        let tagline = escape_html(self.tagline.trim());
        let accent = sanitize_hex(&self.accent_hex);

        let role_line = match (role.is_empty(), company.is_empty()) {
            (false, false) => format!("{role} · {company}"),
            (false, true) => role,
            (true, false) => company,
            (true, true) => String::new(),
        };

        let link_html = if !website.is_empty() {
            let href = if website.starts_with("https://") || website.starts_with("http://") {
                website.to_owned()
            } else {
                format!("https://{website}")
            };
            let display = website
                .trim_start_matches("https://")
                .trim_start_matches("http://")
                .trim_end_matches('/');
            format!(
                "<div style=\"margin-top:4px;\"><a href=\"{}\" style=\"color:{accent};text-decoration:none;font-weight:500;\">{}</a></div>",
                escape_html(&href),
                escape_html(display),
            )
        } else {
            String::new()
        };

        let tagline_html = if !tagline.is_empty() {
            format!(
                "<div style=\"margin-top:6px;font-size:12px;color:#71717A;font-style:italic;\">{tagline}</div>"
            )
        } else {
            String::new()
        };

        let role_html = if !role_line.is_empty() {
            format!("<div style=\"font-size:13px;color:#52525B;margin-top:2px;\">{role_line}</div>")
        } else {
            String::new()
        };

        match self.style {
            SignatureStyle::CustomHtml if !self.raw_html.trim().is_empty() => {
                format!(
                    "<div style=\"margin-top:20px;\">{}</div>",
                    self.raw_html.trim()
                )
            }
            SignatureStyle::CustomHtml | SignatureStyle::Minimal => format!(
                "<div style=\"margin-top:20px;padding-top:12px;border-top:1px solid #E4E4E7;font-family:-apple-system,BlinkMacSystemFont,'Inter',sans-serif;font-size:13.5px;line-height:1.45;color:#18181B;\">\
                 <div style=\"font-weight:600;\">{name}</div>\
                 {role_html}{link_html}{tagline_html}\
                 </div>"
            ),
            SignatureStyle::AccentBar => format!(
                "<div style=\"margin-top:20px;padding:6px 0 6px 14px;border-left:3px solid {accent};font-family:-apple-system,BlinkMacSystemFont,'Inter',sans-serif;font-size:13.5px;line-height:1.45;color:#18181B;\">\
                 <div style=\"font-weight:700;font-size:14.5px;color:#18181B;\">{name}</div>\
                 {role_html}{link_html}{tagline_html}\
                 </div>"
            ),
            SignatureStyle::ExecutiveCard => format!(
                "<div style=\"margin-top:20px;padding:14px 16px;background-color:#F8FAFC;border:1px solid #E2E8F0;border-left:4px solid {accent};border-radius:10px;font-family:-apple-system,BlinkMacSystemFont,'Inter',sans-serif;font-size:13.5px;line-height:1.45;color:#0F172A;\">\
                 <div style=\"font-weight:700;font-size:15px;color:#0F172A;\">{name}</div>\
                 {role_html}{link_html}{tagline_html}\
                 </div>"
            ),
        }
    }

    /// Clean plain-text signature fallback (`text/plain`).
    pub fn to_plain_text(&self) -> String {
        if self.style == SignatureStyle::CustomHtml
            && !self.raw_html.trim().is_empty()
            && self.full_name.trim().is_empty()
        {
            let plain = strip_html_tags(&self.raw_html);
            if !plain.is_empty() {
                return format!("--\n{plain}");
            }
        }
        let mut lines = vec!["--".to_owned()];
        if !self.full_name.trim().is_empty() {
            lines.push(self.full_name.trim().to_owned());
        }
        let role_line = match (self.role.trim().is_empty(), self.company.trim().is_empty()) {
            (false, false) => format!("{} · {}", self.role.trim(), self.company.trim()),
            (false, true) => self.role.trim().to_owned(),
            (true, false) => self.company.trim().to_owned(),
            (true, true) => String::new(),
        };
        if !role_line.is_empty() {
            lines.push(role_line);
        }
        if !self.website.trim().is_empty() {
            lines.push(self.website.trim().to_owned());
        }
        if !self.tagline.trim().is_empty() {
            lines.push(self.tagline.trim().to_owned());
        }
        lines.join("\n")
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SignatureStore {
    pub signatures: Vec<EmailSignature>,
    pub default_for_account: HashMap<String, String>,
}

impl SignatureStore {
    pub fn load_or_seed(primary_name: &str, primary_domain: &str) -> Self {
        let loaded = megamail_core::config::config_base()
            .map(|dir| Self::load_from(&dir.join(FILE)))
            .unwrap_or_default();
        if !loaded.signatures.is_empty() {
            return loaded;
        }
        Self::seeded(primary_name, primary_domain)
    }

    pub fn seeded(primary_name: &str, primary_domain: &str) -> Self {
        let display_name = if primary_name.trim().is_empty() {
            "Daniel".to_owned()
        } else {
            primary_name.trim().to_owned()
        };
        let site = if primary_domain.is_empty()
            || matches!(
                primary_domain,
                "gmail.com" | "outlook.com" | "icloud.com" | "yahoo.com" | "proton.me"
            ) {
            String::new()
        } else {
            primary_domain.to_owned()
        };

        Self {
            signatures: vec![
                EmailSignature {
                    id: "sig-accent".into(),
                    name: "Studio Executive".into(),
                    style: SignatureStyle::AccentBar,
                    full_name: display_name.clone(),
                    role: "Founder".into(),
                    company: String::new(),
                    website: site.clone(),
                    tagline: String::new(),
                    accent_hex: "#4F46E5".into(),
                    raw_html: String::new(),
                },
                EmailSignature {
                    id: "sig-executive".into(),
                    name: "Executive Card".into(),
                    style: SignatureStyle::ExecutiveCard,
                    full_name: display_name.clone(),
                    role: "Creative Director".into(),
                    company: String::new(),
                    website: site.clone(),
                    tagline: String::new(),
                    accent_hex: "#1473E6".into(),
                    raw_html: String::new(),
                },
                EmailSignature {
                    id: "sig-minimal".into(),
                    name: "Clean Minimal".into(),
                    style: SignatureStyle::Minimal,
                    full_name: display_name,
                    role: String::new(),
                    company: String::new(),
                    website: site,
                    tagline: String::new(),
                    accent_hex: "#0F766E".into(),
                    raw_html: String::new(),
                },
            ],
            default_for_account: HashMap::new(),
        }
    }

    pub fn load_from(path: &Path) -> Self {
        let mut bytes = Vec::new();
        let ok = std::fs::File::open(path)
            .and_then(|f| f.take(MAX_BYTES).read_to_end(&mut bytes))
            .is_ok();
        if !ok {
            return Self::default();
        }
        serde_json::from_slice(&bytes).unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = megamail_core::config::config_base()
            .ok_or_else(|| "Signature config directory unavailable.".to_owned())?;
        self.save_to(&dir.join(FILE))
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Could not encode signatures: {e}"))?;
        megamail_core::config::write_private_file(path, &json)
            .map_err(|e| format!("Could not save signatures: {e}"))
    }

    pub fn get(&self, id: &str) -> Option<&EmailSignature> {
        self.signatures.iter().find(|s| s.id == id)
    }

    pub fn default_for(&self, account_id: &str) -> Option<&EmailSignature> {
        if let Some(id) = self.default_for_account.get(account_id) {
            if id.is_empty() {
                return None;
            }
            if let Some(sig) = self.get(id) {
                return Some(sig);
            }
        }
        self.signatures.first()
    }

    pub fn upsert(&mut self, sig: EmailSignature) {
        if let Some(existing) = self.signatures.iter_mut().find(|s| s.id == sig.id) {
            *existing = sig;
        } else {
            self.signatures.push(sig);
        }
    }

    pub fn delete(&mut self, id: &str) {
        self.signatures.retain(|s| s.id != id);
        self.default_for_account.retain(|_, v| v != id);
    }
}

/// Convert composer body + typography/alignment/color options + optional fancy signature
/// into email-client-safe inline-CSS HTML.
///
/// Supports:
/// - Full custom HTML/CSS documents/tables (passed through verbatim when body starts with
///   `<!doctype`, `<html`, `<table`, `<div`, or `<style`)
/// - Markdown headings, bold/italic/underline/strike/code, links, bullets, numbered lists,
///   blockquotes, dividers (`---`), images (`![alt](url)`), and CTA buttons (`[btn: Label](url)`)
/// - Per-section CSS alignment & styled cards via `:::center`, `:::right`, `:::left`,
///   `:::justify`, `:::card`, closed by `:::`
pub fn compose_rich_to_html(
    body: &str,
    opts: &RichComposeOptions,
    signature: Option<&EmailSignature>,
) -> String {
    let (body, quote) = super::reply::split_quote(body);
    let mut tail = signature.map(EmailSignature::to_html).unwrap_or_default();
    if let Some(quote) = quote {
        tail.push_str(
            r#"<blockquote style="margin:16px 0;padding-left:12px;border-left:2px solid #9ca3af">"#,
        );
        for (i, line) in quote.lines().enumerate() {
            if i > 0 {
                tail.push_str("<br>");
            }
            tail.push_str(&escape_html(line.strip_prefix("> ").unwrap_or(line)));
        }
        tail.push_str("</blockquote>");
    }
    let trimmed_body = body.trim();
    let lower_start = trimmed_body
        .get(..16)
        .unwrap_or(trimmed_body)
        .to_ascii_lowercase();
    let is_raw_html_doc = lower_start.starts_with("<!doctype")
        || lower_start.starts_with("<html")
        || lower_start.starts_with("<table")
        || lower_start.starts_with("<div")
        || lower_start.starts_with("<style");
    if is_raw_html_doc {
        let mut out = String::with_capacity(trimmed_body.len() + 512);
        out.push_str(trimmed_body);
        if !tail.is_empty() {
            let lower = trimmed_body.to_ascii_lowercase();
            let pos = lower
                .rfind("</body>")
                .or_else(|| lower.rfind("</html>"))
                .unwrap_or(out.len());
            out.insert_str(pos, &tail);
        }
        return out;
    }

    let base_align_css = opts.align.css();
    let font_css = opts.font.css_family();
    let size_px = opts.font_size_px.clamp(11, 24);
    let ink = opts
        .text_color_hex
        .as_deref()
        .map(sanitize_hex)
        .unwrap_or_else(|| "#18181B".to_owned());

    let mut html = String::with_capacity(body.len() + 768);
    html.push_str(&format!(
        "<div style=\"font-family:{font_css};font-size:{size_px}px;line-height:1.65;color:{ink};text-align:{base_align_css};\">"
    ));

    let mut in_ul = false;
    let mut in_ol = false;
    let mut in_quote = false;
    let mut block_align: Option<&'static str> = None;
    let mut in_card = false;
    let mut para_buf: Vec<String> = Vec::new();

    let close_lists = |html: &mut String, in_ul: &mut bool, in_ol: &mut bool| {
        if *in_ul {
            html.push_str("</ul>");
            *in_ul = false;
        }
        if *in_ol {
            html.push_str("</ol>");
            *in_ol = false;
        }
    };

    let flush_para = |buf: &mut Vec<String>, out: &mut String, cur_align: &str| {
        if !buf.is_empty() {
            out.push_str(&format!(
                "<p style=\"margin:0 0 10px 0;text-align:{cur_align};\">"
            ));
            out.push_str(&buf.join("<br>"));
            out.push_str("</p>");
            buf.clear();
        }
    };

    for raw in body.lines() {
        let trimmed = raw.trim();
        let align_css = block_align.unwrap_or(base_align_css);

        // Per-block alignment / styled callout card directives (`:::center`, `:::right`, `:::card`, `:::`)
        if trimmed == ":::" {
            flush_para(&mut para_buf, &mut html, align_css);
            close_lists(&mut html, &mut in_ul, &mut in_ol);
            if in_quote {
                html.push_str("</blockquote>");
                in_quote = false;
            }
            if in_card {
                html.push_str("</div>");
                in_card = false;
            }
            if block_align.take().is_some() {
                html.push_str("</div>");
            }
            continue;
        }
        if let Some(dir) = trimmed.strip_prefix(":::") {
            let dir_l = dir.trim().to_ascii_lowercase();
            if matches!(
                dir_l.as_str(),
                "center" | "right" | "left" | "justify" | "card"
            ) {
                flush_para(&mut para_buf, &mut html, align_css);
                close_lists(&mut html, &mut in_ul, &mut in_ol);
                if in_quote {
                    html.push_str("</blockquote>");
                    in_quote = false;
                }
                if dir_l == "card" {
                    if in_card {
                        html.push_str("</div>");
                    }
                    let accent = signature
                        .map(|s| sanitize_hex(&s.accent_hex))
                        .unwrap_or_else(|| "#4F46E5".to_owned());
                    html.push_str(&format!(
                        "<div style=\"margin:14px 0;padding:16px 20px;border-radius:0px;background-color:#F8FAFC;border:1px solid #E2E8F0;border-left:4px solid {accent};text-align:{align_css};\">"
                    ));
                    in_card = true;
                } else {
                    if block_align.is_some() {
                        html.push_str("</div>");
                    }
                    let css = match dir_l.as_str() {
                        "center" => "center",
                        "right" => "right",
                        "justify" => "justify",
                        _ => "left",
                    };
                    html.push_str(&format!("<div style=\"text-align:{css};\">"));
                    block_align = Some(css);
                }
                continue;
            }
        }

        if trimmed.is_empty() {
            flush_para(&mut para_buf, &mut html, align_css);
            close_lists(&mut html, &mut in_ul, &mut in_ol);
            if in_quote {
                html.push_str("</blockquote>");
                in_quote = false;
            }
            continue;
        }
        if trimmed == "---" || trimmed == "***" {
            flush_para(&mut para_buf, &mut html, align_css);
            close_lists(&mut html, &mut in_ul, &mut in_ol);
            if in_quote {
                html.push_str("</blockquote>");
                in_quote = false;
            }
            html.push_str("<hr style=\"border:0;border-top:1px solid #E4E4E7;margin:14px 0;\">");
            continue;
        }
        // Inline raw HTML line passthrough inside Markdown bodies
        if is_inline_html_line(trimmed) {
            flush_para(&mut para_buf, &mut html, align_css);
            close_lists(&mut html, &mut in_ul, &mut in_ol);
            if in_quote {
                html.push_str("</blockquote>");
                in_quote = false;
            }
            html.push_str(trimmed);
            continue;
        }
        if let Some((btn_label, btn_url)) = parse_cta_button_line(trimmed) {
            flush_para(&mut para_buf, &mut html, align_css);
            close_lists(&mut html, &mut in_ul, &mut in_ol);
            let accent = signature
                .map(|s| sanitize_hex(&s.accent_hex))
                .unwrap_or_else(|| "#4F46E5".to_owned());
            html.push_str(&format!(
                "<div style=\"margin:14px 0;text-align:{align_css};\">\
                 <a href=\"{btn_url}\" style=\"display:inline-block;padding:10px 20px;border-radius:0px;background-color:{accent};color:#FFFFFF;font-weight:600;text-decoration:none;\">{btn_label}</a>\
                 </div>"
            ));
            continue;
        }
        if let Some((img_alt, img_src)) = parse_md_image_line(trimmed) {
            flush_para(&mut para_buf, &mut html, align_css);
            close_lists(&mut html, &mut in_ul, &mut in_ol);
            html.push_str(&format!(
                "<div style=\"margin:12px 0;text-align:{align_css};\">\
                 <img src=\"{img_src}\" alt=\"{img_alt}\" style=\"max-width:100%;height:auto;border-radius:8px;\">\
                 </div>"
            ));
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("### ") {
            flush_para(&mut para_buf, &mut html, align_css);
            close_lists(&mut html, &mut in_ul, &mut in_ol);
            html.push_str(&format!(
                "<h4 style=\"margin:12px 0 4px 0;font-size:15px;font-weight:700;text-align:{align_css};\">{}</h4>",
                render_inline_md(rest)
            ));
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("## ") {
            flush_para(&mut para_buf, &mut html, align_css);
            close_lists(&mut html, &mut in_ul, &mut in_ol);
            html.push_str(&format!(
                "<h3 style=\"margin:14px 0 6px 0;font-size:17px;font-weight:700;text-align:{align_css};\">{}</h3>",
                render_inline_md(rest)
            ));
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("# ") {
            flush_para(&mut para_buf, &mut html, align_css);
            close_lists(&mut html, &mut in_ul, &mut in_ol);
            html.push_str(&format!(
                "<h2 style=\"margin:14px 0 8px 0;font-size:20px;font-weight:700;text-align:{align_css};\">{}</h2>",
                render_inline_md(rest)
            ));
            continue;
        }
        if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            flush_para(&mut para_buf, &mut html, align_css);
            if in_ol {
                html.push_str("</ol>");
                in_ol = false;
            }
            if in_quote {
                html.push_str("</blockquote>");
                in_quote = false;
            }
            if !in_ul {
                html.push_str(
                    "<ul style=\"margin:0 0 10px 0;padding-left:22px;text-align:left;\">",
                );
                in_ul = true;
            }
            html.push_str(&format!("<li>{}</li>", render_inline_md(rest)));
            continue;
        }
        if let Some(rest) = strip_numbered_list_prefix(trimmed) {
            flush_para(&mut para_buf, &mut html, align_css);
            if in_ul {
                html.push_str("</ul>");
                in_ul = false;
            }
            if in_quote {
                html.push_str("</blockquote>");
                in_quote = false;
            }
            if !in_ol {
                html.push_str(
                    "<ol style=\"margin:0 0 10px 0;padding-left:22px;text-align:left;\">",
                );
                in_ol = true;
            }
            html.push_str(&format!("<li>{}</li>", render_inline_md(rest)));
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('>') {
            flush_para(&mut para_buf, &mut html, align_css);
            close_lists(&mut html, &mut in_ul, &mut in_ol);
            if !in_quote {
                html.push_str(
                    "<blockquote style=\"margin:8px 0;padding:6px 12px;border-left:3px solid #D4D4D8;color:#52525B;background:#FAFAFA;\">",
                );
                in_quote = true;
            } else {
                html.push_str("<br>");
            }
            html.push_str(&render_inline_md(rest.trim_start()));
            continue;
        }

        close_lists(&mut html, &mut in_ul, &mut in_ol);
        if in_quote {
            html.push_str("</blockquote>");
            in_quote = false;
        }
        para_buf.push(render_inline_md(raw));
    }

    let final_align = block_align.unwrap_or(base_align_css);
    flush_para(&mut para_buf, &mut html, final_align);
    close_lists(&mut html, &mut in_ul, &mut in_ol);
    if in_quote {
        html.push_str("</blockquote>");
    }
    if in_card {
        html.push_str("</div>");
    }
    if block_align.is_some() {
        html.push_str("</div>");
    }

    html.push_str(&tail);
    html.push_str("</div>");
    html
}

fn is_inline_html_line(trimmed: &str) -> bool {
    if !trimmed.starts_with('<') || !trimmed.ends_with('>') {
        return false;
    }
    let low = trimmed.get(..12).unwrap_or(trimmed).to_ascii_lowercase();
    [
        "<div", "</div", "<table", "</table", "<tr", "</tr", "<td", "</td", "<p ", "</p>", "<hr",
        "<img", "<span", "<center", "</center", "<br", "<style", "</style",
    ]
    .iter()
    .any(|p| low.starts_with(p))
}

fn strip_html_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() / 2);
    let mut in_tag = false;
    let mut last_space = true;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                if !last_space {
                    out.push(' ');
                    last_space = true;
                }
            }
            _ if in_tag => {}
            c if c.is_whitespace() => {
                if !last_space {
                    out.push(' ');
                    last_space = true;
                }
            }
            c => {
                out.push(c);
                last_space = false;
            }
        }
    }
    out.trim().to_owned()
}

fn parse_cta_button_line(trimmed: &str) -> Option<(String, String)> {
    let rest = trimmed.strip_prefix("[btn:")?;
    let (label, after) = rest.split_once("](")?;
    let url = after.strip_suffix(')')?.trim();
    if !(url.starts_with("https://") || url.starts_with("http://") || url.starts_with("mailto:")) {
        return None;
    }
    Some((escape_html(label.trim()), escape_html(url)))
}

fn parse_md_image_line(trimmed: &str) -> Option<(String, String)> {
    let rest = trimmed.strip_prefix("![")?;
    let (alt, after) = rest.split_once("](")?;
    let src = after.strip_suffix(')')?.trim();
    if !(src.starts_with("https://")
        || src.starts_with("http://")
        || src.starts_with("data:image/"))
    {
        return None;
    }
    Some((escape_html(alt.trim()), escape_html(src)))
}

fn strip_numbered_list_prefix(trimmed: &str) -> Option<&str> {
    let dot = trimmed.find(". ")?;
    if dot == 0 || dot > 3 {
        return None;
    }
    if trimmed[..dot].bytes().all(|b| b.is_ascii_digit()) {
        Some(&trimmed[dot + 2..])
    } else {
        None
    }
}

/// Compose final `text/plain` body appending plain signature when present.
pub fn compose_body_to_plain(body: &str, signature: Option<&EmailSignature>) -> String {
    let (text, quote) = super::reply::split_quote(body);
    let signature = signature.map(EmailSignature::to_plain_text);
    [Some(text.trim_end()), signature.as_deref(), quote]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn render_inline_md(raw: &str) -> String {
    let escaped = escape_html(raw);
    let with_links = replace_md_links(&escaped);
    let with_code = replace_delimited(
        &with_links,
        "`",
        "<code style=\"padding:1px 4px;border-radius:4px;background-color:#F4F4F5;font-family:monospace;font-size:13px;\">",
        "</code>",
    );
    let with_bold = replace_delimited(&with_code, "**", "<strong>", "</strong>");
    let with_underline = replace_delimited(&with_bold, "__", "<u>", "</u>");
    let with_strike = replace_delimited(&with_underline, "~~", "<s>", "</s>");
    replace_delimited(&with_strike, "*", "<em>", "</em>")
}

fn replace_md_links(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(lb) = rest.find('[') {
        out.push_str(&rest[..lb]);
        let after_lb = &rest[lb + 1..];
        if let Some(rb) = after_lb.find("](") {
            let label = &after_lb[..rb];
            let after_url = &after_lb[rb + 2..];
            if let Some(rp) = after_url.find(')') {
                let url = after_url[..rp].trim();
                if url.starts_with("https://")
                    || url.starts_with("http://")
                    || url.starts_with("mailto:")
                {
                    out.push_str(&format!(
                        "<a href=\"{url}\" style=\"color:#1473E6;text-decoration:underline;\">{label}</a>"
                    ));
                    rest = &after_url[rp + 1..];
                    continue;
                }
            }
        }
        out.push('[');
        rest = after_lb;
    }
    out.push_str(rest);
    out
}

fn replace_delimited(s: &str, delim: &str, open: &str, close: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find(delim) {
        out.push_str(&rest[..start]);
        let after_start = &rest[start + delim.len()..];
        if let Some(end) = after_start.find(delim) {
            if end > 0 {
                out.push_str(open);
                out.push_str(&after_start[..end]);
                out.push_str(close);
                rest = &after_start[end + delim.len()..];
                continue;
            }
        }
        out.push_str(delim);
        rest = after_start;
    }
    out.push_str(rest);
    out
}

fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

fn sanitize_hex(raw: &str) -> String {
    let t = raw.trim();
    if t.starts_with('#')
        && (t.len() == 4 || t.len() == 7)
        && t[1..].chars().all(|c| c.is_ascii_hexdigit())
    {
        t.to_owned()
    } else {
        "#4F46E5".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_html_and_markdown_compose() {
        let sig = EmailSignature {
            id: "s1".into(),
            name: "Studio".into(),
            style: SignatureStyle::ExecutiveCard,
            full_name: "Daniel".into(),
            role: "Founder".into(),
            company: "Matari Audio".into(),
            website: "matari-audio.com".into(),
            tagline: "Crafted with precision".into(),
            accent_hex: "#4F46E5".into(),
            raw_html: String::new(),
        };
        let html = compose_rich_to_html(
            "## Quick Update\n\nHere is **bold**, *italic*, `code`, and [Matari](https://matari-audio.com).\n\n- Item one\n- Item two",
            &RichComposeOptions::default(),
            Some(&sig),
        );
        assert!(html.contains("<strong>bold</strong>"));
        assert!(html.contains("<em>italic</em>"));
        assert!(html.contains("Matari Audio"));
        assert!(html.contains("border-left:4px solid #4F46E5"));
        assert!(html.contains("https://matari-audio.com"));

        let plain = compose_body_to_plain("Hello world", Some(&sig));
        assert!(plain.contains("Hello world"));
        assert!(plain.contains("Founder · Matari Audio"));
    }

    #[test]
    fn rich_compose_alignments_cta_and_mail_merge() {
        let opts = RichComposeOptions {
            align: TextAlign::Center,
            font: ComposeFont::Serif,
            font_size_px: 17,
            text_color_hex: None,
        };
        let body = "Hi {{first_name}},\n\n__Underlined__ and [btn: Book Call](https://example.com/call)\n\n1. First\n2. Second";
        let recipients = parse_mass_recipients(
            "Alice Chen <alice@studio.io>\nbob@label.com, Bob\ninvalid-line\nalice@studio.io",
        );
        assert_eq!(recipients.len(), 2);
        assert_eq!(recipients[0].first_name(), "Alice");
        assert_eq!(recipients[1].first_name(), "Bob");

        let merged = apply_merge_vars(body, &recipients[0]);
        assert!(merged.contains("Hi Alice,"));

        let html = compose_rich_to_html(&merged, &opts, None);
        assert!(html.contains("text-align:center"));
        assert!(html.contains("Georgia"));
        assert!(html.contains("font-size:17px"));
        assert!(html.contains("<u>Underlined</u>"));
        assert!(html.contains("<ol "));
        assert!(html.contains("Book Call"));
        assert!(html.contains("https://example.com/call"));
    }

    #[test]
    fn custom_html_signature_aligned_blocks_and_reusable_body_defaults() {
        let custom_sig = EmailSignature {
            id: "sig-custom".into(),
            name: "Brand Footer".into(),
            style: SignatureStyle::CustomHtml,
            raw_html: r#"<table role="presentation"><tr><td><strong>Daniel</strong> · Matari Audio</td></tr></table>"#.into(),
            ..EmailSignature::default()
        };
        let html = compose_rich_to_html(
            "Intro line\n\n:::center\nCentered CTA\n:::\n\n:::card\n**Callout**\n:::",
            &RichComposeOptions::default(),
            Some(&custom_sig),
        );
        assert!(html.contains("text-align:center"));
        assert!(html.contains("border-left:4px solid"));
        assert!(html.contains("<table role=\"presentation\">"));
        assert!(custom_sig.to_plain_text().contains("Matari Audio"));

        // Raw HTML body passthrough preserves full custom table templates
        let raw_doc = compose_rich_to_html(
            "<table style=\"background:#0D0710\"><tr><td>Launch</td></tr></table>",
            &RichComposeOptions::default(),
            Some(&custom_sig),
        );
        assert!(raw_doc.starts_with("<table style=\"background:#0D0710\">"));
        assert!(raw_doc.contains("Matari Audio"));

        // Per-account default reusable body template lookup
        let mut snippets = SnippetStore::default();
        snippets.upsert(QuickSnippet {
            id: "tpl-1".into(),
            name: "Standard Outreach".into(),
            subject: "Quick note".into(),
            body: "Hi {{first_name}},".into(),
            align: TextAlign::Center,
            ..QuickSnippet::default()
        });
        snippets
            .default_for_account
            .insert("12".into(), "tpl-1".into());
        assert_eq!(
            snippets.default_for("12").map(|s| s.name.as_str()),
            Some("Standard Outreach")
        );
        assert!(snippets.default_for("99").is_none());
    }

    #[test]
    fn document_signature_precedes_closing_tags_and_flat_ctas() {
        let sig = EmailSignature {
            style: SignatureStyle::CustomHtml,
            raw_html: "<p>Signed</p>".into(),
            ..Default::default()
        };
        let opts = RichComposeOptions::default();
        for (doc, close) in [
            ("<html><BODY>Hi</BODY></html>", "</BODY>"),
            ("<html>Hi</html>", "</html>"),
        ] {
            let html = compose_rich_to_html(doc, &opts, Some(&sig));
            assert!(html.find("Signed").unwrap() < html.find(close).unwrap());
            assert_eq!(html.matches("Signed").count(), 1);
        }
        let html = compose_rich_to_html(
            ":::card\nWelcome\n:::\n[btn: Open](https://example.org)",
            &opts,
            None,
        );
        assert_eq!(html.matches("border-radius:0px").count(), 2);
    }
}
