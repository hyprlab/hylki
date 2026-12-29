//! Zoom: the REST API v2, signed in with OAuth (PKCE, a public client). The
//! app's registration says what the sign-in may do, so it asks for no scopes.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{Fault, Made, Plan, Service};
use crate::config::{MeetingAccount, OAuthSettings};
use crate::i18n::{i18n, i18n_f};
use crate::services::oauth::{self, RefreshError};

pub(super) struct Zoom;

pub(super) static ZOOM: Zoom = Zoom;

/// A scheduled meeting, and one that recurs with no fixed time: a single
/// link for a whole series, as Zoom's own calendar add-ons make them.
const SCHEDULED: u8 = 2;
const NO_FIXED_TIME: u8 = 3;
/// The longest name Zoom takes for a meeting.
const TOPIC: usize = 200;

/// Where Zoom is: the site, and its API. A debug build can be pointed at a
/// stand-in with `HYLKI_ZOOM_URL`.
fn places() -> (String, String) {
    #[cfg(debug_assertions)]
    if let Ok(url) = std::env::var("HYLKI_ZOOM_URL") {
        return (url.clone(), format!("{url}/v2"));
    }
    ("https://zoom.us".into(), "https://api.zoom.us/v2".into())
}

fn settings(client_id: &str) -> OAuthSettings {
    let (site, _) = places();
    OAuthSettings {
        auth_url: format!("{site}/oauth/authorize"),
        token_url: format!("{site}/oauth/token"),
        client_id: client_id.to_string(),
        client_secret: String::new(),
        scopes: String::new(),
        redirect_uri: String::new(),
    }
}

/// Keyring key for the refresh token of `user`.
fn token_key(user: &str) -> String {
    format!("zoom:{user}")
}

/// The access tokens in use, by user, and until when they are good. Held
/// while one is renewed: Zoom swaps the refresh token each time, and two
/// renewals at once would leave the older one in the keyring.
static ACCESS: Mutex<Option<HashMap<String, (String, Instant)>>> = Mutex::new(None);

fn access(account: &MeetingAccount) -> Result<String, Fault> {
    let mut held = ACCESS.lock().unwrap_or_else(|e| e.into_inner());
    let tokens = held.get_or_insert_with(HashMap::new);
    if let Some((token, until)) = tokens.get(&account.user) {
        if Instant::now() < *until {
            return Ok(token.clone());
        }
    }
    let again = || Fault::Refused(i18n("sign in to Zoom again in Settings → Calendars"));
    let refresh = crate::config::read_cloud_password(&token_key(&account.user))
        .map_err(Fault::Later)?
        .filter(|t| !t.is_empty())
        .ok_or_else(again)?;
    let settings = settings(&client_id_of(account));
    let fresh = oauth::refresh_access_token_as(&settings, &refresh, None).map_err(|e| match e {
        RefreshError::Refused(why) => {
            tracing::warn!("Zoom refused the sign-in: {why}");
            again()
        }
        RefreshError::Unreachable(why) => Fault::Later(why),
    })?;
    if let Some(next) = &fresh.refresh_token {
        if let Err(e) = crate::config::store_cloud_password(&token_key(&account.user), next) {
            tracing::warn!("could not keep the Zoom sign-in: {e}");
        }
    }
    let good_for = fresh.expires_in.unwrap_or(3600).saturating_sub(120);
    let until = Instant::now() + Duration::from_secs(good_for);
    tokens.insert(account.user.clone(), (fresh.access_token.clone(), until));
    Ok(fresh.access_token)
}

fn forget_access(user: &str) {
    if let Some(tokens) = ACCESS.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        tokens.remove(user);
    }
}

fn client_id_of(account: &MeetingAccount) -> String {
    if account.client_id.is_empty() {
        ZOOM.client_id()
    } else {
        account.client_id.clone()
    }
}

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(15))
            .timeout_read(Duration::from_secs(30))
            .timeout_write(Duration::from_secs(30))
            .max_idle_connections(0)
            .build()
    })
}

/// One request; an answer without a body is `Null`.
fn call(token: &str, method: &str, url: &str, body: Option<&Value>) -> Result<Value, Fault> {
    let request = agent()
        .request(method, url)
        .set("Authorization", &format!("Bearer {token}"));
    let answer = match body {
        Some(b) => request.send_json(b),
        None => request.call(),
    };
    match answer {
        Ok(r) if r.status() == 204 => Ok(Value::Null),
        Ok(r) => r.into_json().map_err(|e| Fault::Later(e.to_string())),
        Err(ureq::Error::Transport(t)) => Err(Fault::Later(t.to_string())),
        Err(ureq::Error::Status(code, r)) => {
            let text = r.into_string().unwrap_or_default();
            let said = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|v| v["message"].as_str().map(|m| m.trim().to_string()))
                .filter(|m| !m.is_empty())
                .unwrap_or_else(|| format!("HTTP {code}"));
            Err(match code {
                401 => Fault::Expired(said),
                404 => Fault::Gone,
                429 | 500.. => Fault::Later(said),
                _ => Fault::Refused(said),
            })
        }
    }
}

/// [`call`] for `account`, once more with a new token where the first was
/// turned down: signing in elsewhere ends the one in use.
fn call_as(account: &MeetingAccount, method: &str, path: &str, body: Option<&Value>) -> Result<Value, Fault> {
    let url = format!("{}{path}", places().1);
    match call(&access(account)?, method, &url, body) {
        Err(Fault::Expired(_)) => {
            forget_access(&account.user);
            call(&access(account)?, method, &url, body)
        }
        r => r,
    }
}

/// A plan as the API takes it. The time goes in UTC, and Zoom shows it in
/// the zone of the user's account.
fn body(plan: &Plan) -> Value {
    let topic: String = plan.topic.chars().take(TOPIC).collect();
    let at = plan.time.and_then(|(start, minutes)| {
        let start = chrono::DateTime::from_timestamp(start, 0)?;
        Some((start.format("%Y-%m-%dT%H:%M:%SZ").to_string(), minutes))
    });
    match at {
        Some((start, minutes)) => json!({
            "topic": topic,
            "type": SCHEDULED,
            "start_time": start,
            "duration": minutes,
        }),
        None => json!({ "topic": topic, "type": NO_FIXED_TIME }),
    }
}

/// "85012345678" as Zoom writes it: 850 1234 5678.
fn shown_id(id: &str) -> String {
    match id.len() {
        11 => format!("{} {} {}", &id[..3], &id[3..7], &id[7..]),
        9 | 10 => format!("{} {} {}", &id[..3], &id[3..6], &id[6..]),
        _ => id.to_string(),
    }
}

fn made(answer: &Value) -> Option<Made> {
    let id = answer["id"].as_u64()?.to_string();
    let link = answer["join_url"].as_str().filter(|l| l.starts_with("https://"))?;
    Some(Made {
        shown_id: shown_id(&id),
        id,
        link: link.to_string(),
        passcode: answer["password"].as_str().unwrap_or_default().to_string(),
    })
}

impl Service for Zoom {
    fn id(&self) -> &'static str {
        "zoom"
    }

    fn name(&self) -> &'static str {
        "Zoom"
    }

    fn client_id(&self) -> String {
        oauth::provider_credentials("zoom").0
    }

    fn app_site(&self) -> &'static str {
        "marketplace.zoom.us"
    }

    fn sign_in(&self, client_id: &str) -> Result<String, String> {
        let settings = settings(client_id);
        let first = oauth::run_flow_at(&settings, "callback")?.refresh_token;
        let fresh = oauth::refresh_access_token(&settings, &first)?;
        let me = call(&fresh.access_token, "GET", &format!("{}/users/me", places().1), None)
            .map_err(|e| e.to_string())?;
        let user = me["email"].as_str().unwrap_or_default().to_string();
        if user.is_empty() {
            return Err(i18n("Zoom did not say whose account it is."));
        }
        let refresh = fresh.refresh_token.unwrap_or(first);
        crate::config::store_cloud_password(&token_key(&user), &refresh)
            .map_err(|e| i18n_f("The sign-in could not be saved to the keyring: {e}", &[("e", &e.to_string())]))?;
        forget_access(&user);
        Ok(user)
    }

    fn sign_out(&self, account: &MeetingAccount) {
        // As Zoom documents it for public clients. On 2026-12-29 it answered
        // "Invalid client_id or client_secret" to this and every other form.
        if let Ok(token) = access(account) {
            let form = [("token", token.as_str()), ("client_id", &client_id_of(account))];
            if let Err(e) = agent().post(&format!("{}/oauth/revoke", places().0)).send_form(&form) {
                // Zoom's own reason, which holds no token.
                let why = match e {
                    ureq::Error::Status(code, r) => {
                        let v: serde_json::Value = r.into_json().unwrap_or_default();
                        format!("{code} {}", v["reason"].as_str().unwrap_or_default())
                    }
                    e => e.to_string(),
                };
                tracing::warn!("Zoom did not end the sign-in: {why}");
            }
        }
        forget_access(&account.user);
        crate::config::delete_cloud_password(&token_key(&account.user));
    }

    fn create(&self, account: &MeetingAccount, plan: &Plan) -> Result<Made, Fault> {
        let answer = call_as(account, "POST", "/users/me/meetings", Some(&body(plan)))?;
        made(&answer).ok_or_else(|| Fault::Refused(i18n("the answer had no meeting in it")))
    }

    fn update(&self, account: &MeetingAccount, id: &str, plan: &Plan) -> Result<(), Fault> {
        call_as(account, "PATCH", &format!("/meetings/{id}"), Some(&body(plan))).map(|_| ())
    }

    fn delete(&self, account: &MeetingAccount, id: &str) -> Result<(), Fault> {
        match call_as(account, "DELETE", &format!("/meetings/{id}"), None) {
            Ok(_) | Err(Fault::Gone) => Ok(()),
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plan_is_a_scheduled_meeting_or_one_without_a_time() {
        let mut plan = Plan {
            topic: "Sync".into(),
            time: Some((1_793_523_600, 45)),
        };
        assert_eq!(
            body(&plan),
            json!({"topic": "Sync", "type": 2, "start_time": "2026-11-01T09:00:00Z", "duration": 45})
        );
        plan.time = None;
        plan.topic = "x".repeat(300);
        assert_eq!(body(&plan), json!({"topic": "x".repeat(200), "type": 3}));
    }

    #[test]
    fn a_meeting_is_read_from_the_answer() {
        let m = made(&json!({"id": 85012345678u64, "join_url": "https://us02web.zoom.us/j/85012345678?pwd=a", "password": "q1"})).unwrap();
        assert_eq!((m.id.as_str(), m.shown_id.as_str(), m.passcode.as_str()), ("85012345678", "850 1234 5678", "q1"));
        assert!(made(&json!({"id": 1, "join_url": "javascript:x"})).is_none());
        assert_eq!(shown_id("1234567890"), "123 456 7890");
    }

    /// What each answer of the API means, from a local one that gives them
    /// in turn.
    #[test]
    fn answers_are_sorted() {
        use std::io::{Read, Write};
        let answers = [
            (204, ""),
            (401, r#"{"code":124,"message":"Invalid access token."}"#),
            (404, r#"{"code":3001,"message":"Meeting does not exist: 1."}"#),
            (429, r#"{"message":"Slow down"}"#),
            (400, r#"{"code":4711,"message":"does not contain scopes:[meeting:write:meeting]"}"#),
            (502, "<html>"),
        ];
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/meetings/1", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            answers.map(|(code, body)| {
                let (mut c, _) = listener.accept().unwrap();
                let mut buf = [0u8; 4096];
                let n = c.read(&mut buf).unwrap();
                let _ = write!(c, "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                String::from_utf8_lossy(&buf[..n]).to_string()
            })
        });
        let got: Vec<_> = (0..6).map(|_| call("tok", "DELETE", &url, None)).collect();
        let asked = server.join().unwrap();
        assert!(asked[0].starts_with("DELETE /meetings/1 ") && asked[0].contains("Bearer tok"), "{}", asked[0]);
        assert_eq!(got[0], Ok(Value::Null));
        assert_eq!(got[1], Err(Fault::Expired("Invalid access token.".into())));
        assert_eq!(got[2], Err(Fault::Gone));
        assert_eq!(got[3], Err(Fault::Later("Slow down".into())));
        assert_eq!(got[4], Err(Fault::Refused("does not contain scopes:[meeting:write:meeting]".into())));
        assert_eq!(got[5], Err(Fault::Later("HTTP 502".into())));
    }
}
