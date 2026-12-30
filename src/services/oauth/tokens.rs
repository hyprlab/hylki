//! Talking to the token endpoint: redeeming a code, refreshing an access
//! token, and asking Microsoft Graph who signed in.

use std::sync::OnceLock;
use std::time::Duration;

use serde::Deserialize;

use crate::config::{OAuthSettings, Protocol};
use crate::services::graph_api::{bearer, GRAPH_BASE};

use super::flow::Authorization;

/// The token endpoint and the sign-in's `/me`, with deadlines: a refresh
/// runs ahead of every mail request once the access token expires, so one
/// that waited forever on a dead connection stopped the account's mail with
/// it (#618). A new connection for every request: ureq 2 leaves a kept one
/// with no timeouts (see the Graph agent in `worker::graph::http`).
fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(20))
            .timeout_read(Duration::from_secs(30))
            .timeout_write(Duration::from_secs(30))
            .max_idle_connections(0)
            .build()
    })
}

#[derive(Deserialize)]
struct TokenResponse {
    #[serde(default)]
    access_token: String,
    #[serde(default)]
    refresh_token: String,
    #[serde(default)]
    expires_in: Option<u64>,
}

/// What a refresh gives back.
pub(crate) struct Refreshed {
    pub(crate) access_token: String,
    /// A replacement for the refresh token that was spent, when the provider
    /// rotates them (Microsoft does, on every refresh). Keeping the old one
    /// works only until it expires, about 90 days on, and then the account
    /// has to sign in again.
    pub(crate) refresh_token: Option<String>,
    /// Seconds the access token is good for, when the provider says.
    pub(crate) expires_in: Option<u64>,
}

/// Why a refresh gave no access token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RefreshError {
    /// The provider turned the refresh token down (`invalid_grant` and the
    /// like): it will not work again, and only a new sign-in helps.
    Refused(String),
    /// The provider was not reached, or failed on its side: the same refresh
    /// token is worth trying again later. Told apart from a refusal so a
    /// network not yet up at login does not ask for a new sign-in (#790).
    Unreachable(String),
}

impl std::fmt::Display for RefreshError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RefreshError::Refused(why) | RefreshError::Unreachable(why) => f.write_str(why),
        }
    }
}

/// The OAuth error body a token endpoint answers a bad request with.
#[derive(Deserialize)]
struct ErrorResponse {
    #[serde(default)]
    error: String,
    #[serde(default)]
    error_description: String,
}

/// What the token endpoint's refusal says, short enough for the status bar:
/// the error code and the first sentence of its description. Microsoft's runs
/// on with trace and correlation IDs, which only the log needs.
fn refusal_reason(error: &str, description: &str) -> String {
    let first = description.split(['\r', '\n']).next().unwrap_or_default();
    let first = first.split(" Trace ID:").next().unwrap_or_default().trim();
    let first = match first.find(". ") {
        Some(end) => &first[..=end],
        None => first,
    };
    if first.is_empty() {
        error.to_string()
    } else {
        format!("{error}: {first}")
    }
}

/// Sort a failed token request into a refusal or a fault worth retrying.
/// OAuth answers a refusal with 400 (401 for a bad client) and an `error`
/// code; anything else, a proxy's page included, is no verdict on the token.
fn classify(err: ureq::Error) -> RefreshError {
    match err {
        ureq::Error::Status(code, response) => {
            let body = response.into_string().unwrap_or_default();
            let parsed = serde_json::from_str::<ErrorResponse>(&body)
                .ok()
                .filter(|e| !e.error.is_empty());
            match parsed {
                Some(e)
                    if matches!(code, 400 | 401)
                        && !matches!(
                            e.error.as_str(),
                            "temporarily_unavailable" | "server_error"
                        ) =>
                {
                    tracing::warn!(
                        "token endpoint refused the refresh ({code}): {} {}",
                        e.error,
                        e.error_description
                    );
                    RefreshError::Refused(refusal_reason(&e.error, &e.error_description))
                }
                Some(e) => RefreshError::Unreachable(format!(
                    "{code}, {}",
                    refusal_reason(&e.error, &e.error_description)
                )),
                None => RefreshError::Unreachable(format!("the token endpoint answered {code}")),
            }
        }
        ureq::Error::Transport(t) => RefreshError::Unreachable(t.to_string()),
    }
}

/// Result of a completed sign-in (the refresh token to persist).
pub(crate) struct FlowResult {
    pub(crate) refresh_token: String,
}

/// Redeem an authorization code for the refresh token (blocking).
pub(crate) fn exchange_code(
    settings: &OAuthSettings,
    request: &Authorization,
    code: &str,
) -> Result<FlowResult, String> {
    let mut form: Vec<(&str, &str)> = vec![
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", &request.redirect),
        ("client_id", &settings.client_id),
        ("code_verifier", &request.verifier),
    ];
    if !settings.client_secret.is_empty() {
        form.push(("client_secret", &settings.client_secret));
    }
    let token: TokenResponse = agent()
        .post(&settings.token_url)
        .send_form(&form)
        .map_err(|e| classify(e).to_string())?
        .into_json()
        .map_err(|e| e.to_string())?;

    if token.refresh_token.is_empty() {
        return Err("the provider did not return a refresh token".into());
    }
    Ok(FlowResult {
        refresh_token: token.refresh_token,
    })
}

/// Who signed in to a Microsoft account (blocking): the display name and
/// address Graph reports, and the refresh token to keep, rotated by the
/// refresh this takes. Fills the account in after a sign-in, so it is named
/// by the mailbox actually reached rather than by what was typed.
fn microsoft_whoami(
    settings: &OAuthSettings,
    refresh: &str,
    user: Option<&str>,
) -> Result<(String, String, String), String> {
    let fresh = refresh_access_token_as(settings, refresh, user).map_err(|e| e.to_string())?;
    let me: serde_json::Value = agent()
        .get(&format!(
            "{GRAPH_BASE}/me?$select=displayName,mail,userPrincipalName"
        ))
        .set("Authorization", &bearer(&fresh.access_token))
        .call()
        .map_err(|e| e.to_string())?
        .into_json()
        .map_err(|e| e.to_string())?;
    let name = me["displayName"].as_str().unwrap_or_default().to_string();
    let address = me["mail"]
        .as_str()
        .filter(|m| !m.is_empty())
        .or_else(|| me["userPrincipalName"].as_str())
        .unwrap_or_default()
        .to_string();
    Ok((
        name,
        address,
        fresh.refresh_token.unwrap_or_else(|| refresh.to_string()),
    ))
}

/// What a finished sign-in leaves for an account on `protocol` (blocking):
/// the refresh token to keep and, for a Microsoft Graph account, who signed
/// in (#329). Only Graph is asked: a sign-in for IMAP has a token for the
/// mail server alone, which Graph turns down with a 401 (#917).
pub(crate) fn finish_sign_in(
    protocol: Protocol,
    settings: &OAuthSettings,
    refresh: String,
    user: Option<&str>,
) -> Result<(String, Option<(String, String)>), String> {
    if protocol != Protocol::Graph {
        return Ok((refresh, None));
    }
    let (name, address, refresh) = microsoft_whoami(settings, &refresh, user)?;
    Ok((refresh, Some((name, address))))
}

/// Mint a fresh access token from a stored refresh token (blocking).
pub(crate) fn refresh_access_token(
    settings: &OAuthSettings,
    refresh_token: &str,
) -> Result<Refreshed, String> {
    refresh_access_token_as(settings, refresh_token, None).map_err(|e| e.to_string())
}

/// [`refresh_access_token`] for the account `user` signs in as. Behind
/// Conditional Access that wants a managed device, Entra checks every
/// refresh again: the identity broker's device cookie goes with it, as a
/// header of its own name (#329, see `ms_broker`).
pub(crate) fn refresh_access_token_as(
    settings: &OAuthSettings,
    refresh_token: &str,
    user: Option<&str>,
) -> Result<Refreshed, RefreshError> {
    let mut form: Vec<(&str, &str)> = vec![
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
        ("client_id", &settings.client_id),
    ];
    if !settings.client_secret.is_empty() {
        form.push(("client_secret", &settings.client_secret));
    }
    let mut post = agent().post(&settings.token_url);
    if let Some(cookie) = crate::services::ms_broker::sso_cookie(settings, user) {
        post = post.set(&cookie.name, &cookie.value);
    }
    let token: TokenResponse = post
        .send_form(&form)
        .map_err(classify)?
        .into_json()
        .map_err(|e| RefreshError::Unreachable(e.to_string()))?;
    if token.access_token.is_empty() {
        return Err(RefreshError::Unreachable(
            "no access token in refresh response".into(),
        ));
    }
    let rotated = Some(token.refresh_token).filter(|t| !t.is_empty() && t != refresh_token);
    Ok(Refreshed {
        access_token: token.access_token,
        refresh_token: rotated,
        expires_in: token.expires_in,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Microsoft's description is cut to its first sentence, without the
    /// trace and correlation IDs.
    #[test]
    fn refusal_reason_keeps_the_first_sentence() {
        let d = "AADSTS700082: The refresh token has expired due to inactivity. The token was issued on 2026-09-01.\r\nTrace ID: abc\r\nCorrelation ID: def";
        assert_eq!(
            refusal_reason("invalid_grant", d),
            "invalid_grant: AADSTS700082: The refresh token has expired due to inactivity."
        );
        assert_eq!(
            refusal_reason("invalid_grant", "AADSTS70000: Bad token Trace ID: x"),
            "invalid_grant: AADSTS70000: Bad token"
        );
        assert_eq!(refusal_reason("invalid_grant", ""), "invalid_grant");
    }

    /// #917: only a Graph account's sign-in goes on to ask who signed in.
    /// The token endpoint here answers nobody, so asking is an error.
    #[test]
    fn an_imap_sign_in_does_not_ask_graph() {
        let settings = OAuthSettings {
            token_url: "http://127.0.0.1:1/login.microsoftonline.com/token".into(),
            ..Default::default()
        };
        let finish = |protocol| finish_sign_in(protocol, &settings, "r".into(), None);
        assert_eq!(finish(Protocol::Imap), Ok(("r".into(), None)));
        assert_eq!(finish(Protocol::Pop3), Ok(("r".into(), None)));
        assert!(finish(Protocol::Graph).is_err());
    }

    /// A refusal, a provider fault and a network error, from a local token
    /// endpoint that answers each in turn (#790).
    #[test]
    fn refusals_are_told_from_faults() {
        let answers = [
            (
                400,
                r#"{"error":"invalid_grant","error_description":"AADSTS70000: Gone."}"#,
            ),
            (400, r#"{"error":"temporarily_unavailable"}"#),
            (503, "<html>busy</html>"),
            (400, "<html>proxy</html>"),
        ];
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            use std::io::{Read, Write};
            for (code, body) in answers {
                let (mut conn, _) = listener.accept().unwrap();
                let mut buf = [0u8; 4096];
                let _ = conn.read(&mut buf);
                let _ = write!(
                    conn,
                    "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        let settings = OAuthSettings {
            token_url: format!("http://{addr}/token"),
            client_id: "c".into(),
            ..Default::default()
        };
        let got: Vec<_> = (0..4)
            .map(|_| refresh_access_token_as(&settings, "r", None).err().unwrap())
            .collect();
        server.join().unwrap();
        assert_eq!(
            got[0],
            RefreshError::Refused("invalid_grant: AADSTS70000: Gone.".into())
        );
        assert!(matches!(got[1], RefreshError::Unreachable(_)));
        assert!(matches!(got[2], RefreshError::Unreachable(_)));
        assert!(matches!(got[3], RefreshError::Unreachable(_)));

        // Nothing listening at all.
        let closed = OAuthSettings {
            token_url: format!("http://{addr}/token"),
            client_id: "c".into(),
            ..Default::default()
        };
        assert!(matches!(
            refresh_access_token_as(&closed, "r", None),
            Err(RefreshError::Unreachable(_))
        ));
    }
}
