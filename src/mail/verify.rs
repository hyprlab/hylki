//! Did this message really come from the address in the From: line?
//!
//! Email was designed with no way to prove who sent it — anyone can put anything
//! in `From:`. SPF, DKIM and DMARC close that hole, but the checks are performed
//! by the *receiving* server, which records the outcome in an
//! `Authentication-Results` header. This module reads that verdict back out and
//! turns it into something a person can act on.
//!
//! **Which headers to trust.** A sender can put whatever they like in the message
//! they hand us, `Authentication-Results` included. What they cannot do is forge
//! the headers our own provider prepends on delivery. Trace headers are
//! prepended, so the ones nearest the top are the last hop's — our provider's.
//! Providers don't agree on layout: Gmail packs every method into one header,
//! iCloud emits one per method (`dmarc.icloud.com`, `dkim-verifier.icloud.com`,
//! …) and leads with BIMI. For each method [`check_sender`] takes the first
//! header that reports it, including all the DKIM signatures it reports.
//! Only headers from the topmost one's site are read, so a
//! forged header in another name cannot fill a method the provider left out.
//! That leaves a provider that stamps nothing at all, where the topmost header
//! is the sender's: [`vouch`] keeps a verdict only when its authority is the
//! one that checks the account's other mail (RFC 8601 §5).
//!
//! **What a pass means.** It proves the From: domain wasn't forged. It does not
//! prove the message is safe: a phisher who registers `amaz0n-security.com` and
//! sets up DKIM properly gets a clean pass. That's why domain and display-name
//! mismatches are reported alongside the authentication verdict.

use std::collections::HashSet;

use crate::i18n::{i18n, i18n_f};
use crate::models::{SenderCheck, SenderTrust};

mod vouch;
pub(crate) use vouch::{Tally, Vouchers};

/// One authentication method's outcome, as reported by the receiving server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AuthResult {
    Pass,
    Fail,
    /// Present but inconclusive (`none`, `neutral`, `temperror`, `policy`, …).
    Other,
    /// The method wasn't reported at all.
    Missing,
}

impl AuthResult {
    fn parse(value: &str) -> AuthResult {
        match value {
            "pass" => AuthResult::Pass,
            // `softfail` is SPF's "probably not authorised"; DMARC treats it as a
            // failure and so do we.
            "fail" | "softfail" | "permerror" => AuthResult::Fail,
            _ => AuthResult::Other,
        }
    }
}

/// Everything [`check_sender`] extracts before forming a verdict. Split out so
/// the parsing and the judgement can be tested apart from each other.
#[derive(Debug, Default)]
struct Evidence {
    spf: Option<AuthResult>,
    /// Each result and its own header.d from the first DKIM report.
    dkim: Vec<(AuthResult, Option<String>)>,
    dmarc: Option<AuthResult>,
    from_domain: String,
    from_name: String,
    reply_to_domain: Option<String>,
    return_path_domain: Option<String>,
    /// Whether the receiving server reported any authentication at all.
    checked: bool,
    /// The topmost `Authentication-Results` header's authserv-id, empty for
    /// one that names none (Microsoft's); `None` when there is no header.
    authority: Option<String>,
    /// Which authserv-id supplied each verdict, so the details can name who
    /// vouched — a check attributed to an unfamiliar authority is itself a clue.
    authorities: Vec<(&'static str, String)>,
    /// How to leave the list this came from (RFC 2369/8058), read in the
    /// same pass over the headers so it rides with the verdict.
    unsubscribe: Option<crate::models::Unsubscribe>,
    /// Whether a DKIM signature the provider reported passing covers the
    /// `List-Unsubscribe` header (and `List-Unsubscribe-Post`, when there
    /// is one), as RFC 8058 §4 asks before a one-click POST.
    unsubscribe_signed: bool,
    /// The meeting it invites the reader to (#223), read in the same pass
    /// over the same parse, for the same reason.
    invite: Option<Box<crate::models::Invite>>,
    /// The sensitivity label (#411), likewise.
    label: Option<crate::mail::sensitivity::SensitivityLabel>,
    /// The read receipt asked for (#520), likewise.
    receipt: Option<crate::mail::receipt::ReceiptRequest>,
    /// The read receipt this message is, likewise.
    read: Option<crate::mail::receipt::ReadReport>,
}

impl Evidence {
    fn get(&self, which: Method) -> AuthResult {
        let slot = match which {
            Method::Spf => self.spf,
            // A failure counts only when none of the signatures passed.
            Method::Dkim => self
                .dkim
                .iter()
                .map(|(r, _)| *r)
                .max_by_key(|r| (*r == AuthResult::Pass, *r == AuthResult::Fail)),
            Method::Dmarc => self.dmarc,
        };
        slot.unwrap_or(AuthResult::Missing)
    }

    fn passing_signers(&self) -> impl Iterator<Item = &str> {
        self.dkim
            .iter()
            .filter_map(|(result, domain)| match result {
                AuthResult::Pass => domain.as_deref(),
                _ => None,
            })
    }
}

#[derive(Clone, Copy)]
enum Method {
    Spf,
    Dkim,
    Dmarc,
}

/// Check whether a raw RFC 822 message's From: address was forged.
pub(crate) fn check_sender(raw: &[u8]) -> SenderCheck {
    let evidence = gather(raw);
    judge(&evidence)
}

/// Pull the authentication verdict and addressing out of the raw message.
fn gather(raw: &[u8]) -> Evidence {
    use mail_parser::MessageParser;

    let mut ev = Evidence::default();
    let Some(parsed) = MessageParser::default().parse(raw) else {
        return ev;
    };
    ev.unsubscribe = crate::mail::unsubscribe::detect(&parsed);
    ev.invite = crate::mail::invite::detect(&parsed).map(Box::new);
    ev.label = crate::mail::sensitivity::detect(&parsed);
    ev.receipt = crate::mail::receipt::detect(&parsed);
    ev.read = crate::mail::receipt::read_report(&parsed);

    let first_addr = |a: Option<&mail_parser::Address>| -> Option<String> {
        a.and_then(|a| a.first())
            .and_then(|x| x.address())
            .map(|s| s.to_ascii_lowercase())
    };

    if let Some(addr) = first_addr(parsed.from()) {
        ev.from_domain = domain_of(&addr).unwrap_or_default();
    }
    ev.from_name = parsed
        .from()
        .and_then(|a| a.first())
        .and_then(|x| x.name())
        .unwrap_or_default()
        .to_string();
    ev.reply_to_domain = first_addr(parsed.reply_to()).and_then(|a| domain_of(&a));
    // Return-Path is the bounce address (SMTP MAIL FROM) — the envelope sender,
    // which is what SPF actually authorises. It routinely differs from From: for
    // legitimate bulk mail, so it is reported, never judged on its own.
    ev.return_path_domain = parsed
        .header("Return-Path")
        .and_then(header_text)
        .and_then(|v| domain_of(v.trim().trim_start_matches('<').trim_end_matches('>')));

    // Providers split their verdicts differently: Gmail packs SPF, DKIM and DMARC
    // into one header, while iCloud emits one header per method, each with its
    // own authserv-id (`dmarc.icloud.com`, `dkim-verifier.icloud.com`, …) — and
    // puts BIMI first. Reading only the topmost header therefore saw nothing but
    // BIMI and reported every iCloud message as unverified. Scan them all in
    // order instead, keeping the first header to report each method. Trace
    // headers are prepended, so the first is the most recent, and the provider's
    // own verdict still wins over anything the sender shipped further down.
    // A header from another site than the topmost one is not the provider's
    // (iCloud's several all share icloud.com), whatever it claims.
    for header in parsed
        .headers()
        .iter()
        .filter(|h| h.name().eq_ignore_ascii_case("Authentication-Results"))
    {
        if let Some(line) = header_text(&header.value) {
            let who = authserv_id(&line);
            let top = ev.authority.get_or_insert_with(|| who.clone());
            if registrable(top) != registrable(&who) {
                continue;
            }
            ev.checked = true;
            parse_auth_results(&line, &mut ev);
        }
    }
    // Some servers only emit Received-SPF. Use it when Authentication-Results
    // didn't report SPF itself.
    if ev.spf.is_none() {
        if let Some(line) = parsed.header("Received-SPF").and_then(header_text) {
            let word = line.split_whitespace().next().unwrap_or("").to_string();
            ev.spf = Some(AuthResult::parse(&word.to_ascii_lowercase()));
            ev.checked = true;
        }
    }
    if ev
        .unsubscribe
        .as_ref()
        .is_some_and(|u| u.one_click.is_some())
    {
        let signatures = raw_dkim_signatures(&parsed);
        let needed = ["list-unsubscribe", "list-unsubscribe-post"];
        // A set, so a message with thousands of signatures costs one pass.
        let signers: HashSet<&str> = ev.passing_signers().collect();
        let covered = dkim_covers(&signatures, &signers, &needed);
        ev.unsubscribe_signed = covered;
    }
    ev
}

/// The unfolded value of every `DKIM-Signature` header, as written.
fn raw_dkim_signatures(parsed: &mail_parser::Message) -> Vec<String> {
    let raw = parsed.raw_message();
    parsed
        .headers()
        .iter()
        .filter(|h| h.name().eq_ignore_ascii_case("DKIM-Signature"))
        .filter_map(|h| raw.get(h.offset_start()..h.offset_end()))
        .map(|b| crate::mail::mail_header::unfold(&String::from_utf8_lossy(b)))
        .collect()
}

/// Whether one of these `DKIM-Signature` values, by a domain in `signers`
/// (lowercase, those whose signature passed), lists every header in
/// `needed` in its `h=`.
/// Hylki does not check signatures itself; the provider's verdict says one
/// by that domain held, and its `h=` says what that one covered.
fn dkim_covers(signatures: &[String], signers: &HashSet<&str>, needed: &[&str]) -> bool {
    signatures.iter().any(|sig| {
        let tag = |name: &str| {
            sig.split(';').find_map(|t| {
                let (k, v) = t.split_once('=')?;
                k.trim()
                    .eq_ignore_ascii_case(name)
                    .then(|| v.chars().filter(|c| !c.is_whitespace()).collect::<String>())
            })
        };
        let signed_by = tag("d").is_some_and(|d| signers.contains(d.to_ascii_lowercase().as_str()));
        let headers: Vec<String> = tag("h")
            .unwrap_or_default()
            .split(':')
            .map(str::to_ascii_lowercase)
            .collect();
        signed_by && needed.iter().all(|n| headers.iter().any(|h| h == n))
    })
}

/// Whether the one-click POST (RFC 8058) may run for this message. It acts
/// in the user's name without a page in between, so a forged or altered
/// message must not get to aim it: either the provider's DKIM check
/// vouches for the header, or nothing about the sender looks wrong.
fn one_click_allowed(trust: SenderTrust, unsubscribe_signed: bool) -> bool {
    unsubscribe_signed || !matches!(trust, SenderTrust::Suspicious | SenderTrust::Fail)
}

/// A header's text, whatever shape `mail_parser` stored it in.
fn header_text(value: &mail_parser::HeaderValue) -> Option<String> {
    match value {
        mail_parser::HeaderValue::Text(t) => Some(t.to_string()),
        mail_parser::HeaderValue::TextList(list) => list.first().map(|t| t.to_string()),
        _ => None,
    }
}

/// Tokenize the small part of RFC 8601 we read. Whitespace and comments
/// may surround an equals sign. A quoted reason is a single token even
/// when it contains spaces or semicolons.
fn auth_tokens(mut text: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    // One that never closes must not hide the results after it.
    let mut unclosed = false;
    loop {
        text = text.trim_start();
        let Some(first) = text.chars().next() else {
            break;
        };
        let len = match first {
            ';' | '=' => 1,
            '(' | '"' if unclosed => 1,
            '(' | '"' => {
                let mut chars = text[1..].chars();
                let mut depth = 1;
                while let Some(c) = chars.next() {
                    match c {
                        '\\' => {
                            chars.next();
                        }
                        '(' if first == '(' => depth += 1,
                        ')' if first == '(' => depth -= 1,
                        '"' if first == '"' => depth = 0,
                        _ => {}
                    }
                    if depth == 0 {
                        break;
                    }
                }
                if depth > 0 {
                    unclosed = true;
                    1
                } else {
                    text.len() - chars.as_str().len()
                }
            }
            _ => text
                .find(|c: char| c.is_whitespace() || matches!(c, ';' | '=' | '(' | '"'))
                .unwrap_or(text.len()),
        };
        let (token, rest) = text.split_at(len);
        if !matches!(token, "(" | "\"") && first != '(' {
            tokens.push(token);
        }
        text = rest;
    }
    tokens
}

/// Only the first header reporting each method counts. Within that
/// header, each DKIM result has its own signing domain.
fn parse_auth_results(line: &str, ev: &mut Evidence) {
    let lower = line.to_ascii_lowercase();
    let tokens = auth_tokens(&lower);
    let authority = authserv_id(line);

    let mut this_spf = None;
    let mut this_dkim = Vec::new();
    let mut this_dmarc = None;
    for clause in tokens.split(|token| *token == ";") {
        let &[key, "=", value, ref properties @ ..] = clause else {
            continue;
        };
        match key {
            "spf" => this_spf = Some(AuthResult::parse(value)),
            "dkim" => {
                let domain = properties.windows(3).find_map(|field| match field {
                    ["header.d", "=", d] => Some(d.trim_matches('"').to_owned()),
                    _ => None,
                });
                this_dkim.push((AuthResult::parse(value), domain));
            }
            "dmarc" => {
                this_dmarc = Some(match value {
                    // A permanent DMARC error (for example a malformed policy)
                    // leaves alignment undecided, just as a temporary error does.
                    "permerror" => AuthResult::Other,
                    _ => AuthResult::parse(value),
                });
            }
            _ => {}
        }
    }

    if ev.spf.is_none() {
        if let Some(r) = this_spf {
            ev.spf = Some(r);
            ev.authorities.push(("SPF", authority.clone()));
        }
    }
    if ev.dkim.is_empty() && !this_dkim.is_empty() {
        ev.dkim = this_dkim;
        ev.authorities.push(("DKIM", authority.clone()));
    }
    if ev.dmarc.is_none() {
        if let Some(r) = this_dmarc {
            ev.dmarc = Some(r);
            ev.authorities.push(("DMARC", authority));
        }
    }
}

/// Who an `Authentication-Results` header says is vouching: the authserv-id
/// before the first `;`, without the version that may follow it. Empty when
/// the header opens with a result instead, as Microsoft's do.
fn authserv_id(line: &str) -> String {
    let first = line.split(';').next().unwrap_or("").trim();
    if first.contains('=') {
        return String::new();
    }
    first
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// Whether at least one authentication method failed and none of them passed —
/// the only no-DMARC shape worth remarking on.
fn failed_and_nothing_passed(dkim: AuthResult, spf: AuthResult) -> bool {
    let any_failed = dkim == AuthResult::Fail || spf == AuthResult::Fail;
    let any_passed = dkim == AuthResult::Pass || spf == AuthResult::Pass;
    any_failed && !any_passed
}

/// Turn the evidence into a verdict a person can act on.
fn judge(ev: &Evidence) -> SenderCheck {
    let from = if ev.from_domain.is_empty() {
        "(unknown)"
    } else {
        &ev.from_domain
    };
    let (mut trust, summary) = authentication_verdict(ev, from);
    let mut findings = authentication_findings(ev, from);
    let downgraded_by_addressing = check_addressing(ev, from, &mut trust, &mut findings);

    // Only relabel when the *addressing* is what pulled a clean pass down; a
    // "couldn't confirm" verdict already carries the right sentence.
    let summary = if trust == SenderTrust::Suspicious && downgraded_by_addressing {
        i18n_f(
            "{from} checks out, but the addressing does not match the name on the message.",
            &[("from", from)],
        )
    } else {
        summary
    };
    let mut unsubscribe = ev.unsubscribe.clone();
    if let Some(u) = unsubscribe.as_mut() {
        // The one-click handle is also the list's page (`web`), so the
        // request still reaches the list, through the browser.
        if !one_click_allowed(trust, ev.unsubscribe_signed) {
            u.one_click = None;
        }
    }
    SenderCheck {
        trust,
        summary,
        findings,
        pgp: None,
        unsubscribe,
        invite: ev.invite.clone(),
        label: ev.label.clone(),
        receipt: ev.receipt.clone(),
        read: ev.read.clone(),
        authority: ev.authority.clone(),
        from_domain: ev.from_domain.clone(),
    }
}

/// The verdict the authentication results alone give, with its sentence.
fn authentication_verdict(ev: &Evidence, from: &str) -> (SenderTrust, String) {
    let dmarc = ev.get(Method::Dmarc);
    let dkim = ev.get(Method::Dkim);
    let spf = ev.get(Method::Spf);
    // DKIM only vouches for the From: domain when the signing domain lines up
    // with it — that alignment is exactly what DMARC checks, so we only fall
    // back to it when DMARC wasn't reported.
    let dkim_aligned = ev.passing_signers().any(|d| same_site(d, &ev.from_domain));

    match (dmarc, dkim, spf) {
        (AuthResult::Pass, _, _) => (
            SenderTrust::Pass,
            i18n_f("Your mail provider confirmed this really came from {from}.", &[("from", from)]),
        ),
        (AuthResult::Fail, _, _) => (
            SenderTrust::Fail,
            i18n_f("This message failed the checks that prove it came from {from}. Treat it as a forgery.", &[("from", from)]),
        ),
        _ if dkim_aligned => (
            SenderTrust::Pass,
            i18n_f("This message carries a valid signature from {from}.", &[("from", from)]),
        ),
        // Without a DMARC verdict, one method failing while another passes is
        // routine: mail relayed through a bulk sender or a mailing list breaks
        // DKIM or SPF as a matter of course. Only when *nothing* passed is there
        // something to say — and even then it's "couldn't confirm", not
        // "forgery", which is a claim only DMARC's alignment check can support.
        // Crying forgery over a broken relay signature would teach you to ignore
        // the badge, which is worse than not having one.
        _ if failed_and_nothing_passed(dkim, spf) => (
            SenderTrust::Suspicious,
            i18n_f("This message could not be confirmed as coming from {from}, and the checks that ran on it failed.", &[("from", from)]),
        ),
        _ if !ev.checked => (
            SenderTrust::Unverified,
            i18n("Your mail provider did not report any sender checks for this message."),
        ),
        _ => (
            SenderTrust::Unverified,
            i18n_f("Nothing here proves this came from {from}, or that it did not.", &[("from", from)]),
        ),
    }
}

/// Signatures the details list; ordinary mail carries one to three.
const MAX_SIGNATURES_SHOWN: usize = 10;

/// Keep each signature's result next to its signing domain.
fn authentication_findings(ev: &Evidence, from: &str) -> Vec<String> {
    let mut findings = Vec::new();
    let describe = |name: &str, r: AuthResult| match r {
        AuthResult::Pass => Some(i18n_f("{name}: passed", &[("name", name)])),
        AuthResult::Fail => Some(i18n_f("{name}: FAILED", &[("name", name)])),
        AuthResult::Other => Some(i18n_f("{name}: inconclusive", &[("name", name)])),
        AuthResult::Missing => None,
    };
    findings.extend(describe(
        &i18n("DMARC (is the From: address genuine)"),
        ev.get(Method::Dmarc),
    ));
    for (result, domain) in ev.dkim.iter().take(MAX_SIGNATURES_SHOWN) {
        findings.extend(describe(&i18n("DKIM (signature)"), *result));
        if let Some(d) = domain {
            findings.push(i18n_f("Signed by: {d}", &[("d", d)]));
        }
    }
    findings.extend(describe(&i18n("SPF (sending server)"), ev.get(Method::Spf)));
    if let Some((_, who)) = ev.authorities.first().filter(|(_, who)| !who.is_empty()) {
        findings.push(i18n_f("Checked by: {who}", &[("who", who)]));
    }
    findings.push(i18n_f("From: {from}", &[("from", from)]));
    findings
}

/// Notes on where replies and bounces go and what the display name claims.
/// These never rescue a failure, but they can pull a technically-authenticated
/// message down: the classic phish is a real domain nobody recognises wearing
/// a name everybody does. True when they took a pass down.
fn check_addressing(
    ev: &Evidence,
    from: &str,
    trust: &mut SenderTrust,
    findings: &mut Vec<String>,
) -> bool {
    let mut downgraded = false;
    if let Some(reply) = &ev.reply_to_domain {
        if !same_site(reply, &ev.from_domain) {
            findings.push(i18n_f(
                "Replies would go to {reply}, not {from}",
                &[("reply", reply), ("from", from)],
            ));
            // An organisation answering from another domain of its own (a
            // newsletter's reply address on its mailing service, a1.at
            // replying from email.a1.net) is everyday mail: the note says
            // so, the verdict stands. What the verdict is for is the
            // verified sender whose replies go to a mailbox anyone can
            // open, the way a taken-over account diverts an invoice.
            let diverted = crate::services::logo::is_mailbox_domain(reply)
                && !crate::services::logo::is_mailbox_domain(&ev.from_domain);
            if diverted && *trust == SenderTrust::Pass {
                *trust = SenderTrust::Suspicious;
                downgraded = true;
            }
        }
    }
    if let Some(rp) = &ev.return_path_domain {
        if !same_site(rp, &ev.from_domain) {
            findings.push(i18n_f("Bounces would go to {rp}", &[("rp", rp)]));
        }
    }
    if let Some(claimed) = domain_in_display_name(&ev.from_name) {
        if !same_site(&claimed, &ev.from_domain) {
            findings.push(i18n_f(
                "The sender’s name says “{claimed}” but the address is {from}",
                &[("claimed", &claimed), ("from", from)],
            ));
            if *trust == SenderTrust::Pass {
                *trust = SenderTrust::Suspicious;
                downgraded = true;
            }
        }
    }
    downgraded
}

/// The domain part of an email address, lowercased.
fn domain_of(addr: &str) -> Option<String> {
    let (_, domain) = addr.rsplit_once('@')?;
    let domain = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    (!domain.is_empty()).then_some(domain)
}

/// Whether two domains belong to the same site — `mail.amazon.in` and
/// `amazon.in` do, `amazon.in` and `amazon-security.com` don't.
fn same_site(a: &str, b: &str) -> bool {
    !a.is_empty() && !b.is_empty() && registrable(a) == registrable(b)
}

/// Keep one label above the longest public suffix. For an unlisted suffix
/// (including private mail systems), keep the last two labels as before.
pub(crate) fn registrable(domain: &str) -> String {
    let mut site = domain.trim_end_matches('.');
    if site.len() > 253 || site.contains('\0') || site.parse::<std::net::IpAddr>().is_ok() {
        return site.to_owned();
    }
    while let Some((_, suffix)) = site.split_once('.') {
        if !suffix.contains('.') || webkit6::soup::tld_domain_is_public_suffix(suffix) {
            break;
        }
        site = suffix;
    }
    site.to_owned()
}

/// A domain a display name claims to be, if it states one — either an embedded
/// address (`"billing@apple.com" <x@evil.com>`) or a bare hostname
/// (`"Amazon.co.uk Security"`). Returns `None` for ordinary human names.
fn domain_in_display_name(name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    if let Some(at) = lower.find('@') {
        let rest = &lower[at + 1..];
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-'))
            .unwrap_or(rest.len());
        let domain = rest[..end].trim_end_matches('.');
        if domain.contains('.') {
            return Some(domain.to_string());
        }
    }
    // A bare hostname: a word with a dot and a plausible TLD.
    lower
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-'))
        .find(|word| {
            let word = word.trim_end_matches('.');
            match word.rsplit_once('.') {
                Some((host, tld)) => {
                    !host.is_empty()
                        && (2..=24).contains(&tld.len())
                        && tld.chars().all(|c| c.is_ascii_alphabetic())
                }
                None => false,
            }
        })
        .map(|w| w.trim_end_matches('.').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sender checks use the Public Suffix List. The logo cache still uses
    /// its own approximation for short labels under a two-letter TLD.
    #[test]
    fn registrable_domain_rules_agree_and_differ_as_recorded() {
        let logo = |d: &str| crate::services::logo::domain_of(&format!("someone@{d}"));
        for (domain, here, there) in [
            ("example.com", "example.com", "example.com"),
            ("a.b.example.org", "example.org", "example.org"),
            ("mail.amazon.co.uk", "amazon.co.uk", "amazon.co.uk"),
            ("em.example.com.au", "example.com.au", "example.com.au"),
            ("news.ikea.com", "ikea.com", "ikea.com"),
            ("mail.abc.xyz", "abc.xyz", "abc.xyz"),
            ("mail.bmw.de", "bmw.de", "mail.bmw.de"),
            ("x.gouv.fr", "x.gouv.fr", "gouv.fr"),
        ] {
            assert_eq!(registrable(domain), here, "verify: {domain}");
            assert_eq!(logo(domain).as_deref(), Some(there), "logo: {domain}");
        }
        assert_eq!(registrable("localhost"), "localhost");
        assert_eq!(registrable(""), "");
        assert_eq!(registrable("127.0.0.1"), "127.0.0.1");
        assert_eq!(registrable("mail.example.org."), "example.org");
        assert_eq!(registrable("mail\0.example.org"), "mail\0.example.org");
        assert_eq!(logo("localhost"), None);
        assert_eq!(logo("127.0.0.1"), None);
        assert_eq!(
            crate::services::logo::domain_of("someone@Mail.Example.COM."),
            Some("example.com".into())
        );
    }

    fn msg(headers: &str) -> Vec<u8> {
        format!("{headers}\r\n\r\nbody\r\n").into_bytes()
    }

    #[test]
    fn dmarc_pass_is_a_verified_sender() {
        let check = check_sender(&msg(concat!(
            "Authentication-Results: mx.icloud.com; spf=pass smtp.mailfrom=amazon.in; ",
            "dkim=pass header.d=amazon.in; dmarc=pass (policy=reject)\r\n",
            "From: Amazon <account-update@amazon.in>\r\n",
            "Subject: Your order",
        )));
        assert_eq!(check.trust, SenderTrust::Pass);
        assert!(
            check.findings.iter().any(|f| f.contains("DMARC")),
            "{check:?}"
        );
    }

    /// iCloud splits its verdicts across several headers, one per method, and
    /// puts BIMI first — which carries a `header.d` but no authentication result.
    /// Reading only the topmost header reported every iCloud message as
    /// unverified, and credited BIMI's domain as the DKIM signer.
    #[test]
    fn icloud_one_header_per_method_is_read_in_full() {
        let check = check_sender(&msg(concat!(
            "Authentication-Results: bimi.icloud.com; bimi=pass header.d=amazon.com header.selector=default\r\n",
            "Authentication-Results: arc.icloud.com; arc=none\r\n",
            "Authentication-Results: dmarc.icloud.com; dmarc=pass header.from=amazon.com\r\n",
            "Authentication-Results: dkim-verifier.icloud.com; dkim=pass header.d=amazon.com header.i=@amazon.com\r\n",
            "Authentication-Results: spf.icloud.com; spf=pass smtp.mailfrom=bounces.amazon.com\r\n",
            "From: Amazon.com <account-update@amazon.com>\r\n",
        )));
        assert_eq!(check.trust, SenderTrust::Pass, "{check:?}");
        assert!(
            check
                .findings
                .iter()
                .any(|f| f.contains("Checked by: dmarc.icloud.com")),
            "{check:?}"
        );
    }

    /// A `header.d` on a header that reported no DKIM result (iCloud's BIMI one)
    /// must not be credited as the signing domain.
    #[test]
    fn a_domain_from_a_non_dkim_header_is_not_a_signature() {
        let check = check_sender(&msg(concat!(
            "Authentication-Results: bimi.icloud.com; bimi=pass header.d=amazon.com\r\n",
            "From: Amazon <account-update@amazon.com>\r\n",
        )));
        assert_eq!(check.trust, SenderTrust::Unverified, "{check:?}");
        assert!(
            !check.findings.iter().any(|f| f.starts_with("Signed by")),
            "{check:?}"
        );
    }

    #[test]
    fn dmarc_fail_is_a_forgery() {
        let check = check_sender(&msg(concat!(
            "Authentication-Results: mx.icloud.com; spf=fail; dkim=none; dmarc=fail\r\n",
            "From: Amazon <account-update@amazon.in>\r\n",
        )));
        assert_eq!(check.trust, SenderTrust::Fail);
        assert!(check.summary.contains("forgery"), "{check:?}");
    }

    #[test]
    fn a_forged_authentication_results_in_the_body_cannot_launder_a_failure() {
        // The attacker's own header sits *below* the receiving server's, because
        // trace headers are prepended on delivery. Only the topmost counts.
        let check = check_sender(&msg(concat!(
            "Authentication-Results: mx.icloud.com; dmarc=fail\r\n",
            "Authentication-Results: totally.legit; spf=pass; dkim=pass; dmarc=pass\r\n",
            "From: Amazon <account-update@amazon.in>\r\n",
        )));
        assert_eq!(check.trust, SenderTrust::Fail);
    }

    /// VIREO-11: the provider reported SPF only, and the sender shipped a
    /// DMARC pass in another name below it. Only the provider's site counts.
    #[test]
    fn a_forged_header_cannot_fill_a_method_the_provider_left_out() {
        let check = check_sender(&msg(concat!(
            "Authentication-Results: mx.example.net; spf=pass smtp.mailfrom=bank.example\r\n",
            "Received: from relay.example by mx.example.net\r\n",
            "Authentication-Results: mx.google.com; dmarc=pass header.from=bank.example\r\n",
            "From: Bank <alerts@bank.example>\r\n",
        )));
        assert_eq!(check.trust, SenderTrust::Unverified);
        assert_eq!(check.authority.as_deref(), Some("mx.example.net"));
        assert_eq!(check.from_domain, "bank.example");
    }

    /// Microsoft's headers name no authserv-id: they open with the result.
    #[test]
    fn a_header_that_names_no_authority_is_read_as_unnamed() {
        let check = check_sender(&msg(concat!(
            "Authentication-Results: spf=pass (sender IP is 192.0.2.1) ",
            "smtp.mailfrom=gnome.org; dkim=pass (signature was verified) ",
            "header.d=gnome.org;dmarc=pass action=none header.from=gnome.org;\r\n",
            "From: GNOME <news@gnome.org>\r\n",
        )));
        assert_eq!(check.trust, SenderTrust::Pass);
        assert_eq!(check.authority.as_deref(), Some(""));
        assert!(
            !check.findings.iter().any(|f| f.contains("spf=")),
            "{check:?}"
        );
    }

    /// Real mail from the author's mailbox: a billing notice relayed through a
    /// bulk sender. DKIM breaks in the relay, SPF passes on the relay's own
    /// domain, and no DMARC verdict is reported. Calling this a forgery — as an
    /// earlier rule did — cried wolf on legitimate mail from Toyota and T-Mobile.
    #[test]
    fn a_relay_that_breaks_dkim_while_spf_passes_is_not_a_forgery() {
        let check = check_sender(&msg(concat!(
            "Authentication-Results: mx.icloud.com; dkim=fail header.d=tracking.epriority.com; ",
            "spf=pass smtp.mailfrom=tracking.epriority.com\r\n",
            "From: Toyota Financial <toyotafinancial@toyota.com>\r\n",
            "Return-Path: <bounce@tracking.epriority.com>\r\n",
        )));
        assert_ne!(check.trust, SenderTrust::Fail, "{check:?}");
        // The detail is still there for anyone who looks.
        assert!(
            check
                .findings
                .iter()
                .any(|f| f.contains("DKIM") && f.contains("FAILED")),
            "{check:?}"
        );
    }

    /// Also real: a DMARC failure, which *is* authoritative — it checks alignment
    /// with the From: domain, so nothing legitimate explains it away.
    #[test]
    fn a_reported_dmarc_failure_is_still_a_forgery() {
        let check = check_sender(&msg(concat!(
            "Authentication-Results: mx.icloud.com; dmarc=fail; spf=none\r\n",
            "From: AT&T <attorderstatus@oceff.att-mail.com>\r\n",
        )));
        assert_eq!(check.trust, SenderTrust::Fail);
    }

    #[test]
    fn a_dmarc_policy_error_leaves_the_other_checks_to_decide() {
        for (other, expected) in [
            ("spf=pass", SenderTrust::Unverified),
            ("dkim=pass header.d=example.org", SenderTrust::Pass),
            ("spf=fail", SenderTrust::Suspicious),
        ] {
            let check = check_sender(&msg(&format!(
                "Authentication-Results: mx.example.net; dmarc=permerror; {other}\r\n\
                 From: News <news@example.org>\r\n"
            )));
            assert_eq!(check.trust, expected, "{other}");
            assert!(check
                .findings
                .iter()
                .any(|line| line.starts_with("DMARC") && line.contains("inconclusive")));
        }
    }

    #[test]
    fn permanent_errors_in_spf_and_dkim_still_count_as_failures() {
        for method in ["spf", "dkim"] {
            let check = check_sender(&msg(&format!(
                "Authentication-Results: mx.example.net; {method}=permerror\r\n\
                 From: News <news@example.org>\r\n"
            )));
            assert_eq!(check.trust, SenderTrust::Suspicious, "{method}");
        }
    }

    #[test]
    fn everything_reported_failing_is_flagged_without_claiming_forgery() {
        let check = check_sender(&msg(concat!(
            "Authentication-Results: mx.icloud.com; spf=fail; dkim=fail\r\n",
            "From: Bank <alerts@bank.example>\r\n",
        )));
        assert_eq!(check.trust, SenderTrust::Suspicious);
    }

    #[test]
    fn no_authentication_results_is_unverified_not_a_failure() {
        let check = check_sender(&msg("From: A Friend <friend@example.com>\r\n"));
        assert_eq!(check.trust, SenderTrust::Unverified);
    }

    fn sender_with_results(results: &str) -> SenderCheck {
        check_sender(&msg(&format!(
            "Authentication-Results: mx.example.net; {results}\r\n\
             From: News <news@example.org>\r\n"
        )))
    }

    #[test]
    fn an_aligned_dkim_pass_counts_in_either_order() {
        let aligned = "dkim=pass header.d=mail.example.org";
        for other in [
            "dkim=pass header.d=mailer.net",
            "dkim=fail header.d=mailer.net",
        ] {
            for pair in [format!("{aligned}; {other}"), format!("{other}; {aligned}")] {
                let check = sender_with_results(&pair);
                assert_eq!(check.trust, SenderTrust::Pass, "{pair}");
                assert!(check
                    .findings
                    .iter()
                    .any(|s| s == "Signed by: mail.example.org"));
            }
        }
    }

    #[test]
    fn a_signing_domain_belongs_only_to_its_own_result() {
        for results in [
            "dkim=pass header.d=mailer.net; dkim=fail header.d=example.org",
            "dkim=fail header.d=example.org; dkim=pass header.d=mailer.net",
            "dkim=pass header.d=mailer.net; bimi=pass header.d=example.org",
            "dkim=fail header.d=example.org; dkim=pass",
        ] {
            let check = sender_with_results(results);
            assert_eq!(check.trust, SenderTrust::Unverified, "{results}");
        }
    }

    #[test]
    fn method_and_property_assignments_allow_folding_and_comments() {
        for result in [
            "dmarc = pass",
            "dmarc= \r\n\tpass",
            "DKIM (signature) = pass header.d = example.org",
            "dkim = pass (verified) header.d=\r\n example.org",
            "dkim = pass (via relay; sender) header.d = \"example.org\"",
        ] {
            assert_eq!(
                sender_with_results(result).trust,
                SenderTrust::Pass,
                "{result}"
            );
        }
        assert_eq!(
            sender_with_results("spf = fail").trust,
            SenderTrust::Suspicious
        );
    }

    #[test]
    fn quoted_reasons_and_comments_do_not_supply_results() {
        for results in [
            "spf=pass (details (see note); dmarc=pass here)",
            "dkim=none reason=\"no signature; dmarc=pass here\"",
        ] {
            assert_eq!(sender_with_results(results).trust, SenderTrust::Unverified);
        }
    }

    /// A `(` or `"` the sender got into a value must not hide the failure
    /// reported after it.
    #[test]
    fn an_unclosed_comment_or_quote_does_not_hide_the_results_after_it() {
        for results in [
            "spf=pass smtp.mailfrom=a(b@mailer.net; dmarc=fail",
            "spf=pass (sent by a; dmarc=fail",
            "spf=pass smtp.mailfrom=\"a; dmarc=fail",
            "spf=pass ((a) smtp.mailfrom=\"b; dmarc = fail (p=reject)",
        ] {
            assert_eq!(
                sender_with_results(results).trust,
                SenderTrust::Fail,
                "{results}"
            );
        }
    }

    /// Signers and signatures are matched in one pass. Compared pair by
    /// pair, this many took some twenty seconds.
    #[test]
    fn thousands_of_signatures_are_checked_quickly_and_listed_briefly() {
        const N: usize = 8000;
        let results: String = (0..N)
            .map(|i| format!(" dkim=pass header.d=a{i}.example;"))
            .collect();
        let signatures: String = (0..N)
            .map(|i| format!("DKIM-Signature: d=b{i}.example; h=from\r\n"))
            .collect();
        let raw = msg(&format!(
            "Authentication-Results: mx.example.net;{results}\r\n{signatures}\
             From: News <news@example.org>\r\n\
             List-Unsubscribe: <https://list.example/u/1>\r\n\
             List-Unsubscribe-Post: List-Unsubscribe=One-Click"
        ));
        let started = std::time::Instant::now();
        let check = check_sender(&raw);
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
        assert!(check.unsubscribe.is_some_and(|u| u.one_click.is_some()));
        let signers = check
            .findings
            .iter()
            .filter(|f| f.starts_with("Signed by"))
            .count();
        assert_eq!(signers, MAX_SIGNATURES_SHOWN);
    }

    #[test]
    fn a_later_header_cannot_add_an_aligned_signature() {
        let check = sender_with_results(
            "dkim=pass header.d=mailer.net\r\n\
             Authentication-Results: mx.example.net; dkim=pass header.d=example.org",
        );
        assert_eq!(check.trust, SenderTrust::Unverified);
    }

    #[test]
    fn aligned_dkim_alone_verifies_when_dmarc_is_silent() {
        let check = check_sender(&msg(concat!(
            "Authentication-Results: mx.icloud.com; dkim=pass header.d=mail.amazon.in\r\n",
            "From: Amazon <account-update@amazon.in>\r\n",
        )));
        assert_eq!(check.trust, SenderTrust::Pass);
    }

    #[test]
    fn dkim_signed_by_an_unrelated_domain_does_not_verify() {
        let check = check_sender(&msg(concat!(
            "Authentication-Results: mx.icloud.com; dkim=pass header.d=bulk-sender.net\r\n",
            "From: Amazon <account-update@amazon.in>\r\n",
        )));
        assert_ne!(check.trust, SenderTrust::Pass);
    }

    #[test]
    fn a_display_name_wearing_another_domain_is_suspicious() {
        let check = check_sender(&msg(concat!(
            "Authentication-Results: mx.icloud.com; dmarc=pass\r\n",
            "From: \"Amazon.in Security\" <no-reply@shop-alerts.example>\r\n",
        )));
        assert_eq!(check.trust, SenderTrust::Suspicious);
        assert!(
            check.findings.iter().any(|f| f.contains("amazon.in")),
            "{check:?}"
        );
    }

    #[test]
    fn a_reply_to_a_mailbox_anyone_can_open_is_suspicious() {
        let check = check_sender(&msg(concat!(
            "Authentication-Results: mx.icloud.com; dmarc=pass\r\n",
            "From: Support <support@shop-alerts.example>\r\n",
            "Reply-To: collector@gmail.com\r\n",
        )));
        assert_eq!(check.trust, SenderTrust::Suspicious);
    }

    /// A1 sends from a1.at and takes replies on email.a1.net: worth a note,
    /// not a red banner over a message every check confirmed.
    #[test]
    fn a_reply_to_on_the_senders_other_domain_keeps_the_pass() {
        let check = check_sender(&msg(concat!(
            "Authentication-Results: mx.google.com; dmarc=pass; dkim=pass; spf=pass\r\n",
            "From: A1 Business Team <business-support@a1.at>\r\n",
            "Reply-To: reply-x.500019@email.a1.net\r\n",
        )));
        assert_eq!(check.trust, SenderTrust::Pass);
        assert!(
            check.findings.iter().any(|f| f.contains("email.a1.net")),
            "{check:?}"
        );
    }

    #[test]
    fn an_authenticated_failure_is_never_softened_by_addressing() {
        let check = check_sender(&msg(concat!(
            "Authentication-Results: mx.icloud.com; dmarc=fail\r\n",
            "From: \"Amazon.in\" <account-update@amazon.in>\r\n",
            "Reply-To: collector@gmail.com\r\n",
        )));
        assert_eq!(check.trust, SenderTrust::Fail);
    }

    #[test]
    fn subdomains_count_as_the_same_site() {
        assert!(same_site("mail.amazon.in", "amazon.in"));
        assert!(same_site("amazon.co.uk", "help.amazon.co.uk"));
        assert!(!same_site("amazon.in", "amazon-security.in"));
        assert!(!same_site("amazon.co.uk", "amazon.co"));
    }

    #[test]
    fn sender_sites_stop_at_the_registered_domain() {
        for suffix in ["co.jp", "go.jp", "ed.jp", "lg.jp", "gr.jp", "github.io"] {
            let sender = format!("first.{suffix}");
            let other = format!("second.{suffix}");
            assert!(same_site(&format!("mail.{sender}"), &sender), "{suffix}");
            assert!(!same_site(&other, &sender), "{suffix}");
        }
        assert_eq!(registrable("mail.city.kawasaki.jp"), "city.kawasaki.jp");
        assert_eq!(registrable("mail.a.b.kawasaki.jp"), "a.b.kawasaki.jp");
        assert_eq!(registrable("mail.sender.example"), "sender.example");
    }

    #[test]
    fn a_dkim_pass_for_another_school_does_not_confirm_the_sender() {
        let check = check_sender(&msg(concat!(
            "Authentication-Results: mx.example.net; dkim=pass header.d=first.ed.jp\r\n",
            "From: School <news@second.ed.jp>\r\n",
        )));
        assert_eq!(check.trust, SenderTrust::Unverified);
    }

    #[test]
    fn dkim_coverage_is_read_from_the_passing_domains_h_tag() {
        let sig = |d: &str, h: &str| format!("v=1; a=rsa-sha256; d={d}; s=s1; h={h}; bh=x; b=y");
        let needed = ["list-unsubscribe", "list-unsubscribe-post"];
        let signed = [sig(
            "list.example",
            "From : To:Subject:List-Unsubscribe:\r\n List-Unsubscribe-Post",
        )];
        assert!(dkim_covers(
            &signed,
            &HashSet::from(["list.example"]),
            &needed
        ));
        // The header is signed, but by a domain whose signature was not the
        // one reported passing.
        assert!(!dkim_covers(
            &signed,
            &HashSet::from(["esp.example"]),
            &needed
        ));
        // The passing signature leaves the header out.
        let partial = [sig("list.example", "from:to:subject:list-unsubscribe")];
        assert!(!dkim_covers(
            &partial,
            &HashSet::from(["list.example"]),
            &needed
        ));
        assert!(dkim_covers(
            &partial,
            &HashSet::from(["list.example"]),
            &needed[..1]
        ));
        // A header name that only starts the same is not the header.
        let lookalike = [sig("list.example", "from:list-unsubscribe-x")];
        assert!(!dkim_covers(
            &lookalike,
            &HashSet::from(["list.example"]),
            &needed[..1]
        ));
        assert!(!dkim_covers(
            &[],
            &HashSet::from(["list.example"]),
            &needed[..1]
        ));
    }

    /// RFC 8058 one-click only for a message the provider's DKIM check
    /// vouches for the header of, or one nothing looks wrong about; the rest
    /// open the list's page instead.
    #[test]
    fn one_click_needs_a_signed_header_or_a_sender_with_nothing_wrong() {
        let list = concat!(
            "List-Unsubscribe: <https://list.example/u/1>\r\n",
            "List-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n",
        );
        let check = |auth: &str, extra: &str| {
            check_sender(&msg(&format!(
                "{auth}From: News <news@list.example>\r\n{extra}{list}Subject: s"
            )))
        };
        let signed = "DKIM-Signature: v=1; d=list.example; s=s; h=from:list-unsubscribe:list-unsubscribe-post; bh=x; b=y\r\n";
        let unsigned = "DKIM-Signature: v=1; d=list.example; s=s; h=from:subject; bh=x; b=y\r\n";
        let pass =
            "Authentication-Results: mx.example; dkim=pass header.d=list.example; dmarc=pass\r\n";
        let rogue_reply = "Reply-To: collector@gmail.com\r\n";
        let signed_rogue = format!("{signed}{rogue_reply}");
        let unsigned_rogue = format!("{unsigned}{rogue_reply}");
        for (auth, extra, trust, one_click) in [
            // Nothing wrong with the sender: allowed, signed or not.
            (pass, unsigned, SenderTrust::Pass, true),
            ("", "", SenderTrust::Unverified, true),
            // Something off, but DKIM vouches for the header itself.
            (pass, signed_rogue.as_str(), SenderTrust::Suspicious, true),
            (
                "Authentication-Results: mx.example; dkim=pass header.d=list.example; \
                 dkim=pass header.d=mailer.net; dmarc=pass\r\n",
                signed_rogue.as_str(),
                SenderTrust::Suspicious,
                true,
            ),
            // Something off, and nothing vouches for the header.
            (pass, unsigned_rogue.as_str(), SenderTrust::Suspicious, false),
            (
                "Authentication-Results: mx.example; dkim=pass header.d=mailer.net; \
                 dkim=fail header.d=list.example; dmarc=pass\r\n",
                signed_rogue.as_str(),
                SenderTrust::Suspicious,
                false,
            ),
            (
                "Authentication-Results: mx.example; dkim=fail header.d=list.example; dmarc=fail\r\n",
                signed,
                SenderTrust::Fail,
                false,
            ),
        ] {
            let c = check(auth, extra);
            assert_eq!(c.trust, trust, "{auth}{extra}");
            let u = c.unsubscribe.expect("the list offers a way out");
            assert_eq!(u.one_click.is_some(), one_click, "{auth}{extra}");
            assert_eq!(u.web.as_deref(), Some("https://list.example/u/1"));
        }
    }

    #[test]
    fn display_names_that_state_no_domain_are_left_alone() {
        assert_eq!(domain_in_display_name("Charles Robinson"), None);
        assert_eq!(domain_in_display_name("Accounts Payable"), None);
        assert_eq!(
            domain_in_display_name("billing@apple.com"),
            Some("apple.com".into())
        );
        assert_eq!(
            domain_in_display_name("Amazon.in Security"),
            Some("amazon.in".into())
        );
    }

    #[test]
    fn received_spf_is_used_when_authentication_results_omits_spf() {
        let check = check_sender(&msg(concat!(
            "Received-SPF: fail (domain does not designate sender)\r\n",
            "From: Amazon <account-update@amazon.in>\r\n",
        )));
        assert_eq!(check.trust, SenderTrust::Suspicious);
    }
}
