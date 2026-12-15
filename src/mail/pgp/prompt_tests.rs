//! A cancelled passphrase prompt is asked once per open, not once per
//! message (#792), against a real gpg whose pinentry always cancels.

use super::prompt::{new_open, not_given};
use super::{available, run, unwrap_message, Gpg};

fn lines(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn reads_a_cancel_and_a_refused_prompt() {
    let cancelled = lines(&[
        "NO_SECKEY 640ADC01C6210F47",
        "ERROR pkdecrypt_failed 83886179",
    ]);
    assert!(not_given(&cancelled, false));
    // `--pinentry-mode error`: refused only means "not given" under a hold.
    let refused = lines(&["ERROR pkdecrypt_failed 67108949"]);
    assert!(not_given(&refused, true));
    assert!(!not_given(&refused, false));
    // A key that really is missing.
    let missing = lines(&["NO_SECKEY 640ADC01C6210F47", "DECRYPTION_FAILED"]);
    assert!(!not_given(&missing, true));
}

#[test]
fn a_cancel_holds_until_the_next_open() {
    if !available() {
        eprintln!("gpg not installed; skipping");
        return;
    }
    let home = std::env::temp_dir().join(format!("hylki-gpg-prompt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o700)).unwrap();
    // A pinentry that cancels every request and counts them.
    let count = home.join("asked");
    let pinentry = home.join("pinentry.sh");
    std::fs::write(
        &pinentry,
        format!(
            "#!/bin/sh\necho 'OK ready'\nwhile read cmd rest; do case \"$cmd\" in\n\
             GETPIN) echo x >> '{}'; echo 'ERR 83886179 Operation cancelled <Pinentry>';;\n\
             BYE) echo OK; exit 0;;\n*) echo OK;;\nesac; done\n",
            count.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&pinentry, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(
        home.join("gpg-agent.conf"),
        format!("pinentry-program {}\n", pinentry.display()),
    )
    .unwrap();
    let gpg = Gpg {
        home: Some(home.clone()),
    };
    let gen = run(
        &gpg,
        &[
            "--passphrase",
            "secret",
            "--pinentry-mode",
            "loopback",
            "--quick-gen-key",
            "Prompt Test <prompt@hylki.invalid>",
            "default",
            "default",
            "never",
        ],
        b"",
        None,
    );
    assert!(
        gen.status_lines
            .iter()
            .any(|l| l.starts_with("KEY_CREATED")),
        "{gen:?}"
    );
    // The loopback passphrase above is cached by the agent; start afresh.
    let kill = || {
        let _ = std::process::Command::new("gpgconf")
            .env("GNUPGHOME", &home)
            .args(["--kill", "all"])
            .status();
    };
    kill();
    let enc = run(
        &gpg,
        &[
            "--armor",
            "--trust-model",
            "always",
            "--recipient",
            "prompt@hylki.invalid",
            "--encrypt",
        ],
        b"Content-Type: text/plain\r\n\r\nsecret hello\r\n",
        None,
    );
    let armored = String::from_utf8(enc.stdout).unwrap();
    let mail = format!(
        "From: prompt@hylki.invalid\r\nSubject: s\r\nContent-Type: text/plain\r\n\r\n{armored}\r\n"
    );
    let asked = || {
        std::fs::read_to_string(&count)
            .map(|s| s.lines().count())
            .unwrap_or(0)
    };

    new_open();
    // A thread of three: the first asks, the user cancels, the rest do not ask.
    for _ in 0..3 {
        let u = unwrap_message(mail.as_bytes(), &gpg).expect("recognised");
        assert!(u.status.encrypted && !u.status.decrypted, "{:?}", u.status);
        assert!(u.status.passphrase_cancelled, "{:?}", u.status);
        assert!(
            !u.status
                .notes
                .iter()
                .any(|n| n.contains("not in your keyring")),
            "{:?}",
            u.status.notes
        );
    }
    assert_eq!(asked(), 1);

    // Opened again: asked again, once.
    new_open();
    for _ in 0..2 {
        let u = unwrap_message(mail.as_bytes(), &gpg).expect("recognised");
        assert!(u.status.passphrase_cancelled);
    }
    assert_eq!(asked(), 2);

    // A passphrase the agent holds still decrypts under the hold.
    let warm = run(
        &gpg,
        &[
            "--pinentry-mode",
            "loopback",
            "--passphrase",
            "secret",
            "--decrypt",
        ],
        armored.as_bytes(),
        None,
    );
    assert!(
        warm.status_lines.iter().any(|l| l == "DECRYPTION_OKAY"),
        "{warm:?}"
    );
    let u = unwrap_message(mail.as_bytes(), &gpg).expect("recognised");
    assert!(
        u.status.decrypted && !u.status.passphrase_cancelled,
        "{:?}",
        u.status
    );
    assert_eq!(asked(), 2);

    kill();
    let _ = std::fs::remove_dir_all(&home);
}
