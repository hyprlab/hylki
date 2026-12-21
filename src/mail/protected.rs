//! Signed and encrypted mail whichever way it was done: OpenPGP through
//! gpg, S/MIME through gpgsm (#847).

use super::{pgp, smime};
use crate::mail::pgp::{Gpg, Unwrapped};
use crate::mail::smime::Gpgsm;

/// Whether `raw` is encrypted. Told without GnuPG, so no passphrase prompt
/// comes of asking.
pub(crate) fn is_encrypted(raw: &[u8]) -> bool {
    pgp::is_encrypted(raw) || smime::is_encrypted(raw)
}

/// Whether `raw` waits for the user to open it: nothing of it is rendered,
/// cached or decrypted before. That goes for encrypted mail, and for all
/// OpenPGP mail, whose verdict follows the user's keyring. Mail signed with
/// S/MIME is not held back: checking it asks nothing, and at a university
/// or a company it can be most of the mail there is.
pub(crate) fn waits_for_open(raw: &[u8]) -> bool {
    pgp::detect(raw).is_some() || smime::is_encrypted(raw)
}

/// Whether changing a part of `raw` would break a signature or encryption.
pub(crate) fn is_sealed(raw: &[u8]) -> bool {
    pgp::detect(raw).is_some() || smime::detect(raw).is_some()
}

/// Decrypt and check a message with the user's GnuPG. `None` when it is
/// neither signed nor encrypted.
pub(crate) fn unwrap_message(raw: &[u8]) -> Option<Unwrapped> {
    pgp::unwrap_message(raw, &Gpg::system())
        .or_else(|| smime::unwrap_message(raw, &Gpgsm::system()))
}

/// The message inside one that is only signed, for a reader of raw mail
/// that shows no verdict: S/MIME can wrap the text up with the signature.
/// Never decrypts.
pub(crate) fn signed_content(raw: &[u8]) -> Option<Vec<u8>> {
    match smime::detect(raw)? {
        smime::Shape::Opaque { .. } if !smime::is_encrypted(raw) => {
            smime::unwrap_message(raw, &Gpgsm::system())?.inner
        }
        _ => None,
    }
}
