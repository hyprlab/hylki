//! Which keys in the store `sq` holds to be their owners' (#759).
//!
//! `sq` keeps the user's say on that in the store itself: `sq pki link add`
//! has the store's trust root certify a key's user id, and a key linked as
//! an authority (the user's own, after `sq key generate --own-key`) passes
//! that on to the keys it vouches for. Sequoia's web of trust reads those
//! certifications the way `sq pki authenticate` does, so a key `sq` calls
//! authenticated is one Hylki calls trusted, without a second check here.

use std::collections::HashMap;

use sequoia_openpgp as openpgp;
use sequoia_wot as wot;

use openpgp::cert::prelude::*;
use openpgp::policy::StandardPolicy;
use openpgp::Fingerprint;

/// The user ids `sq` fully authenticates, by key, among `certs`. `sqs` are
/// the keys `sq` keeps in the store for itself, the trust `root` among
/// them, which the paths to a key run through.
pub(super) fn authenticated(
    certs: &[Cert],
    sqs: &[Cert],
    root: &Fingerprint,
) -> HashMap<Fingerprint, Vec<String>> {
    let mut out = HashMap::new();
    // Only a key somebody certified can be reached from the root.
    let certified = |c: &&Cert| c.userids().any(|u| u.certifications().next().is_some());
    if !certs.iter().any(|c| certified(&c)) {
        return out;
    }
    let policy = StandardPolicy::new();
    let network = match wot::Network::from_cert_refs(
        certs.iter().chain(sqs),
        &policy,
        None,
        std::slice::from_ref(root),
    ) {
        Ok(n) => n,
        Err(e) => {
            tracing::warn!(target: "hylki::pgp", "sq's trust could not be read: {e}");
            return out;
        }
    };
    for cert in certs.iter().filter(certified) {
        let fpr = cert.fingerprint();
        let uids: Vec<String> = cert
            .userids()
            .filter(|u| {
                network
                    .authenticate(u.userid(), &fpr, wot::FULLY_TRUSTED)
                    .amount()
                    >= wot::FULLY_TRUSTED
            })
            .map(|u| String::from_utf8_lossy(u.userid().value()).into_owned())
            .collect();
        if !uids.is_empty() {
            out.insert(fpr, uids);
        }
    }
    out
}
