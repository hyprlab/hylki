//! Signing with the user's own keys gpg cannot hold, encrypting to keys gpg
//! cannot hold, and exporting them for Autocrypt.
//!
//! A key of the user's in gpg still signs there: its passphrase stays with
//! gpg and its agent, and its signed message goes inside the encryption
//! whole, as the packets gpg would have put there itself. One in Sequoia's
//! key store signs through the store ([`keystore`]). Sequoia picks the
//! encryption format every recipient's key says it reads, so a message to
//! a v6 key and the user's own v4 key is one gpg decrypts as well (the Sent
//! copy).

use std::io::Write;

use sequoia_openpgp as openpgp;

use openpgp::cert::prelude::*;
use openpgp::parse::Parse;
use openpgp::policy::StandardPolicy;
use openpgp::armor;
use openpgp::serialize::stream::{Armorer, Encryptor, LiteralWriter, Message, Recipient, Signer};
use openpgp::serialize::SerializeInto;
use openpgp::types::HashAlgorithm;

use super::keystore::{self, StoreKey};
use super::store::Store;
use super::{gpg_cannot_hold, names, own_cert, stripped};
use crate::i18n::{i18n, i18n_f};
use crate::mail::pgp::outbound::Recipient as To;
use crate::mail::pgp::{run, Gpg};

/// The hash a signature from the key store is made with: one every v6 key
/// takes (RFC 9580 wants at least 256 bits for Ed25519), named in
/// PGP/MIME's `micalg`.
const HASH: HashAlgorithm = HashAlgorithm::SHA512;

/// A detached, armoured signature over `data` by `local_user`, with its
/// `micalg`, when that key is in Sequoia's key store; `None` leaves it to gpg.
pub(crate) fn sign_detached(
    gpg: &Gpg,
    data: &[u8],
    local_user: &str,
) -> Option<Result<(Vec<u8>, String), String>> {
    let cert = own_cert(gpg, local_user)?;
    Some((|| {
        let key = keystore::signer(gpg, &cert)?;
        let sign = || -> openpgp::Result<Vec<u8>> {
            let mut sink = Vec::new();
            let message = Message::new(&mut sink);
            let message = Armorer::new(message).kind(armor::Kind::Signature).build()?;
            let mut signer = Signer::new(message, key)?
                .hash_algo(HASH)?
                .detached()
                .build()?;
            signer.write_all(data)?;
            signer.finalize()?;
            Ok(sink)
        };
        sign()
            .map(|s| (s, "pgp-sha512".to_string()))
            .map_err(|e| e.to_string())
    })())
}

/// Who signs inside the encryption.
enum Signing {
    None,
    /// gpg's signed message, as it came.
    Gpg(Vec<u8>),
    /// A key from Sequoia's key store.
    Store(Box<StoreKey>),
}

/// `data` encrypted (and, with `local_user`, signed) to every recipient,
/// armoured, when one of them has a key gpg cannot hold or the signing key
/// is one; `None` leaves the message to gpg. `hidden` recipients go in with
/// their key ids zeroed, as gpg's `--hidden-recipient` writes them.
pub(crate) fn encrypt(
    gpg: &Gpg,
    data: &[u8],
    recipients: &[To],
    hidden: &[To],
    local_user: Option<&str>,
) -> Option<Result<Vec<u8>, String>> {
    let store = Store::of(gpg);
    let resolve = |r: &To| -> Result<Cert, String> {
        match r {
            To::Id(id) => store
                .as_ref()
                .and_then(|s| s.find(id))
                .map(Ok)
                .unwrap_or_else(|| {
                    let out = run(gpg, &["--export", id], b"", None);
                    Cert::from_bytes(&out.stdout)
                        .map_err(|_| i18n_f("no OpenPGP key for {addr}", &[("addr", id)]))
                }),
            To::Key(bytes) => Cert::from_bytes(bytes).map_err(|e| e.to_string()),
        }
    };
    // Only a recipient gpg cannot serve takes the message from gpg; the
    // keys are not read out of gpg for every encrypted message otherwise.
    let needs_sequoia = recipients.iter().chain(hidden).any(|r| match r {
        To::Id(id) => store.as_ref().is_some_and(|s| s.find(id).is_some()),
        To::Key(bytes) => Cert::from_bytes(bytes).is_ok_and(|c| gpg_cannot_hold(&c)),
    });
    let own = local_user.and_then(|u| own_cert(gpg, u));
    if !needs_sequoia && own.is_none() {
        return None;
    }
    Some((|| {
        let visible: Vec<Cert> = recipients.iter().map(resolve).collect::<Result<_, _>>()?;
        let hidden: Vec<Cert> = hidden.iter().map(resolve).collect::<Result<_, _>>()?;
        let signing = match (local_user, &own) {
            (_, Some(cert)) => Signing::Store(Box::new(keystore::signer(gpg, cert)?)),
            (Some(u), None) => {
                let out = run(gpg, &["--local-user", u, "--sign"], data, None);
                if out.stdout.is_empty() {
                    return Err(out
                        .detail
                        .unwrap_or_else(|| i18n("gpg did not sign the message.")));
                }
                Signing::Gpg(out.stdout)
            }
            (None, None) => Signing::None,
        };
        seal(data, signing, &visible, &hidden).map_err(|e| e.to_string())
    })())
}

/// The encryption itself, around gpg's signed message as it is, or `data`
/// as a literal message, signed by the key store's key when it signs.
fn seal(
    data: &[u8],
    signing: Signing,
    visible: &[Cert],
    hidden: &[Cert],
) -> openpgp::Result<Vec<u8>> {
    let policy = StandardPolicy::new();
    let mut recipients: Vec<Recipient> = Vec::new();
    for (certs, anonymous) in [(visible, false), (hidden, true)] {
        for cert in certs {
            let vc = cert.with_policy(&policy, None)?;
            let before = recipients.len();
            for ka in vc
                .keys()
                .supported()
                .alive()
                .revoked(false)
                .for_transport_encryption()
            {
                recipients.push(if anonymous {
                    Recipient::new(vc.features(), None, ka.key())
                } else {
                    ka.into()
                });
            }
            if recipients.len() == before {
                return Err(openpgp::Error::InvalidOperation(i18n_f(
                    "Key {id} cannot encrypt.",
                    &[("id", &super::hex(&cert.fingerprint()))],
                ))
                .into());
            }
        }
    }
    let mut sink = Vec::new();
    let message = Message::new(&mut sink);
    let message = Armorer::new(message).build()?;
    let mut message = Encryptor::for_recipients(message, recipients).build()?;
    match signing {
        Signing::Gpg(packets) => {
            message.write_all(&packets)?;
            message.finalize()?;
        }
        Signing::Store(key) => {
            let message = Signer::new(message, *key)?.hash_algo(HASH)?.build()?;
            let mut literal = LiteralWriter::new(message).build()?;
            literal.write_all(data)?;
            literal.finalize()?;
        }
        Signing::None => {
            let mut literal = LiteralWriter::new(message).build()?;
            literal.write_all(data)?;
            literal.finalize()?;
        }
    }
    Ok(sink)
}

/// A key from the store as an Autocrypt header carries it (Level 1): binary,
/// self-signatures only, the user ids for `addr` when it has any, and only
/// the subkeys that encrypt. Under 7 KiB, or `None`, as gpg's export is held to.
pub(crate) fn export_minimal(store: &Store, fpr: &str, addr: &str) -> Option<Vec<u8>> {
    let cert = store.find(fpr)?;
    let policy = StandardPolicy::new();
    let encrypting: Vec<openpgp::Fingerprint> = cert
        .with_policy(&policy, None)
        .ok()?
        .keys()
        .subkeys()
        .for_transport_encryption()
        .map(|ka| ka.key().fingerprint())
        .collect();
    // A key whose user ids name another address still goes whole: the user
    // id is decorative to Autocrypt, which binds the key by `addr=`.
    let any_names = cert.userids().any(|u| names(u.userid(), addr));
    let key = stripped(
        &cert,
        |u| !any_names || names(u, addr),
        |f| encrypting.contains(f),
    )?
    .to_vec()
    .ok()?;
    (!key.is_empty() && key.len() < 7 * 1024).then_some(key)
}
