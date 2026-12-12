//! Keys that are in Sequoia's stores and not in gpg's keyring (#759), as
//! `sq` leaves them: it makes v4 keys unless asked for v6 ones, and gpg
//! never hears of them. The stores are the throwaway keyring's own.

use sequoia_openpgp as openpgp;

use openpgp::cert::prelude::*;
use openpgp::parse::Parse;
use openpgp::serialize::SerializeInto;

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
