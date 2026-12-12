//! Keys that are in Sequoia's stores and not in gpg's keyring (#759), as
//! `sq` leaves them: it makes v4 keys unless asked for v6 ones, and gpg
//! never hears of them. The stores are the throwaway keyring's own.

use sequoia_openpgp as openpgp;

use openpgp::cert::prelude::*;
use openpgp::packet::signature::SignatureBuilder;
use openpgp::parse::Parse;
use openpgp::serialize::SerializeInto;
use openpgp::types::SignatureType;

use super::tests::{
    detached, encrypted_mail, fpr, public, sequoia_decrypts, sign_and_encrypt, signed_mail,
    v4_cert, Root,
};
use super::{gpg_keys, keystore, Store};
use crate::mail::pgp::keys::KeyValidity;
use crate::mail::pgp::{
    available, encrypt, export_public, generate_key, import_keys, list_keys, public_key_for,
    sign_detached, trust_key, unwrap_message, Gpg, KeyInfo, Recipient,
};
use crate::models::{PgpSignature, PgpTrust};

const ME: &str = "Me Four <me4@hylki.invalid>";
const PAL: &str = "Pal Four <pal4@hylki.invalid>";
const PART: &str = "Content-Type: text/plain\r\n\r\nsigned by a key sq made";

/// What `sq key generate` or `sq key import` leaves of a key: the secret
/// half in the key store, the public one in the certificate store.
fn sq_key(gpg: &Gpg, cert: &Cert) {
    keystore::import(gpg, cert.clone()).expect("in the key store");
    sq_cert(gpg, cert);
}

/// What `sq cert import` leaves of somebody's key.
fn sq_cert(gpg: &Gpg, cert: &Cert) {
    Store::of(gpg)
        .unwrap()
        .insert(cert.clone())
        .expect("in the certificate store");
}

fn listed(gpg: &Gpg, cert: &Cert) -> Vec<KeyInfo> {
    list_keys(gpg, false)
        .into_iter()
        .filter(|k| k.fingerprint == fpr(cert))
        .collect()
}

fn good(status: &crate::models::PgpStatus) -> Option<PgpTrust> {
    match status.signature {
        PgpSignature::Good {
            trust,
            from_mismatch: false,
            ..
        } => Some(trust),
        _ => None,
    }
}

#[test]
fn a_v4_key_only_sequoia_has_is_used_from_its_stores() {
    if !available() {
        eprintln!("gpg not installed; skipping");
        return;
    }
    let root = Root::new("sq-v4");
    let me = root.keyring("me");
    let mine = v4_cert(ME);
    let pal = v4_cert(PAL);
    sq_key(&me, &mine);
    sq_cert(&me, &pal);

    // Both are listed, the user's as their own, and gpg has neither.
    let own = list_keys(&me, true);
    assert_eq!(own.len(), 1, "{own:?}");
    assert_eq!(own[0].fingerprint, fpr(&mine));
    assert!(own[0].sequoia && own[0].can_sign && own[0].can_encrypt);
    assert_eq!(own[0].validity, KeyValidity::Ultimate);
    let theirs = listed(&me, &pal);
    assert_eq!(theirs.len(), 1, "{theirs:?}");
    assert!(theirs[0].sequoia && !theirs[0].validity.trusted());
    assert!(gpg_keys::of(&me).public.is_empty());
    assert_eq!(
        public_key_for(&me, "pal4@hylki.invalid").map(|k| k.fingerprint),
        Some(fpr(&pal))
    );

    // The user's signs, and its signature reads as their own.
    let (signature, _) = sign_detached(&me, PART.as_bytes(), &fpr(&mine)).expect("signed");
    let u = unwrap_message(&signed_mail(ME, PART, &signature), &me).expect("signed");
    assert_eq!(good(&u.status), Some(PgpTrust::Full), "{:?}", u.status);

    // The correspondent's signature is checked, and trusted once the user
    // checked the key.
    let mail = signed_mail(PAL, PART, &detached(&pal, PART.as_bytes()));
    let u = unwrap_message(&mail, &me).expect("signed");
    assert_eq!(good(&u.status), Some(PgpTrust::Unknown), "{:?}", u.status);
    trust_key(&me, &fpr(&pal), None).expect("checked");
    let u = unwrap_message(&mail, &me).expect("signed");
    assert_eq!(good(&u.status), Some(PgpTrust::Full), "{:?}", u.status);

    // Mail goes out to it, signed by the user's.
    let data = b"Content-Type: text/plain\r\n\r\nto a key sq imported";
    let sealed = encrypt(
        &me,
        data,
        &[Recipient::Id(fpr(&pal)), Recipient::Id(fpr(&mine))],
        &[],
        Some(&fpr(&mine)),
    )
    .expect("sealed");
    assert_eq!(sequoia_decrypts(&pal, &sealed), data);
    let u = unwrap_message(&encrypted_mail(ME, &sealed), &me).expect("encrypted");
    assert!(u.status.decrypted, "{:?}", u.status);
    assert_eq!(good(&u.status), Some(PgpTrust::Full), "{:?}", u.status);

    // And mail the correspondent sealed for it reads.
    let body = b"Content-Type: text/plain\r\n\r\nsealed for a key sq made";
    let mail = encrypted_mail(PAL, &sign_and_encrypt(&pal, &mine, body));
    let u = unwrap_message(&mail, &me).expect("encrypted");
    assert!(u.status.decrypted, "{:?}", u.status);
    assert_eq!(good(&u.status), Some(PgpTrust::Full), "{:?}", u.status);
}

#[test]
fn a_key_gpg_has_too_stays_with_gpg() {
    if !available() {
        eprintln!("gpg not installed; skipping");
        return;
    }
    let root = Root::new("sq-both");
    let me = root.keyring("me");
    let pal = v4_cert(PAL);
    import_keys(&me, &public(&pal)).expect("in gpg");
    sq_cert(&me, &pal);

    // Listed once, as gpg's, and the store does not answer for it.
    let theirs = listed(&me, &pal);
    assert_eq!(theirs.len(), 1, "{theirs:?}");
    assert!(!theirs[0].sequoia);
    assert!(Store::of(&me).unwrap().find(&fpr(&pal)).is_none());

    // The user's own, with gpg knowing the public half only: the key store
    // has the secret one, so it is the store's, and listed once.
    let mine = v4_cert(ME);
    import_keys(&me, &public(&mine)).expect("in gpg");
    sq_key(&me, &mine);
    let own = listed(&me, &mine);
    assert_eq!(own.len(), 1, "{own:?}");
    assert!(own[0].sequoia && own[0].validity == KeyValidity::Ultimate);
    assert_eq!(list_keys(&me, true).len(), 1);

    // Once gpg has the secret half as well, it is gpg's again.
    let tsk = mine.as_tsk().armored().to_vec().unwrap();
    import_keys(&me, &tsk).expect("secret half in gpg");
    let own = listed(&me, &mine);
    assert_eq!(own.len(), 1, "{own:?}");
    assert!(!own[0].sequoia);
    let secret = list_keys(&me, true);
    assert_eq!(secret.len(), 1, "{secret:?}");
    assert!(!secret[0].sequoia);
}

#[test]
fn mail_signed_by_a_key_sq_imported_reads_when_gpg_decrypts_it() {
    if !available() {
        eprintln!("gpg not installed; skipping");
        return;
    }
    let root = Root::new("sq-signer");
    let me = root.keyring("me");
    let own = generate_key(&me, "Me", "me@hylki.invalid", "never", "").expect("own key");
    let mine = Cert::from_bytes(&export_public(&me, &own).unwrap()).unwrap();
    let pal = v4_cert(PAL);
    sq_cert(&me, &pal);

    let body = b"Content-Type: text/plain\r\n\r\nsealed by a key sq imported";
    let mail = encrypted_mail(PAL, &sign_and_encrypt(&pal, &mine, body));
    let u = unwrap_message(&mail, &me).expect("encrypted");
    assert!(u.status.decrypted, "{:?}", u.status);
    assert_eq!(good(&u.status), Some(PgpTrust::Unknown), "{:?}", u.status);
    assert!(String::from_utf8_lossy(u.inner.as_deref().unwrap())
        .contains("sealed by a key sq imported"));
}

#[test]
fn the_keys_sq_keeps_for_itself_are_not_listed() {
    let root = Root::new("sq-own");
    let me = root.keyring("me");
    let pal = v4_cert(PAL);
    sq_cert(&me, &pal);
    // `sq` lists its trust root and the authorities it makes by fingerprint
    // like any key, and keeps each in a file of its own as well.
    let dir = me.home.as_ref().unwrap().join("pubring.cert.d");
    for (name, uid) in [
        ("trust-root", "Local Trust Root"),
        ("_sequoia_ca_keys.openpgp.org.pgp", "Downloaded from keys.openpgp.org"),
    ] {
        let cert = v4_cert(uid);
        sq_cert(&me, &cert);
        std::fs::write(dir.join(name), cert.as_tsk().to_vec().unwrap()).unwrap();
    }
    let keys = list_keys(&me, false);
    assert_eq!(keys.len(), 1, "{keys:?}");
    assert_eq!(keys[0].fingerprint, fpr(&pal));
}

/// A key made an hour ago, so certifications on it can be told apart by
/// their time.
fn older_cert(uid: &str) -> Cert {
    let then = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    let (cert, _) = CertBuilder::general_purpose(Some(uid))
        .set_creation_time(then)
        .generate()
        .unwrap();
    cert
}

/// `cert` with its user id certified by `by`, `minutes_ago`: as a link from
/// `sq`'s trust root, or a vouch from a key. `trust` is the depth and the
/// amount of a certification that says more than "this is theirs": an
/// authority's, or a retraction's amount of nothing.
fn certified(cert: &Cert, by: &Cert, minutes_ago: u64, trust: Option<(u8, u8)>) -> Cert {
    let mut signer = by
        .primary_key()
        .key()
        .clone()
        .parts_into_secret()
        .unwrap()
        .into_keypair()
        .unwrap();
    let when = std::time::SystemTime::now() - std::time::Duration::from_secs(minutes_ago * 60);
    let mut builder = SignatureBuilder::new(SignatureType::GenericCertification)
        .set_signature_creation_time(when)
        .unwrap();
    if let Some((depth, amount)) = trust {
        builder = builder.set_trust_signature(depth, amount).unwrap();
    }
    let uid = cert.userids().next().unwrap().userid().clone();
    let sig = uid.bind(&mut signer, cert, builder).unwrap();
    cert.clone().insert_packets([sig]).unwrap().0
}

#[test]
fn a_key_sq_authenticates_is_trusted() {
    let root = Root::new("sq-trust");
    let me = root.keyring("me");
    let dir = me.home.as_ref().unwrap().join("pubring.cert.d");
    let trust_root = older_cert("Local Trust Root");
    sq_cert(&me, &trust_root);
    std::fs::write(dir.join("trust-root"), trust_root.as_tsk().to_vec().unwrap()).unwrap();
    let trusted = |cert: &Cert, addr: &str| {
        let key = listed(&me, cert).pop().expect("listed");
        key.validity.trusted() && key.vouched_for(addr)
    };

    // Imported and nothing more: not trusted.
    let pal = older_cert(PAL);
    sq_cert(&me, &pal);
    assert!(!trusted(&pal, "pal4@hylki.invalid"));

    // `sq pki link add`: the trust root certifies the user id.
    sq_cert(&me, &certified(&pal, &trust_root, 30, None));
    assert!(trusted(&pal, "pal4@hylki.invalid"));

    // `sq pki vouch add` by a key linked as an authority, as the user's
    // own is after `sq key generate --own-key`.
    let mine = older_cert(ME);
    sq_cert(&me, &certified(&mine, &trust_root, 30, Some((255, 120))));
    let friend = older_cert("Friend <friend@hylki.invalid>");
    sq_cert(&me, &certified(&friend, &mine, 20, None));
    assert!(trusted(&friend, "friend@hylki.invalid"));
    // A stranger's word counts for nothing.
    let stranger = older_cert("Stranger <stranger@hylki.invalid>");
    let other = older_cert("Other <other@hylki.invalid>");
    sq_cert(&me, &stranger);
    sq_cert(&me, &certified(&other, &stranger, 20, None));
    assert!(!trusted(&other, "other@hylki.invalid"));

    // `sq pki link retract`: a later certification for nothing.
    let linked = certified(&pal, &trust_root, 30, None);
    sq_cert(&me, &certified(&linked, &trust_root, 10, Some((0, 0))));
    assert!(!trusted(&pal, "pal4@hylki.invalid"));
    // What the user checked in Hylki stands whatever `sq` says.
    trust_key(&me, &fpr(&pal), None).expect("checked");
    assert!(trusted(&pal, "pal4@hylki.invalid"));
}

/// The details dialog and the composer's list say what a key in the stores
/// is: its version, algorithms and keys, and that its secret half is at
/// hand when it is the user's own.
#[test]
fn a_store_key_tells_what_it_is_made_of() {
    if !available() {
        eprintln!("gpg not installed; skipping");
        return;
    }
    let root = Root::new("sq-details");
    let me = root.keyring("me");
    let mine = super::tests::v6_cert(&[ME]);
    let pal = v4_cert(PAL);
    sq_key(&me, &mine);
    sq_cert(&me, &pal);

    let own = list_keys(&me, true);
    assert_eq!(own[0].version, 6);
    assert!(
        own[0].kind_label().starts_with("OpenPGP v6 · "),
        "{}",
        own[0].kind_label()
    );
    assert!(!own[0].algorithms.is_empty());

    let d = crate::mail::pgp::key_details(&me, &fpr(&mine)).expect("details");
    assert_eq!(d.version, 6);
    assert!(d.sequoia && d.own);
    assert_eq!(d.parts.len(), mine.keys().count());
    assert_eq!(d.primary().unwrap().fingerprint, fpr(&mine));
    assert!(d.primary().unwrap().usage.certify);
    assert!(d.parts.iter().all(|p| p.secret), "{:?}", d.parts);
    assert_eq!(d.user_ids[0].text, ME);
    assert_eq!(d.user_ids[0].validity, KeyValidity::Ultimate);

    let d = crate::mail::pgp::key_details(&me, &fpr(&pal)).expect("details");
    assert_eq!(d.version, 4);
    assert!(d.sequoia && !d.own);
    assert!(d.parts.iter().all(|p| !p.secret));
    assert_eq!(d.user_ids[0].validity, KeyValidity::Unknown);
    assert!(d.parts.iter().any(|p| p.usage.encrypt));
}

/// A gpg key's details come from gpg: its subkeys and their secret halves.
#[test]
fn a_gpg_key_tells_what_it_is_made_of() {
    if !available() {
        eprintln!("gpg not installed; skipping");
        return;
    }
    let root = Root::new("gpg-details");
    let me = root.keyring("me");
    let made = generate_key(&me, "Dee Tail", "dee@hylki.invalid", "1y", "").expect("a key");
    let key = list_keys(&me, true).into_iter().next().expect("listed");
    assert_eq!(key.fingerprint, made);
    assert_eq!(key.version, 4);
    assert!(!key.algorithms.is_empty(), "{key:?}");
    let d = crate::mail::pgp::key_details(&me, &made).expect("details");
    assert!(d.own && !d.sequoia);
    assert!(d.parts.len() >= 2, "{d:?}");
    assert!(d.parts.iter().any(|p| p.usage.encrypt));
    assert!(d.parts.iter().all(|p| p.secret));
    assert_eq!(d.user_ids[0].text, "Dee Tail <dee@hylki.invalid>");
}
