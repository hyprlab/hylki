//! Mail signed and encrypted by one throwaway gpgsm and read with another.
//! The tests that need gpgsm skip themselves where it is missing.

use std::path::{Path, PathBuf};

use super::inbound::{detect, is_encrypted, judged, unwrap_message, Shape, why_not_decrypted};
use super::standing::{Signer, Standing};
use super::test_keybox::{keybox, DropKeybox};
use super::{keybox as checking, run, sign_detached, Certificate, Gpgsm};
use crate::models::{PgpSignature, PgpStatus, PgpTrust, SmimeSigned, SmimeVerdict};

const BOB: &str = "bob@hylki.invalid";

/// Bob, who sends, and the reader of the mail, who trusts Bob's
/// certificate and has one of their own.
struct Rig {
    bob: Gpgsm,
    me: Gpgsm,
    root: PathBuf,
    _homes: [DropKeybox; 3],
}

impl Rig {
    fn new(name: &str) -> Option<Rig> {
        let root = std::env::temp_dir().join(format!("hylki-sm-{name}-{}", std::process::id()));
        let (bob_home, my_home) = (root.join("bob"), root.join("me"));
        let homes = [
            DropKeybox(my_home.join("hylki-smime")),
            DropKeybox(bob_home.clone()),
            DropKeybox(my_home.clone()),
        ];
        let bob = keybox(
            &bob_home,
            &format!("Name-DN: CN=Bob\nName-Email: {BOB}"),
            false,
        );
        let me = keybox(
            &my_home,
            "Name-DN: CN=Me\nName-Email: me@hylki.invalid",
            false,
        );
        let (Some(bob), Some(me)) = (bob, me) else {
            eprintln!("gpgsm not installed; skipping");
            return None;
        };
        // A signature leaves out the root certificate, which Bob's is.
        std::fs::write(bob_home.join("gpgsm.conf"), "include-certs -1\n").unwrap();
        let rig = Rig {
            bob,
            me,
            root,
            _homes: homes,
        };
        rig.trust(true);
        Some(rig)
    }

    /// Whether the reader's `trustlist.txt` has Bob's certificate.
    fn trust(&self, on: bool) {
        let theirs = std::fs::read_to_string(self.root.join("bob/trustlist.txt")).unwrap();
        let line = if on { theirs } else { "# nobody\n".into() };
        std::fs::write(self.root.join("me/trustlist.txt"), line).unwrap();
    }

    fn read(&self, raw: &[u8]) -> (String, PgpStatus) {
        let u = unwrap_message(raw, &self.me).expect("S/MIME");
        let body = u.inner.unwrap_or_default();
        (String::from_utf8_lossy(&body).into_owned(), u.status)
    }

    /// `data` signed by Bob with the content inside.
    fn opaque(&self, data: &[u8]) -> Vec<u8> {
        let out = run(&self.bob, &["--sign"], data);
        assert!(!out.stdout.is_empty(), "{}", out.log);
        out.stdout
    }

    /// `data` encrypted by Bob to the reader's certificate.
    fn encrypted(&self, data: &[u8]) -> Vec<u8> {
        let mine = run(&self.me, &["--export"], b"").stdout;
        run(&self.bob, &["--import"], &mine);
        // The recipient's root has to be trusted by the sender too.
        let mut list = std::fs::read_to_string(self.root.join("bob/trustlist.txt")).unwrap();
        let own = super::own_certificates(&self.me);
        list.push_str(&format!("{} S relax\n", own[0].fingerprint));
        std::fs::write(self.root.join("bob/trustlist.txt"), list).unwrap();
        stop_agent(&self.root.join("bob"));
        let to = format!("0x{}", own[0].fingerprint);
        let args = ["--disable-crl-checks", "--encrypt", "--recipient", &to];
        let out = run(&self.bob, &args, data);
        assert!(!out.stdout.is_empty(), "{}", out.log);
        out.stdout
    }
}

fn stop_agent(home: &Path) {
    let _ = std::process::Command::new("gpgconf")
        .env("GNUPGHOME", home)
        .args(["--kill", "gpg-agent"])
        .status();
}

fn b64(bytes: &[u8]) -> String {
    let one = crate::encoding::base64_encode(bytes);
    let lines: Vec<&str> = one
        .as_bytes()
        .chunks(76)
        .map(|c| std::str::from_utf8(c).unwrap())
        .collect();
    lines.join("\r\n")
}

const TEXT: &str = "Content-Type: text/plain; charset=utf-8\r\n\r\nMeet at noon.\r\n";

fn detached(from: &str, data: &str, signature: &[u8]) -> Vec<u8> {
    format!(
        "From: Bob <{from}>\r\nSubject: Lunch\r\nMIME-Version: 1.0\r\n\
         Content-Type: multipart/signed; protocol=\"application/x-pkcs7-signature\"; \
         micalg=sha-256; boundary=\"b1\"\r\n\r\n--b1\r\n{data}\r\n--b1\r\n\
         Content-Type: application/x-pkcs7-signature; name=smime.p7s\r\n\
         Content-Transfer-Encoding: base64\r\n\r\n{}\r\n--b1--\r\n",
        b64(signature)
    )
    .into_bytes()
}

fn p7m(kind: &str, der: &[u8]) -> Vec<u8> {
    format!(
        "From: Bob <{BOB}>\r\nSubject: Lunch\r\nMIME-Version: 1.0\r\nContent-Type: {kind}; \
         name=\"smime.p7m\"\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n",
        b64(der)
    )
    .into_bytes()
}

fn trust_of(s: &PgpStatus) -> Option<(PgpTrust, bool)> {
    match &s.signature {
        PgpSignature::Good {
            trust,
            from_mismatch,
            ..
        } => Some((*trust, *from_mismatch)),
        _ => None,
    }
}

#[test]
fn a_detached_signature_is_checked() {
    let Some(rig) = Rig::new("det") else { return };
    let (sig, _) = sign_detached(&rig.bob, TEXT.as_bytes(), BOB).expect("signed");

    let raw = detached(BOB, TEXT, &sig);
    assert!(!is_encrypted(&raw));
    let (body, s) = rig.read(&raw);
    assert!(body.contains("Meet at noon."), "{body}");
    assert_eq!(trust_of(&s), Some((PgpTrust::Full, false)), "{s:?}");
    assert!(!s.encrypted && !s.remote_blocked());
    assert!(
        s.summary().contains("Bob <bob@hylki.invalid>"),
        "{}",
        s.summary()
    );
    // Looking at it left Bob's certificate out of the reader's own keybox.
    let mine = String::from_utf8(run(&rig.me, &["--with-colons", "--list-keys"], b"").stdout);
    assert!(!mine.unwrap().contains(BOB));

    // Line ends lost in a file on disk.
    let lf = String::from_utf8(raw.clone())
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(
        trust_of(&rig.read(lf.as_bytes()).1),
        Some((PgpTrust::Full, false))
    );

    let (body, s) = rig.read(&detached(BOB, &TEXT.replace("noon", "nine"), &sig));
    assert!(body.contains("Meet at nine."));
    assert!(matches!(s.signature, PgpSignature::Bad { .. }), "{s:?}");
    assert_eq!(s.css_class(), "pgp-bad");

    let (_, s) = rig.read(&detached("boss@hylki.invalid", TEXT, &sig));
    assert_eq!(trust_of(&s), Some((PgpTrust::Full, true)), "{s:?}");
    assert_eq!(s.css_class(), "pgp-warn");

    // What was cached is judged again when the trusted authorities change.
    let signed = rig.read(&raw).1.smime.unwrap().signed.unwrap();
    rig.trust(false);
    let s = super::judge(&signed, &rig.me);
    assert_eq!(trust_of(&s), Some((PgpTrust::Unknown, false)), "{s:?}");
    assert_eq!(s.css_class(), "pgp-warn");
}

/// The certificate names no revocation list, so the check cannot be made:
/// the signature stays good, with a note.
#[test]
fn a_revocation_check_that_cannot_be_made_is_said() {
    let Some(rig) = Rig::new("crl") else { return };
    let (sig, _) = sign_detached(&rig.bob, TEXT.as_bytes(), BOB).expect("signed");
    let (_, s) = rig.read(&detached(BOB, TEXT, &sig));
    let before = s.notes.len();
    let after = super::standing::recheck_with(s, &rig.me);
    assert_eq!(trust_of(&after), Some((PgpTrust::Full, false)), "{after:?}");
    assert!(after.notes.len() <= before + 1, "{:?}", after.notes);
    // The answer is kept: the next look needs no asking.
    let (again, to_check) = super::settled(rig.read(&detached(BOB, TEXT, &sig)).1);
    assert!(!to_check);
    assert_eq!(again.notes, after.notes);
}

#[test]
fn text_inside_a_signature_is_read_out() {
    let Some(rig) = Rig::new("opq") else { return };
    let raw = p7m("application/x-pkcs7-mime", &rig.opaque(TEXT.as_bytes()));
    assert!(matches!(detect(&raw), Some(Shape::Opaque { .. })));
    assert!(!is_encrypted(&raw));
    let (body, s) = rig.read(&raw);
    assert!(body.contains("Meet at noon."), "{body}");
    assert_eq!(trust_of(&s), Some((PgpTrust::Full, false)), "{s:?}");
}

#[test]
fn encrypted_mail_is_decrypted_and_its_signature_checked() {
    let Some(rig) = Rig::new("enc") else { return };
    let (sig, _) = sign_detached(&rig.bob, TEXT.as_bytes(), BOB).expect("signed");
    let signed = detached(BOB, TEXT, &sig);
    let both = p7m(
        "application/pkcs7-mime; smime-type=enveloped-data",
        &rig.encrypted(&signed),
    );
    assert!(is_encrypted(&both));
    let (body, s) = rig.read(&both);
    assert!(s.encrypted && s.decrypted, "{s:?}");
    assert!(body.contains("Meet at noon."), "{body}");
    assert_eq!(trust_of(&s), Some((PgpTrust::Full, false)), "{s:?}");
    assert!(
        !s.remote_blocked(),
        "the signature shows it was not altered"
    );

    // Outlook's older type, sent as a plain file, and no signature.
    let alone = p7m("application/octet-stream", &rig.encrypted(TEXT.as_bytes()));
    assert!(is_encrypted(&alone));
    let (body, s) = rig.read(&alone);
    assert!(body.contains("Meet at noon."), "{body}");
    assert!(s.decrypted && s.remote_blocked(), "{s:?}");

    // Read by somebody it was not encrypted to.
    let u = unwrap_message(&both, &rig.bob).unwrap();
    assert!(u.inner.is_none() && u.status.encrypted && !u.status.decrypted);
    assert_eq!(
        u.status.notes,
        vec!["Encrypted to a certificate you do not have.".to_string()]
    );

    // Encrypted mail within a signature waits to be opened as well.
    let wrapped = rig.opaque(&both);
    assert!(is_encrypted(&p7m("application/pkcs7-mime", &wrapped)));
}

/// A `smime.p7s` that brings its own content, properly signed by Bob, beside
/// text Bob never wrote: it must not vouch for what is shown.
#[test]
fn a_signature_with_other_content_inside_vouches_for_nothing() {
    let Some(rig) = Rig::new("swap") else { return };
    let real = rig.opaque(TEXT.as_bytes());
    let (body, s) = rig.read(&detached(BOB, &TEXT.replace("noon", "nine"), &real));
    assert!(body.contains("Meet at nine."));
    assert!(trust_of(&s).is_none(), "{s:?}");
    assert_ne!(
        s.smime.unwrap().signed.unwrap().verdict,
        SmimeVerdict::Intact
    );
}

/// The system's authorities count without a line in the user's file.
#[test]
fn an_authority_the_system_trusts_is_trusted() {
    let Some(rig) = Rig::new("sys") else { return };
    rig.trust(false);
    let pem = run(&rig.bob, &["--armor", "--export"], b"").stdout;
    let k = checking::checking_with(&rig.me, &pem).expect("a keybox");
    let list = std::fs::read_to_string(k.home.unwrap().join("trustlist.txt")).unwrap();
    let bob = &super::own_certificates(&rig.bob)[0].fingerprint;
    assert!(list.contains(&format!("{bob} S relax")), "{list}");
}

#[test]
fn other_mail_is_left_alone() {
    let raw = |ct: &str, body: &str| {
        format!("From: a@b.invalid\r\nMIME-Version: 1.0\r\nContent-Type: {ct}\r\n\r\n{body}")
            .into_bytes()
    };
    assert_eq!(detect(&raw("text/plain", "Hello")), None);
    // OpenPGP's own signed mail.
    let pgp = "--b\r\nContent-Type: text/plain\r\n\r\nHi\r\n--b\r\n\
               Content-Type: application/pgp-signature\r\n\r\nx\r\n--b--\r\n";
    let kind = "multipart/signed; protocol=\"application/pgp-signature\"; boundary=b";
    assert_eq!(detect(&raw(kind, pgp)), None);
    // A file called .p7m that is nothing of the kind.
    assert_eq!(detect(&p7m("application/octet-stream", b"0\x03abc")), None);
    // An encrypted part among others is a file.
    let mixed = "--b\r\nContent-Type: text/html\r\n\r\n<img src=\"http://x/\r\n--b\r\n\
                 Content-Type: application/pkcs7-mime; smime-type=enveloped-data\r\n\
                 Content-Transfer-Encoding: base64\r\n\r\nMAsGCSqGSIb3DQEHAw==\r\n--b--\r\n";
    assert_eq!(detect(&raw("multipart/mixed; boundary=b", mixed)), None);
    // Alone, those same bytes are encrypted mail.
    let der = crate::encoding::base64_decode("MAsGCSqGSIb3DQEHAw==").unwrap();
    assert!(is_encrypted(&p7m("application/pkcs7-mime", &der)));
}

/// What the reader says for each state of the signer's certificate.
#[test]
fn each_state_of_the_certificate_has_its_own_words() {
    let day = 86_400;
    let signed = SmimeSigned {
        verdict: SmimeVerdict::Intact,
        fingerprint: "AB".repeat(20),
        signed_at: Some(1_700_000_000),
        from: BOB.into(),
    };
    let stands = |standing| Signer {
        standing,
        certificate: Certificate {
            subject: "Bob".into(),
            emails: vec!["BOB@hylki.invalid".into()],
            issuer: "Example CA".into(),
            fingerprint: signed.fingerprint.clone(),
            expires: Some(1_700_000_000 + 30 * day),
            revoked: false,
            unusable: false,
            signs: true,
            encrypts: true,
            authority: false,
            validity: None,
        },
    };
    let says = |standing| {
        let s = judged(&signed, Some(stands(standing)));
        assert!(s.notes.contains(&"Issued by Example CA.".to_string()));
        assert!(!s.key_untrusted(), "no key to trust by hand");
        (s.short_label(), s.css_class())
    };
    assert_eq!(says(Standing::Trusted), ("Signed".into(), "pgp-good"));
    let doubt = ("Signed, certificate not trusted".to_string(), "pgp-warn");
    assert_eq!(says(Standing::Untrusted), doubt);
    assert_eq!(says(Standing::Incomplete), doubt);
    assert_eq!(
        says(Standing::Expired),
        ("Signed, certificate expired".into(), "pgp-warn")
    );
    assert_eq!(
        says(Standing::Revoked),
        ("Signed, certificate revoked".into(), "pgp-bad")
    );
    let expired = judged(&signed, Some(stands(Standing::Expired)));
    assert!(
        expired.notes[0].contains("before that"),
        "{:?}",
        expired.notes
    );

    // Somebody else's certificate says so first, expired or not.
    let other = SmimeSigned {
        from: "boss@hylki.invalid".into(),
        ..signed.clone()
    };
    for standing in [Standing::Trusted, Standing::Expired, Standing::Untrusted] {
        let s = judged(&other, Some(stands(standing)));
        assert_eq!(s.short_label(), "Signed by another address");
        assert_eq!(s.css_class(), "pgp-warn");
    }
}

/// The log from #847: to the user, whose key could not be used, and then to
/// the sender, whose certificate is not in the keybox.
#[test]
fn a_failed_key_of_ones_own_is_no_missing_certificate() {
    let own = || {
        vec![Certificate {
            subject: "Ann".into(),
            emails: vec!["ann@hylki.invalid".into()],
            issuer: "GEANT S/MIME RSA 1".into(),
            fingerprint: "ABCD".into(),
            expires: None,
            revoked: false,
            unusable: false,
            signs: true,
            encrypts: true,
            authority: false,
            validity: None,
        }]
    };
    let says = |fingerprint: &str, reason: &str| {
        let log = format!(
            "gpgsm: encrypted to rsa4096 key {fingerprint}\n\
             gpgsm: error decrypting session key: {reason}\n\
             gpgsm: decrypting session key failed: {reason}\n\
             gpgsm: failed to find the certificate: Not found\n\
             gpgsm: message decryption failed: Not found <Keybox>\n"
        );
        why_not_decrypted(&log, "", own)
    };
    assert_eq!(
        says("ABCD", "No such file or directory"),
        "The S/MIME certificate for ann@hylki.invalid could not decrypt this message: \
         No such file or directory."
    );
    assert_eq!(
        says("ABCD", "Bad passphrase"),
        "Wrong passphrase for the S/MIME certificate for ann@hylki.invalid."
    );
    let missing = "Encrypted to a certificate you do not have.";
    // Someone else's certificate that is in the keybox, without its key.
    // gpgsm names the missing smart card daemon or device differently from
    // one setup to another, and says nothing about a certificate it found.
    for reason in ["No SmartCard daemon", "No such device"] {
        let log = format!(
            "gpgsm: encrypted to rsa4096 key EF01\n\
             gpgsm: error decrypting session key: {reason}\n\
             gpgsm: decrypting session key failed: {reason}\n\
             [GNUPG:] DECRYPTION_FAILED\n\
             gpgsm: message decryption failed: {reason} <SCD>\n"
        );
        assert_eq!(why_not_decrypted(&log, "", own), missing);
    }
    let none = "gpgsm: failed to find the certificate: Not found\n";
    assert_eq!(why_not_decrypted(none, "", own), missing);
}
