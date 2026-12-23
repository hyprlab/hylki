//! Key management (#133, second slice): what the settings page and the
//! reader's popover need, all of it gpg on the user's own keyring.

use super::v6::{self, Store};
use super::{run, Gpg, Run};
use crate::i18n::i18n;
use crate::mail::passphrase::SecretKey;

/// A key id or fingerprint in readable groups: its key id, four hex digits
/// at a time. A v4 key id is a fingerprint's last sixteen digits, a v6 one
/// (RFC 9580, sixty-four digits) its first sixteen.
pub(crate) fn key_display(id: &str) -> String {
    let hex: String = id
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .collect::<String>()
        .to_ascii_uppercase();
    if hex.len() == 64 {
        return groups_of_four(&hex[..16]);
    }
    let tail: String = hex
        .chars()
        .rev()
        .take(16)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    groups_of_four(&tail)
}

/// Hex digits in groups of four, the way keys are read out.
fn groups_of_four(hex: &str) -> String {
    hex.as_bytes()
        .chunks(4)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

/// A whole fingerprint as Pango markup, in groups of four with the first
/// and the last group in bold: the two ends are what people compare first
/// (#759). With `two_lines`, split in half the way gpg prints one.
pub(crate) fn fingerprint_markup(fpr: &str, two_lines: bool) -> String {
    let groups: Vec<String> = fpr
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .collect::<String>()
        .to_ascii_uppercase()
        .as_bytes()
        .chunks(4)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect();
    let last = groups.len().saturating_sub(1);
    let half = groups.len().div_ceil(2);
    let mut out = String::new();
    for (i, g) in groups.iter().enumerate() {
        if i > 0 {
            out.push(if two_lines && i == half { '\n' } else { ' ' });
        }
        if i == 0 || i == last {
            out.push_str(&format!("<b>{g}</b>"));
        } else {
            out.push_str(g);
        }
    }
    out
}

/// Whether a fingerprint someone pasted is `fpr`: spaces, colons and a
/// leading `0x` do not count, nor does case. `None` while nothing that
/// could be one has been pasted.
pub(crate) fn same_fingerprint(pasted: &str, fpr: &str) -> Option<bool> {
    let pasted = pasted.trim();
    let pasted = pasted
        .strip_prefix("0x")
        .or_else(|| pasted.strip_prefix("0X"))
        .unwrap_or(pasted);
    let digits: String = pasted
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ':')
        .collect();
    if digits.is_empty() {
        return None;
    }
    let want: String = fpr.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    Some(digits.eq_ignore_ascii_case(&want))
}

/// How far the keyring vouches for a key (the validity column of
/// `--with-colons`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyValidity {
    Revoked,
    Expired,
    Unknown,
    Never,
    Marginal,
    Full,
    Ultimate,
}

impl KeyValidity {
    pub(super) fn from_colon(c: &str) -> KeyValidity {
        match c.chars().next() {
            Some('r') => KeyValidity::Revoked,
            Some('e') => KeyValidity::Expired,
            Some('n') => KeyValidity::Never,
            Some('m') => KeyValidity::Marginal,
            Some('f') => KeyValidity::Full,
            Some('u') => KeyValidity::Ultimate,
            _ => KeyValidity::Unknown,
        }
    }

    /// Whether signatures by this key count as trusted.
    pub(crate) fn trusted(self) -> bool {
        matches!(self, KeyValidity::Full | KeyValidity::Ultimate)
    }

    pub(crate) fn label(self) -> String {
        match self {
            KeyValidity::Revoked => i18n("Revoked"),
            KeyValidity::Expired => i18n("Expired"),
            KeyValidity::Unknown => i18n("Not trusted yet"),
            KeyValidity::Never => i18n("Marked as not trusted"),
            KeyValidity::Marginal => i18n("Marginally trusted"),
            KeyValidity::Full => i18n("Trusted"),
            KeyValidity::Ultimate => i18n("Your own key"),
        }
    }
}

/// One key in the keyring.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeyInfo {
    pub(crate) fingerprint: String,
    /// The long key id (the fingerprint's last sixteen digits).
    pub(crate) key_id: String,
    /// User ids, the primary first.
    pub(crate) uids: Vec<String>,
    /// The user ids the keyring vouches for (full or ultimate validity).
    /// Validity is per user id: a key the user signed for one address can
    /// carry another, added later, that nobody checked.
    vouched_uids: Vec<String>,
    /// The user ids nobody has vouched for yet and a local signature would
    /// cover: not the expired ones, and not those marked as never to be trusted.
    unchecked_uids: Vec<String>,
    /// Whether the secret half is in the keyring (one of the user's own).
    pub(super) secret: bool,
    /// Whether Sequoia keeps the key rather than gpg (#759): a key gpg
    /// cannot hold, in the certificate store and, when it is the user's
    /// own, in Sequoia's key store.
    pub(crate) sequoia: bool,
    /// Whether the key (some subkey) can encrypt.
    pub(crate) can_encrypt: bool,
    /// Whether the key can sign.
    pub(crate) can_sign: bool,
    created: i64,
    pub(crate) expires: Option<i64>,
    pub(crate) validity: KeyValidity,
    pub(super) disabled: bool,
    /// The OpenPGP version: 4, or 6 (RFC 9580), 5 for gpg's LibrePGP keys.
    pub(crate) version: u8,
    /// The algorithms of the primary key and of the subkeys still in use,
    /// each once, the primary's first ("Ed25519", "X25519").
    pub(crate) algorithms: Vec<String>,
}

impl KeyInfo {
    /// A key from the certificate store for keys gpg cannot hold (#759),
    /// one of the user's own (`secret`) when Sequoia's key store has its
    /// secret half.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn from_store(
        fingerprint: String,
        key_id: String,
        uids: Vec<String>,
        vouched_uids: Vec<String>,
        unchecked_uids: Vec<String>,
        (can_encrypt, can_sign): (bool, bool),
        secret: bool,
        created: i64,
        expires: Option<i64>,
        validity: KeyValidity,
        (version, algorithms): (u8, Vec<String>),
    ) -> KeyInfo {
        KeyInfo {
            fingerprint,
            key_id,
            uids,
            vouched_uids,
            unchecked_uids,
            secret,
            sequoia: true,
            can_encrypt,
            can_sign,
            created,
            expires,
            validity,
            disabled: false,
            version,
            algorithms,
        }
    }

    /// How far one of its user ids is trusted, for the details dialog.
    pub(super) fn uid_validity(&self, uid: &str) -> KeyValidity {
        match self.validity {
            KeyValidity::Revoked | KeyValidity::Expired => self.validity,
            KeyValidity::Ultimate => KeyValidity::Ultimate,
            _ if self.vouched_uids.iter().any(|u| u == uid) => KeyValidity::Full,
            _ => KeyValidity::Unknown,
        }
    }

    /// "OpenPGP v6 · Ed25519, X25519": what a key is, where the user picks
    /// between keys for one address (#759).
    pub(crate) fn kind_label(&self) -> String {
        let version = crate::i18n::i18n_f(
            "OpenPGP v{version}",
            &[("version", &self.version.to_string())],
        );
        if self.algorithms.is_empty() {
            version
        } else {
            format!("{version} · {}", self.algorithms.join(", "))
        }
    }

    pub(crate) fn primary_uid(&self) -> &str {
        self.uids.first().map(String::as_str).unwrap_or("")
    }

    /// How one of the user's keys is named where they pick one: its first
    /// address and key id, and Sequoia for a key in its key store (#759),
    /// so a gpg key and a v6 key for one address tell apart.
    pub(crate) fn choice_label(&self) -> String {
        let id = key_display(&self.key_id);
        if self.sequoia {
            crate::i18n::i18n_f(
                "{uid} ({id}, Sequoia)",
                &[("uid", self.primary_uid()), ("id", &id)],
            )
        } else {
            format!("{} ({id})", self.primary_uid())
        }
    }

    /// The addresses in the user ids, lowercased.
    pub(crate) fn emails(&self) -> Vec<String> {
        self.uids
            .iter()
            .filter_map(|u| {
                let (_, addr) = crate::config::split_identity(u);
                let addr = addr.trim().to_ascii_lowercase();
                (!addr.is_empty()).then_some(addr)
            })
            .collect()
    }

    pub(super) fn matches_address(&self, addr: &str) -> bool {
        let addr = addr.trim().to_ascii_lowercase();
        self.emails().contains(&addr)
    }

    /// Whether the keyring vouches for this key belonging to `addr`.
    pub(crate) fn vouched_for(&self, addr: &str) -> bool {
        let addr = addr.trim();
        self.vouched_uids.iter().any(|u| {
            crate::config::split_identity(u)
                .1
                .trim()
                .eq_ignore_ascii_case(addr)
        })
    }

    /// Whether the keyring vouches for every address on the key. A trusted
    /// key can gain an address after it was signed, and that address is not
    /// vouched for until the key is signed again.
    pub(crate) fn fully_vouched(&self) -> bool {
        self.validity.trusted() && self.unchecked_uids.is_empty()
    }

    /// What the Trust dialog shows to compare: the fingerprint, and above it
    /// the user ids that trusting would add when the key is trusted already,
    /// since the fingerprint of a key that gained an address has not changed.
    /// Pango markup.
    pub(crate) fn trust_details(&self) -> String {
        let fpr = fingerprint_markup(&self.fingerprint, true);
        if self.validity.trusted() && !self.unchecked_uids.is_empty() {
            let uids: Vec<String> = self
                .unchecked_uids
                .iter()
                .map(|u| gtk::glib::markup_escape_text(u).to_string())
                .collect();
            format!("{}\n\n{fpr}", uids.join("\n"))
        } else {
            fpr
        }
    }

    /// Whether the key can still be used at all.
    pub(crate) fn usable(&self) -> bool {
        !self.disabled
            && !matches!(self.validity, KeyValidity::Revoked | KeyValidity::Expired)
            && self.expires.is_none_or(|e| e > crate::datefmt::now())
    }

    /// Whether every word of `query` is in one of the key's user ids, its
    /// key id or its fingerprint, ignoring case (#432). Key ids are often
    /// written with a `0x` in front, and fingerprints in groups of four,
    /// which split into words that each match.
    pub(crate) fn matches_search(&self, query: &str) -> bool {
        let haystack = format!(
            "{} {} {}",
            self.uids.join(" "),
            self.key_id,
            self.fingerprint
        )
        .to_lowercase();
        query.to_lowercase().split_whitespace().all(|word| {
            let word = word
                .strip_prefix("0x")
                .filter(|w| !w.is_empty())
                .unwrap_or(word);
            haystack.contains(word)
        })
    }

    /// The fingerprint in readable groups of four.
    #[cfg(test)]
    pub(crate) fn fingerprint_display(&self) -> String {
        groups_of_four(&self.fingerprint)
    }
}

/// The keys in the keyring: the user's own (`secret`) or everyone's, those
/// gpg cannot hold (#759) included.
pub(crate) fn list_keys(gpg: &Gpg, secret: bool) -> Vec<KeyInfo> {
    let list = if secret {
        "--list-secret-keys"
    } else {
        "--list-keys"
    };
    let out = run(
        gpg,
        &[
            "--with-colons",
            "--with-fingerprint",
            "--fixed-list-mode",
            list,
        ],
        b"",
        None,
    );
    let mut keys = parse_colons(&String::from_utf8_lossy(&out.stdout), secret);
    // The store's keys after gpg's, so the account's Automatic key stays
    // the gpg one it has always been.
    let stored = Store::of(gpg).map(|s| s.keys()).unwrap_or_default();
    // One of the user's own that gpg has only the public half of is the
    // store's: listed once, as theirs.
    keys.retain(|k| !stored.iter().any(|s| s.fingerprint == k.fingerprint));
    keys.extend(stored.into_iter().filter(|k| !secret || k.secret));
    keys
}

/// Read `--with-colons` output (`doc/DETAILS`): a `pub`/`sec` record opens
/// a key, its `fpr` names it, `uid` records follow, `sub`/`ssb` add
/// capabilities.
pub(super) fn parse_colons(text: &str, secret: bool) -> Vec<KeyInfo> {
    let mut keys: Vec<KeyInfo> = Vec::new();
    let mut expect_fpr = false;
    for line in text.lines() {
        let f: Vec<&str> = line.split(':').collect();
        match f.first().copied() {
            Some("pub") | Some("sec") => {
                let caps = f.get(11).copied().unwrap_or("");
                keys.push(KeyInfo {
                    fingerprint: String::new(),
                    key_id: f.get(4).copied().unwrap_or("").to_string(),
                    uids: Vec::new(),
                    vouched_uids: Vec::new(),
                    unchecked_uids: Vec::new(),
                    secret,
                    sequoia: false,
                    can_encrypt: caps.contains(['e', 'E']),
                    can_sign: caps.contains(['s', 'S']),
                    created: f.get(5).and_then(|v| v.parse().ok()).unwrap_or(0),
                    expires: f
                        .get(6)
                        .and_then(|v| v.parse().ok())
                        .filter(|e: &i64| *e > 0),
                    validity: KeyValidity::from_colon(f.get(1).copied().unwrap_or("")),
                    disabled: caps.contains('D'),
                    version: 4,
                    algorithms: vec![super::details::gpg_algorithm(
                        f.get(3).copied().unwrap_or(""),
                        f.get(2).copied().unwrap_or(""),
                        f.get(16).copied().unwrap_or(""),
                    )]
                    .into_iter()
                    .filter(|a| !a.is_empty())
                    .collect(),
                });
                expect_fpr = true;
            }
            Some("fpr") if expect_fpr => {
                if let Some(k) = keys.last_mut() {
                    k.fingerprint = f.get(9).copied().unwrap_or("").to_string();
                    k.version = super::details::gpg_version(&k.fingerprint);
                }
                expect_fpr = false;
            }
            Some("uid") => {
                if let Some(k) = keys.last_mut() {
                    let uid = f.get(9).copied().unwrap_or("");
                    // gpg writes the uid C-escaped (\x3a for ':').
                    let uid = uid.replace("\\x3a", ":");
                    let valid = f.get(1).copied().unwrap_or("");
                    if !valid.starts_with('r') {
                        if KeyValidity::from_colon(valid).trusted() {
                            k.vouched_uids.push(uid.clone());
                        } else if !valid.starts_with(['e', 'n', 'i']) {
                            k.unchecked_uids.push(uid.clone());
                        }
                        k.uids.push(uid);
                    }
                }
            }
            Some("sub") | Some("ssb") => {
                if let Some(k) = keys.last_mut() {
                    let caps = f.get(11).copied().unwrap_or("");
                    let expired = f.get(1).copied().unwrap_or("").starts_with(['e', 'r']);
                    if !expired {
                        k.can_encrypt |= caps.contains('e');
                        k.can_sign |= caps.contains('s');
                        let algo = super::details::gpg_algorithm(
                            f.get(3).copied().unwrap_or(""),
                            f.get(2).copied().unwrap_or(""),
                            f.get(16).copied().unwrap_or(""),
                        );
                        if !algo.is_empty() && !k.algorithms.contains(&algo) {
                            k.algorithms.push(algo);
                        }
                    }
                }
                expect_fpr = false;
            }
            _ => {}
        }
    }
    keys.retain(|k| !k.fingerprint.is_empty());
    keys
}

/// The user's own usable key for an address, if any.
pub(crate) fn secret_key_for(gpg: &Gpg, addr: &str) -> Option<KeyInfo> {
    list_keys(gpg, true)
        .into_iter()
        .find(|k| k.usable() && k.can_sign && k.matches_address(addr))
}

/// A usable public key that can encrypt to an address, if any: one the
/// keyring vouches for when there is one, so a key planted beside the real
/// one does not win by being listed first.
pub(crate) fn public_key_for(gpg: &Gpg, addr: &str) -> Option<KeyInfo> {
    pick_public_key(list_keys(gpg, false), addr)
}

pub(super) fn pick_public_key(keys: Vec<KeyInfo>, addr: &str) -> Option<KeyInfo> {
    let mut usable = keys
        .into_iter()
        .filter(|k| k.usable() && k.can_encrypt && k.matches_address(addr));
    let first = usable.next()?;
    if first.vouched_for(addr) {
        return Some(first);
    }
    Some(usable.find(|k| k.vouched_for(addr)).unwrap_or(first))
}

/// The accepted keys Send would otherwise ask about, by address. One that is
/// no longer in the keyring, or is trusted by now, has nothing to take back.
pub(crate) fn still_unchecked(
    mut accepted: Vec<crate::config::AcceptedKey>,
    keys: &[KeyInfo],
) -> Vec<crate::config::AcceptedKey> {
    accepted.retain(|a| {
        keys.iter()
            .any(|k| k.fingerprint == a.fingerprint && !k.vouched_for(&a.addr))
    });
    accepted.sort_by(|a, b| a.addr.cmp(&b.addr));
    accepted
}

/// The key with this fingerprint, if the keyring holds it.
pub(crate) fn key_by_fingerprint(gpg: &Gpg, fpr: &str) -> Option<KeyInfo> {
    let fpr = fpr.to_ascii_uppercase();
    list_keys(gpg, false)
        .into_iter()
        .find(|k| k.fingerprint == fpr)
}

/// The key holding `fpr`, which may name a subkey, as a signature's VALIDSIG
/// does. Listed by itself rather than through [`list_keys`], since it runs for
/// every signed message opened.
pub(super) fn signing_key(gpg: &Gpg, fpr: &str) -> Option<KeyInfo> {
    // The store first: what it has is not gpg's to answer for, and a v6
    // fingerprint is sixty-four digits, which gpg has never heard of.
    let from_store = Store::of(gpg).and_then(|s| s.key(fpr));
    if from_store.is_some() || fpr.len() == 64 {
        return from_store;
    }
    let out = run(
        gpg,
        &[
            "--with-colons",
            "--with-fingerprint",
            "--fixed-list-mode",
            "--list-keys",
            "--",
            fpr,
        ],
        b"",
        None,
    );
    parse_colons(&String::from_utf8_lossy(&out.stdout), false)
        .into_iter()
        .next()
}

/// What an import did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ImportSummary {
    pub(crate) imported: u32,
    pub(super) unchanged: u32,
    /// The fingerprints the import touched.
    pub(crate) fingerprints: Vec<String>,
}

impl ImportSummary {
    /// Count another import into this one.
    fn add(&mut self, other: ImportSummary) {
        self.imported += other.imported;
        self.unchanged += other.unchanged;
        self.fingerprints.extend(other.fingerprints);
    }
}

pub(super) fn import_summary(out: &Run) -> ImportSummary {
    let mut s = ImportSummary::default();
    for line in &out.status_lines {
        // IMPORT_OK <reason> <fingerprint>: reason 0 = unchanged, else new
        // or updated.
        if let Some(rest) = line.strip_prefix("IMPORT_OK ") {
            let mut it = rest.split(' ');
            let reason: u32 = it.next().and_then(|r| r.parse().ok()).unwrap_or(0);
            if let Some(fpr) = it.next() {
                s.fingerprints.push(fpr.to_string());
            }
            if reason == 0 {
                s.unchanged += 1;
            } else {
                s.imported += 1;
            }
        }
    }
    s
}

/// Import keys (armoured or binary) into the keyring.
pub(crate) fn import_keys(gpg: &Gpg, bytes: &[u8]) -> Result<ImportSummary, String> {
    let out = import_run(gpg, bytes, None);
    let s = import_summary(&out);
    if s.fingerprints.is_empty() {
        return Err(import_failure(&out.said)
            .or(out.detail)
            .unwrap_or_else(|| i18n("No key was found in that file.")));
    }
    Ok(s)
}

/// Why gpg imported nothing: the first thing it said that is not a note
/// or a count. What follows the cause only repeats it ("import from
/// '[stdin]' failed: No public key" after "no writable keyring found").
pub(super) fn import_failure(said: &[String]) -> Option<String> {
    said.iter()
        .find(|l| {
            !super::is_tally(l)
                && !l.ends_with(" created")
                && !l.starts_with("WARNING")
                && !l.starts_with("Note")
        })
        .cloned()
}

/// An import as gpg reports it: keys gpg can hold go to gpg, the others
/// (#759) to the certificate store beside it, each reported in an
/// `IMPORT_OK` line of the kind gpg writes. With `only_addr`, a key keeps
/// only its self-signatures and the user ids for that address, as gpg's
/// `import-clean` and `keep-uid` filter leave one.
pub(super) fn import_run(gpg: &Gpg, keydata: &[u8], only_addr: Option<&str>) -> Run {
    let split = v6::split(keydata);
    let mut out = match &split.gpg {
        Some(bytes) => match only_addr {
            Some(addr) => {
                let filter = format!("keep-uid=mbox = {}", addr.trim().to_ascii_lowercase());
                run(
                    gpg,
                    &[
                        "--import-options",
                        "import-clean",
                        "--import-filter",
                        &filter,
                        "--import",
                    ],
                    bytes,
                    None,
                )
            }
            None => run(gpg, &["--import"], bytes, None),
        },
        None => Run::default(),
    };
    v6::keyring_changed(gpg);
    if split.sequoia.is_empty() {
        return out;
    }
    let Some(store) = Store::of(gpg) else {
        return out;
    };
    for cert in split.sequoia {
        let cert = match only_addr {
            Some(addr) => match v6::clean(cert, addr) {
                Some(c) => c,
                None => continue,
            },
            None => cert,
        };
        // The user's own key moving in from elsewhere: its secret half goes
        // to Sequoia's key store, the rest beside the others. A found key
        // (`only_addr`) has been cut down to its public half already.
        if cert.is_tsk() {
            if let Err(e) = v6::import_secret(gpg, cert.clone()) {
                out.detail = Some(e);
                continue;
            }
        }
        match store.insert(cert) {
            Ok((fpr, changed)) => out
                .status_lines
                .push(format!("IMPORT_OK {} {fpr}", u8::from(changed))),
            Err(e) => out.detail = Some(e),
        }
    }
    out
}

/// A key's public half, armoured, for sending to someone.
pub(crate) fn export_public(gpg: &Gpg, fpr: &str) -> Result<Vec<u8>, String> {
    if let Some(cert) = Store::of(gpg).and_then(|s| s.find(fpr)) {
        return v6::armored(&cert);
    }
    let out = run(gpg, &["--armor", "--export", fpr], b"", None);
    if out.stdout.is_empty() {
        return Err(out.detail.unwrap_or_else(|| i18n("Nothing to export.")));
    }
    Ok(out.stdout)
}

/// Make a new key pair for an identity: a signing primary with an
/// encryption subkey (`default default`, the pair the terminal command's
/// bare `rsa4096` does NOT give), protected by `passphrase` (empty = none).
/// The passphrase goes down a pipe, never a command line.
pub(crate) fn generate_key(
    gpg: &Gpg,
    name: &str,
    email: &str,
    expire: &str,
    passphrase: &str,
) -> Result<String, String> {
    let uid = if name.trim().is_empty() {
        email.trim().to_string()
    } else {
        format!("{} <{}>", name.trim(), email.trim())
    };
    let out = run(
        gpg,
        &[
            "--pinentry-mode",
            "loopback",
            "--passphrase-fd",
            "0",
            "--quick-gen-key",
            &uid,
            "default",
            "default",
            expire,
        ],
        format!("{passphrase}\n").as_bytes(),
        None,
    );
    v6::keyring_changed(gpg);
    for line in &out.status_lines {
        if let Some(rest) = line.strip_prefix("KEY_CREATED ") {
            if let Some(fpr) = rest.split(' ').nth(1) {
                return Ok(fpr.to_string());
            }
        }
    }
    Err(out
        .detail
        .unwrap_or_else(|| i18n("gpg did not create the key.")))
}

/// Look a key up by address (WKD, then the keyservers), and by key id
/// when the message named one, importing what is found. gpg asks first, as
/// it is set up; what it cannot find is asked of WKD and keys.openpgp.org
/// by [`super::discovery::fetch_elsewhere`] (#690).
pub(crate) fn fetch_key(
    gpg: &Gpg,
    addr: &str,
    key_id: Option<&str>,
) -> Result<ImportSummary, String> {
    let mut total = ImportSummary::default();
    let mut detail = None;
    if !addr.trim().is_empty() {
        let out = run(
            gpg,
            &[
                "--auto-key-locate",
                "clear,wkd,keyserver",
                "--locate-external-keys",
                addr.trim(),
            ],
            b"",
            None,
        );
        total.add(import_summary(&out));
        detail = out.detail;
        v6::keyring_changed(gpg);
    }
    if total.fingerprints.is_empty() {
        if let Some(id) = key_id.filter(|k| !k.is_empty()) {
            let out = run(gpg, &["--recv-keys", id], b"", None);
            v6::keyring_changed(gpg);
            total.add(import_summary(&out));
            if out.detail.is_some() {
                detail = out.detail;
            }
        }
    }
    if total.fingerprints.is_empty() {
        let https = super::discovery::Https;
        return super::discovery::fetch_elsewhere(&https, gpg, addr, key_id)
            .ok_or_else(|| detail.unwrap_or_else(|| i18n("No key was found for that address.")));
    }
    Ok(total)
}

/// Vouch for a key: a local (non-exportable) signature with one of the
/// user's own keys, which is what makes gpg call it trusted.
///
/// gpg only counts a signature from a key it trusts ultimately, which it gives
/// a key it generates but not one imported from another computer, so signing
/// with an imported key would change nothing. Signing with it is the user
/// saying it is theirs, so it gets that trust first.
pub(crate) fn trust_key(gpg: &Gpg, fpr: &str, signer: Option<&str>) -> Result<(), String> {
    // gpg cannot sign a key it cannot hold (#759); Hylki notes the check.
    if let Some(store) = Store::of(gpg).filter(|s| s.holds(fpr)) {
        return store.check(fpr);
    }
    // gpg signs with a key of its own only.
    let own = list_keys(gpg, true).into_iter().find(|k| {
        !k.sequoia
            && k.usable()
            && k.can_sign
            && signer.is_none_or(|s| k.fingerprint.eq_ignore_ascii_case(s))
    });
    if let Some(own) = own.as_ref().filter(|k| k.validity != KeyValidity::Ultimate) {
        let line = format!("{}:6:\n", own.fingerprint);
        run(gpg, &["--import-ownertrust"], line.as_bytes(), None);
    }
    let mut args = vec!["--yes"];
    if let Some(s) = own.as_ref().map(|k| k.fingerprint.as_str()).or(signer) {
        args.extend(["--local-user", s]);
    }
    args.extend(["--quick-lsign-key", fpr]);
    let out = run(gpg, &args, b"", None);
    // gpg says nothing on success; a failure has a line.
    let failed = out.status_lines.iter().any(|l| {
        l.starts_with("FAILURE") || l.starts_with("INV_SGNR") || l.starts_with("NO_SECKEY")
    });
    if failed {
        return Err(out
            .detail
            .unwrap_or_else(|| i18n("gpg could not sign the key.")));
    }
    Ok(())
}

/// Remove a key from the keyring; the secret half too when it is the
/// user's own.
pub(crate) fn delete_key(gpg: &Gpg, fpr: &str, secret: bool) -> Result<(), String> {
    if let Some(store) = Store::of(gpg).filter(|s| s.holds(fpr)) {
        if secret {
            v6::delete_secret(gpg, fpr)?;
        }
        return store.remove(fpr);
    }
    let cmd = if secret {
        "--delete-secret-and-public-key"
    } else {
        "--delete-keys"
    };
    let out = run(gpg, &["--yes", cmd, fpr], b"", None);
    v6::keyring_changed(gpg);
    if key_by_fingerprint(gpg, fpr).is_some() {
        return Err(out
            .detail
            .unwrap_or_else(|| i18n("gpg could not delete the key.")));
    }
    Ok(())
}

/// One of the user's own keys by fingerprint, if usable for signing.
pub(crate) fn secret_key_by_fingerprint(gpg: &Gpg, fpr: &str) -> Option<KeyInfo> {
    list_keys(gpg, true)
        .into_iter()
        .find(|k| k.fingerprint.eq_ignore_ascii_case(fpr) && k.usable() && k.can_sign)
}

/// The user's own key that `id` (a key id or a fingerprint) is of, or is a
/// subkey of, as the passphrase window names it.
pub(super) fn secret_key(gpg: &Gpg, id: &str) -> Option<SecretKey> {
    let args = [
        "--with-colons",
        "--with-fingerprint",
        "--fixed-list-mode",
        "--list-secret-keys",
        id,
    ];
    let out = run(gpg, &args, b"", None);
    let text = String::from_utf8_lossy(&out.stdout);
    let key = parse_colons(&text, true).into_iter().next()?;
    Some(SecretKey {
        name: key.primary_uid().to_string(),
        issuer: None,
        on_card: text.lines().any(on_card),
        fingerprint: key.fingerprint,
    })
}

/// Whether a `sec` or `ssb` record has a card's serial number, where a key
/// on this computer has "+" and a missing one "#" (doc/DETAILS, field 15).
fn on_card(record: &str) -> bool {
    let mut f = record.split(':');
    matches!(f.next(), Some("sec" | "ssb")) && f.nth(13).is_some_and(|serial| serial.len() > 1)
}

#[cfg(test)]
mod fingerprint_tests {
    use super::{fingerprint_markup, same_fingerprint};

    const V4: &str = "79277AB4A01A00F9574FD84E7949BE459D0D7AF2";

    #[test]
    fn markup_bolds_the_ends() {
        assert_eq!(
            fingerprint_markup(V4, false),
            "<b>7927</b> 7AB4 A01A 00F9 574F D84E 7949 BE45 9D0D <b>7AF2</b>"
        );
        assert_eq!(
            fingerprint_markup(V4, true),
            "<b>7927</b> 7AB4 A01A 00F9 574F\nD84E 7949 BE45 9D0D <b>7AF2</b>"
        );
        let v6 = "AB".repeat(32);
        let two = fingerprint_markup(&v6, true);
        assert_eq!(two.lines().count(), 2);
        assert_eq!(two.matches("<b>").count(), 2);
    }

    #[test]
    fn pasted_fingerprints_compare_loosely() {
        assert_eq!(same_fingerprint("", V4), None);
        assert_eq!(same_fingerprint("   ", V4), None);
        assert_eq!(
            same_fingerprint("7927 7AB4 A01A 00F9 574F  D84E 7949 BE45 9D0D 7AF2", V4),
            Some(true)
        );
        assert_eq!(same_fingerprint(&format!("0x{}", V4.to_lowercase()), V4), Some(true));
        assert_eq!(
            same_fingerprint("79:27:7A:B4:A0:1A:00:F9:57:4F:D8:4E:79:49:BE:45:9D:0D:7A:F2", V4),
            Some(true)
        );
        // One digit off, or only the key id: not the key.
        assert_eq!(same_fingerprint(&V4.replace("7AF2", "7AF3"), V4), Some(false));
        assert_eq!(same_fingerprint("7949BE459D0D7AF2", V4), Some(false));
    }
}
