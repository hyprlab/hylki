//! Recognising S/MIME mail and opening it for the reader (#847): the three
//! shapes of RFC 8551, one inside the other when a message is signed and
//! encrypted.
//!
//! Decrypting uses the user's own keybox and may ask for a passphrase, so it
//! is only for a message being opened. Checking a signature asks nothing
//! and fetches nothing, and can be done to mail as it arrives.

use super::standing::{self, Signer, Standing};
use super::{keybox, outcome_of, run, run_with_key, Certificate, Gpgsm, Run};
use crate::i18n::{i18n, i18n_f};
use crate::mail::passphrase::{self, Locked, Outcome, Purpose};
use crate::mail::pgp;
use crate::models::{PgpSignature, PgpStatus, PgpTrust, SmimeDetails, SmimeSigned, SmimeVerdict};

/// The S/MIME structure a MIME entity is, if any. Only the whole entity
/// counts: a signed or encrypted part among others is a file like any other,
/// so nothing decrypted is ever shown inside somebody else's HTML.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Shape {
    /// CMS enveloped-data: encrypted.
    Encrypted { der: Vec<u8> },
    /// CMS signed-data with the content inside.
    Opaque { der: Vec<u8> },
    /// `multipart/signed`: the signed part's exact bytes and the signature.
    Detached { data: Vec<u8>, signature: Vec<u8> },
}

/// How many layers are opened: signed, encrypted and signed again (RFC 2634)
/// is the most anything sends.
const LAYERS: usize = 4;

/// Find the S/MIME structure of a raw message or a decrypted entity.
pub(crate) fn detect(raw: &[u8]) -> Option<Shape> {
    use mail_parser::{MessageParser, MimeHeaders, PartType};
    let parsed = MessageParser::default().parse(raw)?;
    let root = parsed.root_part();
    let ct = root.content_type()?;
    let kind = ct.ctype().to_ascii_lowercase();
    let sub = ct.subtype().unwrap_or_default().to_ascii_lowercase();
    if kind == "multipart" && sub == "signed" {
        let PartType::Multipart(children) = &root.body else {
            return None;
        };
        let data = parsed.part(*children.first()?)?;
        let sig = parsed.part(*children.get(1)?)?;
        let sig_type = sig.content_type()?;
        let is_smime = |t: &str| {
            let t = t.trim().to_ascii_lowercase();
            t == "application/pkcs7-signature" || t == "application/x-pkcs7-signature"
        };
        if !is_smime(&format!(
            "{}/{}",
            sig_type.ctype(),
            sig_type.subtype().unwrap_or_default()
        )) {
            return None;
        }
        let data = pgp::signed_bytes(raw, data.offset_header, ct.attribute("boundary")?)?;
        return Some(Shape::Detached {
            data,
            signature: sig.contents().to_vec(),
        });
    }
    let named = root
        .attachment_name()
        .is_some_and(|n| n.to_ascii_lowercase().ends_with(".p7m"));
    let is_p7m = kind == "application"
        && (sub == "pkcs7-mime" || sub == "x-pkcs7-mime" || sub == "octet-stream" && named);
    if !is_p7m {
        return None;
    }
    // By what it is rather than by its `smime-type`, which older Outlook
    // leaves out.
    let der = root.contents();
    match content_type(der)? {
        ENVELOPED | AUTH_ENVELOPED => Some(Shape::Encrypted { der: der.to_vec() }),
        // Certificates alone are signed-data too, with nothing signed.
        SIGNED
            if !ct
                .attribute("smime-type")
                .is_some_and(|t| t.eq_ignore_ascii_case("certs-only")) =>
        {
            Some(Shape::Opaque { der: der.to_vec() })
        }
        _ => None,
    }
}

const SIGNED: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02];
const ENVELOPED: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x03];
const AUTH_ENVELOPED: &[u8] = &[
    0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x10, 0x01, 0x17,
];

/// The object identifier a CMS message opens with: a SEQUENCE (its length in
/// any form, the indefinite one included) whose first field says what it is.
fn content_type(der: &[u8]) -> Option<&[u8]> {
    let rest = der.strip_prefix(&[0x30])?;
    let (&len, rest) = rest.split_first()?;
    let rest = if len > 0x80 {
        rest.get(usize::from(len & 0x7f)..)?
    } else {
        rest
    };
    let rest = rest.strip_prefix(&[0x06])?;
    let (&len, rest) = rest.split_first()?;
    rest.get(..usize::from(len))
}

/// Whether opening `raw` means decrypting something, which may ask for a
/// passphrase. Told without gpgsm.
pub(crate) fn is_encrypted(raw: &[u8]) -> bool {
    encrypted_within(raw, LAYERS)
}

fn encrypted_within(raw: &[u8], layers: usize) -> bool {
    match detect(raw) {
        Some(Shape::Encrypted { .. }) => true,
        Some(Shape::Detached { data, .. }) if layers > 1 => encrypted_within(&data, layers - 1),
        // The content sits readable inside, with its own MIME headers.
        Some(Shape::Opaque { der }) => {
            let has = |needle: &[u8]| {
                der.windows(needle.len())
                    .any(|w| w.eq_ignore_ascii_case(needle))
            };
            has(b"pkcs7-mime")
        }
        _ => false,
    }
}

/// Open a message: decrypt it and check its signature, whichever it has.
/// `None` when it is not S/MIME.
pub(crate) fn unwrap_message(raw: &[u8], user: &Gpgsm) -> Option<pgp::Unwrapped> {
    let mut shape = Some(detect(raw)?);
    let mut encrypted = false;
    let mut signed: Option<SmimeSigned> = None;
    let mut inner = None;
    let mut bcc = String::new();
    for _ in 0..LAYERS {
        let Some(this) = shape.take() else { break };
        let content = match this {
            Shape::Encrypted { der } => {
                encrypted = true;
                // A signature around the encryption covers bytes its maker
                // need not have been able to read.
                signed = None;
                match decrypt(&der, user) {
                    Ok(plain) => plain,
                    Err(failed) => return Some(failed.unwrapped(raw)),
                }
            }
            Shape::Detached { data, signature } => {
                signed = Some(check(user, &signature, Some(&data)).0);
                data
            }
            Shape::Opaque { der } => {
                let (verdict, content) = check(user, &der, None);
                signed = Some(verdict);
                if content.is_empty() {
                    inner = None;
                    break;
                }
                content
            }
        };
        let content = if pgp::looks_like_mime(&content) {
            content
        } else {
            pgp::text_entity(&content)
        };
        shape = detect(&content);
        // Around the signature, on a copy its sender kept.
        if encrypted && bcc.is_empty() {
            bcc = bcc_of(&content);
        }
        inner = Some(content);
    }
    if let Some(s) = &mut signed {
        s.from = pgp::from_address(raw);
    }
    let mut status = match &signed {
        Some(s) => judge(s, user),
        None => PgpStatus {
            smime: Some(SmimeDetails::default()),
            sender_addr: pgp::from_address(raw),
            ..Default::default()
        },
    };
    status.encrypted = encrypted;
    status.decrypted = encrypted && inner.is_some();
    if status.decrypted {
        status
            .notes
            .insert(0, i18n("Decrypted with your certificate."));
        status.subject = inner.as_deref().and_then(pgp::protected_subject);
        status.bcc = bcc;
        // Most S/MIME encryption does not notice a change: whoever can
        // alter the message on its way can add a picture whose address
        // carries the text out as it loads (EFAIL). A signature inside that
        // fits shows nobody did.
        let intact = signed
            .as_ref()
            .is_some_and(|s| s.verdict == SmimeVerdict::Intact);
        if !intact {
            if let Some(d) = &mut status.smime {
                d.remote_blocked = true;
            }
        }
    }
    Some(pgp::Unwrapped { inner, status })
}

/// The Bcc a decrypted entity names.
fn bcc_of(entity: &[u8]) -> String {
    mail_parser::MessageParser::default()
        .parse_headers(entity)
        .map(|p| crate::worker::addr_list(p.bcc()))
        .unwrap_or_default()
}

/// A message that would not decrypt, and what the reader says about it.
struct Undecrypted {
    note: String,
    fix_command: Option<String>,
    cancelled: bool,
}

impl Undecrypted {
    fn because(note: String) -> Self {
        Undecrypted {
            note,
            fix_command: None,
            cancelled: false,
        }
    }

    fn unwrapped(self, raw: &[u8]) -> pgp::Unwrapped {
        pgp::Unwrapped {
            inner: None,
            status: PgpStatus {
                encrypted: true,
                notes: vec![self.note],
                sender_addr: pgp::from_address(raw),
                fix_command: self.fix_command,
                passphrase_cancelled: self.cancelled,
                smime: Some(SmimeDetails::default()),
                ..Default::default()
            },
        }
    }
}

fn decrypt(der: &[u8], user: &Gpgsm) -> Result<Vec<u8>, Undecrypted> {
    if !super::available() {
        return Err(Undecrypted::because(i18n(
            "gpgsm is not installed, so this message cannot be read.",
        )));
    }
    let (out, locked) = run_with_key(user, Purpose::Decrypt, &["--decrypt"], der, |out| {
        let wanted = |reason: &str| outcome_of(reason) == Outcome::NoPinentry;
        encrypted_to(&out.log)
            .into_iter()
            .find(|(_, reason)| reason.is_some_and(wanted))
            .map(|(fingerprint, _)| fingerprint.to_string())
    });
    if out.status().any(|l| l == "DECRYPTION_OKAY") && !out.stdout.is_empty() {
        return Ok(out.stdout);
    }
    let said = out.last_line().unwrap_or("no message").to_string();
    // The last line is about the last recipient, who is often the sender.
    let keys: Vec<&str> = out.log.lines().filter_map(super::key_error).collect();
    tracing::warn!(
        target: "hylki::smime",
        "gpgsm did not decrypt: {said} (session key: {})",
        if keys.is_empty() { "no certificate for it".into() } else { keys.join(", ") }
    );
    if locked == Some(Locked::NotGiven) {
        return Err(Undecrypted {
            cancelled: true,
            ..Undecrypted::because(i18n(
                "The passphrase prompt was cancelled. Open the message again to decrypt it.",
            ))
        });
    }
    if let Some(b) = pgp::agent_blocked(&pgp::Gpg::system()) {
        return Err(Undecrypted {
            fix_command: Some(b.command.clone()),
            ..Undecrypted::because(b.message)
        });
    }
    if locked == Some(Locked::CannotAsk) {
        return Err(Undecrypted::because(passphrase::cannot_ask()));
    }
    let own = || super::own_certificates(user);
    Err(Undecrypted::because(why_not_decrypted(&out.log, &said, own)))
}

/// The certificates in the keybox a message is encrypted to, by fingerprint,
/// with the error gpgsm got using each. It tries them in turn and says
/// nothing of a recipient whose certificate it does not have.
fn encrypted_to(log: &str) -> Vec<(&str, Option<&str>)> {
    let mut found: Vec<(&str, Option<&str>)> = Vec::new();
    for line in log.lines() {
        if let Some(rest) = line.strip_prefix("gpgsm: encrypted to ") {
            // "rsa4096 key <fingerprint>"
            found.extend(rest.rsplit(' ').next().map(|fpr| (fpr, None)));
        } else if let (Some(reason), Some(last)) = (super::key_error(line), found.last_mut()) {
            last.1 = Some(reason);
        }
    }
    found
}

/// What gpgsm's log says kept a message shut, with `own` the certificates
/// the user has the key of. gpgsm has no status line for a missing key: with
/// no certificate for the message it finds none, with a certificate but no
/// key the agent goes on to look for a smart card. It says the same of the
/// other recipients, so what happened to the user's own comes first (#847).
pub(super) fn why_not_decrypted(log: &str, said: &str, own: impl Fn() -> Vec<Certificate>) -> String {
    let tried = encrypted_to(log);
    let failed = || {
        let own = own();
        tried.iter().find_map(|(fpr, reason)| {
            let certificate = own.iter().find(|c| c.fingerprint == *fpr)?;
            Some((certificate.address().to_string(), (*reason)?))
        })
    };
    if log.contains("can't connect to the agent") || log.contains("No agent running") {
        return i18n("gpg-agent is not running, so the message cannot be decrypted.");
    }
    if let Some((address, reason)) = (!tried.is_empty()).then(failed).flatten() {
        return match outcome_of(reason) {
            Outcome::WrongPassphrase => i18n_f(
                "Wrong passphrase for the S/MIME certificate for {address}.",
                &[("address", &address)],
            ),
            _ => i18n_f(
                "The S/MIME certificate for {address} could not decrypt this message: {reason}.",
                &[("address", &address), ("reason", reason)],
            ),
        };
    }
    if log.contains("failed to find the certificate")
        || log.contains("No secret key")
        || log.contains("No SmartCard daemon")
        || log.contains("No such device")
    {
        return i18n("Encrypted to a certificate you do not have.");
    }
    if log.contains("ksba_cms_parse failed") {
        return i18n("The encrypted message is damaged.");
    }
    said.trim_start_matches("gpgsm: ").to_string()
}

/// Check a signature: over `data` when that travels beside it, else over the
/// content inside, which is handed back. No prompt and no network.
fn check(user: &Gpgsm, signature: &[u8], data: Option<&[u8]>) -> (SmimeSigned, Vec<u8>) {
    let Some(checking) = keybox::checking(user) else {
        let mut unchecked = SmimeSigned::default();
        if !super::available() {
            unchecked.verdict = SmimeVerdict::NoGpgsm;
        }
        return (unchecked, Vec::new());
    };
    check_in(&checking, signature, data)
}

fn check_in(checking: &Gpgsm, signature: &[u8], data: Option<&[u8]>) -> (SmimeSigned, Vec<u8>) {
    const QUIET: [&str; 3] = ["--pinentry-mode", "error", "--disable-crl-checks"];
    let out = match data {
        None => {
            let args = [&QUIET[..], &["--output", "-", "--verify"]].concat();
            run(checking, &args, signature)
        }
        Some(data) => {
            // gpgsm refuses a signature that brings content of its own, which
            // could be good and say nothing about the data shown.
            // gpgsm takes the signature as a path and the data on stdin.
            static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let path = checking.home.clone().unwrap_or_default().join(format!(
                "sig-{}-{}.p7s",
                std::process::id(),
                COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            if let Err(e) = std::fs::write(&path, signature) {
                tracing::warn!(target: "hylki::smime", "cannot write {}: {e}", path.display());
                return (SmimeSigned::default(), Vec::new());
            }
            let name = path.to_string_lossy();
            let args = [&QUIET[..], &["--verify", &name, "-"]].concat();
            let out = run(checking, &args, &with_crlf(data));
            let _ = std::fs::remove_file(&path);
            out
        }
    };
    (verdict(&out), out.stdout)
}

/// Signed data always has CRLF line ends (RFC 8551 §3.1.1); a message kept
/// in a file here may have lost them.
fn with_crlf(data: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    if !data.contains(&b'\n') || data.windows(2).any(|w| w == b"\r\n") {
        return data.into();
    }
    let mut out = Vec::with_capacity(data.len() + data.len() / 32);
    for &b in data {
        if b == b'\n' {
            out.push(b'\r');
        }
        out.push(b);
    }
    out.into()
}

/// What gpgsm's status lines say about the signature itself. Its trust lines
/// are not read: [`judge`] asks about the certificate each time.
fn verdict(out: &Run) -> SmimeSigned {
    let mut found = SmimeSigned::default();
    for line in out.status() {
        let mut words = line.split(' ');
        match words.next().unwrap_or_default() {
            "BADSIG" => {
                // Several signers and one that does not fit: altered.
                found.verdict = SmimeVerdict::Altered;
                found.fingerprint = words.next().unwrap_or_default().to_string();
                return found;
            }
            "GOODSIG" | "EXPKEYSIG" | "EXPSIG" | "REVKEYSIG"
                if found.verdict == SmimeVerdict::Unchecked =>
            {
                found.verdict = SmimeVerdict::Intact;
                found.fingerprint = words.next().unwrap_or_default().to_string();
            }
            // VALIDSIG <fingerprint> <date> <time> …
            "VALIDSIG" if found.signed_at.is_none() => {
                found.signed_at = words.nth(2).and_then(super::x509_time);
            }
            _ => {}
        }
    }
    if found.verdict == SmimeVerdict::Unchecked {
        tracing::warn!(
            target: "hylki::smime",
            "gpgsm did not check a signature: {}",
            out.last_line().unwrap_or("no message")
        );
    }
    found
}

/// The verdict on a signature checked now or when the message was cached,
/// with the signer's certificate as it stands today.
pub(crate) fn judge(signed: &SmimeSigned, user: &Gpgsm) -> PgpStatus {
    let signer = (!signed.fingerprint.is_empty())
        .then(|| keybox::checking(user))
        .flatten()
        .and_then(|k| standing::signer(&k, &signed.fingerprint));
    judged(signed, signer)
}

pub(super) fn judged(signed: &SmimeSigned, signer: Option<Signer>) -> PgpStatus {
    let mut notes = Vec::new();
    let name = signer.as_ref().map(|s| signer_name(s, &signed.from));
    let signature = match (signed.verdict, &signer) {
        (SmimeVerdict::Altered, _) => PgpSignature::Bad {
            signer: name.clone().unwrap_or_default(),
        },
        (SmimeVerdict::Intact, Some(s)) => intact(signed, s, name.unwrap_or_default(), &mut notes),
        _ => {
            notes.push(if super::available() {
                i18n("gpgsm could not check the signature.")
            } else {
                i18n("gpgsm is not installed, so the signature cannot be checked.")
            });
            PgpSignature::None
        }
    };
    if let Some(s) = &signer {
        notes.push(i18n_f(
            "Issued by {name}.",
            &[("name", &s.certificate.issuer)],
        ));
    }
    PgpStatus {
        signature,
        notes,
        sender_addr: signed.from.clone(),
        smime: Some(SmimeDetails {
            signed: Some(signed.clone()),
            remote_blocked: false,
            // Without gpgsm every signed message would carry a doubt that
            // is about this computer, not about the message.
            quiet: !super::available(),
        }),
        ..Default::default()
    }
}

/// A signature that fits the message, by a certificate that stands as `s`.
fn intact(signed: &SmimeSigned, s: &Signer, name: String, notes: &mut Vec<String>) -> PgpSignature {
    let from_mismatch =
        !signed.from.is_empty() && !pgp::key_carries(&s.certificate.emails, &signed.from);
    if from_mismatch {
        notes.push(i18n_f(
            "The certificate is not for {addr}, the address this message is from, so the signature does not show who sent it.",
            &[("addr", &signed.from)],
        ));
    }
    match s.standing {
        Standing::Revoked => return PgpSignature::RevokedKey { signer: name },
        // That it is somebody else's says more than that it has expired.
        Standing::Expired if !from_mismatch => {
            let day = |t: i64| crate::datefmt::day_month_year(t);
            let expired = s.certificate.expires.unwrap_or_default();
            notes.push(match signed.signed_at.filter(|t| *t < expired) {
                Some(at) => i18n_f(
                    "The certificate expired on {expired}. The signature gives its date as {signed}, before that.",
                    &[("expired", &day(expired)), ("signed", &day(at))],
                ),
                None => i18n_f(
                    "The certificate expired on {expired}.",
                    &[("expired", &day(expired))],
                ),
            });
            return PgpSignature::ExpiredKey { signer: name };
        }
        Standing::Untrusted => notes.push(i18n(
            "The authority that issued the certificate is not trusted on this computer.",
        )),
        Standing::Incomplete => notes.push(i18n(
            "A certificate between the sender’s and a trusted authority is missing.",
        )),
        Standing::Trusted | Standing::Expired => {}
    }
    PgpSignature::Good {
        signer: name,
        key_id: s.certificate.fingerprint.clone(),
        trust: if s.standing == Standing::Trusted {
            PgpTrust::Full
        } else {
            PgpTrust::Unknown
        },
        from_mismatch,
    }
}

/// "Bob Example <bob@example.org>", with the From address when it is one of
/// the certificate's.
fn signer_name(s: &Signer, from: &str) -> String {
    let c = &s.certificate;
    let address = c
        .emails
        .iter()
        .find(|e| e.eq_ignore_ascii_case(from))
        .or(c.emails.first());
    match address {
        Some(a) if a.eq_ignore_ascii_case(&c.subject) || c.subject.is_empty() => a.clone(),
        Some(a) => format!("{} <{a}>", c.subject),
        None => c.subject.clone(),
    }
}
