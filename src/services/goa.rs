//! GNOME Online Accounts (GOA) integration.
//!
//! Reads mail-capable accounts configured in GNOME Settings → Online Accounts via
//! the `org.gnome.OnlineAccounts` D-Bus service (session bus), so the user can
//! enable them in Hylki without re-entering server settings. Password-based
//! providers (generic IMAP/SMTP) have their password retrieved from GOA and stored
//! in Hylki's keyring on import; OAuth2 providers (Gmail, Microsoft) authenticate
//! with a GOA-issued access token (XOAUTH2) fetched fresh at connect time.

use std::collections::{HashMap, HashSet};

use zbus::zvariant::{OwnedObjectPath, OwnedValue};

use crate::config::{AccountConfig, Protocol};

const GOA_DEST: &str = "org.gnome.OnlineAccounts";
const GOA_PATH: &str = "/org/gnome/OnlineAccounts";
const IFACE_ACCOUNT: &str = "org.gnome.OnlineAccounts.Account";
const IFACE_MAIL: &str = "org.gnome.OnlineAccounts.Mail";
const IFACE_CONTACTS: &str = "org.gnome.OnlineAccounts.Contacts";
const IFACE_PASSWORD: &str = "org.gnome.OnlineAccounts.PasswordBased";
const IFACE_OAUTH2: &str = "org.gnome.OnlineAccounts.OAuth2Based";

/// A mail account discovered in GNOME Online Accounts.
#[derive(Debug, Clone)]
pub(crate) struct GoaMailAccount {
    /// GOA account id (e.g. "account_1699…").
    pub(crate) id: String,
    pub(crate) email: String,
    pub(crate) name: String,
    pub(crate) provider: String,
    pub(crate) imap_host: String,
    pub(crate) imap_port: u16,
    pub(crate) imap_user: String,
    pub(crate) smtp_host: String,
    pub(crate) smtp_port: u16,
    pub(crate) smtp_user: String,
    pub(crate) smtp_separate: bool,
    /// Whether GOA can hand us a password (generic IMAP).
    pub(crate) password_based: bool,
    /// Whether the provider uses OAuth2 — imported accounts authenticate with a
    /// GOA-issued token (XOAUTH2) fetched fresh at connect time.
    pub(crate) oauth2: bool,
    /// GOA's `ProviderType` ("google", "ms_graph", "imap_smtp", …). The
    /// Microsoft 365 (`ms_graph`) provider serves no IMAP — its token is scoped
    /// to the Graph API only, so mail runs over Graph (issue #36).
    pub(crate) provider_type: String,
    /// The TLS modes and certificate choices GOA holds for the servers.
    pub(crate) security: crate::config::ServerSecurity,
}

impl GoaMailAccount {
    /// Whether Hylki can reach this account's mail: over IMAP, or over Graph
    /// for Microsoft 365. An Exchange (EWS) account fills in the address
    /// and nothing else, and an import of it would only fail to connect (#316).
    pub(crate) fn can_connect(&self) -> bool {
        !self.imap_host.is_empty() || (self.oauth2 && self.provider_type == "ms_graph")
    }

    /// Turn a discovered GOA account into a Hylki [`AccountConfig`]. Pass the
    /// password for password-based providers, or `oauth = true` for OAuth ones
    /// (the token is fetched from GOA at connect time).
    pub(crate) fn to_config(&self, password: String, oauth: bool) -> AccountConfig {
        AccountConfig {
            folder_roles: Default::default(),
            hidden_folders: Vec::new(),
            folders_seeded: false,
            sent_copy_path: None,
            server_saves_sent: false,
            reply_copies: Default::default(),
            empty_junk_days: 0,
            empty_trash_days: 0,
            clean_lists_days: 0,
            offline_mail: Default::default(),
            offline_content: None,
            offline_attachments: false,
            search_documents: false,
            copy_to_local: false,
            pgp_key: None,
            in_unified: true,
            folder_sort: None,
            sign_by_default: false,
            smime_sign: false,
            smime_encrypt_when_possible: false,
            smime_directory: String::new(),
            plain_subject: false,
            autocrypt: false,
            autocrypt_mutual: false,
            encrypt_with_keys: false,
            graph_directory: false,
            graph_directory_only: false,
            graph_label_names: false,
            shared_mailbox: false,
            name: if self.name.trim().is_empty() {
                self.email.clone()
            } else {
                self.name.clone()
            },
            email: self.email.clone(),
            // Microsoft 365 (`ms_graph`) has no IMAP — mail goes over the Graph
            // API with the GOA token (issue #36).
            protocol: if self.provider_type == "ms_graph" {
                Protocol::Graph
            } else {
                Protocol::Imap
            },
            imap_host: self.imap_host.clone(),
            imap_port: self.imap_port,
            smtp_host: self.smtp_host.clone(),
            smtp_port: self.smtp_port,
            username: if self.imap_user.is_empty() {
                self.email.clone()
            } else {
                self.imap_user.clone()
            },
            password,
            smtp_separate: self.smtp_separate,
            jmap_token: false,
            jmap_generic: false,
            tls_accept_hostname_mismatch: false,
            security: Some(self.security.clone()),
            smtp_username: self.smtp_user.clone(),
            smtp_password: String::new(),
            color: None,
            emoji: None,
            avatar: None,
            gravatar: false,
            signature: None,
            signature_html: false,
            signatures: Vec::new(),
            default_signature: None,
            label: None,
            aliases: Vec::new(),
            enabled: true,
            goa_id: Some(self.id.clone()),
            goa_mail_disabled: false,
            goa_enabled_before_mail_disabled: true,
            oauth,
            oauth_settings: None,
            oauth_refresh: String::new(),
            push: None,
        }
    }
}

impl GoaMailAccount {
    /// Bring an imported account's servers in line with GOA's: what is
    /// changed in GNOME Settings reaches Hylki, and an import from before
    /// GOA's security settings were read picks them up (#254). Returns
    /// whether anything changed. The protocol stays as it is: a Microsoft
    /// 365 account runs over Graph whatever GOA lists.
    pub(crate) fn apply_servers(&self, account: &mut AccountConfig) -> bool {
        let fresh = self.to_config(String::new(), account.oauth);
        let before = (
            account.imap_host.clone(),
            account.imap_port,
            account.smtp_host.clone(),
            account.smtp_port,
            account.username.clone(),
            account.smtp_separate,
            account.smtp_username.clone(),
            account.security.clone(),
        );
        account.imap_host = fresh.imap_host;
        account.imap_port = fresh.imap_port;
        account.smtp_host = fresh.smtp_host;
        account.smtp_port = fresh.smtp_port;
        account.username = fresh.username;
        account.smtp_separate = fresh.smtp_separate;
        account.smtp_username = fresh.smtp_username;
        account.security = fresh.security;
        before
            != (
                account.imap_host.clone(),
                account.imap_port,
                account.smtp_host.clone(),
                account.smtp_port,
                account.username.clone(),
                account.smtp_separate,
                account.smtp_username.clone(),
                account.security.clone(),
            )
    }
}

fn get_str(map: &HashMap<String, OwnedValue>, key: &str) -> String {
    map.get(key)
        .and_then(|v| <&str>::try_from(v).ok())
        .unwrap_or_default()
        .to_string()
}

fn get_bool(map: &HashMap<String, OwnedValue>, key: &str) -> bool {
    map.get(key)
        .and_then(|v| bool::try_from(v).ok())
        .unwrap_or(false)
}

/// Split a GOA `ImapHost`/`SmtpHost` value into host and port. GOA stores a
/// custom port inside the host string ("mail.example.com:1143", or
/// "[2001:db8::1]:1993" for IPv6); with no port present, `default_port` applies.
fn host_and_port(value: String, default_port: u16) -> (String, u16) {
    if let Some(rest) = value.strip_prefix('[') {
        if let Some((host, suffix)) = rest.split_once(']') {
            let port = suffix
                .strip_prefix(':')
                .and_then(|p| p.parse().ok())
                .unwrap_or(default_port);
            return (host.to_string(), port);
        }
    }
    // A single colon separates host from port; more than one means a bare IPv6
    // address with no port at all.
    if value.matches(':').count() == 1 {
        if let Some((host, port)) = value.rsplit_once(':') {
            return (host.to_string(), port.parse().unwrap_or(default_port));
        }
    }
    (value, default_port)
}

type ManagedObjects = HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>;

/// List mail-capable GNOME Online Accounts. Returns an empty list if GOA isn't
/// running or has no mail accounts — never errors into the UI.
pub(crate) fn list_mail_accounts() -> Vec<GoaMailAccount> {
    match try_list() {
        Ok(v) => v,
        Err(e) => {
            tracing::debug!("GOA discovery skipped: {e}");
            Vec::new()
        }
    }
}

fn try_list() -> Result<Vec<GoaMailAccount>, String> {
    let conn = zbus::blocking::Connection::session().map_err(|e| e.to_string())?;
    let reply = conn
        .call_method(
            Some(GOA_DEST),
            GOA_PATH,
            Some("org.freedesktop.DBus.ObjectManager"),
            "GetManagedObjects",
            &(),
        )
        .map_err(|e| e.to_string())?;
    let (objects,): (ManagedObjects,) = reply.body().deserialize().map_err(|e| e.to_string())?;

    Ok(objects.values().filter_map(mail_account).collect())
}

/// The mail account one GOA object describes, if it is one and its Mail
/// service is on.
fn mail_account(ifaces: &HashMap<String, HashMap<String, OwnedValue>>) -> Option<GoaMailAccount> {
    let (Some(account), Some(mail)) = (ifaces.get(IFACE_ACCOUNT), ifaces.get(IFACE_MAIL)) else {
        return None;
    };
    // Skip accounts whose Mail service is turned off in GNOME Settings.
    if get_bool(account, "MailDisabled") {
        return None;
    }
    // `UseSsl` is TLS from the first byte, `UseTls` a STARTTLS upgrade. GOA
    // never lets a mail account go unencrypted: with neither set, its own
    // sign-in check opens with TLS, and so does Hylki.
    let imap_ssl = get_bool(mail, "ImapUseSsl");
    let imap_starttls = !imap_ssl && get_bool(mail, "ImapUseTls");
    let smtp_ssl = get_bool(mail, "SmtpUseSsl");
    let smtp_starttls = !smtp_ssl && get_bool(mail, "SmtpUseTls");
    let email = {
        let e = get_str(mail, "EmailAddress");
        if e.is_empty() {
            get_str(account, "PresentationIdentity")
        } else {
            e
        }
    };
    if email.is_empty() {
        return None;
    }
    let imap_user = get_str(mail, "ImapUserName");
    let smtp_user = get_str(mail, "SmtpUserName");
    // The host strings may carry a custom port ("host:1143"); without one,
    // the conventional port for the advertised transport applies (143 for
    // STARTTLS IMAP, else 993; 587 for STARTTLS SMTP, else 465).
    let (imap_host, imap_port) = host_and_port(
        get_str(mail, "ImapHost"),
        if imap_starttls { 143 } else { 993 },
    );
    let (smtp_host, smtp_port) = host_and_port(
        get_str(mail, "SmtpHost"),
        if smtp_starttls { 587 } else { 465 },
    );
    let oauth2 = ifaces.contains_key(IFACE_OAUTH2);
    Some(GoaMailAccount {
        id: get_str(account, "Id"),
        email,
        name: {
            let n = get_str(mail, "Name");
            if n.is_empty() {
                get_str(account, "PresentationIdentity")
            } else {
                n
            }
        },
        provider: get_str(account, "ProviderName"),
        imap_host,
        imap_port,
        imap_user: imap_user.clone(),
        smtp_host,
        smtp_port,
        smtp_user: smtp_user.clone(),
        smtp_separate: !smtp_user.is_empty() && smtp_user != imap_user,
        password_based: ifaces.contains_key(IFACE_PASSWORD),
        oauth2,
        provider_type: get_str(account, "ProviderType"),
        security: crate::config::ServerSecurity {
            imap_starttls,
            smtp_starttls,
            imap_accept_invalid_certs: get_bool(mail, "ImapAcceptSslErrors"),
            smtp_accept_invalid_certs: get_bool(mail, "SmtpAcceptSslErrors"),
            // An OAuth provider always signs in with its token.
            smtp_no_auth: !oauth2
                && mail.contains_key("SmtpUseAuth")
                && !get_bool(mail, "SmtpUseAuth"),
        },
    })
}

/// A GNOME Online Accounts account whose token can reach the provider's
/// file storage: Microsoft 365 (OneDrive). Google is left out on purpose:
/// GOA's Google token carries no Drive scope on every system (Fedora
/// builds the Files feature out), so Drive is not offered.
#[derive(Debug, Clone)]
pub(crate) struct GoaFilesAccount {
    pub(crate) id: String,
    /// The account's e-mail, or its presentation identity.
    pub(crate) email: String,
    /// GOA's `ProviderType`: "ms_graph".
    pub(crate) provider_type: String,
    /// Whether the account's Files service is switched on in GNOME
    /// Settings; off means the user did not mean files to be reachable.
    pub(crate) files_enabled: bool,
}

/// List the GOA accounts that can serve cloud attachments (#144): every
/// OAuth2 Microsoft 365 account, Files switch or not. Empty when GOA is
/// not around. Blocking.
pub(crate) fn list_files_accounts() -> Vec<GoaFilesAccount> {
    let list = || -> Result<Vec<GoaFilesAccount>, String> {
        let conn = zbus::blocking::Connection::session().map_err(|e| e.to_string())?;
        let reply = conn
            .call_method(
                Some(GOA_DEST),
                GOA_PATH,
                Some("org.freedesktop.DBus.ObjectManager"),
                "GetManagedObjects",
                &(),
            )
            .map_err(|e| e.to_string())?;
        let (objects,): (ManagedObjects,) =
            reply.body().deserialize().map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for ifaces in objects.values() {
            let Some(account) = ifaces.get(IFACE_ACCOUNT) else {
                continue;
            };
            if !ifaces.contains_key(IFACE_OAUTH2) {
                continue;
            }
            let provider_type = get_str(account, "ProviderType");
            if provider_type != "ms_graph" {
                continue;
            }
            let email = {
                let e = ifaces
                    .get(IFACE_MAIL)
                    .map(|m| get_str(m, "EmailAddress"))
                    .unwrap_or_default();
                if e.is_empty() {
                    get_str(account, "PresentationIdentity")
                } else {
                    e
                }
            };
            out.push(GoaFilesAccount {
                id: get_str(account, "Id"),
                email,
                provider_type,
                files_enabled: !get_bool(account, "FilesDisabled"),
            });
        }
        out.sort_by(|a, b| a.email.cmp(&b.email));
        Ok(out)
    };
    match list() {
        Ok(v) => v,
        Err(e) => {
            tracing::debug!("GOA files discovery skipped: {e}");
            Vec::new()
        }
    }
}

/// A GNOME Online Account, as the Contacts settings name it.
#[derive(Debug, Clone)]
pub(crate) struct GoaContactsAccount {
    /// GOA's `ProviderType`: "google", "ms_graph", "owncloud" (Nextcloud),
    /// "webdav"...
    pub(crate) provider_type: String,
    /// GOA's own name for the provider ("Google", "Nextcloud").
    pub(crate) provider_name: String,
    /// The account as GOA shows it: its address or user name.
    pub(crate) identity: String,
    /// Contacts is switched off for the account in GNOME Settings.
    pub(crate) contacts_disabled: bool,
}

/// Every GNOME Online Account by its ID, for the Contacts settings to name
/// the address books EDS keeps for them (#408). Empty when GOA is not
/// around. Blocking.
pub(crate) fn contacts_accounts() -> HashMap<String, GoaContactsAccount> {
    let list = || -> Result<HashMap<String, GoaContactsAccount>, String> {
        let conn = zbus::blocking::Connection::session().map_err(|e| e.to_string())?;
        let reply = conn
            .call_method(
                Some(GOA_DEST),
                GOA_PATH,
                Some("org.freedesktop.DBus.ObjectManager"),
                "GetManagedObjects",
                &(),
            )
            .map_err(|e| e.to_string())?;
        let (objects,): (ManagedObjects,) =
            reply.body().deserialize().map_err(|e| e.to_string())?;
        let mut out = HashMap::new();
        for ifaces in objects.values() {
            let Some(account) = ifaces.get(IFACE_ACCOUNT) else {
                continue;
            };
            out.insert(
                get_str(account, "Id"),
                GoaContactsAccount {
                    provider_type: get_str(account, "ProviderType"),
                    provider_name: get_str(account, "ProviderName"),
                    identity: get_str(account, "PresentationIdentity"),
                    contacts_disabled: get_bool(account, "ContactsDisabled"),
                },
            );
        }
        Ok(out)
    };
    list().unwrap_or_else(|e| {
        tracing::debug!("GOA accounts unavailable: {e}");
        HashMap::new()
    })
}

/// A GNOME Online Account that has an address book, for Hylki to sync itself
/// where Evolution Data Server does not (#882).
#[derive(Debug, Clone)]
pub(crate) struct GoaBooksAccount {
    pub(crate) id: String,
    /// GOA's `ProviderType`, as in [`GoaContactsAccount`].
    pub(crate) provider_type: String,
    /// The account as GOA shows it.
    pub(crate) identity: String,
    /// The user name GOA signs in with.
    pub(crate) user: String,
    /// Where its CardDAV server is; empty for Microsoft 365, which has none,
    /// and for an account whose Contacts are switched off.
    pub(crate) uri: String,
    /// The user accepted the server's certificate as it is.
    pub(crate) any_certificate: bool,
    /// Contacts is switched off for the account in GNOME Settings.
    pub(crate) disabled: bool,
}

/// The GNOME Online Accounts that have an address book. An error means they
/// are not known, not that there are none. Blocking.
pub(crate) fn books_accounts() -> Result<Vec<GoaBooksAccount>, String> {
    let conn = zbus::blocking::Connection::session().map_err(|e| e.to_string())?;
    let reply = conn
        .call_method(
            Some(GOA_DEST),
            GOA_PATH,
            Some("org.freedesktop.DBus.ObjectManager"),
            "GetManagedObjects",
            &(),
        )
        .map_err(|e| e.to_string())?;
    let (objects,): (ManagedObjects,) = reply.body().deserialize().map_err(|e| e.to_string())?;
    Ok(objects.values().filter_map(books_account).collect())
}

fn books_account(ifaces: &HashMap<String, HashMap<String, OwnedValue>>) -> Option<GoaBooksAccount> {
    let account = ifaces.get(IFACE_ACCOUNT)?;
    let contacts = ifaces.get(IFACE_CONTACTS);
    let provider_type = get_str(account, "ProviderType");
    let disabled = get_bool(account, "ContactsDisabled");
    // GOA takes the Contacts interface off an account switched off, and
    // gives a Microsoft 365 one none though its token reaches them.
    let has_books = contacts.is_some()
        || (provider_type == "ms_graph" && ifaces.contains_key(IFACE_OAUTH2))
        || disabled;
    let id = get_str(account, "Id");
    if !has_books || id.is_empty() {
        return None;
    }
    Some(GoaBooksAccount {
        id,
        provider_type,
        identity: get_str(account, "PresentationIdentity"),
        user: get_str(account, "Identity"),
        uri: contacts.map(|c| get_str(c, "Uri")).unwrap_or_default(),
        any_certificate: contacts.is_some_and(|c| get_bool(c, "AcceptSslErrors")),
        disabled,
    })
}

/// The password GOA keeps for an account that is not a mail one (Nextcloud,
/// WebDAV). Blocking.
pub(crate) fn account_password(goa_id: &str) -> Option<String> {
    let conn = zbus::blocking::Connection::session().ok()?;
    let path = format!("/org/gnome/OnlineAccounts/Accounts/{goa_id}");
    let read = || {
        ["password", "", goa_id]
            .iter()
            .find_map(|id| password_by_id(&conn, &path, id))
    };
    read().or_else(|| {
        ensure_credentials(&conn, &path);
        read()
    })
}

/// What currently exists in GNOME Online Accounts, as far as reconciliation
/// cares: which account objects are present at all, and which of them have their
/// Mail service switched off in GNOME Settings.
#[derive(Debug, Clone)]
pub(crate) struct GoaLiveState {
    /// Ids of every GOA account object, mail-capable or not — so merely
    /// disabling Mail doesn't count as removal.
    pub(crate) account_ids: HashSet<String>,
    /// Ids whose Mail service is explicitly disabled in GNOME Settings.
    pub(crate) disabled_mail_ids: HashSet<String>,
    /// The mail accounts, by id, with their current server settings.
    pub(crate) mail: HashMap<String, GoaMailAccount>,
}

/// Snapshot the live GOA account state in one `GetManagedObjects` call. Returns
/// `None` when GOA / the session bus can't be reached — callers MUST treat that
/// as "unknown", not "no accounts", or they'd wrongly prune every imported GOA
/// account whenever GOA is momentarily unavailable. Blocking.
pub(crate) fn live_state() -> Option<GoaLiveState> {
    let conn = zbus::blocking::Connection::session().ok()?;
    let reply = conn
        .call_method(
            Some(GOA_DEST),
            GOA_PATH,
            Some("org.freedesktop.DBus.ObjectManager"),
            "GetManagedObjects",
            &(),
        )
        .ok()?;
    let (objects,): (ManagedObjects,) = reply.body().deserialize().ok()?;
    let mut state = GoaLiveState {
        account_ids: HashSet::new(),
        disabled_mail_ids: HashSet::new(),
        mail: objects
            .values()
            .filter_map(mail_account)
            .map(|m| (m.id.clone(), m))
            .collect(),
    };
    for account in objects
        .values()
        .filter_map(|ifaces| ifaces.get(IFACE_ACCOUNT))
    {
        let id = get_str(account, "Id");
        if id.is_empty() {
            continue;
        }
        if get_bool(account, "MailDisabled") {
            state.disabled_mail_ids.insert(id.clone());
        }
        state.account_ids.insert(id);
    }
    Some(state)
}

/// [`live_state`], given up on after `timeout`, for the main thread at
/// startup. A zbus call has no timeout of its own, and a GOA daemon that
/// never answers then held the window from ever appearing (#691). Giving
/// up is the same "unknown" as an unreachable GOA; the call goes on in a
/// thread of its own and its late answer is dropped.
pub(crate) fn live_state_within(timeout: std::time::Duration) -> Option<GoaLiveState> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("hylki-goa-state".into())
        .spawn(move || {
            let _ = tx.send(live_state());
        })
        .ok()?;
    match rx.recv_timeout(timeout) {
        Ok(state) => state,
        Err(_) => {
            tracing::warn!(
                "GNOME Online Accounts did not answer within {} s; its accounts are left as they are",
                timeout.as_secs()
            );
            None
        }
    }
}

/// Watch GNOME Online Accounts for changes — accounts added and removed, and
/// property edits (e.g. the Mail service being switched on or off) — and hand `on_change`
/// a fresh [`GoaLiveState`] for each. Signals arrive in bursts for a single
/// Settings edit, so they are coalesced for 300 ms and snapshotted once, on a
/// dedicated thread — never the GTK main thread. Silently no-ops if GOA or the
/// session bus is unavailable.
pub(crate) fn watch_changes<F: Fn(GoaLiveState) + Send + 'static>(on_change: F) {
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let _ = std::thread::Builder::new()
        .name("goa-watch-dispatch".into())
        .spawn(move || {
            while rx.recv().is_ok() {
                // Swallow the burst, then snapshot once it goes quiet.
                while rx
                    .recv_timeout(std::time::Duration::from_millis(300))
                    .is_ok()
                {}
                if let Some(state) = live_state() {
                    on_change(state);
                }
            }
        });

    // An account added in GNOME Settings: without this, the import list only
    // learned of it the next time something else made it look again.
    let added_tx = tx.clone();
    let _ = std::thread::Builder::new()
        .name("goa-added-watch".into())
        .spawn(move || {
            if let Err(e) = watch_added_signals(&added_tx) {
                tracing::debug!("GOA added watch stopped: {e}");
            }
        });
    let removed_tx = tx.clone();
    let _ = std::thread::Builder::new()
        .name("goa-removed-watch".into())
        .spawn(move || {
            if let Err(e) = watch_removed_signals(&removed_tx) {
                tracing::debug!("GOA removal watch stopped: {e}");
            }
        });
    let _ = std::thread::Builder::new()
        .name("goa-properties-watch".into())
        .spawn(move || {
            if let Err(e) = watch_property_signals(&tx) {
                tracing::debug!("GOA properties watch stopped: {e}");
            }
        });
}

fn watch_added_signals(tx: &std::sync::mpsc::Sender<()>) -> Result<(), Box<dyn std::error::Error>> {
    let conn = zbus::blocking::Connection::session()?;
    let om = zbus::blocking::fdo::ObjectManagerProxy::builder(&conn)
        .destination(GOA_DEST)?
        .path(GOA_PATH)?
        .build()?;
    let mut added = om.receive_interfaces_added()?;
    for _ in added.by_ref() {
        let _ = tx.send(());
    }
    Ok(())
}

fn watch_removed_signals(
    tx: &std::sync::mpsc::Sender<()>,
) -> Result<(), Box<dyn std::error::Error>> {
    let conn = zbus::blocking::Connection::session()?;
    let om = zbus::blocking::fdo::ObjectManagerProxy::builder(&conn)
        .destination(GOA_DEST)?
        .path(GOA_PATH)?
        .build()?;
    // Blocks until GOA emits an InterfacesRemoved signal; ends if the bus closes.
    let mut removed = om.receive_interfaces_removed()?;
    for _ in removed.by_ref() {
        let _ = tx.send(());
    }
    Ok(())
}

/// Property edits (MailDisabled among them) don't touch the ObjectManager; they
/// surface as `PropertiesChanged` on the account objects themselves.
fn watch_property_signals(
    tx: &std::sync::mpsc::Sender<()>,
) -> Result<(), Box<dyn std::error::Error>> {
    let conn = zbus::blocking::Connection::session()?;
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(GOA_DEST)?
        .interface("org.freedesktop.DBus.Properties")?
        .member("PropertiesChanged")?
        .path_namespace("/org/gnome/OnlineAccounts/Accounts")?
        .build();
    let signals = zbus::blocking::MessageIterator::for_match_rule(rule, &conn, Some(32))?;
    for signal in signals {
        signal?;
        let _ = tx.send(());
    }
    Ok(())
}

/// Fetch a fresh OAuth2 access token for a GOA account (by id). GOA refreshes the
/// token as needed, so this always returns a currently-valid token. Blocking.
pub(crate) fn oauth_token(goa_id: &str) -> Option<String> {
    // A failure here surfaces as an authentication error several layers up, with
    // nothing to say why. Log the D-Bus reason before discarding it.
    match try_oauth_token(goa_id) {
        Ok(token) => Some(token),
        Err(e) => {
            tracing::warn!("GOA GetAccessToken failed for {goa_id}: {e}");
            None
        }
    }
}

fn try_oauth_token(goa_id: &str) -> Result<String, String> {
    let conn = zbus::blocking::Connection::session().map_err(|e| e.to_string())?;
    let path = format!("/org/gnome/OnlineAccounts/Accounts/{goa_id}");
    let reply = conn
        .call_method(
            Some(GOA_DEST),
            path.as_str(),
            Some(IFACE_OAUTH2),
            "GetAccessToken",
            &(),
        )
        .map_err(|e| e.to_string())?;
    // GetAccessToken() -> (access_token: s, expires_in: i)
    let (token, _expires): (String, i32) = reply.body().deserialize().map_err(|e| e.to_string())?;
    if token.is_empty() {
        Err("GOA returned an empty access token".to_string())
    } else {
        Ok(token)
    }
}

/// Ask GOA to validate or refresh an account's credentials before reading them.
///
/// Geary does this first and it matters: GOA may need to unlock the keyring or
/// renew a token, and without it `GetPassword` can come back empty for an
/// account that is perfectly usable. Failure is not fatal — GOA often still has
/// a cached secret — so the caller carries on and lets the read decide.
fn ensure_credentials(conn: &zbus::blocking::Connection, path: &str) {
    if let Err(e) = conn.call_method(
        Some(GOA_DEST),
        path,
        Some(IFACE_ACCOUNT),
        "EnsureCredentials",
        &(),
    ) {
        tracing::debug!("GOA EnsureCredentials failed for {path}: {e}");
    }
}

/// Read one credential by id, if GOA has it.
fn password_by_id(
    conn: &zbus::blocking::Connection,
    path: &str,
    credential_id: &str,
) -> Option<String> {
    let reply = conn
        .call_method(
            Some(GOA_DEST),
            path,
            Some(IFACE_PASSWORD),
            "GetPassword",
            &(credential_id,),
        )
        .map_err(|e| tracing::debug!("GOA GetPassword({credential_id}) failed: {e}"))
        .ok()?;
    let (password,): (String,) = reply.body().deserialize().ok()?;
    (!password.is_empty()).then_some(password)
}

/// The IMAP and SMTP passwords GOA holds for a mail account.
///
/// GOA's mail provider files these under `imap-password` and `smtp-password`;
/// other providers use a plain `password`, and some builds hand back the account
/// secret whatever id they are given. All three are tried rather than assuming
/// one, because getting it wrong leaves an account that silently can't log in
/// (issue #17) — and since accounts imported from GOA no longer expose their
/// password field, there is no longer a manual way out.
pub(crate) fn mail_passwords(goa_id: &str) -> (Option<String>, Option<String>) {
    let Ok(conn) = zbus::blocking::Connection::session() else {
        tracing::warn!("GOA passwords unavailable: no session bus");
        return (None, None);
    };
    let path = format!("/org/gnome/OnlineAccounts/Accounts/{goa_id}");
    let first = |ids: &[&str]| ids.iter().find_map(|id| password_by_id(&conn, &path, id));
    // This runs at every connect (#254), and EnsureCredentials signs in to
    // both servers to check: only ask for it when GOA had nothing to give.
    let mut imap = first(&["imap-password", "password", goa_id]);
    if imap.is_none() {
        ensure_credentials(&conn, &path);
        imap = first(&["imap-password", "password", goa_id]);
    }
    // Most servers use one password for both; only look for a separate SMTP one,
    // and fall back to the incoming password rather than sending none.
    let smtp = first(&["smtp-password"]).or_else(|| imap.clone());
    if imap.is_none() {
        tracing::warn!("GNOME Online Accounts returned no password for {goa_id}");
    }
    (imap, smtp)
}

#[cfg(test)]
mod tests {
    use super::host_and_port;

    fn mail_object(
        imap_host: &str,
        imap_tls: &str,
        accept: bool,
    ) -> super::HashMap<String, super::HashMap<String, super::OwnedValue>> {
        use zbus::zvariant::{OwnedValue, Str};
        let s = |v: &str| OwnedValue::from(Str::from(v.to_string()));
        let mut account = super::HashMap::new();
        account.insert("Id".to_string(), s("account_1"));
        account.insert("ProviderType".to_string(), s("imap_smtp"));
        account.insert("MailDisabled".to_string(), OwnedValue::from(false));
        let mut mail = super::HashMap::new();
        mail.insert("EmailAddress".to_string(), s("me@example.org"));
        mail.insert("ImapHost".to_string(), s(imap_host));
        mail.insert("ImapUserName".to_string(), s("me"));
        mail.insert(
            "ImapUseSsl".to_string(),
            OwnedValue::from(imap_tls == "ssl"),
        );
        mail.insert(
            "ImapUseTls".to_string(),
            OwnedValue::from(imap_tls == "starttls"),
        );
        mail.insert("ImapAcceptSslErrors".to_string(), OwnedValue::from(accept));
        mail.insert("SmtpHost".to_string(), s("mail.example.org"));
        mail.insert("SmtpUserName".to_string(), s("me"));
        mail.insert("SmtpUseAuth".to_string(), OwnedValue::from(true));
        mail.insert("SmtpUseSsl".to_string(), OwnedValue::from(false));
        mail.insert("SmtpUseTls".to_string(), OwnedValue::from(true));
        let mut ifaces = super::HashMap::new();
        ifaces.insert(super::IFACE_ACCOUNT.to_string(), account);
        ifaces.insert(super::IFACE_MAIL.to_string(), mail);
        ifaces.insert(super::IFACE_PASSWORD.to_string(), super::HashMap::new());
        ifaces
    }

    #[test]
    fn a_generic_imap_account_carries_its_security() {
        let g = super::mail_account(&mail_object("mail.example.org", "starttls", true)).unwrap();
        assert_eq!(
            (g.imap_host.as_str(), g.imap_port),
            ("mail.example.org", 143)
        );
        assert_eq!(
            (g.smtp_host.as_str(), g.smtp_port),
            ("mail.example.org", 587)
        );
        assert!(g.security.imap_starttls && g.security.smtp_starttls);
        assert!(g.security.imap_accept_invalid_certs && !g.security.smtp_accept_invalid_certs);
        assert!(!g.security.smtp_no_auth && g.password_based);
        // Neither flag: GOA itself opens with TLS, on 993.
        let g = super::mail_account(&mail_object("mail.example.org", "none", false)).unwrap();
        assert_eq!(g.imap_port, 993);
        assert!(!g.security.imap_starttls);
    }

    #[test]
    fn an_edit_in_gnome_settings_reaches_the_imported_account() {
        let g = super::mail_account(&mail_object("mail.example.org", "ssl", false)).unwrap();
        let mut account = g.to_config(String::new(), false);
        account.security = None; // imported before the security was read
        account.label = Some("Work".into());
        assert!(g.apply_servers(&mut account));
        assert_eq!(account.security.as_ref(), Some(&g.security));
        assert!(
            !g.apply_servers(&mut account),
            "nothing new the second time"
        );
        let moved =
            super::mail_account(&mail_object("imap.example.net:1143", "starttls", true)).unwrap();
        assert!(moved.apply_servers(&mut account));
        assert_eq!(
            (account.imap_host.as_str(), account.imap_port),
            ("imap.example.net", 1143)
        );
        assert!(account.security.as_ref().is_some_and(|s| s.imap_starttls));
        assert_eq!(
            account.label.as_deref(),
            Some("Work"),
            "Hylki's own settings stay"
        );
    }

    #[test]
    fn goa_host_may_include_a_custom_port() {
        assert_eq!(
            host_and_port("mail.example.com:1143".into(), 143),
            ("mail.example.com".into(), 1143)
        );
        assert_eq!(
            host_and_port("[2001:db8::1]:1993".into(), 993),
            ("2001:db8::1".into(), 1993)
        );
    }

    #[test]
    fn bare_hosts_fall_back_to_the_default_port() {
        assert_eq!(
            host_and_port("mail.example.com".into(), 993),
            ("mail.example.com".into(), 993)
        );
        // A bare IPv6 address has many colons but no port.
        assert_eq!(
            host_and_port("2001:db8::1".into(), 143),
            ("2001:db8::1".into(), 143)
        );
        // A bracketed IPv6 address without a port.
        assert_eq!(
            host_and_port("[2001:db8::1]".into(), 143),
            ("2001:db8::1".into(), 143)
        );
    }

    #[test]
    fn unparseable_ports_fall_back_to_the_default() {
        assert_eq!(
            host_and_port("mail.example.com:imaps".into(), 993),
            ("mail.example.com".into(), 993)
        );
    }
}

/// Import the first generic IMAP/SMTP account from a GOA daemon and test its
/// servers. Needs a session bus with one (`GOA_LIVE=1`, and
/// DBUS_SESSION_BUS_ADDRESS pointed at it).
#[cfg(test)]
mod live {
    #[test]
    #[ignore]
    fn import_and_connect() {
        if std::env::var("GOA_LIVE").is_err() {
            return;
        }
        let all = super::list_mail_accounts();
        eprintln!("listed: {all:#?}");
        let g = all
            .iter()
            .find(|g| g.provider_type == "imap_smtp")
            .expect("an imap_smtp account");
        let (imap, _smtp) = super::mail_passwords(&g.id);
        let config = g.to_config(imap.expect("a password"), false);
        let result = crate::worker::test_connection_blocking(config);
        eprintln!("incoming: {:?}\nsmtp: {:?}", result.incoming, result.smtp);
        assert!(result.incoming.is_ok() && result.smtp.is_ok());
    }
}
