//! The user's own v6 keys in Sequoia's key store, end to end (#759): the
//! store is the throwaway keyring's own, beside it.

use sequoia_openpgp as openpgp;

use openpgp::cert::prelude::*;
use openpgp::policy::StandardPolicy;
use openpgp::serialize::SerializeInto;
use openpgp::Profile;

use super::keystore;
use super::tests::{
    encrypted_mail, fpr, public, sequoia_decrypts, sign_and_encrypt, signed_mail, v6_cert, Root,
    SIX,
};
use super::Store;
use crate::mail::pgp::keys::KeyValidity;
use crate::mail::pgp::{
    available, delete_key, encrypt, import_keys, list_keys, sign_detached, unwrap_message, Gpg,
    Recipient,
};
use crate::models::{PgpSignature, PgpTrust};

const ME: &str = "Me Six <me6@hylki.invalid>";
const PART: &str = "Content-Type: text/plain\r\n\r\nsigned from the key store";

fn tsk(cert: &Cert) -> Vec<u8> {
    cert.as_tsk().armored().to_vec().unwrap()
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
fn an_own_v6_key_signs_and_reads_through_the_key_store() {
    if !available() {
        eprintln!("gpg not installed; skipping");
        return;
    }
    let root = Root::new("keystore");
    let me = root.keyring("me");
    let mine = v6_cert(&[ME]);
    import_keys(&me, &tsk(&mine)).expect("imported");

    // The secret half went to the key store, the public half beside the
    // other keys gpg cannot hold.
    let dir = keystore::dir(&me).unwrap();
    assert!(dir.join(format!("{}.pgp", mine.fingerprint())).is_file());
    assert!(!Store::of(&me).unwrap().find(&fpr(&mine)).unwrap().is_tsk());
    let own = list_keys(&me, true);
    assert_eq!(own.len(), 1, "{own:?}");
    assert!(own[0].sequoia && own[0].can_sign && own[0].can_encrypt);
    assert_eq!(own[0].validity, KeyValidity::Ultimate);

    // It signs.
    let (signature, micalg) = sign_detached(&me, PART.as_bytes(), &fpr(&mine)).expect("signed");
    assert_eq!(micalg, "pgp-sha512");
    let u = unwrap_message(&signed_mail(ME, PART, &signature), &me).expect("signed");
    assert_eq!(good(&u.status), Some(PgpTrust::Full), "{:?}", u.status);

    // It reads mail a correspondent with a v6 key sent it.
    let six = v6_cert(&[SIX]);
    import_keys(&me, &public(&six)).unwrap();
    let body = b"Content-Type: text/plain\r\n\r\nsealed for the key store";
    let mail = encrypted_mail(SIX, &sign_and_encrypt(&six, &mine, body));
    let u = unwrap_message(&mail, &me).expect("encrypted");
    assert!(u.status.decrypted, "{:?}", u.status);
    assert_eq!(good(&u.status), Some(PgpTrust::Unknown), "{:?}", u.status);
    assert!(
        String::from_utf8_lossy(u.inner.as_deref().unwrap()).contains("sealed for the key store")
    );

    // It sends: signed by the key store, to the correspondent and to itself.
    let data = b"Content-Type: text/plain\r\n\r\nfrom the key store";
    let sealed = encrypt(
        &me,
        data,
        &[Recipient::Id(fpr(&six)), Recipient::Id(fpr(&mine))],
        &[],
        Some(&fpr(&mine)),
    )
    .expect("sealed");
    assert_eq!(sequoia_decrypts(&six, &sealed), data);
    let u = unwrap_message(&encrypted_mail(ME, &sealed), &me).expect("encrypted");
    assert!(u.status.decrypted, "{:?}", u.status);
    assert_eq!(good(&u.status), Some(PgpTrust::Full), "{:?}", u.status);

    // Deleting it takes the secret half out of the key store too.
    delete_key(&me, &fpr(&mine), true).expect("deleted");
    assert!(!dir.join(format!("{}.pgp", mine.fingerprint())).exists());
    assert!(list_keys(&me, true).is_empty());
}

#[test]
fn a_locked_key_takes_its_password_from_gpg_agent() {
    if !available() {
        eprintln!("gpg not installed; skipping");
        return;
    }
    let root = Root::new("locked");
    let me = root.keyring("me");
    // Set before gpg starts the keyring's agent.
    std::fs::write(
        root.0.join("me").join("gpg-agent.conf"),
        "allow-preset-passphrase\n",
    )
    .unwrap();
    let (mine, _) = CertBuilder::general_purpose(Some(ME))
        .set_profile(Profile::RFC9580)
        .unwrap()
        .set_password(Some("correct horse".into()))
        .generate()
        .unwrap();
    import_keys(&me, &tsk(&mine)).expect("imported");
    let policy = StandardPolicy::new();
    let signing = mine
        .keys()
        .with_policy(&policy, None)
        .for_signing()
        .next()
        .unwrap()
        .key()
        .clone()
        .parts_into_public()
        .role_into_unspecified();
    preset(&me, &keystore::cache_id(&signing), "correct horse");

    let (signature, _) = sign_detached(&me, PART.as_bytes(), &fpr(&mine)).expect("signed");
    let u = unwrap_message(&signed_mail(ME, PART, &signature), &me).expect("signed");
    assert_eq!(good(&u.status), Some(PgpTrust::Full), "{:?}", u.status);
}

/// Put a password in the keyring's agent, as pinentry would have.
fn preset(gpg: &Gpg, cache_id: &str, password: &str) {
    let home = gpg.home.as_ref().unwrap();
    let hex: String = password.bytes().map(|b| format!("{b:02X}")).collect();
    let out = std::process::Command::new("gpg-connect-agent")
        .env("GNUPGHOME", home)
        .arg(format!("PRESET_PASSPHRASE {cache_id} -1 {hex}"))
        .arg("/bye")
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("OK"),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}
