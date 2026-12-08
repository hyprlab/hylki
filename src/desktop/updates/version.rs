//! Version numbers as each source writes them, put in order. The app's
//! own is SemVer ("2.1.0-beta.2"); apt writes the same release
//! "2.1.0~beta.2-1" and dnf "2.1.0~beta.2" with its release apart, since
//! a tilde is what makes a beta sort before its release there.

use std::cmp::Ordering;

/// A version reduced to what orders it: the release numbers and the
/// prerelease identifiers, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Version {
    release: Vec<u64>,
    pre: Vec<String>,
}

impl Version {
    /// SemVer, or a package's upstream version with `~` for the prerelease.
    /// None for anything that does not start with a number.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let text = text.trim().trim_start_matches('v');
        // Build metadata never orders anything.
        let text = text.split('+').next().unwrap_or(text);
        let (release, pre) = match text.find(['-', '~']) {
            Some(i) => (&text[..i], Some(&text[i + 1..])),
            None => (text, None),
        };
        let release: Vec<u64> = release
            .split('.')
            .map(str::parse)
            .collect::<Result<_, _>>()
            .ok()?;
        if release.is_empty() {
            return None;
        }
        let pre = pre
            .map(|p| p.split('.').map(str::to_string).collect())
            .unwrap_or_default();
        Some(Self { release, pre })
    }

    /// apt's "2.1.0~beta.2-1": the Debian revision after the last hyphen
    /// goes, and what is left reads as above.
    pub(crate) fn parse_deb(text: &str) -> Option<Self> {
        let text = text.trim();
        let upstream = text.rsplit_once('-').map_or(text, |(u, _)| u);
        // An epoch ("1:2.0.0") never appears on these packages, but would
        // otherwise stop the parse.
        let upstream = upstream.split_once(':').map_or(upstream, |(_, v)| v);
        Self::parse(upstream)
    }

    /// Written back as SemVer, the way the app shows its own version.
    pub(crate) fn display(&self) -> String {
        let release = self
            .release
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(".");
        if self.pre.is_empty() {
            release
        } else {
            format!("{release}-{}", self.pre.join("."))
        }
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        let len = self.release.len().max(other.release.len());
        for i in 0..len {
            let a = self.release.get(i).copied().unwrap_or(0);
            let b = other.release.get(i).copied().unwrap_or(0);
            match a.cmp(&b) {
                Ordering::Equal => {}
                unequal => return unequal,
            }
        }
        // A prerelease comes before its release.
        match (self.pre.is_empty(), other.pre.is_empty()) {
            (true, true) => return Ordering::Equal,
            (true, false) => return Ordering::Greater,
            (false, true) => return Ordering::Less,
            (false, false) => {}
        }
        for (a, b) in self.pre.iter().zip(&other.pre) {
            let order = match (a.parse::<u64>(), b.parse::<u64>()) {
                (Ok(a), Ok(b)) => a.cmp(&b),
                (Ok(_), Err(_)) => Ordering::Less,
                (Err(_), Ok(_)) => Ordering::Greater,
                (Err(_), Err(_)) => a.cmp(b),
            };
            if order != Ordering::Equal {
                return order;
            }
        }
        self.pre.len().cmp(&other.pre.len())
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn betas_come_before_their_release_and_after_the_last() {
        assert!(v("2.1.0-beta.2") < v("2.1.0"));
        assert!(v("2.1.0-beta.2") > v("2.1.0-beta.1"));
        assert!(v("2.1.0-beta.10") > v("2.1.0-beta.9"));
        assert!(v("2.1.0-beta.1") > v("2.0.0"));
        assert!(v("2.0.0") < v("2.0.1"));
        assert!(v("1.50.1") < v("2.0.0"));
        assert_eq!(v("2.0.0").cmp(&v("2.0.0")), Ordering::Equal);
    }

    #[test]
    fn packages_read_as_the_app_writes_it() {
        assert_eq!(Version::parse_deb("2.1.0~beta.2-1"), Some(v("2.1.0-beta.2")));
        assert_eq!(Version::parse_deb("2.0.0-1"), Some(v("2.0.0")));
        assert_eq!(Version::parse("2.1.0~beta.2"), Some(v("2.1.0-beta.2")));
        assert_eq!(v("2.1.0~beta.2").display(), "2.1.0-beta.2");
        assert_eq!(Version::parse("nonsense"), None);
    }
}
