//! Stands in for `flatpak-spawn` inside the Flatpak, where the manifest
//! installs it as `/app/bin/flatpak-spawn`, ahead of the runtime's on `PATH`.
//!
//! WebKit starts its web and network processes through `flatpak-spawn`, which
//! asks the Flatpak portal on the host. When that fails even once, the socket
//! WebKit gave the process closes unused and WebKit aborts the whole app
//! (#774, <https://bugs.webkit.org/show_bug.cgi?id=305344>). This runs the
//! real `flatpak-spawn` and keeps the socket open meanwhile, so a start that
//! failed can be tried again with WebKit none the wiser. What went wrong goes
//! to the app's log (`desktop::spawn_log`), as `flatpak-spawn` only says it
//! on stderr.
//!
//! It also gives WebKit's processes the user's font settings (#859), see
//! [`with_font_settings`].
//!
//! WebKit's main branch calls the portal itself and survives a failure. Once
//! the runtime has that release, WebKit no longer runs this and it can go,
//! but the font settings then need another way in.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

const REAL: &str = "/usr/bin/flatpak-spawn";

/// The waits before each further try. A portal that crashed is started again
/// by the next call, so the first is short.
const WAITS: [Duration; 3] = [
    Duration::from_millis(100),
    Duration::from_millis(400),
    Duration::from_millis(1000),
];

/// A process that has run this long did start, whatever it ends with.
const STARTED_AFTER: Duration = Duration::from_secs(30);

/// How much of `flatpak-spawn`'s stderr is kept to say why it failed.
const REASON_BYTES: usize = 1000;

fn main() {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let Some(name) = webkit_process(&args) else {
        // Anything else (an image loader, a shell) gets the real thing.
        let err = Command::new(REAL).args(&args).exec();
        eprintln!("{REAL}: {err}");
        std::process::exit(127);
    };
    let with_fonts = match host_config_dir() {
        Some(dir) => with_font_settings(&args, &dir),
        None => args.clone(),
    };
    let code = supervise(REAL, &with_fonts, &args, &name, &WAITS, &report);
    std::process::exit(code);
}

/// The WebKit process `args` starts, or `None` when it is something else.
/// WebKit writes every option as `--name=value`, so the command is the first
/// argument that is not an option.
fn webkit_process(args: &[OsString]) -> Option<String> {
    let command = args.iter().find(|a| !a.as_bytes().starts_with(b"-"))?;
    let name = Path::new(command).file_name()?.to_str()?;
    (name.starts_with("WebKit") && name.ends_with("Process")).then(|| name.to_string())
}

/// The user's own config directory on the host. Flatpak names it only since
/// 1.13, and leaves `HOME` as it is on the host.
fn host_config_dir() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    var("HOST_XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| var("HOME").map(|home| Path::new(&home).join(".config")))
}

/// `args` with the user's fontconfig folder in `config` readable by the
/// process they start. Its sandbox has none of the app's file access, so
/// without this WebKit's "sans-serif" is the runtime's, whatever font the
/// user chose (#859). The portal mounts the folder where it is on the host,
/// while WebKit hands on the app's own `XDG_CONFIG_HOME`, so that is pointed
/// at the host's too: the process has no other config to read there.
fn with_font_settings(args: &[OsString], config: &Path) -> Vec<OsString> {
    // A folder linked from elsewhere (dotfiles) is only mounted there.
    let fonts = match config.join("fontconfig").canonicalize() {
        Ok(dir) if dir.is_dir() && dir.ends_with("fontconfig") => dir,
        _ => return args.to_vec(),
    };
    let option = |name: &str, value: &Path| {
        let mut option = OsString::from(name);
        option.push(value);
        option
    };
    let mut all = vec![option("--sandbox-expose-path-ro=", &fonts)];
    all.extend(linked_files(&fonts).iter().map(|f| option("--sandbox-expose-path-ro=", f)));
    if let Some(parent) = fonts.parent() {
        all.push(option("--env=XDG_CONFIG_HOME=", parent));
    }
    all.extend(
        args.iter()
            .filter(|a| !a.as_bytes().starts_with(b"--env=XDG_CONFIG_HOME="))
            .cloned(),
    );
    all
}

/// The files fontconfig reads in `fonts` that are links to elsewhere in the
/// home directory. One into `/usr` is the runtime's own file in there.
fn linked_files(fonts: &Path) -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").and_then(|h| Path::new(&h).canonicalize().ok());
    let Some(home) = home else { return Vec::new() };
    let mut found = vec![fonts.join("fonts.conf")];
    if let Ok(entries) = std::fs::read_dir(fonts.join("conf.d")) {
        found.extend(entries.flatten().map(|e| e.path()));
    }
    let mut targets: Vec<PathBuf> = found
        .iter()
        .filter_map(|f| f.canonicalize().ok())
        .filter(|t| t.is_file() && t.starts_with(&home) && !t.starts_with(fonts))
        .collect();
    targets.sort();
    targets.dedup();
    targets
}

/// The descriptors `--forward-fd` names, owned from here on: holding them is
/// what keeps WebKit waiting through a failed try.
fn forwarded(args: &[OsString]) -> Vec<OwnedFd> {
    let mut seen: Vec<RawFd> = Vec::new();
    for arg in args {
        let fd = arg
            .to_str()
            .and_then(|a| a.strip_prefix("--forward-fd="))
            .and_then(|n| n.parse::<RawFd>().ok());
        if let Some(fd) = fd {
            // SAFETY: F_GETFD only asks whether the number is open.
            if fd > 2 && !seen.contains(&fd) && unsafe { libc::fcntl(fd, libc::F_GETFD) } >= 0 {
                seen.push(fd);
            }
        }
    }
    seen.into_iter()
        // SAFETY: open, inherited, listed once, and nothing else here owns it.
        .map(|fd| unsafe { OwnedFd::from_raw_fd(fd) })
        .collect()
}

/// How one run of `flatpak-spawn` ended.
enum Run {
    /// The process started, or WebKit stopped waiting for it.
    Ended(i32),
    /// It never got as far as WebKit: what stderr said.
    NotStarted(i32, String),
}

/// Run `real` until WebKit's process starts or the tries are used up, and
/// return the exit code to leave with. The last try is made with `plain`,
/// WebKit's own arguments, in case what we added is what is refused.
fn supervise(
    real: &str,
    args: &[OsString],
    plain: &[OsString],
    name: &str,
    waits: &[Duration],
    report: &dyn Fn(&str),
) -> i32 {
    let mut sockets = forwarded(args);
    let tries = waits.len() + 1;
    for attempt in 1.. {
        let connected = || {
            if attempt > 1 {
                report(&format!("{name} started on try {attempt}"));
            }
        };
        let args = if attempt == tries { plain } else { args };
        match run(real, args, &mut sockets, &connected) {
            Ok(Run::Ended(code)) => return code,
            Ok(Run::NotStarted(code, why)) => {
                let why = if why.is_empty() { "no reason given" } else { &why };
                report(&format!(
                    "{name} did not start (try {attempt} of {tries}, exit code {code}): {why}"
                ));
                match waits.get(attempt - 1) {
                    Some(wait) => std::thread::sleep(*wait),
                    None => {
                        // The app aborts as soon as the socket closes: let it
                        // log the line above first.
                        std::thread::sleep(Duration::from_millis(100));
                        return code;
                    }
                }
            }
            Err(e) => {
                report(&format!("{name} did not start: {real}: {e}"));
                return 127;
            }
        }
    }
    unreachable!("the tries are counted")
}

/// One run. `sockets` is emptied once WebKit's process has taken over, so a
/// later crash of it closes the connection as it would without us.
/// `connected` is called when WebKit answers the process.
fn run(
    real: &str,
    args: &[OsString],
    sockets: &mut Vec<OwnedFd>,
    connected: &dyn Fn(),
) -> std::io::Result<Run> {
    let me = std::process::id();
    let mut command = Command::new(real);
    command.args(args).stderr(Stdio::piped());
    // SAFETY: prctl, getppid and raise are async-signal-safe.
    unsafe {
        command.pre_exec(move || {
            // A signal that ends us ends it too; flatpak-spawn passes SIGTERM
            // on to the sandbox.
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            if libc::getppid() as u32 != me {
                libc::raise(libc::SIGTERM);
            }
            Ok(())
        });
    }
    let mut child = command.spawn()?;
    let mut stderr = child.stderr.take().expect("stderr is piped");
    // SAFETY: our own end of the pipe; the child's end is a separate file.
    unsafe { libc::fcntl(stderr.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };
    // SAFETY: the child is not reaped yet, so its pid is its own.
    let pidfd = unsafe { libc::syscall(libc::SYS_pidfd_open, child.id(), 0) } as RawFd;
    if pidfd < 0 {
        // Nothing to wait on beside the pipe: run it without a second try.
        sockets.clear();
        // SAFETY: as above, back to blocking.
        unsafe { libc::fcntl(stderr.as_raw_fd(), libc::F_SETFL, 0) };
        let _ = std::io::copy(&mut stderr, &mut std::io::stderr());
        return Ok(Run::Ended(exit_code(child.wait()?)));
    }
    // SAFETY: just opened, owned by nothing else.
    let pidfd = unsafe { OwnedFd::from_raw_fd(pidfd) };

    let began = Instant::now();
    let mut said: Vec<u8> = Vec::new();
    let mut stderr_open = true;
    loop {
        let waiting = !sockets.is_empty();
        let mut fds = [
            poll_fd(Some(pidfd.as_raw_fd())),
            poll_fd(stderr_open.then(|| stderr.as_raw_fd())),
            poll_fd(sockets.first().map(AsRawFd::as_raw_fd)),
        ];
        let timeout = if waiting {
            STARTED_AFTER.saturating_sub(began.elapsed()).as_millis() as i32
        } else {
            -1
        };
        // SAFETY: three valid entries; poll skips negative descriptors.
        let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, timeout) };
        if n < 0 {
            let e = std::io::Error::last_os_error();
            if e.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return Err(e);
        }
        // WebKit writes only after its process has connected, and hangs up
        // when it no longer wants one. Either way there is no second try.
        if n == 0 || fds[2].revents != 0 {
            if fds[2].revents == libc::POLLIN {
                connected();
            }
            sockets.clear();
            said = Vec::new();
        }
        if fds[1].revents != 0 {
            stderr_open = pass_on(&mut stderr, (!sockets.is_empty()).then_some(&mut said));
        }
        if fds[0].revents != 0 {
            if stderr_open {
                pass_on(&mut stderr, (!sockets.is_empty()).then_some(&mut said));
            }
            let code = exit_code(child.wait()?);
            // 1 is what flatpak-spawn, flatpak and bwrap leave with when they
            // fail. A web process that crashed or was killed has another.
            if code == 1 && !sockets.is_empty() {
                let why = String::from_utf8_lossy(&said);
                let why: Vec<&str> = why.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
                return Ok(Run::NotStarted(code, why.join("; ")));
            }
            return Ok(Run::Ended(code));
        }
    }
}

fn poll_fd(fd: Option<RawFd>) -> libc::pollfd {
    libc::pollfd {
        fd: fd.unwrap_or(-1),
        events: libc::POLLIN,
        revents: 0,
    }
}

/// Copy what is waiting on the child's stderr to ours, keeping the end of it
/// in `keep`. False once the pipe is closed.
fn pass_on(from: &mut impl Read, mut keep: Option<&mut Vec<u8>>) -> bool {
    let mut buf = [0u8; 4096];
    loop {
        match from.read(&mut buf) {
            Ok(0) => return false,
            Ok(n) => {
                let _ = std::io::stderr().write_all(&buf[..n]);
                if let Some(keep) = keep.as_deref_mut() {
                    keep.extend_from_slice(&buf[..n]);
                    let extra = keep.len().saturating_sub(REASON_BYTES);
                    keep.drain(..extra);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return e.kind() == std::io::ErrorKind::WouldBlock,
        }
    }
}

fn exit_code(status: ExitStatus) -> i32 {
    status
        .code()
        .unwrap_or_else(|| 128 + status.signal().unwrap_or(0))
}

/// Hand a line to the app's log. The path is the one `desktop::spawn_log`
/// listens on.
fn report(line: &str) {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let sent = var("XDG_RUNTIME_DIR").zip(var("FLATPAK_ID")).is_some_and(|(run, id)| {
        let path = Path::new(&run).join("app").join(id).join("hylki-spawn-log");
        std::os::unix::net::UnixDatagram::unbound().is_ok_and(|s| {
            s.set_nonblocking(true).is_ok() && s.send_to(line.as_bytes(), path).is_ok()
        })
    });
    if !sent {
        eprintln!("hylki: {line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::os::fd::IntoRawFd;
    use std::os::unix::net::UnixStream;

    const NO_WAIT: [Duration; 3] = [Duration::ZERO; 3];

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    /// Supervise `sh -c script` in flatpak-spawn's place, with the socket's
    /// number as `$0` and a file that does not exist yet as `$1`. Returns the
    /// exit code, what was reported, and what WebKit's end of the socket got.
    fn spawn(script: &str, webkit_says: &[u8]) -> (i32, Vec<String>, String) {
        let (mut webkit, theirs) = UnixStream::pair().unwrap();
        webkit.write_all(webkit_says).unwrap();
        let fd = theirs.into_raw_fd();
        // SAFETY: the descriptor is open; WebKit's is inherited like this.
        unsafe { libc::fcntl(fd, libc::F_SETFD, 0) };
        let marks = std::env::temp_dir().join(format!("hylki-spawn-{}-{fd}", std::process::id()));
        let _ = std::fs::remove_file(&marks);
        let args: Vec<OsString> = vec![
            "-c".into(),
            script.into(),
            fd.to_string().into(),
            marks.clone().into(),
            format!("--forward-fd={fd}").into(),
        ];
        let lines = RefCell::new(Vec::new());
        let code = supervise("/bin/sh", &args, &args, "WebKitWebProcess", &NO_WAIT, &|l| {
            lines.borrow_mut().push(l.to_string())
        });
        let _ = std::fs::remove_file(&marks);
        let mut got = String::new();
        // A socket with unread data in it closes with a reset.
        let _ = webkit.read_to_string(&mut got);
        (code, lines.into_inner(), got)
    }

    #[test]
    fn only_webkits_processes_are_supervised() {
        let web = "/usr/libexec/webkitgtk-6.0/WebKitWebProcess";
        let name = |list: &[&str]| webkit_process(&args(list));
        assert_eq!(
            name(&["--forward-fd=9", "--env=A=/x/WebKitNo", web, "7", "9"]).as_deref(),
            Some("WebKitWebProcess")
        );
        assert_eq!(name(&["--sandbox", "echo"]), None);
        assert_eq!(name(&["--sandbox", "/usr/libexec/glycin-loaders/2+/glycin-svg", web]), None);
        assert_eq!(name(&["--version"]), None);
    }

    #[test]
    fn font_settings_reach_webkits_processes() {
        let web = "/usr/libexec/webkitgtk-6.0/WebKitWebProcess";
        let given = args(&["--sandbox", "--env=XDG_CONFIG_HOME=/app/config", "--env=A=b", web, "7"]);
        let root = std::env::temp_dir().join(format!("hylki-fonts-{}", std::process::id()));
        let (config, dots) = (root.join("config"), root.join("dots"));
        std::fs::create_dir_all(&config).unwrap();
        std::fs::create_dir_all(dots.join("fontconfig")).unwrap();
        // No font settings: nothing to share, nothing changed.
        assert_eq!(with_font_settings(&given, &config), given);

        let shared = |dir: &Path| {
            let dir = dir.canonicalize().unwrap();
            args(&[
                &format!("--sandbox-expose-path-ro={}/fontconfig", dir.display()),
                &format!("--env=XDG_CONFIG_HOME={}", dir.display()),
                "--sandbox",
                "--env=A=b",
                web,
                "7",
            ])
        };
        let fonts = config.join("fontconfig");
        std::fs::create_dir(&fonts).unwrap();
        assert_eq!(with_font_settings(&given, &config), shared(&config));

        // Linked from elsewhere: shared from where it really is.
        std::fs::remove_dir(&fonts).unwrap();
        std::os::unix::fs::symlink(dots.join("fontconfig"), &fonts).unwrap();
        assert_eq!(with_font_settings(&given, &config), shared(&dots));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_last_try_is_webkits_own() {
        let tries = RefCell::new(0);
        let refused = args(&["-c", "exit 1"]);
        let plain = args(&["-c", "exit 0"]);
        // A socket for it to hold, or a failure is not tried again.
        let (_webkit, theirs) = UnixStream::pair().unwrap();
        let hold: OsString = format!("--forward-fd={}", theirs.into_raw_fd()).into();
        let with = |a: Vec<OsString>| [a, vec![hold.clone()]].concat();
        let code = supervise("/bin/sh", &with(refused), &with(plain), "WebKitWebProcess", &NO_WAIT, &|_| {
            *tries.borrow_mut() += 1
        });
        assert_eq!((code, tries.into_inner()), (0, 3));
    }

    #[test]
    fn a_failed_start_is_tried_again_on_the_same_socket() {
        let (code, lines, got) = spawn(
            r#"[ -e "$1" ] && { eval "printf hello >&$0"; exit 0; }
               touch "$1"; echo "Portal call failed: The connection is closed" >&2; exit 1"#,
            b"",
        );
        assert_eq!((code, got.as_str()), (0, "hello"));
        assert_eq!(
            lines,
            ["WebKitWebProcess did not start (try 1 of 4, exit code 1): Portal call failed: The connection is closed"]
        );
    }

    #[test]
    fn the_tries_run_out() {
        let (code, lines, got) = spawn(r#"echo x >> "$1"; wc -l < "$1" >&2; exit 1"#, b"");
        assert_eq!((code, got.as_str()), (1, ""));
        assert_eq!(lines.len(), 4);
        assert!(lines[3].ends_with("(try 4 of 4, exit code 1): 4"), "{lines:?}");
    }

    #[test]
    fn a_process_webkit_answered_is_not_started_twice() {
        let (code, lines, _) = spawn("sleep 0.2; exit 1", b"init");
        assert_eq!((code, lines.len()), (1, 0));
    }

    #[test]
    fn a_crash_is_not_a_failed_start() {
        let (code, lines, _) = spawn("kill -SEGV $$", b"");
        assert_eq!((code, lines.len()), (139, 0));
    }
}
