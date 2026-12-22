//! What S/MIME made of a message (#847), carried on the same status as the
//! OpenPGP verdict so that everything that asks whether mail is signed or
//! encrypted asks once, and the words the reader has for it.

use super::{PgpSignature as S, PgpStatus, PgpTrust};
use crate::i18n::{i18n, i18n_f};

/// Whether a signature fits the message it is on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum SmimeVerdict {
    Intact,
    Altered,
    /// gpgsm could make nothing of it.
    #[default]
    Unchecked,
    /// There was no gpgsm to check it. Read again once there is one.
    NoGpgsm,
}

/// What was found out about a signature from the message, which stays true
/// and is cached with it. How its certificate stands does not, and is
/// looked up when the message is shown.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct SmimeSigned {
    pub(crate) verdict: SmimeVerdict,
    /// The signer's certificate.
    pub(crate) fingerprint: String,
    /// When it was signed, as the signer says.
    #[serde(default)]
    pub(crate) signed_at: Option<i64>,
    /// The message's From address, lowercased.
    #[serde(default)]
    pub(crate) from: String,
}

/// The S/MIME side of a [`PgpStatus`]; `None` there for OpenPGP mail.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct SmimeDetails {
    pub(crate) signed: Option<SmimeSigned>,
    /// It was decrypted and nothing shows it was not altered on its way:
    /// its remote content is never loaded.
    #[serde(default)]
    pub(crate) remote_blocked: bool,
    /// There is a signature and no gpgsm to check it with: said in the
    /// details, not beside the sender of every message.
    #[serde(default)]
    pub(crate) quiet: bool,
}

/// One line for the chip's tooltip and the popover heading.
pub(super) fn summary(status: &PgpStatus) -> String {
    if status.encrypted && !status.decrypted {
        return i18n("Encrypted with S/MIME; could not be decrypted");
    }
    if status.encrypted {
        return match &status.signature {
            S::Good {
                signer,
                from_mismatch: true,
                ..
            } => i18n_f(
                "Encrypted, and signed by {signer}, whose certificate is not for the sender’s address {addr}",
                &[("signer", signer), ("addr", &status.sender_addr)],
            ),
            S::Good { signer, .. } => {
                i18n_f("Encrypted, and signed by {signer}", &[("signer", signer)])
            }
            S::Bad { .. } => i18n(
                "Encrypted, but the signature does not match: the message may have been altered",
            ),
            S::ExpiredKey { signer } => i18n_f(
                "Encrypted, and signed by {signer} with an expired certificate",
                &[("signer", signer)],
            ),
            S::RevokedKey { signer } => i18n_f(
                "Encrypted, and signed by {signer} with a revoked certificate",
                &[("signer", signer)],
            ),
            _ => i18n("Encrypted with S/MIME"),
        };
    }
    match &status.signature {
        S::Good {
            signer,
            from_mismatch: true,
            ..
        } => i18n_f(
            "Signed by {signer}, whose certificate is not for the sender’s address {addr}",
            &[("signer", signer), ("addr", &status.sender_addr)],
        ),
        S::Good { signer, .. } => i18n_f("Signed by {signer}", &[("signer", signer)]),
        S::Bad { .. } => {
            i18n("The S/MIME signature does not match; the message may have been altered")
        }
        S::ExpiredKey { signer } => i18n_f(
            "Signed by {signer} with an expired certificate",
            &[("signer", signer)],
        ),
        S::RevokedKey { signer } => i18n_f(
            "Signed by {signer} with a revoked certificate",
            &[("signer", signer)],
        ),
        _ => i18n("S/MIME-signed; the signature could not be checked"),
    }
}

/// The chip's own words where S/MIME's differ from OpenPGP's.
pub(super) fn short_label(status: &PgpStatus) -> Option<String> {
    if status.encrypted && !status.decrypted {
        return None;
    }
    match &status.signature {
        S::Good {
            from_mismatch: false,
            trust,
            ..
        } if *trust != PgpTrust::Full => Some(i18n("Signed, certificate not trusted")),
        S::ExpiredKey { .. } => Some(i18n("Signed, certificate expired")),
        S::RevokedKey { .. } => Some(i18n("Signed, certificate revoked")),
        _ => None,
    }
}
