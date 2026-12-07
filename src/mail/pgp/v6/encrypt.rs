//! Encrypting to keys gpg cannot hold, and exporting them for Autocrypt.
//!
//! gpg still signs: the user's key and its passphrase stay with gpg and its
//! agent. Its signed message goes inside the encryption whole, as the
//! packets gpg would have put there itself. Sequoia picks the encryption
//! format every recipient's key says it reads, so a message to a v6 key
//! and the user's own v4 key is one gpg decrypts as well (the Sent copy).

use std::io::Write;

use sequoia_openpgp as openpgp;

use openpgp::cert::prelude::*;
use openpgp::parse::Parse;
use openpgp::policy::StandardPolicy;
use openpgp::serialize::stream::{Armorer, Encryptor, LiteralWriter, Message, Recipient};
use openpgp::serialize::SerializeInto;

use super::store::Store;
use super::{gpg_cannot_hold, names, stripped};
use crate::i18n::{i18n, i18n_f};
use crate::mail::pgp::outbound::Recipient as To;
use crate::mail::pgp::{run, Gpg};

/// `data` encrypted (and, with `local_user`, signed by gpg) to every
/// recipient, armoured, when one of them has a key gpg cannot hold; `None`
/// leaves the message to gpg. `hidden` recipients go in with their key ids
/// zeroed, as gpg's `--hidden-recipient` writes them.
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
    if !needs_sequoia {
        return None;
    }
    Some((|| {
        let visible: Vec<Cert> = recipients.iter().map(resolve).collect::<Result<_, _>>()?;
        let hidden: Vec<Cert> = hidden.iter().map(resolve).collect::<Result<_, _>>()?;
        let signed = match local_user {
            Some(u) => {
                let out = run(gpg, &["--local-user", u, "--sign"], data, None);
                if out.stdout.is_empty() {
                    return Err(out
                        .detail
                        .unwrap_or_else(|| i18n("gpg did not sign the message.")));
                }
                Some(out.stdout)
            }
            None => None,
        };
        seal(data, signed.as_deref(), &visible, &hidden).map_err(|e| e.to_string())
    })())
}

/// The encryption itself: `signed`, gpg's signed message, as it is, or
/// `data` as a literal one.
fn seal(
    data: &[u8],
    signed: Option<&[u8]>,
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
    match signed {
        Some(packets) => {
            message.write_all(packets)?;
            message.finalize()?;
        }
        None => {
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
