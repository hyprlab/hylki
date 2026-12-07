//! Reading mail encrypted to one of the user's own keys in Sequoia's key
//! store (#759), which gpg has no secret half for. The signature inside is
//! checked on the way, against the stores and then gpg's keyring.

use std::io::Read;

use sequoia_openpgp as openpgp;

use openpgp::cert::prelude::*;
use openpgp::crypto::SessionKey;
use openpgp::packet::{Packet, PKESK, SKESK};
use openpgp::parse::stream::{
    DecryptionHelper, DecryptorBuilder, MessageStructure, VerificationHelper,
};
use openpgp::parse::{PacketParser, PacketParserResult, Parse};
use openpgp::policy::StandardPolicy;
use openpgp::types::SymmetricAlgorithm;
use openpgp::KeyHandle;

type PublicKey =
    openpgp::packet::Key<openpgp::packet::key::PublicParts, openpgp::packet::key::UnspecifiedRole>;

use super::keystore;
use super::store::Store;
use super::verify::Helper;
use crate::mail::pgp::status::Outcome;
use crate::mail::pgp::Gpg;

/// A decrypted message: the verdict on its signature, the plaintext, and
/// whether the signer's key was a found one.
pub(crate) type Decrypted = (Outcome, Vec<u8>, bool);

/// `message` decrypted with a key from the store: the verdict on its
/// signature, the plaintext, and whether the signer's key was a found one.
/// `None` when no key there is one it was encrypted to.
pub(crate) fn decrypt(gpg: &Gpg, message: &[u8]) -> Option<Result<Decrypted, String>> {
    let recipients = recipients(message)?;
    let held = keystore::held(gpg);
    if held.is_empty() {
        return None;
    }
    let store = Store::of(gpg)?;
    let policy = StandardPolicy::new();
    // The store's keys that can decrypt, with the certificate each is on.
    let mut keys = Vec::new();
    for cert in store.certs().iter() {
        let Ok(vc) = cert.with_policy(&policy, None) else {
            continue;
        };
        for ka in vc
            .keys()
            .for_transport_encryption()
            .for_storage_encryption()
        {
            let fpr = ka.key().fingerprint();
            if !held.contains(&fpr) {
                continue;
            }
            // A hidden recipient names no key, so any of the user's may be it.
            let named = recipients.iter().any(|r| match r {
                Some(handle) => handle.aliases(KeyHandle::from(&fpr)),
                None => true,
            });
            if named {
                keys.push((
                    cert.clone(),
                    ka.key().clone().parts_into_public().role_into_unspecified(),
                ));
            }
        }
    }
    if keys.is_empty() {
        return None;
    }
    let helper = Decrypt {
        gpg: gpg.clone(),
        keys,
        verify: Helper::new(gpg).with_gpg(gpg),
        error: None,
    };
    let mut d = match DecryptorBuilder::from_bytes(message)
        .map_err(|e| e.to_string())
        .and_then(|b| {
            b.with_policy(&policy, None, helper)
                .map_err(|e| e.to_string())
        }) {
        Ok(d) => d,
        Err(e) => return Some(Err(e)),
    };
    let mut plaintext = Vec::new();
    if let Err(e) = d.read_to_end(&mut plaintext) {
        return Some(Err(e.to_string()));
    }
    let helper = d.into_helper();
    let (mut outcome, found) = helper.verify.finish();
    outcome.decryption_ok = true;
    Some(Ok((outcome, plaintext, found)))
}

/// Who the message is encrypted to: the key each PKESK names, `None` for a
/// hidden one. `None` when it is not an encrypted message.
fn recipients(message: &[u8]) -> Option<Vec<Option<KeyHandle>>> {
    let mut ppr = PacketParser::from_bytes(message).ok()?;
    let mut out = Vec::new();
    while let PacketParserResult::Some(pp) = ppr {
        match &pp.packet {
            Packet::PKESK(p) => out.push(p.recipient()),
            Packet::SKESK(_) | Packet::Marker(_) => {}
            _ => break,
        }
        ppr = pp.next().ok()?.1;
    }
    (!out.is_empty()).then_some(out)
}

struct Decrypt {
    gpg: Gpg,
    /// The user's keys the message may be for, each with its certificate.
    keys: Vec<(Cert, PublicKey)>,
    verify: Helper,
    /// Why no key opened the message (a cancelled password, say).
    error: Option<String>,
}

impl VerificationHelper for Decrypt {
    fn get_certs(&mut self, ids: &[KeyHandle]) -> openpgp::Result<Vec<Cert>> {
        self.verify.get_certs(ids)
    }

    fn check(&mut self, structure: MessageStructure) -> openpgp::Result<()> {
        self.verify.check(structure)
    }
}

impl DecryptionHelper for Decrypt {
    fn decrypt(
        &mut self,
        pkesks: &[PKESK],
        _: &[SKESK],
        sym_algo: Option<SymmetricAlgorithm>,
        decrypt: &mut dyn FnMut(Option<SymmetricAlgorithm>, &SessionKey) -> bool,
    ) -> openpgp::Result<Option<Cert>> {
        for pkesk in pkesks {
            for (cert, public) in &self.keys {
                let names = match pkesk.recipient() {
                    Some(h) => h.aliases(KeyHandle::from(public.fingerprint())),
                    None => true,
                };
                if !names {
                    continue;
                }
                let mut key = match keystore::unlocked(&self.gpg, cert, public.clone()) {
                    Ok(k) => k,
                    Err(e) => {
                        self.error = Some(e.clone());
                        // A cancelled prompt is the user's answer for every
                        // key: asking again for the next is not wanted.
                        return Err(openpgp::Error::InvalidOperation(e).into());
                    }
                };
                if let Some((algo, sk)) = pkesk.decrypt(&mut key, sym_algo) {
                    if decrypt(algo, &sk) {
                        return Ok(Some(cert.clone()));
                    }
                }
            }
        }
        let why = self.error.clone().unwrap_or_else(|| {
            crate::i18n::i18n("No key of yours in Sequoia’s key store opened the message.")
        });
        Err(openpgp::Error::InvalidOperation(why).into())
    }
}
