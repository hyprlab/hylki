//! Checking signatures gpg cannot: made by a v6 key, by a key using an
//! algorithm only RFC 9580 defines, or by a key gpg does not have and
//! Sequoia's stores do. The verdict comes out as the [`Outcome`] gpg's
//! status lines give, so the reader shows it the same way.

use std::io::Read;

use sequoia_openpgp as openpgp;

use openpgp::cert::prelude::*;
use openpgp::packet::Packet;
use openpgp::parse::stream::{
    DetachedVerifierBuilder, GoodChecksum, MessageLayer, MessageStructure, VerificationError,
    VerificationHelper, VerifierBuilder,
};
use openpgp::parse::{PacketParser, PacketParserResult, Parse};
use openpgp::policy::StandardPolicy;
use openpgp::types::{PublicKeyAlgorithm, RevocationStatus};
use openpgp::KeyHandle;

use super::hex;
use super::store::{valid_user_ids, Store};
use crate::mail::pgp::status::Outcome;
use crate::mail::pgp::Gpg;
use crate::models::PgpTrust;

/// Whether armoured or binary signature data holds a signature for this
/// module: one gpg cannot read, or one by a key that is in the stores and
/// not in gpg's keyring, as the keys `sq` makes and imports are.
fn signature_for_sequoia(gpg: &Gpg, data: &[u8]) -> bool {
    let Ok(mut ppr) = PacketParser::from_bytes(data) else {
        return false;
    };
    while let PacketParserResult::Some(pp) = ppr {
        if let Packet::Signature(sig) = &pp.packet {
            if sig.version() >= 6
                || matches!(
                    sig.pk_algo(),
                    PublicKeyAlgorithm::Ed25519 | PublicKeyAlgorithm::Ed448
                )
                || sig.get_issuers().iter().any(|h| keeps(gpg, &h.to_hex()))
            {
                return true;
            }
        }
        match pp.recurse() {
            Ok((_, next)) => ppr = next,
            Err(_) => return false,
        }
    }
    false
}

/// Whether the store that goes with `gpg`, or Hylki's own of found keys,
/// has the key `id` names (a fingerprint or a key id, a subkey's too).
pub(crate) fn keeps(gpg: &Gpg, id: &str) -> bool {
    let has = |gpg: &Gpg| Store::of(gpg).is_some_and(|s| s.find(id).is_some());
    has(gpg) || gpg.found_keyring_if_any().is_some_and(|found| has(&found))
}

/// A PGP/MIME detached signature over `data`, checked against the store
/// that goes with `gpg` and then Hylki's own of found keys. With it,
/// whether the key was a found one. `None` when the signature is not for
/// this module (see [`signature_for_sequoia`]).
pub(crate) fn verify_detached(gpg: &Gpg, data: &[u8], signature: &[u8]) -> Option<(Outcome, bool)> {
    if !signature_for_sequoia(gpg, signature) {
        return None;
    }
    let policy = StandardPolicy::new();
    let helper = Helper::new(gpg);
    let mut v = DetachedVerifierBuilder::from_bytes(signature)
        .ok()?
        .with_policy(&policy, None, helper)
        .ok()?;
    let _ = v.verify_bytes(data);
    Some(v.into_helper().finish())
}

/// A clear-signed block (RFC 9580 §7) whose signature gpg cannot check:
/// the verdict, the signed text, and whether the key was a found one.
pub(crate) fn verify_cleartext(gpg: &Gpg, text: &[u8]) -> Option<(Outcome, Vec<u8>, bool)> {
    let block = cleartext_block(text)?;
    let sig_start = find(block, b"-----BEGIN PGP SIGNATURE-----")?;
    if !signature_for_sequoia(gpg, &block[sig_start..]) {
        return None;
    }
    read_with(gpg, block)
}

/// A signed (or plain) message as gpg's `--unwrap` leaves a decrypted one:
/// gpg decrypts mail from a v6 sender but stops at the signature inside,
/// and hands it over whole. The verdict, the message itself, and whether
/// the key was a found one; `None` when it is not OpenPGP data.
pub(crate) fn read_signed(gpg: &Gpg, unwrapped: &[u8]) -> Option<(Outcome, Vec<u8>, bool)> {
    read_with(gpg, unwrapped)
}

fn read_with(gpg: &Gpg, message: &[u8]) -> Option<(Outcome, Vec<u8>, bool)> {
    let policy = StandardPolicy::new();
    let helper = Helper::new(gpg);
    let mut v = VerifierBuilder::from_bytes(message)
        .ok()?
        .with_policy(&policy, None, helper)
        .ok()?;
    let mut out = Vec::new();
    v.read_to_end(&mut out).ok()?;
    let (outcome, found) = v.into_helper().finish();
    Some((outcome, out, found))
}

/// The clear-signed block in a text body, from its first line to the end
/// of the signature.
fn cleartext_block(text: &[u8]) -> Option<&[u8]> {
    let begin = find(text, b"-----BEGIN PGP SIGNED MESSAGE-----")?;
    let end_marker = b"-----END PGP SIGNATURE-----";
    let end = begin + find(&text[begin..], end_marker)? + end_marker.len();
    Some(&text[begin..end])
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Hands the verifier the keys from both stores and keeps its verdict.
pub(super) struct Helper {
    main: Option<Store>,
    found: Option<Store>,
    /// The keyring to ask for a signer neither store has, for a message
    /// only Sequoia could decrypt: the signer's key may well be in gpg.
    gpg: Option<Gpg>,
    /// The keys gpg handed over.
    from_gpg: Vec<openpgp::Fingerprint>,
    verdict: Option<Verdict>,
}

/// The first signature's verdict, with the key that made it when the
/// stores had it.
struct Verdict {
    outcome: Outcome,
    cert: Option<Cert>,
}

impl Helper {
    pub(super) fn new(gpg: &Gpg) -> Helper {
        Helper {
            main: Store::of(gpg),
            found: gpg.found_keyring_if_any().as_ref().and_then(Store::of),
            gpg: None,
            from_gpg: Vec::new(),
            verdict: None,
        }
    }

    /// Ask gpg too for a signer the stores lack.
    pub(super) fn with_gpg(mut self, gpg: &Gpg) -> Helper {
        self.gpg = Some(gpg.clone());
        self
    }

    /// The verdict, trusted as far as the user's store (or gpg, for a key
    /// it handed over) says, and whether the key came from the store of
    /// found keys, which nobody vouched for.
    pub(super) fn finish(self) -> (Outcome, bool) {
        let Some(Verdict { mut outcome, cert }) = self.verdict else {
            return (Outcome::default(), false);
        };
        let Some(cert) = cert else {
            return (outcome, false);
        };
        let fpr = hex(&cert.fingerprint());
        if let Some(gpg) = self.gpg.as_ref().filter(|_| self.from_gpg.contains(&cert.fingerprint())) {
            let trusted = crate::mail::pgp::keys::signing_key(gpg, &fpr)
                .is_some_and(|k| k.validity.trusted());
            outcome.trust = Some(if trusted {
                PgpTrust::Full
            } else {
                PgpTrust::Unknown
            });
            return (outcome, false);
        }
        let in_main = self.main.as_ref().is_some_and(|s| s.holds(&fpr));
        let trusted = in_main
            && self
                .main
                .as_ref()
                .and_then(|s| s.key(&fpr))
                .is_some_and(|k| k.validity.trusted());
        outcome.trust = Some(if trusted {
            PgpTrust::Full
        } else {
            PgpTrust::Unknown
        });
        (outcome, !in_main)
    }
}

impl VerificationHelper for Helper {
    fn get_certs(&mut self, ids: &[KeyHandle]) -> openpgp::Result<Vec<Cert>> {
        let mut certs: Vec<Cert> = Vec::new();
        for store in [&self.main, &self.found].into_iter().flatten() {
            for id in ids {
                if let Some(c) = store.find(&id.to_hex()) {
                    if !certs.iter().any(|h| h.fingerprint() == c.fingerprint()) {
                        certs.push(c);
                    }
                }
            }
        }
        if let (Some(gpg), true) = (&self.gpg, certs.is_empty()) {
            for id in ids {
                let out = crate::mail::pgp::run(gpg, &["--export", &id.to_hex()], b"", None);
                if let Ok(c) = Cert::from_bytes(&out.stdout) {
                    self.from_gpg.push(c.fingerprint());
                    certs.push(c);
                }
            }
        }
        Ok(certs)
    }

    fn check(&mut self, structure: MessageStructure) -> openpgp::Result<()> {
        for layer in structure {
            if let MessageLayer::SignatureGroup { results } = layer {
                if let Some(first) = results.into_iter().next() {
                    self.verdict = Some(verdict(first));
                    return Ok(());
                }
            }
        }
        Ok(())
    }
}

/// One signature's result in gpg's words.
fn verdict(result: Result<GoodChecksum, VerificationError>) -> Verdict {
    let mut outcome = Outcome::default();
    let named = |kind: &str, key: &openpgp::KeyID, cert: &Cert| {
        let uid = valid_user_ids(cert).into_iter().next().unwrap_or_default();
        Some((kind.to_string(), key.to_hex().to_ascii_uppercase(), uid))
    };
    let cert = match result {
        Ok(GoodChecksum { ka, .. }) => {
            let cert = ka.cert().clone();
            outcome.sig = named("GOODSIG", &ka.key().keyid(), &cert);
            outcome.fingerprint = Some(hex(&cert.fingerprint()));
            Some(cert)
        }
        Err(VerificationError::MissingKey { sig }) => {
            outcome.missing_key = sig
                .get_issuers()
                .first()
                .map(|h| h.to_hex().to_ascii_uppercase());
            None
        }
        Err(VerificationError::BadKey { ka, .. }) => {
            let cert = ka.cert().clone();
            let vc = ka.valid_cert();
            let kind = if matches!(vc.revocation_status(), RevocationStatus::Revoked(_)) {
                "REVKEYSIG"
            } else if vc.alive().is_err() || ka.alive().is_err() {
                "EXPKEYSIG"
            } else {
                "BADSIG"
            };
            outcome.sig = named(kind, &ka.key().keyid(), &cert);
            outcome.fingerprint = Some(hex(&cert.fingerprint()));
            Some(cert)
        }
        Err(VerificationError::BadSignature { sig, ka, .. }) => {
            let cert = ka.cert().clone();
            let expired = sig
                .signature_expiration_time()
                .is_some_and(|t| t <= std::time::SystemTime::now());
            let kind = if expired { "EXPSIG" } else { "BADSIG" };
            outcome.sig = named(kind, &ka.key().keyid(), &cert);
            outcome.fingerprint = Some(hex(&cert.fingerprint()));
            Some(cert)
        }
        Err(VerificationError::UnboundKey { sig, cert, .. }) => {
            let key = sig
                .issuers()
                .next()
                .cloned()
                .unwrap_or_else(|| cert.keyid());
            outcome.sig = named("BADSIG", &key, cert);
            Some(cert.clone())
        }
        // Damaged, or of a kind nobody can check: no verdict, as gpg gives none.
        Err(_) => None,
    };
    Verdict { outcome, cert }
}
