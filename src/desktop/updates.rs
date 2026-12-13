//! Looking for a newer Hylki, and installing it where the app can. How
//! depends on how it was installed: the Flatpak asks the Flatpak portal
//! and, when asked to check now, its repository's summary (`flatpak`), the AppImage replaces itself (`appimage`), and the RPM and
//! DEB read the repositories dnf and apt update them from (`packages`),
//! leaving the install to those. A build from source, or a distribution's
//! own package, has none of these, and the app never looks.

mod appimage;
pub(crate) mod flatpak;
mod packages;
mod version;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::OnceLock;
use std::time::Duration;

pub(crate) use appimage::Bundle;
pub(crate) use version::Version;

/// How this copy of Hylki was installed, as far as updating it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Install {
    Flatpak,
    AppImage(PathBuf),
    Rpm,
    Deb,
}

impl Install {
    /// This copy's install, or None when it updates some other way.
    pub(crate) fn detect() -> Option<Self> {
        static DETECTED: OnceLock<Option<Install>> = OnceLock::new();
        DETECTED.get_or_init(Self::read).clone()
    }

    fn read() -> Option<Self> {
        // A debug build stands in for any install, to try each by hand.
        if cfg!(debug_assertions) {
            if let Ok(kind) = std::env::var("HYLKI_UPDATES_AS") {
                return match kind.as_str() {
                    "flatpak" => Some(Self::Flatpak),
                    "rpm" => Some(Self::Rpm),
                    "deb" => Some(Self::Deb),
                    "appimage" => std::env::var_os("HYLKI_UPDATES_BUNDLE")
                        .map(|p| Self::AppImage(PathBuf::from(p))),
                    _ => None,
                };
            }
        }
        if crate::desktop::platform::is_flatpak() {
            return Some(Self::Flatpak);
        }
        if let Some(bundle) = crate::desktop::platform::appimage() {
            return Some(Self::AppImage(bundle));
        }
        // The packages put the binary here and their repository beside it;
        // a distribution's package or `install.sh` does not do both.
        let packaged = std::env::current_exe()
            .is_ok_and(|exe| exe == std::path::Path::new("/usr/bin/hylki"));
        if packaged && packages::is_rpm() {
            Some(Self::Rpm)
        } else if packaged && packages::is_deb() {
            Some(Self::Deb)
        } else {
            None
        }
    }

    /// The command that installs the update, for the packages.
    pub(crate) fn command(&self) -> Option<&'static str> {
        match self {
            Self::Rpm => Some("sudo dnf upgrade --refresh hylki"),
            Self::Deb => Some("sudo apt update && sudo apt install --only-upgrade hylki"),
            _ => None,
        }
    }
}

/// A newer Hylki that a check found (the Flatpak's portal reports its own
/// as `flatpak::Event`s).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    /// Its version, where the source says.
    pub(crate) version: Option<Version>,
    /// For an AppImage, the bundle to download.
    pub(crate) bundle: Option<Bundle>,
}

/// The version running now.
pub(crate) fn running() -> Version {
    // A debug build can pass for an older one, to be offered an update.
    if cfg!(debug_assertions) {
        if let Some(v) = std::env::var("HYLKI_UPDATES_RUNNING").ok().and_then(|v| Version::parse(&v)) {
            return v;
        }
    }
    Version::parse(crate::VERSION).expect("the crate version is SemVer")
}

/// Look for a newer Hylki than this one. Blocks on the network: run it off
/// the main thread. Ok(None) when this is the newest.
pub(crate) fn check(install: &Install) -> Result<Option<Found>, String> {
    let newer = |v: Option<Version>| v.filter(|v| *v > running());
    match install {
        Install::Flatpak => {
            if !flatpak::remote_differs()? {
                return Ok(None);
            }
            // As for the AppImage: the commit says there is another build,
            // the apt suites what version it is.
            let version = channel_version();
            if version.as_ref().is_some_and(|v| *v <= running()) {
                return Ok(None);
            }
            Ok(Some(Found { version, bundle: None }))
        }
        Install::Rpm => Ok(newer(packages::newest_rpm()?).map(|v| Found {
            version: Some(v),
            bundle: None,
        })),
        Install::Deb => Ok(newer(packages::newest_deb()?).map(|v| Found {
            version: Some(v),
            bundle: None,
        })),
        Install::AppImage(path) => {
            let Some(bundle) = appimage::newer_bundle(path)? else {
                return Ok(None);
            };
            // The zsync file has no version; the apt suites of the same
            // channel, published with it, do. Only for the alert's text:
            // a bundle that differs from this one is the update either way,
            // unless they say this version is already the newest.
            let version = channel_version();
            if version.as_ref().is_some_and(|v| *v <= running()) {
                return Ok(None);
            }
            Ok(Some(Found { version, bundle: Some(bundle) }))
        }
    }
}

/// The channel's newest version when it is newer than this one: the
/// version of what the Flatpak's portal found, which it only knows by
/// commit. Blocks on the network: run it off the main thread.
pub(crate) fn newer_on_channel() -> Option<Version> {
    channel_version().filter(|v| *v > running())
}

/// The newest version on this build's channel, from the apt suites, which
/// every ship publishes with the AppImage and the Flatpak: a beta build
/// moves on to a newer stable one.
fn channel_version() -> Option<Version> {
    let suites: &[&str] = if cfg!(feature = "beta") { &["beta", "stable"] } else { &["stable"] };
    suites
        .iter()
        .filter_map(|suite| {
            packages::deb_versions("https://hylki.hyprlab.co/deb", suite, packages::deb_arch()).ok()
        })
        .flatten()
        .max()
}

/// Download `bundle` and put it in place of the running AppImage. Blocks:
/// run it off the main thread.
pub(crate) fn install_appimage(
    running: &std::path::Path,
    bundle: &Bundle,
    cancel: &AtomicBool,
    progress: impl FnMut(u32),
) -> Result<(), String> {
    appimage::install(running, bundle, cancel, progress)
}

/// Short timeouts for the checks: a slow server must not keep one alive.
fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(15))
            .timeout_read(Duration::from_secs(30))
            .user_agent("Hylki")
            .build()
    })
}

/// The download of a whole AppImage may take minutes; only a stall ends it.
fn download_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .user_agent("Hylki")
        .build()
}
