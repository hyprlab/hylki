//! How a signer's certificate stands now (#847). That a signature fits a
//! message never changes, so it is kept with the message; whether its
//! certificate is trusted, has expired or was revoked does, so it is asked
//! of the keybox each time, by the certificate's fingerprint alone.
//!
//! Revocation is asked separately, and only once a message is on screen: it
//! means downloading the authority's list from an address written in the
//! certificate. Doing that for any mail that arrives would tell a sender it
//! was read, so the check is made only for a certificate already trusted.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::{keybox, run, Certificate, Gpgsm};
use crate::i18n::i18n;
use crate::models::{PgpSignature, PgpStatus, PgpTrust};

/// What the keybox says about a certificate's chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Standing {
    Trusted,
    /// Its chain ends at an authority nobody here trusts.
    Untrusted,
    /// A certificate of its chain is missing or unusable.
    Incomplete,
    Expired,
    Revoked,
}

impl Standing {
    /// From the validity a listing with `--with-validation` gives.
    pub(super) fn of(validity: Option<char>) -> Standing {
        match validity {
            Some('f' | 'u') => Standing::Trusted,
            Some('e') => Standing::Expired,
            Some('r') => Standing::Revoked,
            Some('n') => Standing::Untrusted,
            _ => Standing::Incomplete,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Signer {
    pub(super) standing: Standing,
    pub(super) certificate: Certificate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Revocation {
    Valid,
    Revoked,
    /// Offline, the server is down, or the certificate names no list.
    Unknown,
}

/// The signer and when it was asked, per keybox and fingerprint: a folder
/// of mail from the same few people asks once.
type Memo<T> = Mutex<Option<HashMap<(Gpgsm, String), (T, Instant)>>>;
static SIGNERS: Memo<Signer> = Mutex::new(None);
static REVOCATIONS: Memo<Revocation> = Mutex::new(None);

const SIGNER_KEPT: Duration = Duration::from_secs(10 * 60);
const REVOCATION_KEPT: Duration = Duration::from_secs(12 * 60 * 60);
/// A check that failed is tried again sooner, but not for every message of
/// a conversation read offline.
const FAILURE_KEPT: Duration = Duration::from_secs(10 * 60);

fn recall<T: Clone>(
    memo: &Memo<T>,
    key: &(Gpgsm, String),
    kept: impl Fn(&T) -> Duration,
) -> Option<T> {
    let guard = memo.lock().unwrap_or_else(|e| e.into_inner());
    let (value, at) = guard.as_ref()?.get(key)?;
    (at.elapsed() < kept(value)).then(|| value.clone())
}

fn remember<T>(memo: &Memo<T>, key: (Gpgsm, String), value: T) {
    memo.lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(HashMap::new)
        .insert(key, (value, Instant::now()));
}

/// The trusted authorities changed: every certificate is asked about again.
pub(super) fn forget() {
    *SIGNERS.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The certificate `fingerprint` in the keybox `checking`, and how it
/// stands. Nothing is fetched and nobody is asked anything.
pub(super) fn signer(checking: &Gpgsm, fingerprint: &str) -> Option<Signer> {
    let key = (checking.clone(), fingerprint.to_string());
    if let Some(s) = recall(&SIGNERS, &key, |_| SIGNER_KEPT) {
        return Some(s);
    }
    let certificate = validated(checking, fingerprint, false)?;
    let signer = Signer {
        standing: Standing::of(certificate.validity),
        certificate,
    };
    remember(&SIGNERS, key, signer.clone());
    Some(signer)
}

/// The certificate with its chain validated, and with `online` its
/// revocation too.
fn validated(checking: &Gpgsm, fingerprint: &str, online: bool) -> Option<Certificate> {
    // Kept to what a fingerprint is made of: it came out of the cache.
    if fingerprint.is_empty() || !fingerprint.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let name = format!("0x{fingerprint}");
    let mut args = vec!["--pinentry-mode", "error"];
    if !online {
        args.push("--disable-crl-checks");
    }
    args.extend(["--with-colons", "--with-validation", "--list-keys", &name]);
    let out = run(checking, &args, b"");
    super::parse_certificates(&String::from_utf8_lossy(&out.stdout))
        .into_iter()
        .find(|c| c.fingerprint.eq_ignore_ascii_case(fingerprint))
}

pub(super) fn revocation(checking: &Gpgsm, fingerprint: &str) -> Revocation {
    let key = (checking.clone(), fingerprint.to_string());
    if let Some(r) = recall(&REVOCATIONS, &key, kept) {
        return r;
    }
    let found = match validated(checking, fingerprint, true).and_then(|c| c.validity) {
        Some('f' | 'u') => Revocation::Valid,
        Some('r') => Revocation::Revoked,
        _ => Revocation::Unknown,
    };
    if found == Revocation::Revoked {
        // The keybox remembers it from here on.
        forget();
    }
    remember(&REVOCATIONS, key, found);
    found
}

fn kept(r: &Revocation) -> Duration {
    match r {
        Revocation::Unknown => FAILURE_KEPT,
        _ => REVOCATION_KEPT,
    }
}

/// The fingerprint whose revocation is worth asking about: only a signature
/// that would otherwise be shown as good.
fn to_check(status: &PgpStatus) -> Option<&str> {
    let signed = status.smime.as_ref()?.signed.as_ref()?;
    matches!(
        status.signature,
        PgpSignature::Good {
            trust: PgpTrust::Full,
            ..
        }
    )
    .then_some(signed.fingerprint.as_str())
}

/// `status` with the revocation check already made for its certificate, if
/// one was, and whether it has yet to be made (with [`recheck`], off the main
/// thread).
pub(crate) fn settled(mut status: PgpStatus) -> (PgpStatus, bool) {
    let Some(fingerprint) = to_check(&status) else {
        return (status, false);
    };
    let known = REVOCATIONS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|m| {
            m.iter()
                .find(|((_, f), (r, at))| f == fingerprint && at.elapsed() < kept(r))
                .map(|(_, (r, _))| *r)
        });
    match known {
        Some(r) => {
            apply(&mut status, r);
            (status, false)
        }
        None => (status, true),
    }
}

/// Ask the certificate authority whether the signer's certificate has been
/// revoked, and settle `status` with the answer. Goes to the network.
pub(crate) fn recheck(status: PgpStatus) -> PgpStatus {
    recheck_with(status, &Gpgsm::system())
}

pub(super) fn recheck_with(mut status: PgpStatus, user: &Gpgsm) -> PgpStatus {
    let found = to_check(&status).and_then(|f| Some(revocation(&keybox::checking(user)?, f)));
    if let Some(r) = found {
        apply(&mut status, r);
    }
    status
}

fn apply(status: &mut PgpStatus, found: Revocation) {
    match found {
        Revocation::Valid => {}
        Revocation::Revoked => {
            if let PgpSignature::Good { signer, .. } = &status.signature {
                status.signature = PgpSignature::RevokedKey {
                    signer: signer.clone(),
                };
            }
        }
        // As for signing: a server that does not answer is no reason to
        // doubt the signature, but it is said.
        Revocation::Unknown => {
            let note = i18n("Whether the certificate has been revoked could not be checked.");
            if !status.notes.contains(&note) {
                status.notes.push(note);
            }
        }
    }
}
