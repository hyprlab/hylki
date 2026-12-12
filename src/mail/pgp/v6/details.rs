//! What a key in Sequoia's stores is made of, for the details dialog and
//! the composer's list of keys (#759): see `crate::mail::pgp::details`.

use std::collections::HashSet;

use sequoia_openpgp as openpgp;

use openpgp::cert::prelude::*;
use openpgp::crypto::mpi::PublicKey;
use openpgp::packet::key::{KeyParts, KeyRole};
use openpgp::packet::Key;
use openpgp::policy::StandardPolicy;
use openpgp::types::RevocationStatus;
use openpgp::Fingerprint;

use super::hex;
use super::store::unix;
use crate::mail::pgp::details::{curve_name, KeyDetails, KeyPart, PartState, Usage, UserIdDetails};
use crate::mail::pgp::keys::{KeyInfo, KeyValidity};

/// A key's algorithm the way gpg's are named here: the curve for the
/// older elliptic-curve keys, whose algorithm alone ("EdDSA") does not
/// say which.
pub(super) fn algorithm<P: KeyParts, R: KeyRole>(key: &Key<P, R>) -> String {
    match key.mpis() {
        PublicKey::RSA { n, .. } => format!("RSA {}", n.bits()),
        PublicKey::DSA { p, .. } => format!("DSA {}", p.bits()),
        PublicKey::ElGamal { p, .. } => format!("ElGamal {}", p.bits()),
        PublicKey::EdDSA { curve, .. }
        | PublicKey::ECDSA { curve, .. }
        | PublicKey::ECDH { curve, .. } => curve_name(&curve.to_string()),
        _ => key.pk_algo().to_string(),
    }
}

/// The certificate's version, and the algorithms of its primary key and
/// of the subkeys still in use, each once.
pub(super) fn kind(cert: &Cert) -> (u8, Vec<String>) {
    let primary = cert.primary_key().key();
    let mut algorithms = vec![algorithm(primary)];
    let policy = StandardPolicy::new();
    if let Ok(vc) = cert.with_policy(&policy, None) {
        for ka in vc.keys().subkeys().alive().revoked(false) {
            let a = algorithm(ka.key());
            if !algorithms.contains(&a) {
                algorithms.push(a);
            }
        }
    }
    (primary.version(), algorithms)
}

/// The whole certificate, `info` being how the store lists it and `held`
/// the keys whose secret half Sequoia's key store has.
pub(super) fn details(cert: &Cert, info: &KeyInfo, held: &HashSet<Fingerprint>) -> KeyDetails {
    let policy = StandardPolicy::new();
    let parts = cert
        .keys()
        .map(|ka| {
            let key = ka.key();
            let (usage, expires, state) = match ka.with_policy(&policy, None) {
                Ok(vka) => {
                    let usage = vka
                        .key_flags()
                        .map(|f| Usage {
                            certify: f.for_certification(),
                            sign: f.for_signing(),
                            encrypt: f.for_transport_encryption() || f.for_storage_encryption(),
                            authenticate: f.for_authentication(),
                        })
                        .unwrap_or_default();
                    let state = if matches!(vka.revocation_status(), RevocationStatus::Revoked(_)) {
                        PartState::Revoked
                    } else if vka.alive().is_err() {
                        PartState::Expired
                    } else {
                        PartState::Valid
                    };
                    (usage, vka.key_expiration_time().map(unix), state)
                }
                // No binding the policy accepts (SHA-1, say): never used.
                Err(_) => (Usage::default(), None, PartState::Invalid),
            };
            KeyPart {
                fingerprint: hex(&key.fingerprint()),
                algorithm: algorithm(key),
                created: unix(key.creation_time()),
                expires,
                usage,
                state,
                secret: held.contains(&key.fingerprint()),
            }
        })
        .collect();
    let mut user_ids: Vec<UserIdDetails> = info
        .uids
        .iter()
        .map(|u| UserIdDetails {
            text: u.clone(),
            validity: info.uid_validity(u),
        })
        .collect();
    // The revoked ones too, after the rest, as `sq inspect` shows them.
    for ua in cert.userids() {
        let revoked = ua
            .with_policy(&policy, None)
            .is_ok_and(|vu| matches!(vu.revocation_status(), RevocationStatus::Revoked(_)));
        if revoked {
            user_ids.push(UserIdDetails {
                text: String::from_utf8_lossy(ua.userid().value()).into_owned(),
                validity: KeyValidity::Revoked,
            });
        }
    }
    KeyDetails {
        version: info.version,
        validity: info.validity,
        sequoia: true,
        own: info.validity == KeyValidity::Ultimate,
        user_ids,
        parts,
    }
}
