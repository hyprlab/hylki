//! RPM and DEB installs: the newest Hylki in the repositories this computer
//! already takes it from. The package files put those repositories in
//! place (packaging/), with the beta one switched off, so reading them
//! answers both what is newer and on which channel: the same indexes dnf
//! and apt read. Installing stays with them, since it needs the
//! administrator.

use std::io::Read;

use super::version::Version;

/// Where the RPM puts its repositories, and the beta one beside it.
const RPM_REPOS: [&str; 2] = [
    "/etc/yum.repos.d/hylki.repo",
    "/etc/yum.repos.d/hylki-beta.repo",
];
/// Where the DEB puts its sources, and the beta suite's beside them.
const DEB_SOURCES: [&str; 2] = [
    "/etc/apt/sources.list.d/hylki.sources",
    "/etc/apt/sources.list.d/hylki-beta.sources",
];

/// An index larger than this is not one of ours.
const INDEX_LIMIT: u64 = 32 << 20;

/// Whether the RPM, which carries the dnf repository, is installed.
pub(super) fn is_rpm() -> bool {
    std::path::Path::new(RPM_REPOS[0]).is_file()
}

/// Whether the DEB, which carries the apt source, is installed.
pub(super) fn is_deb() -> bool {
    std::path::Path::new(DEB_SOURCES[0]).is_file()
}

/// The newest version in the enabled dnf repositories.
pub(super) fn newest_rpm() -> Result<Option<Version>, String> {
    let mut newest = None;
    let mut errors = Vec::new();
    for base in RPM_REPOS
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .flat_map(|text| rpm_base_urls(&text))
    {
        match rpm_versions(&base) {
            Ok(found) => newest = newest.max(found.into_iter().max()),
            Err(e) => errors.push(e),
        }
    }
    settle(newest, errors)
}

/// The newest version in the enabled apt suites.
pub(super) fn newest_deb() -> Result<Option<Version>, String> {
    let mut newest = None;
    let mut errors = Vec::new();
    for (uri, suite) in DEB_SOURCES
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .flat_map(|text| deb_suites(&text))
    {
        match deb_versions(&uri, &suite, deb_arch()) {
            Ok(found) => newest = newest.max(found.into_iter().max()),
            Err(e) => errors.push(e),
        }
    }
    settle(newest, errors)
}

/// One repository answering is enough; none answering is an error.
fn settle(newest: Option<Version>, errors: Vec<String>) -> Result<Option<Version>, String> {
    match (newest, errors.into_iter().next()) {
        (None, Some(e)) => Err(e),
        (newest, _) => Ok(newest),
    }
}

/// apt's name for this machine's architecture.
pub(super) fn deb_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        other => other,
    }
}

/// The `baseurl` of every section that dnf would read: a section is on
/// unless it says `enabled=0`.
fn rpm_base_urls(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut base: Option<String> = None;
    let mut enabled = true;
    let mut flush = |base: &mut Option<String>, enabled: &mut bool| {
        if let Some(b) = base.take().filter(|_| *enabled) {
            out.push(b);
        }
        *enabled = true;
    };
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            flush(&mut base, &mut enabled);
        } else if let Some((key, value)) = line.split_once('=') {
            match key.trim() {
                "baseurl" => base = Some(value.trim().trim_end_matches('/').to_string()),
                "enabled" => enabled = !matches!(value.trim(), "0" | "false" | "no"),
                _ => {}
            }
        }
    }
    flush(&mut base, &mut enabled);
    out
}

/// Every Hylki version in one dnf repository for this architecture:
/// repomd.xml names the primary index, which lists the packages.
fn rpm_versions(base: &str) -> Result<Vec<Version>, String> {
    let repomd = fetch_text(&format!("{base}/repodata/repomd.xml"))?;
    let primary = repomd
        .split("<data ")
        .find(|d| d.starts_with("type=\"primary\""))
        .and_then(|d| attr(d, "<location", "href"))
        .ok_or_else(|| format!("{base}: no primary index"))?;
    let gz = fetch_bytes(&format!("{base}/{primary}"))?;
    let mut xml = String::new();
    flate2::read::GzDecoder::new(gz.as_slice())
        .take(INDEX_LIMIT)
        .read_to_string(&mut xml)
        .map_err(|e| format!("{base}: {e}"))?;
    Ok(rpm_primary_versions(&xml, std::env::consts::ARCH))
}

fn rpm_primary_versions(xml: &str, arch: &str) -> Vec<Version> {
    xml.split("<package ")
        .skip(1)
        .filter(|p| p.contains("<name>hylki</name>"))
        .filter(|p| p.contains(&format!("<arch>{arch}</arch>")))
        .filter_map(|p| attr(p, "<version", "ver"))
        .filter_map(|v| Version::parse(&v))
        .collect()
}

/// The value of `name="…"` in the first `tag` of `text`.
fn attr(text: &str, tag: &str, name: &str) -> Option<String> {
    let start = text.find(tag)?;
    let end = start + text[start..].find('>')?;
    let element = &text[start..end];
    let key = format!(" {name}=\"");
    let from = element.find(&key)? + key.len();
    let len = element[from..].find('"')?;
    Some(element[from..from + len].to_string())
}

/// Each (URI, suite) of a deb822 sources file that apt would read: a
/// stanza is on unless it says `Enabled: no`.
fn deb_suites(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for stanza in text.split("\n\n") {
        let mut uris = Vec::new();
        let mut suites = Vec::new();
        let mut enabled = true;
        for line in stanza.lines() {
            // A continuation line (the key in Signed-By) or a comment.
            if line.starts_with([' ', '\t', '#']) {
                continue;
            }
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            let words = || value.split_whitespace().map(str::to_string);
            match key.trim().to_ascii_lowercase().as_str() {
                "uris" => uris.extend(words()),
                "suites" => suites.extend(words()),
                "enabled" => enabled = !value.trim().eq_ignore_ascii_case("no"),
                _ => {}
            }
        }
        if enabled {
            for uri in &uris {
                for suite in &suites {
                    out.push((uri.trim_end_matches('/').to_string(), suite.clone()));
                }
            }
        }
    }
    out
}

/// Every Hylki version in one apt suite for this architecture.
pub(super) fn deb_versions(uri: &str, suite: &str, arch: &str) -> Result<Vec<Version>, String> {
    let index = fetch_text(&format!("{uri}/dists/{suite}/main/binary-{arch}/Packages"))?;
    Ok(deb_index_versions(&index))
}

fn deb_index_versions(index: &str) -> Vec<Version> {
    index
        .split("\n\n")
        .filter(|p| p.lines().any(|l| l.trim_end() == "Package: hylki"))
        .filter_map(|p| p.lines().find_map(|l| l.strip_prefix("Version:")))
        .filter_map(Version::parse_deb)
        .collect()
}

pub(super) fn fetch_bytes(url: &str) -> Result<Vec<u8>, String> {
    let resp = super::agent().get(url).call().map_err(|e| format!("{url}: {e}"))?;
    let mut bytes = Vec::new();
    resp.into_reader()
        .take(INDEX_LIMIT)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{url}: {e}"))?;
    Ok(bytes)
}

fn fetch_text(url: &str) -> Result<String, String> {
    String::from_utf8(fetch_bytes(url)?).map_err(|e| format!("{url}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dnf_reads_only_the_enabled_repositories() {
        let stable = include_str!("../../../packaging/fedora/hylki.repo");
        let beta = include_str!("../../../packaging/fedora/hylki-beta.repo");
        assert_eq!(rpm_base_urls(stable), ["https://hylki.hyprlab.co/rpm/stable"]);
        assert!(rpm_base_urls(beta).is_empty());
        let on = beta.replace("enabled=0", "enabled=1");
        assert_eq!(rpm_base_urls(&on), ["https://hylki.hyprlab.co/rpm/beta"]);
    }

    #[test]
    fn apt_reads_only_the_enabled_suites() {
        let stable = include_str!("../../../packaging/debian/hylki.sources");
        let beta = include_str!("../../../packaging/debian/hylki-beta.sources");
        assert_eq!(
            deb_suites(stable),
            [("https://hylki.hyprlab.co/deb".to_string(), "stable".to_string())]
        );
        assert!(deb_suites(beta).is_empty());
        let on = beta.replace("Enabled: no", "Enabled: yes");
        assert_eq!(deb_suites(&on)[0].1, "beta");
    }

    #[test]
    fn indexes_give_the_versions_of_this_package_alone() {
        let index = "Package: hylki\nVersion: 2.0.0-1\nArchitecture: amd64\n\n\
                     Package: hylki-other\nVersion: 9.0.0-1\n\n\
                     Package: hylki\nVersion: 2.1.0~beta.2-1\n";
        let found = deb_index_versions(index);
        assert_eq!(found.into_iter().max().unwrap().display(), "2.1.0-beta.2");

        let xml = r#"<metadata><package type="rpm"><name>hylki</name><arch>x86_64</arch>
            <version epoch="0" ver="2.0.0" rel="1.fc44"/></package>
            <package type="rpm"><name>hylki</name><arch>aarch64</arch>
            <version epoch="0" ver="3.0.0" rel="1.fc44"/></package></metadata>"#;
        let found = rpm_primary_versions(xml, "x86_64");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].display(), "2.0.0");

        let repomd = r#"<repomd><data type="filelists"><location href="repodata/f.xml.gz"/></data>
            <data type="primary"><location href="repodata/p-primary.xml.gz"/></data></repomd>"#;
        let primary = repomd
            .split("<data ")
            .find(|d| d.starts_with("type=\"primary\""))
            .and_then(|d| attr(d, "<location", "href"));
        assert_eq!(primary.as_deref(), Some("repodata/p-primary.xml.gz"));
    }
}
