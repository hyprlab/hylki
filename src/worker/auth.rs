//! Credentials at connect time: OAuth access tokens (refreshed and cached
//! per refresh token) and the password, read again from GOA or the keyring.

use std::time::Duration;

use crate::config::AccountConfig;
use crate::i18n::i18n_f;
use crate::worker::{KeyringRead, WorkerEvent};

/// The SASL identity for XOAUTH2 (the IMAP/SMTP username, else the email).
pub(super) fn oauth_user(account: &AccountConfig) -> String {
    if account.username.trim().is_empty() {
        account.email.clone()
    } else {
        account.username.clone()
    }
}

/// Why an account has no access token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TokenError {
    /// The saved sign-in no longer works: the provider refused it, or there
    /// is none. Only signing in again helps.
    SignInAgain(String),
    /// The provider or the keyring did not answer this time: the next try
    /// can work with the same sign-in (#790).
    NotNow(String),
}

impl std::fmt::Display for TokenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TokenError::SignInAgain(why) | TokenError::NotNow(why) => f.write_str(why),
        }
    }
}

/// Fetch a fresh OAuth access token for this account — from GNOME Online Accounts
/// (imported) or by refreshing a natively-added account's stored refresh token.
pub(super) async fn fetch_oauth_token(account: &AccountConfig) -> Option<String> {
    fetch_oauth_token_checked(account).await.ok()
}

/// [`fetch_oauth_token`], saying why there is no token. All of it runs off
/// the async threads: a keyring that does not answer holds its caller for the
/// whole D-Bus timeout, and a refresh goes over the network.
pub(super) async fn fetch_oauth_token_checked(
    account: &AccountConfig,
) -> Result<String, TokenError> {
    let account = account.clone();
    tokio::task::spawn_blocking(move || oauth_token_checked(&account))
        .await
        .unwrap_or_else(|e| Err(TokenError::NotNow(e.to_string())))
}

/// [`fetch_oauth_token`] for a plain thread (blocking): the composer's
/// directory search asks from one (#410). It shares the remembered access
/// tokens, so it seldom costs a refresh of its own.
pub(crate) fn oauth_token_blocking(account: &AccountConfig) -> Option<String> {
    oauth_token_checked(account).ok()
}

/// [`oauth_token_blocking`], saying why there is no token.
fn oauth_token_checked(account: &AccountConfig) -> Result<String, TokenError> {
    if let Some(goa_id) = account.goa_id.as_deref() {
        return crate::services::goa::oauth_token(goa_id)
            .ok_or_else(|| TokenError::SignInAgain("GNOME Online Accounts gave no token".into()));
    }
    // Natively-added OAuth account: refresh with the keyring-stored refresh token.
    // The client credentials saved with the account MUST be used — a refresh token
    // is bound to the OAuth client that issued it, so switching clients requires
    // re-adding the account (a fresh sign-in), not swapping creds here.
    let settings = account
        .oauth_settings
        .as_ref()
        .ok_or_else(|| TokenError::SignInAgain("no OAuth client saved".into()))?;
    let refresh = saved_refresh(account)?;
    if let Some(token) = cached_access_token(&refresh) {
        return Ok(token);
    }
    // One refresh per account at a time. Mail, calendar and the directory all
    // ask at startup, and each spending the same refresh token kept whichever
    // rotated one was stored last.
    let lock = refresh_lock(&account.email);
    let _held = lock.lock().unwrap_or_else(|p| p.into_inner());
    // Whoever held the lock may have renewed it, and rotated the refresh token.
    let refresh = saved_refresh(account)?;
    if let Some(token) = cached_access_token(&refresh) {
        return Ok(token);
    }
    refreshed_access_token(account, settings, refresh)
}

/// The refresh token the keyring holds for this account.
fn saved_refresh(account: &AccountConfig) -> Result<String, TokenError> {
    match crate::config::read_oauth_refresh(&account.email) {
        Ok(Some(refresh)) => Ok(refresh),
        Ok(None) => Err(TokenError::SignInAgain(
            "no saved sign-in in the keyring".into(),
        )),
        Err(e) => {
            tracing::warn!(
                "could not read the OAuth sign-in for {}: {e}",
                account.email
            );
            Err(TokenError::NotNow(format!(
                "the keyring did not answer: {e}"
            )))
        }
    }
}

/// The lock an account's refreshes take turns on.
fn refresh_lock(email: &str) -> std::sync::Arc<std::sync::Mutex<()>> {
    static LOCKS: std::sync::Mutex<
        Option<std::collections::HashMap<String, std::sync::Arc<std::sync::Mutex<()>>>>,
    > = std::sync::Mutex::new(None);
    let mut g = LOCKS.lock().unwrap_or_else(|p| p.into_inner());
    g.get_or_insert_with(Default::default)
        .entry(email.to_string())
        .or_default()
        .clone()
}

/// A new access token from the provider for `refresh` (blocking).
fn refreshed_access_token(
    account: &AccountConfig,
    settings: &crate::config::OAuthSettings,
    refresh: String,
) -> Result<String, TokenError> {
    use crate::services::oauth::RefreshError;
    let email = &account.email;
    let user = oauth_user(account);
    let fresh = crate::services::oauth::refresh_access_token_as(settings, &refresh, Some(&user))
        .map_err(|e| {
            tracing::warn!("OAuth token refresh for {email} failed: {e}");
            match e {
                RefreshError::Refused(why) => TokenError::SignInAgain(why),
                RefreshError::Unreachable(why) => TokenError::NotNow(why),
            }
        })?;
    // The provider spent the old refresh token and handed out another:
    // that one is what works from now on.
    let refresh = match fresh.refresh_token {
        Some(rotated) => match crate::config::store_oauth_refresh(email, &rotated) {
            Ok(()) => rotated,
            Err(e) => {
                tracing::warn!("could not keep the new OAuth refresh token for {email}: {e}");
                refresh
            }
        },
        None => refresh,
    };
    if let Some(secs) = fresh.expires_in {
        remember_access_token(&refresh, &fresh.access_token, secs);
    }
    Ok(fresh.access_token)
}

/// Access tokens minted for natively-added OAuth accounts, by the refresh
/// token they came from, with when to stop using them. Every IMAP
/// connection, SMTP send and Graph request asked the provider for a new one
/// before; a token is good for an hour. Keyed by refresh token, so a fresh
/// sign-in never picks up the old account's token.
///
/// The end is wall-clock time, not `Instant`: Linux's monotonic clock stops
/// while the machine sleeps, so after a night's suspend a token dead for
/// hours still looked fresh, and Graph turned every request down until the
/// suspended hour had run out awake (#790).
static ACCESS_TOKENS: std::sync::Mutex<
    Option<std::collections::HashMap<String, (String, std::time::SystemTime)>>,
> = std::sync::Mutex::new(None);

/// How long before its stated expiry a token is no longer handed out, so a
/// long sync that starts with it does not run past the end.
const ACCESS_TOKEN_MARGIN: u64 = 5 * 60;

fn cached_access_token(refresh: &str) -> Option<String> {
    let mut g = ACCESS_TOKENS.lock().ok()?;
    let map = g.get_or_insert_with(Default::default);
    match map.get(refresh) {
        Some((token, until)) if std::time::SystemTime::now() < *until => Some(token.clone()),
        Some(_) => {
            map.remove(refresh);
            None
        }
        None => None,
    }
}

fn remember_access_token(refresh: &str, token: &str, expires_in: u64) {
    let Some(secs) = expires_in
        .checked_sub(ACCESS_TOKEN_MARGIN)
        .filter(|s| *s > 0)
    else {
        return;
    };
    if let Ok(mut g) = ACCESS_TOKENS.lock() {
        let until = std::time::SystemTime::now() + Duration::from_secs(secs);
        g.get_or_insert_with(Default::default)
            .insert(refresh.to_string(), (token.to_string(), until));
    }
}

/// Stop handing out this account's remembered access token: the server
/// turned it down, so the next sign-in asks the provider for a new one.
pub(crate) fn forget_access_token(account: &AccountConfig) {
    if account.goa_id.is_some() || account.oauth_settings.is_none() {
        return;
    }
    let Some(refresh) = crate::config::load_oauth_refresh(&account.email) else {
        return;
    };
    if let Ok(mut g) = ACCESS_TOKENS.lock() {
        if let Some(map) = g.as_mut() {
            map.remove(&refresh);
        }
    }
}

/// [`forget_access_token`] for whichever account `token` belongs to: Graph
/// requests carry the token, not the account, and a turned-down one has to
/// go before the next sync asks for it again (#790).
pub(crate) fn forget_access_token_value(token: &str) {
    if let Ok(mut g) = ACCESS_TOKENS.lock() {
        if let Some(map) = g.as_mut() {
            map.retain(|_, (held, _)| held != token);
        }
    }
}

/// The password an account signs in with: the one the worker holds or, when
/// it holds none, the keyring's, read again at every sign-in. The worker reads
/// the keyring once when it starts, and a keyring locked or still starting at
/// login then left the account signing in with an empty password until Hylki
/// restarted (#375). A keyring that cannot be read is reported as such, and
/// no sign-in goes out without the password.
pub(super) fn sign_in_password_blocking(
    account: &AccountConfig,
    smtp: bool,
) -> Result<String, String> {
    let separate = smtp && account.smtp_separate;
    let held = if separate {
        &account.smtp_password
    } else {
        &account.password
    };
    if !held.is_empty() || account.oauth {
        return Ok(held.clone());
    }
    let read = if separate {
        crate::config::read_smtp_password(&account.email)
    } else {
        crate::config::read_password(&account.email)
    };
    read.map(Option::unwrap_or_default).map_err(|e| {
        tracing::warn!("could not read the keyring for {}: {e}", account.email);
        i18n_f(
            "Could not read the password for {email} from the keyring ({e}). It is tried again at the next connection.",
            &[("email", &account.email), ("e", &e)],
        )
    })
}

/// [`sign_in_password_blocking`] off the async runtime's threads: a keyring
/// that does not answer holds its caller for the whole D-Bus timeout.
pub(super) async fn sign_in_password(
    account: &AccountConfig,
    smtp: bool,
) -> Result<String, String> {
    let held = if smtp && account.smtp_separate {
        &account.smtp_password
    } else {
        &account.password
    };
    if !held.is_empty() || account.oauth {
        return Ok(held.clone());
    }
    let account = account.clone();
    tokio::task::spawn_blocking(move || sign_in_password_blocking(&account, smtp))
        .await
        .map_err(|e| e.to_string())?
}

/// How long a keyring read may stay silent before the user is told. The read
/// goes on: a locked keyring answers once it is unlocked.
const KEYRING_SILENT: Duration = Duration::from_secs(10);

/// The passwords a starting worker needs, a legacy one on disk moved to the
/// keyring instead (and stripped from disk). A keyring that errors or does
/// not answer is reported, so a missing password has a reason on screen
/// (#573). An OAuth account signs in with a token and reads nothing.
pub(super) async fn resolve_keyring_passwords(
    account: &mut AccountConfig,
    emit: &impl Fn(WorkerEvent),
) {
    if !account.password.is_empty() {
        let _ = crate::config::store_password(&account.email, &account.password);
        crate::config::strip_passwords_on_disk();
    } else if !account.oauth {
        let email = account.email.clone();
        let read = move || crate::config::read_password(&email);
        if let Some(pw) = read_reported(read, KEYRING_SILENT, emit).await {
            account.password = pw;
        }
    }
    if account.smtp_separate && account.smtp_password.is_empty() && !account.oauth {
        let email = account.email.clone();
        let read = move || crate::config::read_smtp_password(&email);
        if let Some(pw) = read_reported(read, KEYRING_SILENT, emit).await {
            account.smtp_password = pw;
        }
    }
}

/// Run a keyring `read` off the async runtime's threads, telling the UI when
/// it errors or is still silent after `silent_after`. `None` when there is no
/// password to use, whatever the reason.
async fn read_reported(
    read: impl FnOnce() -> Result<Option<String>, String> + Send + 'static,
    silent_after: Duration,
    emit: &impl Fn(WorkerEvent),
) -> Option<String> {
    let mut task = tokio::task::spawn_blocking(read);
    let answer = match tokio::time::timeout(silent_after, &mut task).await {
        Ok(answer) => answer,
        Err(_) => {
            emit(WorkerEvent::Keyring(KeyringRead::Silent));
            let answer = task.await;
            emit(WorkerEvent::Keyring(KeyringRead::Answered));
            answer
        }
    };
    match answer.unwrap_or_else(|e| Err(e.to_string())) {
        Ok(password) => password,
        Err(e) => {
            tracing::warn!("could not read a password from the keyring: {e}");
            emit(WorkerEvent::Keyring(KeyringRead::Failed(e)));
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::worker::test_support::sample_account;

    /// A password the worker holds is used as it is, and an OAuth account
    /// needs none, so neither reads the keyring (#375).
    #[test]
    fn sign_in_password_prefers_the_held_one() {
        let held = AccountConfig {
            password: "pw".into(),
            smtp_separate: true,
            smtp_password: "smtp".into(),
            ..sample_account()
        };
        assert_eq!(sign_in_password_blocking(&held, false).as_deref(), Ok("pw"));
        assert_eq!(
            sign_in_password_blocking(&held, true).as_deref(),
            Ok("smtp")
        );
        let oauth = AccountConfig {
            oauth: true,
            password: String::new(),
            ..sample_account()
        };
        assert_eq!(sign_in_password_blocking(&oauth, false).as_deref(), Ok(""));
    }

    /// A token Graph turned down is no longer handed out, and the other
    /// accounts keep theirs.
    #[test]
    fn a_refused_token_is_forgotten() {
        remember_access_token("refresh-790-a", "token-790-a", 3600);
        remember_access_token("refresh-790-b", "token-790-b", 3600);
        assert_eq!(
            cached_access_token("refresh-790-a").as_deref(),
            Some("token-790-a")
        );
        forget_access_token_value("token-790-a");
        assert_eq!(cached_access_token("refresh-790-a"), None);
        assert_eq!(
            cached_access_token("refresh-790-b").as_deref(),
            Some("token-790-b")
        );
    }

    /// The events a keyring read sends, from a closure standing in for it.
    fn reported(
        read: impl FnOnce() -> Result<Option<String>, String> + Send + 'static,
    ) -> (Option<String>, Vec<KeyringRead>) {
        let events = std::sync::Mutex::new(Vec::new());
        let emit = |e: WorkerEvent| match e {
            WorkerEvent::Keyring(read) => events.lock().unwrap().push(read),
            other => panic!("unexpected event {other:?}"),
        };
        let rt = tokio::runtime::Runtime::new().unwrap();
        let password = rt.block_on(read_reported(read, Duration::from_millis(50), &emit));
        (password, events.into_inner().unwrap())
    }

    /// A keyring that answers at once is not worth a word; one that errors
    /// is reported, and leaves no password (#573).
    #[test]
    fn keyring_reads_report_errors_only() {
        assert_eq!(
            reported(|| Ok(Some("pw".into()))),
            (Some("pw".into()), vec![])
        );
        assert_eq!(reported(|| Ok(None)), (None, vec![]));
        assert_eq!(
            reported(|| Err("locked".into())),
            (None, vec![KeyringRead::Failed("locked".into())])
        );
    }

    /// A silent keyring is reported, and its late answer still counts.
    #[test]
    fn a_silent_keyring_is_reported_and_waited_for() {
        let slow = || {
            std::thread::sleep(Duration::from_millis(300));
            Ok(Some("pw".into()))
        };
        assert_eq!(
            reported(slow),
            (
                Some("pw".into()),
                vec![KeyringRead::Silent, KeyringRead::Answered]
            )
        );
    }
}
