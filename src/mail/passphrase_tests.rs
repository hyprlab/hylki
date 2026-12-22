//! Asking for a passphrase where gpg-agent's pinentry does not work (#847),
//! against a real gpg and gpgsm whose pinentry always fails.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::passphrase::{declined, Answer, Desk, Purpose, Request, TEST_DESK};
use super::pgp::{self, Gpg};
use super::smime::{self, Gpgsm};

/// A user at the desk: what they type next, what they were asked, and what
/// is in the keyring.
#[derive(Default)]
struct User {
    types: Mutex<Vec<Option<(&'static str, bool)>>>,
    asked: Mutex<Vec<Request>>,
    kept: Mutex<Vec<(String, String)>>,
    on_main_thread: AtomicBool,
}

impl User {
    fn sits_down() -> Arc<User> {
        let user = Arc::new(User::default());
        TEST_DESK.with(|d| *d.borrow_mut() = Some(user.clone()));
        user
    }

    /// Passphrases to type, first to last, with whether to remember each;
    /// `None` cancels.
    fn will_type(&self, answers: &[Option<(&'static str, bool)>]) {
        *self.types.lock().unwrap() = answers.iter().rev().copied().collect();
    }

    fn asked(&self) -> Vec<Request> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }
}

impl Desk for User {
    fn can_ask(&self) -> bool {
        !self.on_main_thread.load(Ordering::Relaxed)
    }

    fn ask(&self, request: &Request) -> Option<Answer> {
        self.asked.lock().unwrap().push(request.clone());
        let next = self.types.lock().unwrap().pop();
        let (passphrase, remember) = next.expect("not asked more often than expected")?;
        Some(Answer {
            passphrase: passphrase.into(),
            remember,
        })
    }

    fn remembered(&self, fingerprint: &str) -> Option<String> {
        let kept = self.kept.lock().unwrap();
        let found = kept.iter().find(|(f, _)| f == fingerprint);
        found.map(|(_, p)| p.clone())
    }

    fn remember(&self, fingerprint: &str, passphrase: &str) {
        self.kept
            .lock()
            .unwrap()
            .push((fingerprint.into(), passphrase.into()));
    }

    fn forget(&self, fingerprint: &str) {
        self.kept.lock().unwrap().retain(|(f, _)| f != fingerprint);
    }
}

/// A GnuPG home whose agent cannot show a prompt, removed with its agent at
/// the end.
struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Home {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        let home = std::env::temp_dir().join(format!("hylki-pass-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&home)
            .unwrap();
        let pinentry = home.join("pinentry.sh");
        std::fs::write(
            &pinentry,
            "#!/bin/sh\necho 'OK ready'\nwhile read cmd rest; do case \"$cmd\" in\n\
             GETPIN) echo 'ERR 83918849 No such file or directory <Pinentry>';;\n\
             BYE) echo OK; exit 0;;\n*) echo OK;;\nesac; done\n",
        )
        .unwrap();
        std::fs::set_permissions(&pinentry, std::fs::Permissions::from_mode(0o755)).unwrap();
        let home = Home(home);
        home.configure("");
        home
    }

    fn configure(&self, more: &str) {
        let pinentry = self.0.join("pinentry.sh");
        let conf = format!("pinentry-program {}\n{more}\n", pinentry.display());
        std::fs::write(self.0.join("gpg-agent.conf"), conf).unwrap();
        self.forget();
    }

    /// Have the agent start afresh, without the passphrases it was given.
    fn forget(&self) {
        let _ = Command::new("gpgconf")
            .env("GNUPGHOME", &self.0)
            .args(["--kill", "all"])
            .status();
    }

    /// Run a GnuPG program here with `input`, for its output.
    fn gnupg(&self, program: &str, args: &[&str], input: &[u8]) -> Vec<u8> {
        let mut child = Command::new(program)
            .env("GNUPGHOME", &self.0)
            .args(["--batch", "--no-tty", "--quiet"])
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input).unwrap();
        child.wait_with_output().unwrap().stdout
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        self.forget();
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const TEXT: &[u8] = b"Content-Type: text/plain\r\n\r\nsecret hello\r\n";

fn has(program: &str) -> bool {
    let there = Command::new(program).arg("--version").output().is_ok();
    if !there {
        eprintln!("{program} not installed; skipping");
    }
    there
}

fn status_of(
    mail: &[u8],
    open: impl Fn(&[u8]) -> Option<pgp::Unwrapped>,
) -> crate::models::PgpStatus {
    pgp::new_open();
    open(mail).expect("recognised").status
}

#[test]
fn openpgp_asks_in_our_own_window() {
    if !has("gpg") {
        return;
    }
    let user = User::sits_down();
    let home = Home::new("pgp");
    let gpg = Gpg::at(home.0.clone());
    let fpr = pgp::generate_key(&gpg, "Ann", "ann@hylki.invalid", "never", "right one").unwrap();
    let to = [
        "--armor",
        "--trust-model",
        "always",
        "-r",
        &fpr,
        "--encrypt",
    ];
    let armored = String::from_utf8(home.gnupg("gpg", &to, TEXT)).unwrap();
    let mail = format!("From: ann@hylki.invalid\r\nContent-Type: text/plain\r\n\r\n{armored}\r\n");
    let open = |raw: &[u8]| pgp::unwrap_message(raw, &gpg);

    // Wrong, then right, with the agent remembering it for the next one.
    home.forget();
    user.will_type(&[Some(("wrong", false)), Some(("right one", false))]);
    let status = status_of(mail.as_bytes(), open);
    assert!(status.decrypted, "{status:?}");
    let asked = user.asked();
    assert_eq!(
        asked.iter().map(|r| r.wrong).collect::<Vec<_>>(),
        [false, true]
    );
    assert_eq!(asked[0].purpose, Purpose::Decrypt);
    let key = asked[0].key.as_ref().expect("the key is named");
    assert_eq!(
        (key.name.as_str(), &key.fingerprint),
        ("Ann <ann@hylki.invalid>", &fpr)
    );
    assert!(status_of(mail.as_bytes(), open).decrypted);
    assert!(user.asked().is_empty(), "the agent has it");
    assert!(
        user.kept.lock().unwrap().is_empty(),
        "nobody asked to keep it"
    );

    // Cancelled: the rest of what was opened does not ask.
    home.forget();
    user.will_type(&[None]);
    assert!(status_of(mail.as_bytes(), open).passphrase_cancelled);
    assert!(open(mail.as_bytes()).unwrap().status.passphrase_cancelled);
    assert_eq!(user.asked().len(), 1);

    // Signing asks for itself, a cancelled decryption or not.
    user.will_type(&[None, Some(("right one", true))]);
    let refused = pgp::sign_detached(&gpg, TEXT, &fpr).unwrap_err();
    assert!(declined(&refused), "{refused}");
    pgp::sign_detached(&gpg, TEXT, &fpr).expect("signed");
    assert_eq!(user.asked()[1].purpose, Purpose::Sign);

    // Remembered while signing, and used to decrypt.
    home.forget();
    assert!(status_of(mail.as_bytes(), open).decrypted);
    assert!(user.asked().is_empty());

    // One that no longer fits is dropped.
    home.forget();
    user.kept.lock().unwrap()[0].1 = "an old one".into();
    user.will_type(&[None]);
    status_of(mail.as_bytes(), open);
    assert!(user.kept.lock().unwrap().is_empty());
    assert!(!user.asked()[0].wrong, "the user typed nothing wrong");

    // Quitting signs on the main thread, which the window runs on: with the
    // agent's help alone, and without waiting for whoever has it open.
    home.forget();
    let (opened, open_now) = channel();
    let (quit, quitting) = channel();
    let waits = std::thread::spawn({
        let (home, fpr) = (home.0.clone(), fpr.clone());
        move || {
            struct Open(Mutex<(Sender<()>, Receiver<()>)>);
            impl Desk for Open {
                fn can_ask(&self) -> bool {
                    true
                }
                fn ask(&self, _: &Request) -> Option<Answer> {
                    let ends = self.0.lock().unwrap();
                    ends.0.send(()).unwrap();
                    ends.1.recv_timeout(Duration::from_secs(20)).expect("quit");
                    None
                }
                fn remembered(&self, _: &str) -> Option<String> {
                    None
                }
                fn remember(&self, _: &str, _: &str) {}
                fn forget(&self, _: &str) {}
            }
            let desk = Arc::new(Open(Mutex::new((opened, quitting))));
            TEST_DESK.with(|d| *d.borrow_mut() = Some(desk));
            pgp::sign_detached(&Gpg::at(home), TEXT, &fpr).unwrap_err()
        }
    });
    open_now.recv().expect("the window is open");
    user.on_main_thread.store(true, Ordering::Relaxed);
    let refused = pgp::sign_detached(&gpg, TEXT, &fpr).unwrap_err();
    assert!(declined(&refused), "{refused}");
    quit.send(()).expect("still open");
    assert!(declined(&waits.join().unwrap()));
    user.on_main_thread.store(false, Ordering::Relaxed);
    user.will_type(&[Some(("right one", false))]);
    pgp::sign_detached(&gpg, TEXT, &fpr).expect("signed");
    user.on_main_thread.store(true, Ordering::Relaxed);
    pgp::sign_detached(&gpg, TEXT, &fpr).expect("the agent has it");
    assert_eq!(user.asked().len(), 1);
    user.on_main_thread.store(false, Ordering::Relaxed);
    home.forget();

    // An agent that takes no passphrase from us says so.
    home.configure("no-allow-loopback-pinentry");
    let status = status_of(mail.as_bytes(), open);
    assert!(
        status.notes[0].contains("no-allow-loopback-pinentry"),
        "{status:?}"
    );
    assert!(user.asked().is_empty(), "nothing typed for nothing");
}

#[test]
fn smime_asks_in_our_own_window() {
    if !has("gpgsm") || !has("openssl") {
        return;
    }
    let user = User::sits_down();
    let home = Home::new("smime");
    let gpgsm = Gpgsm::at(home.0.clone());
    let me = certificate(&home, "me");
    let bob = certificate(&home, "bob");
    let p12 = home.0.join("me.p12");
    openssl(
        &home.0,
        &[
            "pkcs12",
            "-export",
            "-inkey",
            "me.key",
            "-in",
            "me.pem",
            "-passout",
            "pass:right one",
            "-out",
            "me.p12",
        ],
    );
    let import = [
        "--pinentry-mode",
        "loopback",
        "--passphrase-fd",
        "0",
        "--import",
        p12.to_str().unwrap(),
    ];
    home.gnupg("gpgsm", &import, b"right one\n");
    std::fs::write(home.0.join("trustlist.txt"), format!("{me} S relax\n")).unwrap();
    // To me and then to its sender, whose certificate is not in the keybox.
    let mail = encrypted(&home.0, &["me.pem", "bob.pem"]);
    let open = |raw: &[u8]| smime::unwrap_message(raw, &gpgsm);

    home.forget();
    user.will_type(&[Some(("wrong", false)), Some(("right one", true))]);
    let status = status_of(&mail, open);
    assert!(status.decrypted, "{status:?}");
    let asked = user.asked();
    assert_eq!(
        asked.iter().map(|r| r.wrong).collect::<Vec<_>>(),
        [false, true]
    );
    let key = asked[0].key.as_ref().expect("the certificate is named");
    assert_eq!(
        (key.name.as_str(), &key.fingerprint),
        ("me <me@hylki.invalid>", &me)
    );
    assert_eq!(key.issuer.as_deref(), Some("me"));

    // Remembered, and used to sign.
    home.forget();
    smime::sign_detached(&gpgsm, TEXT, "me@hylki.invalid").expect("signed");
    assert!(user.asked().is_empty());
    user.kept.lock().unwrap().clear();

    home.forget();
    user.will_type(&[None, None]);
    assert!(status_of(&mail, open).passphrase_cancelled);
    let refused = smime::sign_detached(&gpgsm, TEXT, "me@hylki.invalid").unwrap_err();
    assert!(format!("{refused:?}").contains("canceled"), "{refused:?}");
    assert_eq!(user.asked().len(), 2);

    // Not mine to open, whether or not I have the certificate: not asked.
    let theirs = encrypted(&home.0, &["bob.pem"]);
    for _ in 0..2 {
        let status = status_of(&theirs, open);
        assert_eq!(
            status.notes,
            ["Encrypted to a certificate you do not have."]
        );
        home.gnupg(
            "gpgsm",
            &["--import", home.0.join("bob.pem").to_str().unwrap()],
            b"",
        );
    }
    assert!(user.asked().is_empty());
    assert_ne!(me, bob);
}

fn openssl(dir: &Path, args: &[&str]) {
    let out = Command::new("openssl")
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// `<name>.pem` and `<name>.key`, and the certificate's fingerprint.
fn certificate(home: &Home, name: &str) -> String {
    let (key, pem) = (format!("{name}.key"), format!("{name}.pem"));
    let mail = format!("subjectAltName=email:{name}@hylki.invalid");
    let subject = format!("/CN={name}");
    openssl(
        &home.0,
        &[
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-days",
            "30",
            "-keyout",
            &key,
            "-out",
            &pem,
            "-subj",
            &subject,
            "-addext",
            &mail,
            "-addext",
            "keyUsage=critical,digitalSignature,keyEncipherment",
        ],
    );
    let out = Command::new("openssl")
        .current_dir(&home.0)
        .args(["x509", "-noout", "-fingerprint", "-sha1", "-in", &pem])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    text.trim().rsplit('=').next().unwrap().replace(':', "")
}

/// [`TEXT`] as a mail encrypted to these certificates.
fn encrypted(dir: &Path, to: &[&str]) -> Vec<u8> {
    std::fs::write(dir.join("text"), TEXT).unwrap();
    let fixed = [
        "cms", "-encrypt", "-aes256", "-binary", "-in", "text", "-outform", "SMIME", "-out", "mail",
    ];
    openssl(dir, &[&fixed[..], to].concat());
    let body = std::fs::read(dir.join("mail")).unwrap();
    [b"From: bob@hylki.invalid\r\n".as_slice(), &body].concat()
}
