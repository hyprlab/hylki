//! What a key is made of (#759), for the details dialog under Settings →
//! Encryption and the composer's list of keys: its version, the algorithm
//! of the primary key and of each subkey, what each one does, and how far
//! each user id is trusted. `sq inspect --cert` prints the same.
//!
//! gpg's keys are read from `--with-colons`; the keys in Sequoia's stores
//! are read by `v6::Store::details`.

use super::keys::{parse_colons, KeyValidity};
use super::v6::Store;
use super::{run, Gpg};
use crate::i18n::i18n;

/// One key of a certificate: the primary key or a subkey.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeyPart {
    pub(crate) fingerprint: String,
    pub(crate) algorithm: String,
    pub(crate) created: i64,
    pub(crate) expires: Option<i64>,
    pub(crate) usage: Usage,
    pub(crate) state: PartState,
    /// Whether its secret half is at hand, for one of the user's own keys.
    pub(crate) secret: bool,
}

/// What a key is for, as its key flags say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Usage {
    pub(crate) certify: bool,
    pub(crate) sign: bool,
    pub(crate) encrypt: bool,
    pub(crate) authenticate: bool,
}

impl Usage {
    /// From gpg's capability letters, the lower-case ones being the key's
    /// own (the primary's upper-case ones speak for the whole certificate).
    fn from_colon(caps: &str) -> Usage {
        Usage {
            certify: caps.contains('c'),
            sign: caps.contains('s'),
            encrypt: caps.contains('e'),
            authenticate: caps.contains('a'),
        }
    }

    /// "Signs, certifies", in the order `sq` names them.
    pub(crate) fn label(self) -> String {
        let mut parts = Vec::new();
        if self.certify {
            parts.push(i18n("certifies"));
        }
        if self.sign {
            parts.push(i18n("signs"));
        }
        if self.encrypt {
            parts.push(i18n("encrypts"));
        }
        if self.authenticate {
            parts.push(i18n("authenticates"));
        }
        if parts.is_empty() {
            return i18n("No usage set");
        }
        let text = parts.join(", ");
        let mut chars = text.chars();
        match chars.next() {
            Some(first) => first.to_uppercase().chain(chars).collect(),
            None => text,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PartState {
    Valid,
    Expired,
    Revoked,
    /// No binding signature that today's policy accepts.
    Invalid,
}

/// A user id and how far it is trusted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UserIdDetails {
    pub(crate) text: String,
    pub(crate) validity: KeyValidity,
}

/// A whole certificate, as the details dialog shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeyDetails {
    pub(crate) version: u8,
    pub(crate) validity: KeyValidity,
    pub(crate) sequoia: bool,
    /// Whether it is one of the user's own keys.
    pub(crate) own: bool,
    pub(crate) user_ids: Vec<UserIdDetails>,
    /// The primary key first, then the subkeys.
    pub(crate) parts: Vec<KeyPart>,
}

impl KeyDetails {
    pub(crate) fn primary(&self) -> Option<&KeyPart> {
        self.parts.first()
    }
}

/// The version gpg's key has, which its fingerprint's length gives: gpg
/// prints no version, and a v5 key (LibrePGP) has a 64-digit fingerprint
/// as a v6 one does.
pub(super) fn gpg_version(fpr: &str) -> u8 {
    match fpr.len() {
        32 => 3,
        64 => 5,
        _ => 4,
    }
}

/// An algorithm the way people know it, from gpg's colon fields: the
/// algorithm number, the size in bits and the curve name.
pub(super) fn gpg_algorithm(algo: &str, bits: &str, curve: &str) -> String {
    if !curve.is_empty() {
        return curve_name(curve);
    }
    let name = match algo {
        "1" | "2" | "3" => "RSA",
        "16" | "20" => "ElGamal",
        "17" => "DSA",
        "" => return String::new(),
        other => return format!("#{other}"),
    };
    match bits {
        "" | "0" => name.to_string(),
        bits => format!("{name} {bits}"),
    }
}

/// gpg's curve names as RFC 9580 names the algorithms: cv25519 is X25519,
/// the curve gpg's legacy ECDH uses.
pub(super) fn curve_name(curve: &str) -> String {
    match curve.to_ascii_lowercase().as_str() {
        "ed25519" => "Ed25519",
        "cv25519" | "curve25519" => "X25519",
        "ed448" => "Ed448",
        "cv448" | "x448" => "X448",
        "nistp256" | "nist p-256" => "NIST P-256",
        "nistp384" | "nist p-384" => "NIST P-384",
        "nistp521" | "nist p-521" => "NIST P-521",
        "ky768_cv25519" => "ML-KEM-768+X25519",
        "ky1024_cv448" => "ML-KEM-1024+X448",
        _ => return curve.to_string(),
    }
    .to_string()
}

/// The details of the key with this primary fingerprint, wherever it is.
pub(crate) fn key_details(gpg: &Gpg, fpr: &str) -> Option<KeyDetails> {
    if let Some(store) = Store::of(gpg) {
        if let Some(d) = store.details(fpr) {
            return Some(d);
        }
    }
    let fpr = fpr.trim().to_ascii_uppercase();
    let listed = |list: &str| {
        let out = run(
            gpg,
            &[
                "--with-colons",
                "--with-fingerprint",
                "--with-subkey-fingerprint",
                "--fixed-list-mode",
                list,
                "--",
                &fpr,
            ],
            b"",
            None,
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let public = listed("--list-keys");
    let info = parse_colons(&public, false)
        .into_iter()
        .find(|k| k.fingerprint == fpr)?;
    let secret_text = listed("--list-secret-keys");
    let mut details = parse_details(&public)?;
    // Which halves are at hand: `+` in the secret listing's token field.
    let secrets = secret_halves(&secret_text);
    for part in &mut details.parts {
        part.secret = secrets.contains(&part.fingerprint);
    }
    details.own = !secrets.is_empty();
    details.validity = info.validity;
    Some(details)
}

/// The fingerprints whose secret half gpg has, from a secret listing.
fn secret_halves(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut pending: Option<bool> = None;
    for line in text.lines() {
        let f: Vec<&str> = line.split(':').collect();
        match f.first().copied() {
            Some("sec") | Some("ssb") => {
                pending = Some(f.get(14).copied().unwrap_or("").contains('+'));
            }
            Some("fpr") if pending.take() == Some(true) => {
                out.push(f.get(9).copied().unwrap_or("").to_string());
            }
            _ => {}
        }
    }
    out
}

/// One certificate's records from a public `--with-colons` listing, with
/// `--with-subkey-fingerprint`.
pub(super) fn parse_details(text: &str) -> Option<KeyDetails> {
    let mut details: Option<KeyDetails> = None;
    let mut expect_fpr = false;
    for line in text.lines() {
        let f: Vec<&str> = line.split(':').collect();
        let field = |i: usize| f.get(i).copied().unwrap_or("");
        match f.first().copied() {
            Some("pub") | Some("sub") => {
                if field(0) == "pub" {
                    if details.is_some() {
                        // The next certificate: one is all that is asked for.
                        break;
                    }
                    details = Some(KeyDetails {
                        version: 4,
                        validity: KeyValidity::from_colon(field(1)),
                        sequoia: false,
                        own: false,
                        user_ids: Vec::new(),
                        parts: Vec::new(),
                    });
                }
                let Some(d) = details.as_mut() else { continue };
                let validity = field(1);
                d.parts.push(KeyPart {
                    fingerprint: String::new(),
                    algorithm: gpg_algorithm(field(3), field(2), field(16)),
                    created: field(5).parse().unwrap_or(0),
                    expires: field(6).parse().ok().filter(|e: &i64| *e > 0),
                    usage: Usage::from_colon(field(11)),
                    state: if validity.starts_with('r') {
                        PartState::Revoked
                    } else if validity.starts_with('e') {
                        PartState::Expired
                    } else {
                        PartState::Valid
                    },
                    secret: false,
                });
                expect_fpr = true;
            }
            Some("fpr") if expect_fpr => {
                if let Some(part) = details.as_mut().and_then(|d| d.parts.last_mut()) {
                    part.fingerprint = field(9).to_string();
                }
                expect_fpr = false;
            }
            Some("uid") => {
                if let Some(d) = details.as_mut() {
                    d.user_ids.push(UserIdDetails {
                        text: field(9).replace("\\x3a", ":"),
                        validity: KeyValidity::from_colon(field(1)),
                    });
                }
            }
            _ => {}
        }
    }
    let mut details = details?;
    details.version = gpg_version(&details.primary()?.fingerprint);
    Some(details)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = "\
tru:o:1:1797085428:1:3:1:5
pub:u:255:22:831591F04CD49C1F:1797085428:1828621428::u:::scESC:::::ed25519:::0:
fpr:::::::::550BBE23DB0A0F746025CEEB831591F04CD49C1F:
uid:u::::1797085428::3DA5::Ed Test <ed@example.org>::::::::::0:
uid:r::::1797085428::3DA6::Ed Old <old@example.org>::::::::::0:
sub:u:255:18:B41E7FF74E793ADE:1797085428:1828621428:::::e:::::cv25519::
fpr:::::::::DEAB65BEB3B55B323179385BB41E7FF74E793ADE:
sub:e:3072:1:1111222233334444:1697085428:1700000000:::::s::::::23:
fpr:::::::::AAAABBBBCCCCDDDDEEEEFFFF1111222233334444:
pub:u:3072:1:1B9F0FAAC71EF374:1797085428:::u:::scSC::::::23::0:
fpr:::::::::7D74D9F751351B9E4662A3C21B9F0FAAC71EF374:
";

    #[test]
    fn reads_one_certificate_with_its_subkeys() {
        let d = parse_details(LISTING).expect("a certificate");
        assert_eq!(d.version, 4);
        assert_eq!(d.parts.len(), 3);
        let primary = d.primary().unwrap();
        assert_eq!(primary.algorithm, "Ed25519");
        assert_eq!(
            primary.fingerprint,
            "550BBE23DB0A0F746025CEEB831591F04CD49C1F"
        );
        assert!(primary.usage.certify && primary.usage.sign && !primary.usage.encrypt);
        assert_eq!(d.parts[1].algorithm, "X25519");
        assert!(d.parts[1].usage.encrypt);
        assert_eq!(d.parts[2].algorithm, "RSA 3072");
        assert_eq!(d.parts[2].state, PartState::Expired);
        assert_eq!(d.user_ids.len(), 2);
        assert_eq!(d.user_ids[1].validity, KeyValidity::Revoked);
    }

    #[test]
    fn names_algorithms_as_people_know_them() {
        assert_eq!(gpg_algorithm("22", "255", "ed25519"), "Ed25519");
        assert_eq!(gpg_algorithm("18", "255", "cv25519"), "X25519");
        assert_eq!(gpg_algorithm("1", "4096", ""), "RSA 4096");
        assert_eq!(gpg_algorithm("19", "256", "nistp256"), "NIST P-256");
        assert_eq!(gpg_version(&"A".repeat(64)), 5);
    }

    #[test]
    fn secret_halves_are_the_ones_marked_present() {
        let text = "\
sec:u:255:22:831591F04CD49C1F:1797085428:1828621428::u:::scESC:::#::ed25519:::0:
fpr:::::::::550BBE23DB0A0F746025CEEB831591F04CD49C1F:
ssb:u:255:18:B41E7FF74E793ADE:1797085428:1828621428:::::e:::+::cv25519::
fpr:::::::::DEAB65BEB3B55B323179385BB41E7FF74E793ADE:
";
        assert_eq!(
            secret_halves(text),
            vec!["DEAB65BEB3B55B323179385BB41E7FF74E793ADE".to_string()]
        );
    }

    #[test]
    fn usage_reads_like_a_sentence() {
        let u = Usage {
            certify: true,
            sign: true,
            ..Usage::default()
        };
        assert_eq!(u.label(), "Certifies, signs");
    }
}
