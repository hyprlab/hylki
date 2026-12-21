//! Looking up a correspondent's certificate in their organization's LDAP
//! directory (#847), at the address an account has for it.
//!
//! What a directory answers is only a candidate: it goes into Hylki's own
//! keybox (see `keybox`), where a certificate counts once its chain ends at a
//! trusted authority. So the directory is asked without a password, and a
//! false answer cannot have mail encrypted to somebody else.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use ldap3::{LdapConnAsync, LdapConnSettings, Scope, SearchEntry, SearchOptions};

use super::{run, standing, Gpgsm};

/// How long a directory has to answer. A send can wait for it.
const ANSWER_WITHIN: Duration = Duration::from_secs(6);
/// How long what it said holds, and how long one that failed is left alone.
const ANSWER_KEPT: Duration = Duration::from_secs(10 * 60);
const FAILURE_KEPT: Duration = Duration::from_secs(60);
/// The most entries to take for one address.
const MOST: i32 = 20;

/// Where certificates are kept in an entry, as RFC 4523 has it and as
/// some servers answer without being asked for `;binary`.
const ATTRIBUTES: [&str; 2] = ["userCertificate;binary", "userCertificate"];

/// An LDAP directory, from `ldap://host:port/base` or `ldaps://…`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Directory {
    server: String,
    base: String,
}

impl Directory {
    /// `None` when `address` is not the address of a directory.
    pub(crate) fn parse(address: &str) -> Option<Directory> {
        let (scheme, rest) = address.trim().split_once("://")?;
        let scheme = scheme.to_ascii_lowercase();
        if scheme != "ldap" && scheme != "ldaps" {
            return None;
        }
        let (host, base) = rest.split_once('/').unwrap_or((rest, ""));
        // What an LDAP address has after the base (attributes, a filter) is
        // known here already.
        let base = base.split('?').next().unwrap_or_default();
        let named = host.split(':').next().is_some_and(|h| !h.is_empty());
        if !named || host.contains(['@', '?', '#']) || host.contains(char::is_whitespace) {
            return None;
        }
        Some(Directory {
            server: format!("{scheme}://{host}"),
            base: crate::encoding::percent::decode(base, false)
                .trim()
                .to_string(),
        })
    }

    /// The certificates (DER) of every entry with one of `addrs`.
    fn search(&self, addrs: &[String]) -> Result<Vec<Vec<u8>>, String> {
        let (directory, addrs) = (self.clone(), addrs.to_vec());
        // On a thread of its own: the parser panics on an answer that is not
        // LDAP.
        std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| e.to_string())?
                .block_on(async {
                    tokio::time::timeout(ANSWER_WITHIN, directory.ask(&addrs))
                        .await
                        .map_err(|_| crate::i18n::i18n("The server did not answer."))?
                        .map_err(|e| e.to_string())
                })
        })
        .join()
        .unwrap_or_else(|_| Err(crate::i18n::i18n("The server’s answer is not LDAP.")))
    }

    async fn ask(&self, addrs: &[String]) -> ldap3::result::Result<Vec<Vec<u8>>> {
        let settings = LdapConnSettings::new().set_conn_timeout(ANSWER_WITHIN);
        let (connection, mut ldap) = LdapConnAsync::with_settings(settings, &self.server).await?;
        ldap3::drive!(connection);
        let mut found = Vec::new();
        for addr in addrs {
            let (entries, _) = ldap
                .with_search_options(SearchOptions::new().sizelimit(MOST))
                .search(&self.base, Scope::Subtree, &filter(addr), ATTRIBUTES)
                .await?
                .success()
                .or_else(|e| match e {
                    // No such entry, or a base that is not there.
                    ldap3::LdapError::LdapResult { result } if result.rc == 32 => {
                        Ok((Vec::new(), result))
                    }
                    e => Err(e),
                })?;
            for entry in entries {
                let mut entry = SearchEntry::construct(entry);
                for (name, values) in entry.bin_attrs.drain() {
                    if name.to_ascii_lowercase().starts_with("usercertificate") {
                        found.extend(values);
                    }
                }
            }
        }
        let _ = ldap.unbind().await;
        Ok(found)
    }
}

/// The search for one address: `mail` everywhere, and the further addresses
/// an Exchange directory lists beside it.
fn filter(addr: &str) -> String {
    let addr = ldap3::ldap_escape(addr);
    format!("(|(mail={addr})(proxyAddresses=smtp:{addr}))")
}

/// When each directory was last asked about an address, and what went wrong.
type Asked = HashMap<(Directory, String), (Instant, Option<String>)>;
static ASKED: Mutex<Option<Asked>> = Mutex::new(None);

/// Ask `directory` for the certificates of `addrs`, except those asked for
/// a moment ago, and put what it has into the keybox `checking`. What went
/// wrong, if something did. Goes to the network.
pub(super) fn fetch(directory: &Directory, checking: &Gpgsm, addrs: &[String]) -> Option<String> {
    let mut failed = None;
    let due: Vec<String> = {
        let guard = ASKED.lock().unwrap_or_else(|e| e.into_inner());
        let last = |a: &String| guard.as_ref()?.get(&(directory.clone(), a.clone()));
        addrs
            .iter()
            .filter(|a| match last(a) {
                Some((at, None)) => at.elapsed() >= ANSWER_KEPT,
                Some((at, Some(e))) if at.elapsed() < FAILURE_KEPT => {
                    failed = Some(e.clone());
                    false
                }
                _ => true,
            })
            .cloned()
            .collect()
    };
    if due.is_empty() {
        return failed;
    }
    let error = match directory.search(&due) {
        Ok(found) => {
            import(checking, &found);
            None
        }
        Err(e) => {
            tracing::warn!(target: "hylki::smime", "the certificate directory {}: {e}", directory.server);
            Some(e)
        }
    };
    let mut guard = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    let asked = guard.get_or_insert_with(HashMap::new);
    for addr in due {
        asked.insert((directory.clone(), addr), (Instant::now(), error.clone()));
    }
    error.or(failed)
}

fn import(checking: &Gpgsm, certificates: &[Vec<u8>]) {
    use base64::Engine;
    let mut pem = String::new();
    // A certificate is a SEQUENCE.
    for der in certificates.iter().filter(|d| d.first() == Some(&0x30)) {
        let b64 = base64::engine::general_purpose::STANDARD.encode(der);
        pem.push_str("-----BEGIN CERTIFICATE-----\n");
        for line in b64.as_bytes().chunks(64) {
            pem.push_str(&String::from_utf8_lossy(line));
            pem.push('\n');
        }
        pem.push_str("-----END CERTIFICATE-----\n");
    }
    if pem.is_empty() {
        return;
    }
    run(checking, &["--import"], pem.as_bytes());
    // An authority's certificate may have been what others waited for.
    standing::forget();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_directory_is_an_ldap_address() {
        let d = Directory::parse(" ldaps://ldap.example.edu:3269/ou=People,dc=example%2Cdc=edu ")
            .expect("a directory");
        assert_eq!(d.server, "ldaps://ldap.example.edu:3269");
        assert_eq!(d.base, "ou=People,dc=example,dc=edu");
        let d = Directory::parse("LDAP://ldap.example.edu").expect("a directory");
        assert_eq!(
            (d.server.as_str(), d.base.as_str()),
            ("ldap://ldap.example.edu", "")
        );
        let d = Directory::parse("ldap://h/dc=x?userCertificate?sub?(mail=%s)").unwrap();
        assert_eq!(d.base, "dc=x");
        for bad in [
            "",
            "ldap.example.edu",
            "https://example.edu",
            "ldap://",
            "ldap:///dc=x",
            "ldap://user:pw@host/",
            "ldap://a b/",
        ] {
            assert_eq!(Directory::parse(bad), None, "{bad}");
        }
    }

    /// An address cannot add to the search it is looked up with.
    #[test]
    fn an_address_is_only_ever_an_address() {
        assert_eq!(
            filter("a*)(mail=b@x"),
            "(|(mail=a\\2a\\29\\28mail=b@x)(proxyAddresses=smtp:a\\2a\\29\\28mail=b@x))"
        );
    }

    /// Against temp/i847's directory: `LDAP_LIVE=ldap://127.0.0.1:2849/dc=example,dc=org`.
    #[test]
    #[ignore]
    fn live_a_directory_answers() {
        let Ok(address) = std::env::var("LDAP_LIVE") else {
            return;
        };
        let d = Directory::parse(&address).expect("a directory");
        let found = d.search(&["bob@example.org".into()]).expect("an answer");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0][0], 0x30);
        assert!(d.search(&["nobody@example.org".into()]).unwrap().is_empty());
        let nowhere = Directory::parse("ldap://127.0.0.1:9/dc=x").unwrap();
        assert!(nowhere.search(&["bob@example.org".into()]).is_err());
    }
}
