//! Mail built encrypted with S/MIME (#847) by one throwaway gpgsm and read
//! with another. Skipped where gpgsm is missing.

use std::io::Write;
use std::path::PathBuf;

use super::build::{build_draft, build_email};
use super::editable::{decrypt_draft, editable_from_raw};
use crate::config::AccountConfig;
use crate::mail::smime::test_keybox::{keybox, stand_in, DropKeybox};
use crate::mail::smime::{is_encrypted, unwrap_message, Encryptor, Gpgsm};
use crate::models::PgpSignature;
use crate::worker::test_support::{sample_account, sample_outgoing};
use crate::worker::OutgoingMessage;

const ME: &str = "me@hylki.invalid";
const BOB: &str = "bob@hylki.invalid";

/// I write, Bob reads. I know Bob's certificate and trust it.
struct Rig {
    me: Gpgsm,
    bob: Gpgsm,
    root: PathBuf,
    _homes: Vec<DropKeybox>,
}

impl Rig {
    fn new(name: &str) -> Option<Rig> {
        let root = std::env::temp_dir().join(format!("hylki-se-{name}-{}", std::process::id()));
        let homes = ["me/hylki-smime", "bob/hylki-smime", "me", "bob"]
            .map(|d| DropKeybox(root.join(d)))
            .into();
        let make = |dir: &str, address: &str| {
            let dn = format!("Name-DN: CN={dir}\nName-Email: {address}");
            keybox(&root.join(dir), &dn, false)
        };
        let (Some(me), Some(bob)) = (make("me", ME), make("bob", BOB)) else {
            eprintln!("gpgsm not installed; skipping");
            return None;
        };
        let rig = Rig {
            me,
            bob,
            root,
            _homes: homes,
        };
        rig.introduce(&rig.bob, &rig.me);
        rig.introduce(&rig.me, &rig.bob);
        let both = rig.trusted("me") + &rig.trusted("bob");
        for dir in ["me", "bob"] {
            std::fs::write(rig.root.join(dir).join("trustlist.txt"), &both).unwrap();
        }
        stand_in(&rig.me);
        Some(rig)
    }

    fn trusted(&self, dir: &str) -> String {
        std::fs::read_to_string(self.root.join(dir).join("trustlist.txt")).unwrap()
    }

    /// Put the certificate of `who` in the keybox of `to`.
    fn introduce(&self, who: &Gpgsm, to: &Gpgsm) {
        let certificate = who.command().arg("--export").output().unwrap().stdout;
        let mut import = to
            .command()
            .arg("--import")
            .stdin(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        import
            .stdin
            .take()
            .unwrap()
            .write_all(&certificate)
            .unwrap();
        assert!(import.wait().unwrap().success());
    }
}

fn account() -> AccountConfig {
    AccountConfig {
        name: "Me".into(),
        email: ME.into(),
        ..sample_account()
    }
}

fn message() -> OutgoingMessage {
    OutgoingMessage {
        to: format!("Bob <{BOB}>"),
        subject: "Lunch".into(),
        body: "Meet at noon.".into(),
        smime_encrypt: true,
        ..sample_outgoing()
    }
}

#[test]
fn everyone_it_is_for_can_read_it_and_nobody_else() {
    let Some(rig) = Rig::new("sent") else { return };
    let msg = OutgoingMessage {
        smime_sign: true,
        // OpenPGP's Sign does not take S/MIME's encryption away.
        sign: true,
        ..message()
    };
    let raw = build_email(&account(), &msg).expect("built").formatted();
    let text = String::from_utf8_lossy(&raw).into_owned();
    assert!(is_encrypted(&raw), "{text}");
    assert!(text.contains("smime-type=enveloped-data"), "{text}");
    assert!(text.contains("Subject: Lunch"), "{text}");
    assert!(!text.contains("Meet at noon"));
    // Bob, and me in Sent.
    for reader in [&rig.bob, &rig.me] {
        let u = unwrap_message(&raw, reader).expect("S/MIME");
        assert!(u.status.decrypted, "{:?}", u.status);
        let inner = String::from_utf8(u.inner.expect("the text")).unwrap();
        assert!(inner.contains("Meet at noon."), "{inner}");
        assert!(
            matches!(u.status.signature, PgpSignature::Good { .. }),
            "{:?}",
            u.status
        );
    }
    // OpenPGP's Encrypt wins, as the composer has only one of them on.
    let both = OutgoingMessage {
        encrypt: true,
        ..message()
    };
    if let Ok(built) = build_email(&account(), &both) {
        assert!(!is_encrypted(&built.formatted()));
    }
}

#[test]
fn nothing_goes_out_readable_or_shows_who_was_in_bcc() {
    let Some(rig) = Rig::new("refused") else {
        return;
    };
    let refused = |msg: &OutgoingMessage| match build_email(&account(), msg) {
        Ok(m) => panic!("sent: {}", String::from_utf8_lossy(&m.formatted())),
        Err(e) => e.to_string(),
    };
    let hidden = OutgoingMessage {
        bcc: format!("ada@hylki.invalid, {BOB}, {ME}"),
        ..message()
    };
    let e = refused(&hidden);
    assert!(e.contains("ada@hylki.invalid"), "{e}");
    assert!(!e.contains(BOB) && !e.contains(ME), "{e}");
    // To someone without a certificate, beside one who has it.
    let stranger = OutgoingMessage {
        cc: "carol@hylki.invalid".into(),
        ..message()
    };
    assert!(refused(&stranger).contains("no S/MIME certificate for carol@hylki.invalid"));
    // From an address that is not on my certificate.
    let alias = OutgoingMessage {
        from_alias: Some("alias@hylki.invalid".into()),
        ..message()
    };
    assert!(refused(&alias).contains("alias@hylki.invalid"));

    let encryptor = Encryptor::at(&rig.me);
    assert!(encryptor.problems(ME, &[BOB.into()]).is_empty());
    let named = encryptor.problems(ME, &[BOB.into(), "carol@hylki.invalid".into()]);
    assert_eq!(named.len(), 1, "{named:?}");
    // Bob's certificate, no longer trusted.
    let own: String = rig.trusted("me").lines().next().unwrap().to_string() + "\n";
    std::fs::write(rig.root.join("me/trustlist.txt"), own).unwrap();
    let e = refused(&message());
    assert!(e.contains("not trusted on this computer"), "{e}");
}

#[test]
fn a_draft_is_kept_for_me_alone_and_opens_as_it_was() {
    let Some(rig) = Rig::new("draft") else { return };
    let msg = OutgoingMessage {
        // A recipient without a certificate yet, and one hidden.
        to: "Carol <carol@hylki.invalid>".into(),
        bcc: "ada@hylki.invalid".into(),
        smime_sign: true,
        ..message()
    };
    let raw = build_draft(&account(), &msg).expect("built").formatted();
    let text = String::from_utf8_lossy(&raw).into_owned();
    assert!(is_encrypted(&raw), "{text}");
    assert!(!text.contains("ada@hylki.invalid") && !text.contains("noon"));
    let bob = unwrap_message(&raw, &rig.bob).expect("S/MIME");
    assert!(bob.inner.is_none() && !bob.status.decrypted);

    let opened = editable_from_raw(&decrypt_draft(&raw).expect("decrypted"), &[]);
    assert_eq!(opened.to, "Carol <carol@hylki.invalid>");
    assert_eq!(opened.bcc, "ada@hylki.invalid");
    assert_eq!(opened.subject, "Lunch");
    assert!(opened.body_html.contains("Meet at noon."));
    assert!(opened.smime_encrypt && !opened.encrypt);

    // From an address without a certificate it cannot be sealed. It is
    // kept, and still says that it is to be encrypted.
    let alias = OutgoingMessage {
        from_alias: Some("alias@hylki.invalid".into()),
        ..msg
    };
    let raw = build_draft(&account(), &alias).expect("built").formatted();
    assert!(!is_encrypted(&raw));
    let opened = editable_from_raw(&raw, &[]);
    assert!(opened.smime_encrypt);
    assert_eq!(opened.bcc, "ada@hylki.invalid");
}
