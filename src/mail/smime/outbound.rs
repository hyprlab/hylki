//! Encrypting outgoing mail (#847): the certificate for each recipient, and
//! the message encrypted to all of them and to the sender.
//!
//! It is done in Hylki's own keybox (see `keybox`), which holds the
//! certificates that came with signed mail beside the user's, and trusts what
//! a signature is trusted by. gpgsm needs no private key to encrypt, so the
//! user's own keybox and agent are not asked.
//!
//! That keybox also holds what strangers signed with. So a certificate is
//! picked here, among those whose chain checks out, and named to gpgsm by its
//! fingerprint: by address gpgsm could take one anybody made.

use std::sync::mpsc;
use std::time::Duration;

use super::directory::{self, Directory};
use super::standing::{revocation, signer, Revocation, Standing};
use super::{certificates, keybox, run, Certificate, Gpgsm};
use crate::i18n::i18n_f;

/// How long a send waits for the revocation lists. A server that does not
/// answer is no reason not to send, as for signing.
const REVOCATION_WAIT: Duration = Duration::from_secs(10);

/// Why a message cannot be encrypted to an address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Problem {
    /// No certificate names the address.
    Missing,
    /// Its certificates are for signing only.
    SignsOnly,
    Expired,
    Revoked,
    /// Issued by an authority nobody here trusts.
    Untrusted {
        issuer: String,
    },
    /// The certificate of the authority that issued it is not known.
    MissingIssuer,
}

impl Problem {
    /// What the sender reads about `address`, which is their own when `own`.
    pub(crate) fn text(&self, address: &str, own: bool) -> String {
        let args = [("address", address)];
        match self {
            Problem::Missing if own => i18n_f(
                "There is no S/MIME certificate of your own for {address}, so you could not read the message in Sent.",
                &args,
            ),
            Problem::Missing => i18n_f(
                "There is no S/MIME certificate for {address}. It comes with any signed message from them.",
                &args,
            ),
            Problem::SignsOnly => i18n_f(
                "The S/MIME certificate for {address} is only for signing.",
                &args,
            ),
            Problem::Expired => i18n_f("The S/MIME certificate for {address} has expired.", &args),
            Problem::Revoked => i18n_f(
                "The S/MIME certificate for {address} has been revoked.",
                &args,
            ),
            Problem::Untrusted { issuer } => i18n_f(
                "The S/MIME certificate for {address} was issued by {issuer}, which is not trusted on this computer.",
                &[("address", address), ("issuer", issuer)],
            ),
            Problem::MissingIssuer => i18n_f(
                "The certificate that issued the S/MIME certificate for {address} is missing. Import your certificate authority’s certificates with gpgsm.",
                &args,
            ),
        }
    }

    /// Which to name when an address has several certificates and none will
    /// do: a real one that has run out says more than a stranger's.
    fn rank(&self) -> u8 {
        match self {
            Problem::Revoked => 0,
            Problem::Expired => 1,
            Problem::Untrusted { .. } => 2,
            Problem::MissingIssuer => 3,
            Problem::SignsOnly => 4,
            Problem::Missing => 5,
        }
    }
}

impl Certificate {
    /// Who vouches for it and until when, for the recipient's badge.
    pub(crate) fn summary(&self) -> String {
        let issuer = ("issuer", self.issuer.as_str());
        match self.expires {
            Some(at) => i18n_f(
                "S/MIME certificate from {issuer}, valid until {date}.",
                &[issuer, ("date", &crate::datefmt::day_month_year(at))],
            ),
            None => i18n_f("S/MIME certificate from {issuer}.", &[issuer]),
        }
    }
}

/// The certificate to encrypt to for an address, or why there is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RecipientCertificate {
    pub(crate) addr: String,
    pub(crate) found: Result<Certificate, Problem>,
}

/// The certificates mail can be encrypted to: the user's own GnuPG, for
/// their copy, and the keybox that knows which others to trust.
pub(crate) struct Encryptor {
    user: Gpgsm,
    checking: Option<Gpgsm>,
    directory: Option<Directory>,
}

/// Why a message cannot be encrypted as it is, before a send.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Obstacles {
    /// A line each.
    pub(crate) lines: Vec<String>,
    /// The recipients some of them are about, without whom it could go.
    pub(crate) recipients: Vec<String>,
    /// One is about the sender's own certificate.
    pub(crate) own: bool,
}

impl Encryptor {
    /// Can run gpgsm for a while the first time, so not on the main thread.
    pub(crate) fn system() -> Encryptor {
        let user = Gpgsm::system();
        Encryptor {
            checking: keybox::checking(&user),
            user,
            directory: None,
        }
    }

    /// With the directory at `address`, as the account has it, to look for
    /// certificates that are missing.
    pub(crate) fn with_directory(mut self, address: &str) -> Encryptor {
        self.directory = Directory::parse(address);
        self
    }

    /// For a test: `user` alone, with none of the system's authorities.
    #[cfg(test)]
    pub(crate) fn at(user: &Gpgsm) -> Encryptor {
        Encryptor {
            checking: keybox::checking_with(user, &[]),
            user: user.clone(),
            directory: None,
        }
    }

    /// The certificate of each address. Nothing goes over the network.
    pub(crate) fn recipients(&self, addrs: &[String]) -> Vec<RecipientCertificate> {
        let all = match &self.checking {
            Some(c) if !addrs.is_empty() => certificates(c, "--list-keys"),
            _ => Vec::new(),
        };
        addrs
            .iter()
            .map(|addr| RecipientCertificate {
                addr: addr.clone(),
                found: choose(&all, addr, |c| self.standing(c)),
            })
            .collect()
    }

    /// Ask the account's directory for whoever of `found` has no usable
    /// certificate. `None` when there is nobody to ask for, or nothing to
    /// ask; else what went wrong, if something did. Goes to the network.
    pub(crate) fn fetch_missing(&self, found: &[RecipientCertificate]) -> Option<Option<String>> {
        let missing: Vec<String> = found
            .iter()
            .filter(|r| r.found.is_err())
            .map(|r| r.addr.clone())
            .collect();
        let (directory, checking) = self.directory.as_ref().zip(self.checking.as_ref())?;
        (!missing.is_empty()).then(|| directory::fetch(directory, checking, &missing))
    }

    /// The user's certificate for `address`, for the copy they keep: one
    /// they have the key of, or they could not read what they sent.
    pub(crate) fn own(&self, address: &str) -> Result<Certificate, Problem> {
        choose(&super::own_certificates(&self.user), address, |c| {
            self.standing(c)
        })
    }

    fn standing(&self, certificate: &Certificate) -> Standing {
        self.checking
            .as_ref()
            .and_then(|c| signer(c, &certificate.fingerprint))
            .map_or(Standing::Incomplete, |s| s.standing)
    }

    /// Before a send: everything that stands in the way of encrypting to
    /// `addrs` and to the sender at `from`. Asks the directory for missing
    /// certificates and the certificate authorities whether one was
    /// revoked, so this can take a while; what they answer is remembered.
    pub(crate) fn problems(&self, from: &str, addrs: &[String]) -> Obstacles {
        let others: Vec<String> = addrs
            .iter()
            .filter(|a| !a.eq_ignore_ascii_case(from))
            .cloned()
            .collect();
        let mut found = self.recipients(&others);
        let asked = self.fetch_missing(&found);
        if asked.is_some() {
            found = self.recipients(&others);
        }
        let mut all = vec![(true, from.to_string(), self.own(from))];
        all.extend(found.into_iter().map(|r| (false, r.addr, r.found)));
        let fingerprints: Vec<String> = all
            .iter()
            .filter_map(|(_, _, found)| Some(found.as_ref().ok()?.fingerprint.clone()))
            .collect();
        let revoked = match &self.checking {
            Some(c) => revoked(c, fingerprints),
            None => Vec::new(),
        };
        let mut obstacles = Obstacles::default();
        for (own, addr, found) in all {
            let problem = match found {
                Ok(c) if revoked.contains(&c.fingerprint) => Problem::Revoked,
                Ok(_) => continue,
                Err(p) => p,
            };
            obstacles.lines.push(problem.text(&addr, own));
            match own {
                true => obstacles.own = true,
                false => obstacles.recipients.push(addr),
            }
        }
        if let (Some(Some(error)), false) = (asked, obstacles.recipients.is_empty()) {
            obstacles.lines.push(i18n_f(
                "The certificate directory could not be asked: {error}",
                &[("error", &error)],
            ));
        }
        obstacles
    }

    /// The certificates to encrypt one message with, whose recipients are
    /// `addrs` and whose sender is at `from`. They are looked up again: what
    /// the composer saw of them can be long ago.
    pub(crate) fn seal(&self, from: &str, addrs: &[String]) -> Result<Seal, String> {
        let own = self.own(from).map_err(|p| p.text(from, true))?;
        let mut others = Vec::new();
        for r in self.recipients(addrs) {
            // Another certificate of the sender's own address would do too,
            // but it is `own` that they have the key of.
            if r.addr.eq_ignore_ascii_case(from) {
                continue;
            }
            let c = r.found.map_err(|p| p.text(&r.addr, false))?;
            others.push((r.addr.to_ascii_lowercase(), c.fingerprint));
        }
        Ok(Seal {
            checking: self
                .checking
                .clone()
                .ok_or_else(|| Problem::Missing.text(from, true))?,
            own: own.fingerprint,
            others,
        })
    }
}

/// The certificates of everyone one message is for, by fingerprint.
pub(crate) struct Seal {
    checking: Gpgsm,
    own: String,
    others: Vec<(String, String)>,
}

impl Seal {
    /// `data` as CMS enveloped data (DER), encrypted to the sender and to
    /// each of `addrs`, who are among those the seal was made for.
    pub(crate) fn encrypt(&self, addrs: &[String], data: &[u8]) -> Result<Vec<u8>, String> {
        let mut names = vec![format!("0x{}", self.own)];
        for (addr, fingerprint) in &self.others {
            if addrs.iter().any(|a| a.eq_ignore_ascii_case(addr)) {
                names.push(format!("0x{fingerprint}"));
            }
        }
        names.sort();
        names.dedup();
        // The composer asked for the revocation lists before the send. Asked
        // again here, a server that is down would refuse mail that may
        // already wait in the Outbox.
        let mut args = vec![
            "--pinentry-mode",
            "error",
            "--disable-crl-checks",
            "--cipher-algo",
            "AES256",
            "--encrypt",
        ];
        for name in &names {
            args.extend(["--recipient", name]);
        }
        let out = run(&self.checking, &args, data);
        let refused = out.status().any(|l| l.starts_with("INV_RECP"));
        if !out.success || refused || out.stdout.is_empty() {
            let why = out.last_line().unwrap_or("no message").to_string();
            tracing::warn!(target: "hylki::smime", "gpgsm did not encrypt: {why}");
            return Err(i18n_f(
                "gpgsm did not encrypt the message: {error}",
                &[("error", &why)],
            ));
        }
        Ok(out.stdout)
    }
}

/// The certificate for `address` that allows encryption, checks out, and is
/// the last to expire.
fn choose(
    all: &[Certificate],
    address: &str,
    standing: impl Fn(&Certificate) -> Standing,
) -> Result<Certificate, Problem> {
    let mut named: Vec<&Certificate> = all.iter().filter(|c| names(c, address)).collect();
    named.sort_by_key(|c| std::cmp::Reverse(c.expires));
    let mut problem = Problem::Missing;
    for c in named {
        let found = if !c.encrypts {
            Problem::SignsOnly
        } else {
            match standing(c) {
                Standing::Trusted => return Ok(c.clone()),
                Standing::Expired => Problem::Expired,
                Standing::Revoked => Problem::Revoked,
                Standing::Untrusted => Problem::Untrusted {
                    issuer: c.issuer.clone(),
                },
                Standing::Incomplete => Problem::MissingIssuer,
            }
        };
        if found.rank() < problem.rank() {
            problem = found;
        }
    }
    Err(problem)
}

/// Which of these certificates their authorities have revoked, as far as
/// they answer in time.
fn revoked(checking: &Gpgsm, fingerprints: Vec<String>) -> Vec<String> {
    let (out, answers) = mpsc::channel();
    let checking = checking.clone();
    std::thread::spawn(move || {
        for fpr in fingerprints {
            let found = revocation(&checking, &fpr);
            if out.send((fpr, found)).is_err() {
                return;
            }
        }
    });
    let until = std::time::Instant::now() + REVOCATION_WAIT;
    let mut revoked = Vec::new();
    // Ends when every answer is in, as the sender is gone then.
    while let Ok((fpr, found)) =
        answers.recv_timeout(until.saturating_duration_since(std::time::Instant::now()))
    {
        if found == Revocation::Revoked {
            revoked.push(fpr);
        }
    }
    revoked
}

/// What the certificates of the user's own that name an address can do.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct OwnUses {
    pub(crate) signs: bool,
    pub(crate) encrypts: bool,
}

/// Whether to offer S/MIME to someone writing from `address`. One that will
/// not do, as it has expired, still counts: the send then says so.
pub(crate) fn own_uses(address: &str) -> OwnUses {
    if !super::available() {
        return OwnUses::default();
    }
    uses_of(&super::own_certificates(&Gpgsm::system()), address)
}

fn uses_of(own: &[Certificate], address: &str) -> OwnUses {
    let mut uses = OwnUses::default();
    for c in own.iter().filter(|c| names(c, address)) {
        uses.signs |= c.signs;
        uses.encrypts |= c.encrypts;
    }
    uses
}

fn names(certificate: &Certificate, address: &str) -> bool {
    certificate
        .emails
        .iter()
        .any(|e| e.eq_ignore_ascii_case(address.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cert(fpr: &str, expires: i64, encrypts: bool) -> Certificate {
        Certificate {
            subject: String::new(),
            emails: vec!["Bob@Example.org".into()],
            issuer: "Rig CA".into(),
            fingerprint: fpr.into(),
            expires: Some(expires),
            revoked: false,
            unusable: false,
            signs: true,
            encrypts,
            authority: false,
            validity: None,
        }
    }

    /// The newest certificate that checks out, never one a stranger made
    /// for the address, however new it is.
    #[test]
    fn a_strangers_certificate_is_never_encrypted_to() {
        let all = [
            cert("OLD", 10, true),
            cert("RENEWED", 20, true),
            cert("SIGNS", 30, false),
            cert("STRANGER", 40, true),
        ];
        let standing = |c: &Certificate| match c.fingerprint.as_str() {
            "STRANGER" => Standing::Untrusted,
            _ => Standing::Trusted,
        };
        let found = choose(&all, "bob@example.org", standing).expect("a certificate");
        assert_eq!(found.fingerprint, "RENEWED");
        assert_eq!(
            choose(&all, "ob@example.org", standing),
            Err(Problem::Missing)
        );
    }

    #[test]
    fn the_problem_named_is_the_real_certificates() {
        let all = [cert("STRANGER", 40, true), cert("OLD", 10, true)];
        let found = choose(&all, "bob@example.org", |c| match c.fingerprint.as_str() {
            "OLD" => Standing::Expired,
            _ => Standing::Untrusted,
        });
        assert_eq!(found, Err(Problem::Expired));
        let signs = [cert("SIGNS", 30, false)];
        let found = choose(&signs, "bob@example.org", |_| Standing::Trusted);
        assert_eq!(found, Err(Problem::SignsOnly));
    }
}
