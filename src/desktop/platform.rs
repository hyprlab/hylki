//! Host platform detection (distro + desktop), used to tailor the keyring /
//! Secret Service setup guidance we show the user.
//!
//! This works both for a native build and inside the Flatpak sandbox: the
//! sandbox's own `/etc/os-release` describes the *runtime*, not the host, so we
//! prefer the host copy Flatpak mounts at `/run/host/os-release`. The desktop
//! session is read from the standard XDG env vars, which Flatpak passes through.

use std::fs;
use std::path::PathBuf;

/// Whether Hylki is running inside a Flatpak sandbox.
pub(crate) fn is_flatpak() -> bool {
    std::path::Path::new("/.flatpak-info").exists()
}

/// The user's home: the host's, from inside the sandbox too.
pub(crate) fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(dirs::home_dir)
}

/// A key file (a `.desktop` entry, an EDS `.source`, a D-Bus `.service`,
/// `/.flatpak-info`), or `None` if it does not parse.
pub(crate) fn keyfile(data: &str) -> Option<gtk::glib::KeyFile> {
    let kf = gtk::glib::KeyFile::new();
    kf.load_from_data(data, gtk::glib::KeyFileFlags::NONE)
        .ok()?;
    Some(kf)
}

/// One non-empty value from a key file's group.
pub(crate) fn keyfile_value(data: &str, group: &str, key: &str) -> Option<String> {
    let v = keyfile(data)?.string(group, key).ok()?;
    let v = v.trim();
    (!v.is_empty()).then(|| v.to_string())
}

/// Why a test that decodes an image cannot run here, or `None` when it can.
/// GTK decodes images with glycin, whose loaders run in a sandbox of their
/// own; inside Flatpak that sandbox comes from the portal, which only makes
/// one for an application. A Flatpak runtime run directly, as running the
/// tests inside the GNOME SDK does, has no application, so every decode
/// fails there for a reason that is not the code under test.
#[cfg(test)]
pub(crate) fn image_loaders_unavailable() -> Option<&'static str> {
    let info = fs::read_to_string("/.flatpak-info").ok()?;
    let is_app = keyfile(&info).is_some_and(|kf| kf.has_group("Application"));
    (!is_app).then_some(
        "skipped: a Flatpak runtime with no application cannot start glycin's image loaders",
    )
}

/// The AppImage this process was launched from (#235), if it was one. The
/// runtime sets `APPIMAGE` to the bundle's own path, which is the only
/// lasting one: the binary runs from a temporary mount that is gone the
/// moment the app exits, so anything that has to name Hylki *later* — a
/// restart, a launcher, the GNOME Files entry — has to name the bundle.
/// `APPIMAGE` alone does not mean *this* app is one: the runtime exports it
/// into the environment, and a child process started from an AppImage (a
/// terminal, an editor, a launcher) inherits it and would take its parent's
/// bundle for its own. The pair with `APPDIR` is what settles it — our own
/// binary has to be running from inside that mount.
pub(crate) fn appimage() -> Option<PathBuf> {
    let bundle = PathBuf::from(std::env::var_os("APPIMAGE")?);
    let mount = PathBuf::from(std::env::var_os("APPDIR")?);
    let exe = std::env::current_exe().ok()?;
    (bundle.is_file() && exe.starts_with(&mount)).then_some(bundle)
}

/// Whether Hylki runs from an AppImage.
pub(crate) fn is_appimage() -> bool {
    appimage().is_some()
}

/// Contents of the *host* os-release (falls back to the local one natively).
fn os_release() -> String {
    for path in [
        "/run/host/os-release",
        "/etc/os-release",
        "/usr/lib/os-release",
    ] {
        if let Ok(text) = fs::read_to_string(path) {
            if !text.trim().is_empty() {
                return text;
            }
        }
    }
    String::new()
}

/// Value of a `KEY=value` field in os-release text, unquoted and lowercased.
fn field_in(text: &str, key: &str) -> Option<String> {
    let prefix = format!("{key}=");
    text.lines().find_map(|line| {
        line.strip_prefix(&prefix)
            .map(|v| v.trim().trim_matches('"').to_ascii_lowercase())
    })
}

/// Whether the given os-release text describes Linux Mint.
fn text_is_mint(text: &str) -> bool {
    field_in(text, "ID").as_deref() == Some("linuxmint")
        || field_in(text, "ID_LIKE")
            .is_some_and(|v| v.split_whitespace().any(|id| id == "linuxmint"))
}

/// True on Linux Mint (matches `ID=linuxmint`, or Mint listed in `ID_LIKE`).
fn is_linux_mint() -> bool {
    text_is_mint(&os_release())
}

/// Whether `XDG_CURRENT_DESKTOP` lists one of `names`.
pub(crate) fn desktop_is(names: &[&str]) -> bool {
    lists_desktop(
        &std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(),
        names,
    )
}

/// [`desktop_is`], for the variable's value: names with colons between them.
fn lists_desktop(value: &str, names: &[&str]) -> bool {
    value
        .split(':')
        .any(|d| names.iter().any(|n| d.eq_ignore_ascii_case(n)))
}

/// True when the current desktop session is Cinnamon (Mint's default).
fn is_cinnamon() -> bool {
    let has_cinnamon = |var: &str| {
        std::env::var(var)
            .map(|v| v.to_ascii_lowercase().contains("cinnamon"))
            .unwrap_or(false)
    };
    has_cinnamon("XDG_CURRENT_DESKTOP")
        || has_cinnamon("XDG_SESSION_DESKTOP")
        || has_cinnamon("DESKTOP_SESSION")
}

/// The combination we specifically tailor keyring guidance for.
pub(crate) fn is_mint_cinnamon() -> bool {
    is_linux_mint() && is_cinnamon()
}

/// The terminal command that installs the nautilus-python bindings (the
/// loader GNOME Files needs for the Hylki extension, #188) on this machine,
/// judged by the host's os-release. `None` for a distribution whose package
/// manager and package name are not known here.
pub(crate) fn nautilus_python_install_command() -> Option<&'static str> {
    install_command_for(&os_release())
}

fn install_command_for(text: &str) -> Option<&'static str> {
    let id = field_in(text, "ID").unwrap_or_default();
    let like = field_in(text, "ID_LIKE").unwrap_or_default();
    // The distribution's own id first, then the family it says it is like
    // (Mint and Pop!_OS say ubuntu/debian, Nobara says fedora, Manjaro arch).
    let families = std::iter::once(id.as_str()).chain(like.split_whitespace());
    for family in families {
        let cmd = match family {
            "fedora" | "rhel" | "centos" | "rocky" | "almalinux" | "nobara" | "ultramarine" => {
                "sudo dnf install nautilus-python"
            }
            "debian" | "ubuntu" | "linuxmint" | "pop" | "elementary" | "zorin" | "neon" => {
                "sudo apt install python3-nautilus"
            }
            "arch" | "manjaro" | "endeavouros" | "cachyos" | "garuda" => {
                "sudo pacman -S python-nautilus"
            }
            "opensuse" | "opensuse-tumbleweed" | "opensuse-leap" | "suse" | "sles" => {
                "sudo zypper install python3-nautilus"
            }
            "gentoo" => "sudo emerge dev-python/nautilus-python",
            "alpine" => "sudo apk add nautilus-python",
            "void" => "sudo xbps-install nautilus-python",
            _ => continue,
        };
        return Some(cmd);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{field_in, install_command_for, lists_desktop, text_is_mint};

    #[test]
    fn a_desktop_is_found_by_its_whole_name() {
        let settings = ["GNOME", "Unity"];
        assert!(lists_desktop("GNOME", &settings));
        assert!(lists_desktop("ubuntu:GNOME", &settings));
        assert!(lists_desktop("Unity:Unity7:ubuntu", &settings));
        assert!(!lists_desktop("X-Cinnamon", &settings));
        assert!(!lists_desktop("GNOME-Flashback", &settings));
        assert!(!lists_desktop("", &settings));
    }

    #[test]
    fn install_command_follows_the_distribution_family() {
        assert_eq!(
            install_command_for(FEDORA),
            Some("sudo dnf install nautilus-python")
        );
        // Mint is not listed itself but says it is like ubuntu/debian… and
        // is listed anyway; either path gives apt.
        assert_eq!(
            install_command_for(MINT),
            Some("sudo apt install python3-nautilus")
        );
        assert_eq!(
            install_command_for("ID=nobara\nID_LIKE=fedora"),
            Some("sudo dnf install nautilus-python")
        );
        assert_eq!(
            install_command_for("ID=endeavouros\nID_LIKE=arch"),
            Some("sudo pacman -S python-nautilus")
        );
        assert_eq!(
            install_command_for("ID=\"opensuse-tumbleweed\"\nID_LIKE=\"opensuse suse\""),
            Some("sudo zypper install python3-nautilus")
        );
        assert_eq!(install_command_for("ID=nixos"), None);
        assert_eq!(install_command_for(""), None);
    }

    const MINT: &str = r#"NAME="Linux Mint"
VERSION="22.3 (Zara)"
ID=linuxmint
ID_LIKE="ubuntu debian"
PRETTY_NAME="Linux Mint 22.3""#;

    const FEDORA: &str = "NAME=Fedora Linux\nID=fedora\nPRETTY_NAME=\"Fedora Linux 44\"";

    #[test]
    fn detects_mint_by_id() {
        assert!(text_is_mint(MINT));
        assert!(!text_is_mint(FEDORA));
        assert!(!text_is_mint(""));
    }

    #[test]
    fn detects_mint_when_only_in_id_like() {
        // A derivative that identifies as something else but lists Mint in ID_LIKE.
        let text = "ID=lmde\nID_LIKE=\"linuxmint debian\"";
        assert!(text_is_mint(text));
    }

    #[test]
    fn field_is_unquoted_and_lowercased() {
        assert_eq!(field_in(MINT, "ID").as_deref(), Some("linuxmint"));
        assert_eq!(field_in(MINT, "ID_LIKE").as_deref(), Some("ubuntu debian"));
        assert_eq!(field_in(MINT, "MISSING"), None);
    }
}
