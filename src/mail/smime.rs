//! S/MIME through `gpgsm`, the S/MIME half of the GnuPG that OpenPGP
//! already goes through: outgoing mail signed with the user's X.509
//! certificate (#478) and encrypted to its recipients' (#847, in `outbound`),
//! and mail that arrives decrypted and its signature checked (`inbound`). The certificate sits in gpgsm's keybox and
//! its key in gpg-agent, which asks for a passphrase through pinentry, or
//! has Hylki ask where that does not work; Hylki never sees the key.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use super::passphrase::{unlock, Locked, Mode, Outcome, Purpose, SecretKey};
use crate::i18n::i18n;

mod directory;
mod inbound;
#[cfg(test)]
mod inbound_tests;
mod keybox;
mod known;
mod outbound;
mod standing;
#[cfg(test)]
pub(crate) mod test_keybox;

pub(crate) use directory::Directory;
pub(crate) use inbound::{detect, is_encrypted, judge, unwrap_message, Shape};
pub(crate) use keybox::stop;
pub(crate) use known::{certificates_for, correspondents, Known};
pub(crate) use outbound::{own_uses, Encryptor, Obstacles, OwnUses, RecipientCertificate};
pub(crate) use standing::{recheck, settled};

/// A gpgsm to talk to: the user's, or one with its own home (tests).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub(crate) struct Gpgsm {
    /// `GNUPGHOME` for the child process; `None` = the user's own.
    home: Option<PathBuf>,
}

impl Gpgsm {
    /// The user's gpgsm, honoring `HYLKI_GNUPGHOME` as OpenPGP does.
    pub(crate) fn system() -> Gpgsm {
        #[cfg(test)]
        if let Some(gpgsm) = test_keybox::standing_in() {
            return gpgsm;
        }
        Gpgsm {
            home: std::env::var_os("HYLKI_GNUPGHOME").map(PathBuf::from),
        }
    }

    #[cfg(test)]
    pub(crate) fn at(home: PathBuf) -> Gpgsm {
        Gpgsm { home: Some(home) }
    }

    pub(crate) fn command(&self) -> Command {
        let mut c = Command::new("gpgsm");
        c.args(["--batch", "--no-tty", "--status-fd", "2"]);
        if let Some(h) = &self.home {
            c.env("GNUPGHOME", h);
        }
        crate::mail::pgp::sandbox_free_env(&mut c);
        c
    }
}

/// Whether there is a `gpgsm`. Checked once per process.
pub(crate) fn available() -> bool {
    static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AVAILABLE.get_or_init(|| version(&Gpgsm::default()).is_some())
}

/// What one gpgsm run produced.
#[derive(Debug, Default)]
struct Run {
    success: bool,
    stdout: Vec<u8>,
    /// Status (`[GNUPG:] …`) and log lines as gpgsm wrote them, the log in
    /// English whatever the locale.
    log: String,
}

impl Run {
    /// The status lines, prefix stripped.
    fn status(&self) -> impl Iterator<Item = &str> {
        self.log
            .lines()
            .filter_map(|l| l.strip_prefix("[GNUPG:] "))
    }

    /// The last thing gpgsm said, for a failure nobody parsed.
    fn last_line(&self) -> Option<&str> {
        last_line(&self.log)
    }
}

/// The last log line that is not a status line.
fn last_line(log: &str) -> Option<&str> {
    log.lines()
        .rfind(|l| !l.starts_with("[GNUPG:]") && !l.trim().is_empty())
}

/// Run gpgsm with `input` on stdin.
fn run(gpgsm: &Gpgsm, args: &[&str], input: &[u8]) -> Run {
    run_as(gpgsm, Mode::Agent, args, input)
}

/// Run gpgsm for something that needs a private key of the user's, whose
/// passphrase is asked for if it has one. `fingerprint` finds in a run the
/// certificate it could not use. Returned with why the key stayed locked,
/// if it did.
fn run_with_key(
    gpgsm: &Gpgsm,
    purpose: Purpose,
    args: &[&str],
    input: &[u8],
    fingerprint: impl Fn(&Run) -> Option<String>,
) -> (Run, Option<Locked>) {
    let unlocked = unlock(
        &gpgsm.home,
        purpose,
        |mode| run_as(gpgsm, mode, args, input),
        |out| outcome(&out.log),
        |out| {
            let fingerprint = fingerprint(out)?;
            let c = own_certificates(gpgsm)
                .into_iter()
                .find(|c| c.fingerprint == fingerprint)?;
            Some(SecretKey {
                name: c.who(),
                issuer: Some(c.issuer),
                fingerprint: c.fingerprint,
                on_card: false,
            })
        },
    );
    (unlocked.run, unlocked.locked)
}

/// How a run that needed a private key ended. gpgsm has no status line for
/// it, only GnuPG's name for the error in its log.
fn outcome(log: &str) -> Outcome {
    let mut outcome = Outcome::Failed;
    for line in log.lines() {
        let found = if line == "[GNUPG:] DECRYPTION_OKAY"
            || line.starts_with("[GNUPG:] SIG_CREATED ")
        {
            Outcome::Done
        } else if line.starts_with("gpgsm: setting pinentry mode 'loopback' failed") {
            Outcome::NotTaken
        } else if let Some(reason) = key_error(line) {
            outcome_of(reason)
        } else {
            continue;
        };
        outcome = outcome.max(found);
    }
    outcome
}

/// GnuPG's name for what kept a key from being used, on the line that says
/// so.
fn key_error(line: &str) -> Option<&str> {
    let reason = line
        .strip_prefix("gpgsm: error decrypting session key: ")
        .or_else(|| line.strip_prefix("gpgsm: error creating signature: "))?;
    // Where it came from may follow: "Permission denied <Pinentry>".
    Some(reason.split(" <").next().unwrap_or(reason).trim())
}

fn outcome_of(reason: &str) -> Outcome {
    match reason {
        "Operation cancelled" | "Operation fully cancelled" | "Timeout" => Outcome::Cancelled,
        "No pinentry" => Outcome::NoPinentry,
        "Bad passphrase" | "Bad PIN" => Outcome::WrongPassphrase,
        // A certificate without its key: the agent goes on to look for a
        // smart card. Depending on the setup it says "No SmartCard daemon"
        // or "No such device".
        "No secret key" | "No SmartCard daemon" | "No such device" => Outcome::Failed,
        _ => Outcome::Stuck,
    }
}

/// [`run`], with the passphrase from where `mode` says.
fn run_as(gpgsm: &Gpgsm, mode: Mode, args: &[&str], input: &[u8]) -> Run {
    let failed = |e: std::io::Error| Run {
        log: format!("gpgsm: {e}"),
        ..Default::default()
    };
    let mut command = gpgsm.command();
    // Kept open until gpgsm has it.
    let _passphrase = match mode.apply(&mut command) {
        Ok(pipe) => pipe,
        Err(e) => return failed(e),
    };
    let spawned = command
        .args(args)
        // The log lines are read, so they have to be in English. No "en"
        // translation exists, so this gives the untranslated text and leaves
        // the locale, which gpgsm hands on to pinentry, as it is.
        .env("LANGUAGE", "en")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => return failed(e),
    };
    // Fed from a thread: gpgsm may write before it has read everything, and
    // a pipe full both ways is a deadlock.
    let stdin = child.stdin.take();
    let input = input.to_vec();
    let feeder = std::thread::spawn(move || {
        if let Some(mut s) = stdin {
            let _ = s.write_all(&input);
        }
    });
    let out = child.wait_with_output();
    let _ = feeder.join();
    let out = match out {
        Ok(o) => o,
        Err(e) => return failed(e),
    };
    let log = String::from_utf8_lossy(&out.stderr).into_owned();
    for line in log.lines().filter(|l| !l.starts_with("gpgsm: DBG:")) {
        tracing::debug!(target: "hylki::smime", "{line}");
    }
    Run {
        success: out.status.success(),
        stdout: out.stdout,
        log,
    }
}

/// Why gpgsm would not sign, from the reason on its `INV_SGNR` line, so
/// the sender hears what to do rather than gpgsm's last words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SignError {
    /// No certificate names the address.
    NoCertificate,
    /// A certificate names it, but gpg-agent has no usable key for it.
    NoPrivateKey,
    Revoked,
    Expired,
    /// Its chain ends at a root missing from `trustlist.txt`.
    NotTrusted,
    /// The certificate of the authority that issued it is not in gpgsm.
    MissingIssuer,
    /// Anything else, in gpgsm's words.
    Other(String),
}

/// A detached CMS signature (DER) over `data` by the user's certificate for
/// `address`, with the `micalg` value RFC 8551 wants beside it
/// ("sha-256"), read from gpgsm's SIG_CREATED line. The certificate chain,
/// all but the root, travels inside the signature.
///
/// gpgsm checks the certificate's revocation list before it signs, and
/// refuses when it cannot fetch one: offline, behind a proxy, or with a
/// certificate authority that is down. That check is tried first; when it
/// is what failed, the signature is made without it, as Thunderbird goes
/// ahead when a revocation server does not answer. A certificate the list
/// says is revoked is still refused, also when only an earlier check could
/// read the list: gpgsm marks the certificate in its keybox.
pub(crate) fn sign_detached(
    gpgsm: &Gpgsm,
    data: &[u8],
    address: &str,
) -> Result<(Vec<u8>, &'static str), SignError> {
    let certificate = certificate_for(gpgsm, address);
    let signer = &match &certificate {
        Some(c) => format!("0x{}", c.fingerprint),
        // In angle brackets the whole address has to match: without them
        // gpgsm takes ann@example.org for part of joann@example.org.
        None => format!("<{address}>"),
    };
    match run_sign(gpgsm, data, signer, false) {
        Err(Refused {
            crl_failed: true, ..
        }) => {
            if certificate.is_some_and(|c| c.revoked) {
                return Err(SignError::Revoked);
            }
            tracing::info!("gpgsm could not check the revocation list; signing without it");
            run_sign(gpgsm, data, signer, true).map_err(|r| r.error)
        }
        other => other.map_err(|r| r.error),
    }
}

/// The user's certificate for `address`, to be named to gpgsm by its
/// fingerprint. gpgsm's own search by address misses one that has the
/// address only in its subject when the keybox is keyboxd (#843), and
/// refuses to choose between an old certificate and its renewal. With no
/// private key for any of them, a certificate without one is returned, so
/// that gpgsm says that is what is missing.
fn certificate_for(gpgsm: &Gpgsm, address: &str) -> Option<Certificate> {
    ["--list-secret-keys", "--list-keys"]
        .iter()
        .find_map(|list| best_for(certificates(gpgsm, list), address))
}

/// The certificate to sign with among those naming `address`: one made for
/// signing, still valid, and the last to expire.
fn best_for(certificates: Vec<Certificate>, address: &str) -> Option<Certificate> {
    certificates
        .into_iter()
        .filter(|c| c.emails.iter().any(|e| e.eq_ignore_ascii_case(address)))
        .max_by_key(|c| (c.signs, !c.unusable, c.expires))
}

struct Refused {
    error: SignError,
    /// The revocation list could not be fetched, checked or was out of date.
    crl_failed: bool,
}

fn run_sign(
    gpgsm: &Gpgsm,
    data: &[u8],
    signer: &str,
    skip_crl: bool,
) -> Result<(Vec<u8>, &'static str), Refused> {
    let mut args = vec!["--detach-sign", "--local-user", signer];
    if skip_crl {
        args.insert(0, "--disable-crl-checks");
    }
    let (out, locked) = run_with_key(gpgsm, Purpose::Sign, &args, data, |_| {
        signer.strip_prefix("0x").map(str::to_string)
    });
    if let Some(locked) = locked {
        return Err(Refused {
            error: SignError::Other(locked.not_signed()),
            crl_failed: false,
        });
    }
    let created = out.status().find_map(|l| l.strip_prefix("SIG_CREATED "));
    match created {
        Some(rest) if out.success && !out.stdout.is_empty() => {
            let micalg = micalg(rest);
            Ok((out.stdout, micalg))
        }
        _ => Err(refusal(&out.log)),
    }
}

/// What gpgsm's status and log lines say went wrong. The `INV_SGNR`
/// reasons are GnuPG's (doc/DETAILS). A failed revocation check comes with
/// whatever reason the check itself failed for, "not found" (1) among them,
/// so it is told by the log line gpgsm writes for it. 11 comes only from
/// that check, and 12 from it or from the certificate's own chain, where
/// trying again without the check gives 12 again (#844).
fn refusal(stderr: &str) -> Refused {
    let reason = stderr
        .lines()
        .find_map(|l| l.strip_prefix("[GNUPG:] INV_SGNR "))
        .and_then(|rest| rest.split(' ').next());
    let last_line = last_line(stderr);
    tracing::warn!(
        reason = reason.unwrap_or("none"),
        "gpgsm did not sign: {}",
        last_line.unwrap_or("no message")
    );
    // The log line too: when a later check in the chain fails, the reason
    // is that one's and no longer 4. A revoked certificate stays refused
    // whatever else went wrong.
    let revoked = reason == Some("4") || stderr.contains("certificate has been revoked");
    let crl_failed = !revoked
        && (matches!(reason, Some("6" | "7" | "11" | "12"))
            || stderr.contains("checking the CRL failed")
            || (matches!(reason, Some("0") | None) && stderr.contains("dirmngr")));
    let error = match reason {
        _ if revoked => SignError::Revoked,
        Some("1") => SignError::NoCertificate,
        Some("5") => SignError::Expired,
        Some("9") => SignError::NoPrivateKey,
        Some("10") => SignError::NotTrusted,
        Some("12") => SignError::MissingIssuer,
        _ => SignError::Other(
            last_line
                .map(str::to_string)
                .unwrap_or_else(|| i18n("gpgsm did not sign the message.")),
        ),
    };
    Refused { error, crl_failed }
}

/// RFC 8551's name for the hash in `SIG_CREATED <type> <pk algo> <hash
/// algo> …`, which gives libgcrypt's number for it.
fn micalg(sig_created: &str) -> &'static str {
    match sig_created.split(' ').nth(2) {
        Some("2") => "sha-1",
        Some("9") => "sha-384",
        Some("10") => "sha-512",
        Some("11") => "sha-224",
        _ => "sha-256",
    }
}

/// A certificate in gpgsm's keybox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Certificate {
    /// The subject's common name, or the whole subject without one.
    pub(crate) subject: String,
    pub(crate) emails: Vec<String>,
    /// The issuer's common name, or its whole name.
    pub(crate) issuer: String,
    pub(crate) fingerprint: String,
    pub(crate) expires: Option<i64>,
    /// gpgsm's validity field says so, from the last list it could read.
    pub(crate) revoked: bool,
    /// Revoked or expired, as gpgsm's validity field says.
    pub(crate) unusable: bool,
    /// Its key usage allows signing: some authorities issue one certificate
    /// for signing and another for encryption.
    pub(crate) signs: bool,
    /// Its key usage allows encryption.
    pub(crate) encrypts: bool,
    /// It is for signing other certificates.
    pub(crate) authority: bool,
    /// The letter in gpgsm's validity field (doc/DETAILS). Its chain has
    /// been checked only where the listing asked for that.
    pub(crate) validity: Option<char>,
}

impl Certificate {
    /// Who it is for: "Ann Example <ann@example.org>".
    pub(crate) fn who(&self) -> String {
        match self.emails.first() {
            Some(addr) if *addr != self.subject => format!("{} <{addr}>", self.subject),
            _ => self.subject.clone(),
        }
    }

    /// Its first address, or the subject of one without.
    fn address(&self) -> &str {
        self.emails.first().unwrap_or(&self.subject)
    }
}

/// gpgsm's version ("2.4.9"), or `None` when there is no gpgsm.
pub(crate) fn version(gpgsm: &Gpgsm) -> Option<String> {
    let out = gpgsm.command().arg("--version").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .next()?
        .split_whitespace()
        .last()
        .map(str::to_string)
}

/// The certificates gpgsm can sign with, for Settings → Encryption.
pub(crate) fn own_certificates(gpgsm: &Gpgsm) -> Vec<Certificate> {
    certificates(gpgsm, "--list-secret-keys")
}

fn certificates(gpgsm: &Gpgsm, list: &str) -> Vec<Certificate> {
    let Ok(out) = gpgsm.command().args(["--with-colons", list]).output() else {
        return Vec::new();
    };
    parse_certificates(&String::from_utf8_lossy(&out.stdout))
}

/// `--with-colons` records for X.509 (doc/DETAILS): `crs` opens a
/// certificate with its issuer in field 10, `fpr` names it, and its `uid`
/// records are the subject and then its addresses.
fn parse_certificates(text: &str) -> Vec<Certificate> {
    let mut out: Vec<Certificate> = Vec::new();
    let mut expect_fpr = false;
    for line in text.lines() {
        let f: Vec<&str> = line.split(':').collect();
        let field = |i: usize| f.get(i).copied().unwrap_or("");
        match f.first().copied() {
            Some("crs") | Some("crt") => {
                let expires = x509_time(field(6));
                out.push(Certificate {
                    subject: String::new(),
                    emails: Vec::new(),
                    issuer: common_name(&unescape(field(9))),
                    fingerprint: String::new(),
                    expires,
                    revoked: field(1).starts_with('r'),
                    unusable: field(1).starts_with(['r', 'e'])
                        || expires.is_some_and(|e| e <= crate::datefmt::now()),
                    signs: field(11).contains('s'),
                    encrypts: field(11).contains('e'),
                    authority: field(11).contains('c') && !field(11).contains('e'),
                    validity: field(1).chars().next(),
                });
                expect_fpr = true;
            }
            Some("fpr") if expect_fpr => {
                if let Some(c) = out.last_mut() {
                    c.fingerprint = field(9).to_string();
                }
                expect_fpr = false;
            }
            Some("uid") => {
                if let Some(c) = out.last_mut() {
                    let uid = unescape(field(9));
                    if let Some(addr) = uid.strip_prefix('<').and_then(|u| u.strip_suffix('>')) {
                        c.emails.push(addr.to_string());
                    } else if c.subject.is_empty() {
                        c.subject = common_name(&uid);
                    }
                }
            }
            _ => {}
        }
    }
    out.retain(|c| !c.fingerprint.is_empty());
    out
}

/// gpgsm writes a colon in a name as `\x3a`.
fn unescape(s: &str) -> String {
    s.replace("\\x3a", ":")
}

/// The `CN=` part of a distinguished name, or the whole name.
fn common_name(dn: &str) -> String {
    dn.split(',')
        .find_map(|part| part.trim().strip_prefix("CN="))
        .map(str::to_string)
        .unwrap_or_else(|| dn.to_string())
}

/// gpgsm's time: `20280101T000000` in UTC, or seconds since 1970.
fn x509_time(s: &str) -> Option<i64> {
    if s.is_empty() {
        return None;
    }
    if s.bytes().all(|b| b.is_ascii_digit()) {
        return s.parse().ok().filter(|t: &i64| *t > 0);
    }
    chrono::NaiveDateTime::parse_from_str(s, "%Y%m%dT%H%M%S")
        .ok()
        .map(|t| t.and_utc().timestamp())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn micalg_follows_the_hash_gpgsm_used() {
        assert_eq!(micalg("D 1 8 00 20261123T144859 FPR"), "sha-256");
        assert_eq!(micalg("D 1 10 00 20261123T144859 FPR"), "sha-512");
        assert_eq!(micalg("D 1 2 00 20261123T144859 FPR"), "sha-1");
    }

    /// gpgsm 2.4.9's own output, from a certificate missing from the
    /// keybox and from one whose revocation list could not be fetched.
    #[test]
    fn refusals_are_told_apart() {
        let missing = "gpgsm: can't sign using 'a@b.invalid': No public key\n\
                       [GNUPG:] INV_SGNR 1 a@b.invalid\n[GNUPG:] INV_RECP 1 a@b.invalid\n";
        let r = refusal(missing);
        assert_eq!(r.error, SignError::NoCertificate);
        assert!(!r.crl_failed);

        let crl = "gpgsm: certificate #2F27/CN=Test CA\n\
                   gpgsm: checking the CRL failed: Server indicated a failure\n\
                   gpgsm: can't sign using 'a@b.invalid': Server indicated a failure\n\
                   [GNUPG:] INV_SGNR 0 a@b.invalid\n";
        let r = refusal(crl);
        assert!(r.crl_failed);
        assert_eq!(
            r.error,
            SignError::Other(
                "gpgsm: can't sign using 'a@b.invalid': Server indicated a failure".into()
            )
        );

        let revoked = "gpgsm: dirmngr cache-only key lookup\n[GNUPG:] INV_SGNR 4 a@b.invalid\n";
        let r = refusal(revoked);
        assert_eq!(r.error, SignError::Revoked);
        assert!(!r.crl_failed, "a revoked certificate is not retried");
    }

    /// The revocation check's own failures, each under another reason, are
    /// retried without it; a certificate it found revoked first is not (#844).
    #[test]
    fn a_failed_revocation_check_is_told_from_a_missing_certificate() {
        let not_found = "gpgsm: certificate #00CA/CN=Test Sub\n\
                         gpgsm: checking the CRL failed: Not found\n\
                         gpgsm: can't sign using '0xAB': No public key\n\
                         [GNUPG:] INV_SGNR 1 0xAB\n";
        assert!(refusal(not_found).crl_failed);
        let missing = "[GNUPG:] INV_SGNR 11 0xAB\n";
        assert!(refusal(missing).crl_failed);

        let revoked_first = "gpgsm: certificate has been revoked: 2026-12-01\n\
                             gpgsm: checking the CRL failed: Missing certificate\n\
                             [GNUPG:] INV_SGNR 11 0xAB\n";
        let r = refusal(revoked_first);
        assert_eq!(r.error, SignError::Revoked);
        assert!(!r.crl_failed);

        let no_key = "gpgsm: can't sign using '0xAB': No secret key\n[GNUPG:] INV_SGNR 9 0xAB\n";
        let r = refusal(no_key);
        assert_eq!(r.error, SignError::NoPrivateKey);
        assert!(!r.crl_failed);

        let issuer = "gpgsm: issuer certificate not found\n[GNUPG:] INV_SGNR 12 0xAB\n";
        assert_eq!(refusal(issuer).error, SignError::MissingIssuer);
    }

    #[test]
    fn the_best_certificate_for_the_address_signs() {
        let cert =
            |fpr: &str, email: &str, expires: i64, signs: bool, unusable: bool| Certificate {
                subject: String::new(),
                emails: vec![email.into()],
                issuer: String::new(),
                fingerprint: fpr.into(),
                expires: Some(expires),
                revoked: unusable,
                unusable,
                signs,
                encrypts: false,
                authority: false,
                validity: None,
            };
        let all = vec![
            cert("OLD", "Jane@Example.org", 10, true, false),
            cert("RENEWED", "Jane@Example.org", 20, true, false),
            cert("ENCRYPTS", "Jane@Example.org", 30, false, false),
            cert("REVOKED", "Jane@Example.org", 40, true, true),
            cert("OTHER", "mary-jane@example.org", 50, true, false),
        ];
        let best = |addr| best_for(all.clone(), addr).map(|c| c.fingerprint);
        assert_eq!(best("jane@example.org").as_deref(), Some("RENEWED"));
        assert_eq!(best("ane@example.org"), None);
    }

    /// gpgsm 2.4.9's listing of a self-signed certificate.
    #[test]
    fn reads_the_certificates_gpgsm_lists() {
        let text = "/tmp/gh/pubring.kbx\n\
            ---------------------\n\
            crs:n:2048:1:DF93FEDE2F7C57ED:20261212T142410:20280101T000000:172034EA42F0189D::CN=Sam Test,O=Example,C=FI::esES::::::23:\n\
            fpr:::::::::CA34DBB32ACB95166619B398DF93FEDE2F7C57ED:::CA34DBB32ACB95166619B398DF93FEDE2F7C57ED:\n\
            grp:::::::::237FF1137666D2D7CCF2BB3B6B9F5AEA2B896287:\n\
            uid:n::::::::CN=Sam Test,O=Example,C=FI:::\n\
            uid:n::::::::<sam@example.org>::\n";
        let certs = parse_certificates(text);
        assert_eq!(certs.len(), 1);
        let c = &certs[0];
        assert_eq!(c.subject, "Sam Test");
        assert_eq!(c.issuer, "Sam Test");
        assert_eq!(c.emails, vec!["sam@example.org".to_string()]);
        assert_eq!(c.fingerprint, "CA34DBB32ACB95166619B398DF93FEDE2F7C57ED");
        assert_eq!(c.expires, Some(1830297600));
        assert!(!c.unusable);
        assert!(c.signs && c.encrypts);
    }
}
