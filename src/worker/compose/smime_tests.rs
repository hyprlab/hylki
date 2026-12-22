//! Mail built encrypted with S/MIME (#847) by one throwaway gpgsm and read
//! with others. Skipped where gpgsm is missing.

use std::io::Write;
use std::path::PathBuf;

use super::build::{build_draft, build_email, build_outgoing};
use super::editable::{decrypt_draft, editable_from_raw, queued_with_bcc, without_recipients};
use super::smime_mime::Built;
use crate::config::AccountConfig;
use crate::mail::smime::test_keybox::{keybox, stand_in, DropKeybox};
use crate::mail::smime::{is_encrypted, unwrap_message, Encryptor, Gpgsm};
use crate::models::PgpSignature;
use crate::worker::outbox::queue_outbox_message;
use crate::worker::test_support::{sample_account, sample_outgoing};
use crate::worker::OutgoingMessage;

const ME: &str = "me@hylki.invalid";
const BOB: &str = "bob@hylki.invalid";
const ADA: &str = "ada@hylki.invalid";

/// I write, Bob and Ada read. I know their certificates and trust them.
struct Rig {
    me: Gpgsm,
    bob: Gpgsm,
    ada: Gpgsm,
    root: PathBuf,
    _homes: Vec<DropKeybox>,
}

impl Rig {
    fn new(name: &str) -> Option<Rig> {
        let root = std::env::temp_dir().join(format!("hylki-se-{name}-{}", std::process::id()));
        let homes = ["me", "bob", "ada"]
            .into_iter()
            .flat_map(|d| [root.join(d).join("hylki-smime"), root.join(d)])
            .map(DropKeybox)
            .collect();
        let make = |dir: &str, address: &str| {
            let dn = format!("Name-DN: CN={dir}\nName-Email: {address}");
            keybox(&root.join(dir), &dn, false)
        };
        let (Some(me), Some(bob), Some(ada)) = (make("me", ME), make("bob", BOB), make("ada", ADA))
        else {
            eprintln!("gpgsm not installed; skipping");
            return None;
        };
        let rig = Rig {
            me,
            bob,
            ada,
            root,
            _homes: homes,
        };
        for other in [&rig.bob, &rig.ada] {
            rig.introduce(other, &rig.me);
            rig.introduce(&rig.me, other);
        }
        let all = rig.trusted("me") + &rig.trusted("bob") + &rig.trusted("ada");
        for dir in ["me", "bob", "ada"] {
            std::fs::write(rig.root.join(dir).join("trustlist.txt"), &all).unwrap();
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
fn nothing_goes_out_readable() {
    let Some(rig) = Rig::new("refused") else {
        return;
    };
    let refused = |msg: &OutgoingMessage| match build_email(&account(), msg) {
        Ok(m) => panic!("sent: {}", String::from_utf8_lossy(&m.formatted())),
        Err(e) => e.to_string(),
    };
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
    assert!(encryptor.problems(ME, &[BOB.into()]).lines.is_empty());
    let named = encryptor.problems(ME, &[BOB.into(), "carol@hylki.invalid".into()]);
    assert_eq!(named.lines.len(), 1, "{named:?}");
    assert_eq!(named.recipients, ["carol@hylki.invalid"]);
    assert!(!named.own);
    // Bob's certificate, no longer trusted.
    let own: String = rig.trusted("me").lines().next().unwrap().to_string() + "\n";
    std::fs::write(rig.root.join("me/trustlist.txt"), own).unwrap();
    let e = refused(&message());
    assert!(e.contains("not trusted on this computer"), "{e}");
}

/// CMS says who else can read a message, so nobody in Bcc is in the one the
/// others get.
#[test]
fn whoever_is_in_bcc_gets_a_message_of_their_own() {
    let Some(rig) = Rig::new("bcc") else { return };
    let msg = OutgoingMessage {
        // Bob and I are no secret.
        bcc: format!("Ada <{ADA}>, {BOB}, {ME}"),
        smime_sign: true,
        ..message()
    };
    let Ok(Built::Copies(copies)) = build_outgoing(&account(), &msg) else {
        panic!("one message for everybody");
    };
    let to = |m: &lettre::Message| -> Vec<String> {
        m.envelope().to().iter().map(|a| a.to_string()).collect()
    };
    let reads = |raw: &[u8], who: &Gpgsm| {
        let u = unwrap_message(raw, who).expect("S/MIME");
        let text = u.inner.map(|i| String::from_utf8(i).unwrap());
        text.is_some_and(|t| t.contains("Meet at noon."))
    };
    let clear = |raw: &[u8]| String::from_utf8_lossy(raw).into_owned();

    let main = copies.main.formatted();
    assert_eq!(to(&copies.main), [BOB, ME]);
    assert!(reads(&main, &rig.bob) && reads(&main, &rig.me) && !reads(&main, &rig.ada));
    assert!(!clear(&main).contains("ada"), "{}", clear(&main));

    assert_eq!(copies.bcc.len(), 1);
    let own = copies.bcc[0].formatted();
    assert_eq!(to(&copies.bcc[0]), [ADA]);
    assert!(reads(&own, &rig.ada) && !reads(&own, &rig.bob));
    assert!(!clear(&own).contains("Bcc:"));
    // The same message, so replies to either find the conversation.
    let headers = |raw: &[u8]| {
        let raw = clear(raw);
        let of = |name: &str| {
            raw.lines()
                .find(|l| l.starts_with(name))
                .unwrap()
                .to_string()
        };
        ["Message-ID:", "Date:", "To:", "Subject:"].map(of)
    };
    assert_eq!(headers(&main), headers(&own));
    assert_eq!(headers(&main), headers(&copies.sent));

    // What I keep is for me alone, and says who was in Bcc only inside.
    assert!(!reads(&copies.sent, &rig.bob) && !reads(&copies.sent, &rig.ada));
    assert!(!clear(&copies.sent).contains("Bcc:") && !clear(&copies.sent).contains("ada@"));
    let kept = unwrap_message(&copies.sent, &rig.me).expect("S/MIME");
    assert_eq!(kept.status.bcc, format!("Ada <{ADA}>, {BOB}, {ME}"));
    assert!(matches!(kept.status.signature, PgpSignature::Good { .. }));
    // Opened from the Outbox to be edited, it has them back.
    let opened = editable_from_raw(&decrypt_draft(&copies.sent).expect("decrypted"), &[]);
    assert_eq!(opened.bcc, format!("Ada <{ADA}>, {BOB}, {ME}"));
    assert_eq!(opened.to, format!("Bob <{BOB}>"));
    // S/MIME marks the encrypted part as a file, which the text is not.
    assert!(opened.body_html.contains("Meet at noon."));

    // Not signed, and with nobody named at all.
    let alone = OutgoingMessage {
        to: String::new(),
        bcc: format!("{ADA}, {BOB}"),
        ..message()
    };
    let Ok(Built::Copies(copies)) = build_outgoing(&account(), &alone) else {
        panic!("one message for both");
    };
    assert_eq!(to(&copies.main), [ADA]);
    assert_eq!(to(&copies.bcc[0]), [BOB]);
    assert!(!reads(&copies.main.formatted(), &rig.bob));
    let kept = unwrap_message(&copies.sent, &rig.me).expect("S/MIME");
    assert_eq!(kept.status.bcc, format!("{ADA}, {BOB}"));
    // Sent past the Outbox there would be nowhere for the copies to wait.
    let refused = build_email(&account(), &alone)
        .expect_err("refused")
        .to_string();
    assert!(refused.contains("Outbox"), "{refused}");
}

/// In the Outbox it is one message until it has gone.
#[test]
fn the_outbox_keeps_every_copy() {
    let Some(rig) = Rig::new("outbox") else {
        return;
    };
    let cache = crate::cache::Cache::in_memory().expect("cache");
    let msg = OutgoingMessage {
        bcc: ADA.into(),
        ..message()
    };
    let id =
        queue_outbox_message(Some(&cache), 1, &account(), &msg, None, "", None).expect("queued");
    let listed = cache.outbox_items(1);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].rcpts, [BOB]);
    let sent = listed[0].sent_raw.clone().expect("a copy to keep");
    assert!(unwrap_message(&sent, &rig.me).unwrap().status.decrypted);
    let copies = cache.outbox_sent(id, 1);
    assert_eq!(copies.len(), 1);
    assert_eq!(copies[0].rcpts, [ADA]);
    assert!(
        unwrap_message(&copies[0].raw, &rig.ada)
            .unwrap()
            .status
            .decrypted
    );
    // Microsoft 365 reads the recipients off the message.
    let raw = queued_with_bcc(&without_recipients(&copies[0].raw), &copies[0].rcpts);
    let head = String::from_utf8_lossy(&raw)
        .split("\r\n\r\n")
        .next()
        .unwrap()
        .to_string();
    assert!(head.contains(ADA) && !head.contains(BOB), "{head}");
    assert!(head.contains("Subject: Lunch"), "{head}");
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
