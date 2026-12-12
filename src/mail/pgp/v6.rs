//! OpenPGP v6 (RFC 9580, #759) and Sequoia's stores, beside GnuPG.
//!
//! GnuPG does not read v6 keys or signatures, nor v4 keys that use the
//! algorithms RFC 9580 added (Ed25519, X25519 and the 448-bit pair in their
//! native form). Sequoia handles those, and the keys that are in its stores
//! and not in gpg's keyring, as the v4 keys `sq` makes and imports are. gpg
//! stays the keyring for every key it has.
//!
//! - Keys gpg cannot hold go into an OpenPGP certificate store
//!   (`pgp.cert.d`), the one `sq` and Sequoia's `gpg-sq` share. Every key
//!   there is used but the ones gpg has too, which are left to gpg. Which
//!   of them the user has checked is kept by Hylki ([`store`]); the ones
//!   `sq` authenticates count as checked too ([`sq_trust`]).
//! - Their signatures are checked here ([`verify`]). A message signed with
//!   one and encrypted to the user is decrypted by gpg's `--unwrap`, which
//!   keeps the signature for this module to check.
//! - Mail to them is signed by gpg and encrypted here ([`encrypt`]).
//! - The user's own keys of that kind live in Sequoia's key store
//!   ([`keystore`]), which signs with them and decrypts mail sent to them
//!   ([`decrypt`]). Their passwords are asked for through gpg-agent.

use sequoia_openpgp as openpgp;

use openpgp::cert::{Cert, CertParser};
use openpgp::parse::Parse;
use openpgp::serialize::SerializeInto;
use openpgp::types::PublicKeyAlgorithm;

mod decrypt;
mod details;
mod encrypt;
mod gpg_keys;
mod keystore;
mod sq_trust;
mod store;
mod verify;

pub(super) use decrypt::decrypt;
pub(super) use encrypt::{encrypt, export_minimal, sign_detached};
pub(super) use store::Store;
pub(super) use verify::{keeps, read_signed, verify_cleartext, verify_detached};

/// One of the user's own keys in Sequoia's key store, by the fingerprint
/// of its primary key or a subkey.
pub(super) fn own_cert(gpg: &crate::mail::pgp::Gpg, fpr: &str) -> Option<Cert> {
    let cert = Store::of(gpg)?.find(fpr)?;
    keystore::holds_secret(&keystore::held(gpg), &cert).then_some(cert)
}

/// Put the secret halves of a key gpg cannot hold into Sequoia's key store.
pub(super) fn import_secret(gpg: &crate::mail::pgp::Gpg, cert: Cert) -> Result<bool, String> {
    keystore::import(gpg, cert)
}

/// Take the secret halves of the user's key with this fingerprint out of
/// Sequoia's key store.
pub(super) fn delete_secret(gpg: &crate::mail::pgp::Gpg, fpr: &str) -> Result<(), String> {
    match own_cert(gpg, fpr) {
        Some(cert) => keystore::delete(gpg, &cert),
        None => Ok(()),
    }
}

/// Hylki changed `gpg`'s keyring: which of the store's keys gpg has too is
/// worked out again.
pub(super) fn keyring_changed(gpg: &crate::mail::pgp::Gpg) {
    gpg_keys::forget(gpg);
}

/// Whether gpg cannot take `cert`: a v6 key, or one with a key that uses
/// an algorithm only RFC 9580 defines.
pub(super) fn gpg_cannot_hold(cert: &Cert) -> bool {
    cert.keys().any(|ka| {
        let key = ka.key();
        key.version() >= 6
            || matches!(
                key.pk_algo(),
                PublicKeyAlgorithm::Ed25519
                    | PublicKeyAlgorithm::Ed448
                    | PublicKeyAlgorithm::X25519
                    | PublicKeyAlgorithm::X448
            )
    })
}

/// Key data split between the two: what gpg imports (the bytes as they
/// came when nothing in them is for Sequoia, so gpg reports on them as it
/// always has) and the certificates it cannot hold.
pub(super) struct Split {
    pub(super) gpg: Option<Vec<u8>>,
    pub(super) sequoia: Vec<Cert>,
}

pub(super) fn split(keydata: &[u8]) -> Split {
    let whole = || Split {
        gpg: Some(keydata.to_vec()),
        sequoia: Vec::new(),
    };
    let Ok(parser) = CertParser::from_bytes(keydata) else {
        return whole();
    };
    let certs: Vec<Cert> = parser.filter_map(Result::ok).collect();
    if !certs.iter().any(gpg_cannot_hold) {
        return whole();
    }
    let (sequoia, rest): (Vec<Cert>, Vec<Cert>) = certs.into_iter().partition(gpg_cannot_hold);
    let mut gpg = Vec::new();
    for cert in &rest {
        // As a key, with any secret half, so the user's own key moving
        // computers in one file with a v6 key still reaches gpg whole.
        if let Ok(bytes) = cert.as_tsk().to_vec() {
            gpg.extend(bytes);
        }
    }
    Split {
        gpg: (!gpg.is_empty()).then_some(gpg),
        sequoia,
    }
}

/// A key with its self-signatures only, the user ids `keep_uid` takes and
/// the subkeys `keep_subkey` takes: what gpg's `import-clean` and
/// `export-minimal` leave of one. `None` when that is not a key any more.
fn stripped(
    cert: &Cert,
    keep_uid: impl Fn(&openpgp::packet::UserID) -> bool,
    keep_subkey: impl Fn(&openpgp::Fingerprint) -> bool,
) -> Option<Cert> {
    use openpgp::packet::Packet;
    let primary = cert.primary_key();
    let mut packets: Vec<Packet> = vec![primary.key().clone().into()];
    packets.extend(primary.self_signatures().cloned().map(Packet::from));
    packets.extend(primary.self_revocations().cloned().map(Packet::from));
    for ua in cert.userids().filter(|u| keep_uid(u.userid())) {
        packets.push(ua.userid().clone().into());
        packets.extend(ua.self_signatures().cloned().map(Packet::from));
        packets.extend(ua.self_revocations().cloned().map(Packet::from));
    }
    for ka in cert.keys().subkeys() {
        if !keep_subkey(&ka.key().fingerprint()) {
            continue;
        }
        packets.push(ka.key().clone().into());
        packets.extend(ka.self_signatures().cloned().map(Packet::from));
        packets.extend(ka.self_revocations().cloned().map(Packet::from));
    }
    Cert::from_packets(packets.into_iter()).ok()
}

/// Whether a user id's address is `addr`, ignoring case.
fn names(uid: &openpgp::packet::UserID, addr: &str) -> bool {
    let text = String::from_utf8_lossy(uid.value());
    crate::config::split_identity(&text)
        .1
        .trim()
        .eq_ignore_ascii_case(addr.trim())
}

/// A key as Hylki keeps one it found for `addr` (Autocrypt, WKD, a
/// keyserver): self-signatures only, and only the user ids for that
/// address, so it cannot pass for anyone else's. `None` when none names it.
pub(super) fn clean(cert: Cert, addr: &str) -> Option<Cert> {
    if !cert.userids().any(|u| names(u.userid(), addr)) {
        return None;
    }
    stripped(&cert, |u| names(u, addr), |_| true)
}

/// For key data with a key gpg cannot hold: whether it is one key, and that
/// key's primary key or a subkey has `id` (a key id or a fingerprint).
/// `None` leaves other key data to gpg.
pub(super) fn carries_id(keydata: &[u8], id: &str) -> Option<bool> {
    let certs: Vec<Cert> = CertParser::from_bytes(keydata)
        .ok()?
        .filter_map(Result::ok)
        .collect();
    if !certs.iter().any(gpg_cannot_hold) {
        return None;
    }
    let Ok(handle) = id
        .trim()
        .trim_start_matches("0x")
        .parse::<openpgp::KeyHandle>()
    else {
        return Some(false);
    };
    Some(
        certs.len() == 1
            && certs[0]
                .keys()
                .any(|k| k.key().key_handle().aliases(&handle)),
    )
}

/// A key's public half, binary.
pub(super) fn binary(cert: &Cert) -> Option<Vec<u8>> {
    cert.to_vec().ok()
}

/// A key's public half, armoured.
pub(super) fn armored(cert: &Cert) -> Result<Vec<u8>, String> {
    cert.armored().to_vec().map_err(|e| e.to_string())
}

/// Upper-case hex, the form gpg prints fingerprints in.
pub(super) fn hex(fpr: &openpgp::Fingerprint) -> String {
    fpr.to_hex().to_ascii_uppercase()
}

#[cfg(test)]
mod keystore_tests;
#[cfg(test)]
mod sq_tests;
#[cfg(test)]
pub(super) mod tests;
