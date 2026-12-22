//! Other people's certificates as Settings and the contact page show them
//! (#847): what came with signed mail, from a directory, or from the user's
//! own keybox, and whether each is trusted here.

use super::standing::Standing;
use super::{keybox, own_certificates, parse_certificates, run, Certificate, Gpgsm};
use crate::i18n::i18n;

/// A correspondent's certificate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Known {
    pub(crate) certificate: Certificate,
    standing: Standing,
}

impl Known {
    /// What keeps it from being used, besides having expired.
    pub(crate) fn doubt(&self) -> Option<String> {
        match self.standing {
            Standing::Trusted | Standing::Expired => None,
            Standing::Untrusted => Some(i18n("not trusted on this computer")),
            Standing::Incomplete => Some(i18n("its issuer’s certificate is missing")),
            Standing::Revoked => Some(i18n("revoked")),
        }
    }
}

/// Everybody's but the user's, by name. Runs gpgsm.
pub(crate) fn correspondents() -> Vec<Known> {
    of(&Gpgsm::system())
}

/// Those that name one of `addrs`, the one that lasts longest first.
pub(crate) fn certificates_for(addrs: &[String]) -> Vec<Known> {
    let mut found = correspondents();
    found.retain(|k| {
        k.certificate
            .emails
            .iter()
            .any(|e| addrs.iter().any(|a| a.trim().eq_ignore_ascii_case(e)))
    });
    found.sort_by_key(|k| std::cmp::Reverse(k.certificate.expires));
    found
}

fn of(user: &Gpgsm) -> Vec<Known> {
    match keybox::checking(user) {
        Some(checking) => listed(&checking, &own_certificates(user)),
        None => Vec::new(),
    }
}

fn listed(checking: &Gpgsm, own: &[Certificate]) -> Vec<Known> {
    let args = [
        "--pinentry-mode",
        "error",
        "--disable-crl-checks",
        "--with-colons",
        "--with-validation",
        "--list-keys",
    ];
    let out = run(checking, &args, b"");
    let mut found: Vec<Known> = parse_certificates(&String::from_utf8_lossy(&out.stdout))
        .into_iter()
        .filter(|c| !c.authority && !c.emails.is_empty())
        .filter(|c| !own.iter().any(|o| o.fingerprint == c.fingerprint))
        .map(|certificate| Known {
            standing: Standing::of(certificate.validity),
            certificate,
        })
        .collect();
    found.sort_by_key(|k| k.certificate.subject.to_lowercase());
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An authority's certificate signs others and encrypts nothing.
    #[test]
    fn an_authority_is_not_a_correspondent() {
        let listing = |caps: &str| {
            format!(
                "crt:f:2048:1:AA:20261221T000000:20280101T000000:01::CN=Root::{caps}:\n\
                 fpr:::::::::AABB:::\nuid:f::::::::CN=X::\nuid:f::::::::<x@example.org>::\n"
            )
        };
        let authority = |caps| parse_certificates(&listing(caps))[0].authority;
        assert!(authority("cC") && authority("scSC"));
        assert!(!authority("esES") && !authority("eE") && !authority("sS"));
        // One without a key usage may do anything, and is a person's own.
        assert!(!authority("escESC"));
    }
}
