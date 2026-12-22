//! Talking to gpg-agent itself, and stopping the daemons that gpg started
//! inside the Flatpak (#847).

use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use super::{agent_socket, Gpg};

/// The agent's lines for one command, started first if it is not running.
pub(super) fn send(gpg: &Gpg, command: &str) -> Result<Vec<String>, String> {
    let mut c = Command::new("gpg-connect-agent");
    if let Some(h) = &gpg.home {
        c.env("GNUPGHOME", h);
    }
    super::sandbox_free_env(&mut c);
    let mut child = c
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("gpg-connect-agent: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(format!("{command}\n/bye\n").as_bytes())
            .map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect())
}

/// Whether the agent for a `GNUPGHOME` (`None` = the default) takes a
/// passphrase from the program that uses the key: not with
/// `no-allow-loopback-pinentry` in its settings.
pub(in crate::mail) fn takes_passphrase(home: &Option<PathBuf>) -> bool {
    let gpg = Gpg { home: home.clone() };
    send(&gpg, "OPTION pinentry-mode=loopback")
        .map_or(true, |lines| !lines.iter().any(|l| l.starts_with("ERR ")))
}

/// GnuPG's daemons and their sockets, which are all in one directory.
const DAEMONS: [(&str, &str); 3] = [
    ("dirmngr", "S.dirmngr"),
    ("keyboxd", "S.keyboxd"),
    ("gpg-agent", "S.gpg-agent"),
];

/// Stop the daemons for the user's GnuPG that run in this sandbox, as they
/// do when the computer has none. They keep the sandbox running, and listen
/// on the sockets every gpg of the user's looks for: left behind, the agent
/// goes on answering there with a pinentry that no longer reaches a desktop,
/// and gpg in a terminal fails too. The computer's own are left alone, with
/// the passphrases the agent remembers.
pub(crate) fn stop() {
    if !crate::desktop::platform::is_flatpak() {
        return;
    }
    let gpg = Gpg::system();
    let Some(sockets) = agent_socket(gpg.home.clone()) else {
        return;
    };
    for (daemon, socket) in DAEMONS {
        let own = UnixStream::connect(sockets.with_file_name(socket))
            .is_ok_and(|daemon| in_this_sandbox(&daemon));
        if !own {
            continue;
        }
        tracing::info!("stopping the {daemon} started in the sandbox");
        let mut c = Command::new("gpgconf");
        if let Some(home) = &gpg.home {
            c.env("GNUPGHOME", home);
        }
        let _ = c
            .args(["--kill", daemon])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// Whether whoever listens at the other end runs in this sandbox. It has
/// process ids of its own, and the kernel gives 0 for a process that has
/// none there.
fn in_this_sandbox(peer: &UnixStream) -> bool {
    let mut cred = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: `cred` and `len` are valid for writes of the sizes given.
    let got = unsafe {
        libc::getsockopt(
            peer.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut cred).cast(),
            &mut len,
        )
    };
    got == 0 && cred.pid > 0
}
