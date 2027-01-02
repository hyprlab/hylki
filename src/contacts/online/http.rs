//! The requests to an address book's server: signing in (a token, or a
//! password by Basic or Digest), following redirects without giving the
//! sign-in away, and telling the ways a request fails apart.

use std::cell::RefCell;
use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

use gtk::glib;
use url::Url;

use crate::i18n::{i18n, i18n_f};

/// The longest answer read: an address book with photos is big.
const MAX_ANSWER: u64 = 128 * 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const IO_TIMEOUT: Duration = Duration::from_secs(60);
const MAX_REDIRECTS: usize = 8;

/// Why a request did not do what it was for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Failure {
    /// The server was not reached, or said to come back later: a change
    /// waits and is sent again.
    Offline(String),
    /// The sign-in was not accepted, or there is none to use.
    SignIn(String),
    /// The card changed on the server since it was read.
    Conflict,
    /// The card is not on the server.
    Gone,
    /// The server will not do it, however often it is asked.
    Refused(String),
}

impl Failure {
    pub(super) fn text(&self) -> String {
        match self {
            Failure::Offline(e) | Failure::SignIn(e) | Failure::Refused(e) => e.clone(),
            Failure::Conflict => i18n("It was changed somewhere else."),
            Failure::Gone => i18n("It is not on the server any more."),
        }
    }

    pub(super) fn rejected() -> Failure {
        Failure::SignIn(i18n("The server did not accept the user name or password."))
    }

    pub(super) fn no_password() -> Failure {
        Failure::SignIn(i18n("Enter the password to sign in."))
    }
}

pub(super) enum SignIn {
    /// Nobody: only what is there for everyone.
    None,
    /// An access token, from GNOME Online Accounts.
    Token(String),
    Password {
        user: String,
        password: String,
    },
}

/// The way a password is sent, once the server has said.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Scheme {
    Unknown,
    Basic,
    Digest(Challenge),
}

/// A Digest challenge (RFC 7616).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Challenge {
    realm: String,
    nonce: String,
    opaque: String,
    /// `MD5`, `SHA-256` or either with `-sess`; empty is MD5.
    algorithm: String,
    /// Whether the server takes `qop=auth`.
    qop: bool,
    count: u32,
}

pub(super) struct Answer {
    pub(super) status: u16,
    /// Where the answer came from, redirects followed.
    pub(super) url: Url,
    pub(super) etag: String,
    pub(super) location: String,
    pub(super) body: Vec<u8>,
}

impl Answer {
    pub(super) fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

pub(super) struct Request<'a> {
    pub(super) method: &'a str,
    pub(super) headers: &'a [(&'a str, &'a str)],
    pub(super) body: &'a [u8],
}

impl<'a> Request<'a> {
    pub(super) fn new(method: &'a str) -> Self {
        Request {
            method,
            headers: &[],
            body: b"",
        }
    }
}

/// The requests of one sync or one write. Made anew for each: ureq keeps no
/// deadline on a connection it uses again, and one kept over a suspend would
/// wait on a dead server forever (#618).
pub(super) struct Http {
    agent: ureq::Agent,
    sign_in: SignIn,
    scheme: RefCell<Scheme>,
}

impl Http {
    /// `any_certificate`: the user accepted the server's certificate as it
    /// is, in GNOME Online Accounts.
    pub(super) fn new(sign_in: SignIn, any_certificate: bool) -> Result<Http, Failure> {
        let mut tls = native_tls::TlsConnector::builder();
        if any_certificate {
            tls.danger_accept_invalid_certs(true)
                .danger_accept_invalid_hostnames(true);
        }
        let tls = tls.build().map_err(|e| Failure::Refused(e.to_string()))?;
        Ok(Http {
            agent: ureq::AgentBuilder::new()
                .timeout_connect(CONNECT_TIMEOUT)
                .timeout_read(IO_TIMEOUT)
                .timeout_write(IO_TIMEOUT)
                .redirects(0)
                .user_agent(concat!("Hylki/", env!("CARGO_PKG_VERSION")))
                .tls_connector(Arc::new(tls))
                .build(),
            sign_in,
            scheme: RefCell::new(Scheme::Unknown),
        })
    }

    /// Send a request signed in, and give the answer whatever its status,
    /// but for one that is about the sign-in or about coming back later.
    pub(super) fn send(&self, url: &Url, req: &Request) -> Result<Answer, Failure> {
        self.send_within(url, req, &|_| true)
    }

    /// [`Http::send`], sent on by the server only to where `within` allows.
    fn send_within(
        &self,
        url: &Url,
        req: &Request,
        within: &dyn Fn(&Url) -> bool,
    ) -> Result<Answer, Failure> {
        let mut url = url.clone();
        let mut tried_challenge = false;
        for _ in 0..=MAX_REDIRECTS {
            let auth = self.authorization(req.method, &url);
            let sent = auth.is_some();
            let resp = self.once(&url, req, auth.as_deref())?;
            let status = resp.status();
            match status {
                301 | 302 | 303 | 307 | 308 => {
                    let next = resp
                        .header("Location")
                        .and_then(|l| url.join(l).ok())
                        .ok_or_else(|| Failure::Refused(http_error(status, "")))?;
                    if !may_follow(&url, &next) || !within(&next) {
                        return Err(Failure::Refused(i18n_f(
                            "The server sent Hylki on to {address}, which is not secure.",
                            &[("address", next.as_str())],
                        )));
                    }
                    tracing::debug!(target: "hylki::contacts", "redirected to {}", shown(&next));
                    url = next;
                }
                401 => {
                    let challenges: Vec<String> = resp
                        .all("WWW-Authenticate")
                        .into_iter()
                        .map(str::to_string)
                        .collect();
                    if matches!(self.sign_in, SignIn::Token(_)) {
                        return Err(Failure::SignIn(i18n(
                            "The server did not accept the sign-in of GNOME Online Accounts.",
                        )));
                    }
                    if tried_challenge || !self.take_challenge(&challenges, sent) {
                        return Err(Failure::rejected());
                    }
                    tried_challenge = true;
                }
                429 | 502 | 503 | 504 => {
                    return Err(Failure::Offline(i18n(
                        "The server is not available right now.",
                    )))
                }
                _ => {
                    let etag = resp.header("ETag").unwrap_or_default().to_string();
                    let location = resp.header("Location").unwrap_or_default().to_string();
                    let mut body = Vec::new();
                    resp.into_reader()
                        .take(MAX_ANSWER)
                        .read_to_end(&mut body)
                        .map_err(|e| Failure::Offline(e.to_string()))?;
                    return Ok(Answer {
                        status,
                        url,
                        etag,
                        location,
                        body,
                    });
                }
            }
        }
        Err(Failure::Refused(i18n("The server redirects without end.")))
    }

    /// A picture from an address a card names: `signed` for one kept by the
    /// address book's own service, which may send Hylki on to where `within`
    /// allows. The sign-in goes along, and the address is only as good as
    /// whoever wrote the card. Else redirects are not followed.
    pub(super) fn picture(
        &self,
        url: &Url,
        signed: bool,
        max: u64,
        within: &dyn Fn(&Url) -> bool,
    ) -> Result<Vec<u8>, Failure> {
        let answer = if signed {
            self.send_within(url, &Request::new("GET"), within)?
        } else {
            let resp = self.once(url, &Request::new("GET"), None)?;
            let status = resp.status();
            let mut body = Vec::new();
            resp.into_reader()
                .take(max + 1)
                .read_to_end(&mut body)
                .map_err(|e| Failure::Offline(e.to_string()))?;
            Answer {
                status,
                url: url.clone(),
                etag: String::new(),
                location: String::new(),
                body,
            }
        };
        if answer.status != 200 || answer.body.is_empty() || answer.body.len() as u64 > max {
            return Err(Failure::Gone);
        }
        Ok(answer.body)
    }

    fn once(
        &self,
        url: &Url,
        req: &Request,
        auth: Option<&str>,
    ) -> Result<ureq::Response, Failure> {
        // The sign-in and what a card says are never logged.
        tracing::debug!(target: "hylki::contacts", "> {} {}", req.method, shown(url));
        let mut r = self.agent.request(req.method, url.as_str());
        for (name, value) in req.headers {
            r = r.set(name, value);
        }
        if let Some(a) = auth {
            r = r.set("Authorization", a);
        }
        let sent = if req.body.is_empty() && !matches!(req.method, "PUT" | "POST") {
            r.call()
        } else {
            r.send_bytes(req.body)
        };
        let resp = match sent {
            Ok(resp) | Err(ureq::Error::Status(_, resp)) => resp,
            Err(ureq::Error::Transport(t)) => {
                tracing::debug!(target: "hylki::contacts", "< {t}");
                return Err(transport_failure(url, &t));
            }
        };
        tracing::debug!(target: "hylki::contacts", "< {}", resp.status());
        Ok(resp)
    }

    /// The header that signs a request in, if it may be sent there yet: a
    /// password goes out unasked over TLS only. Over plain HTTP, which some
    /// accounts are set up with though the server sends one on to HTTPS,
    /// the server has to ask for it first.
    fn authorization(&self, method: &str, url: &Url) -> Option<String> {
        let tls = url.scheme() == "https";
        match &self.sign_in {
            SignIn::None => None,
            // The tests' server speaks plain HTTP on this computer.
            SignIn::Token(t) => {
                (tls || cfg!(test) && url.port() == Some(18_082)).then(|| format!("Bearer {t}"))
            }
            SignIn::Password { user, password } => match &mut *self.scheme.borrow_mut() {
                Scheme::Unknown if !tls => None,
                Scheme::Unknown | Scheme::Basic => Some(format!(
                    "Basic {}",
                    crate::encoding::base64_encode(format!("{user}:{password}").as_bytes())
                )),
                Scheme::Digest(c) => {
                    c.count += 1;
                    let cnonce = crate::rng::nonce(16).ok()?;
                    c.answer(method, &target(url), user, password, &cnonce)
                }
            },
        }
    }

    /// Take up how the server asks to be signed in to; `sent` when a sign-in
    /// was sent and turned down. Whether to try again.
    fn take_challenge(&self, challenges: &[String], sent: bool) -> bool {
        if !matches!(self.sign_in, SignIn::Password { .. }) {
            return false;
        }
        let mut scheme = self.scheme.borrow_mut();
        let digest = challenges.iter().find_map(|c| Challenge::read(c));
        match (&*scheme, digest) {
            // A nonce runs out, and the server says so with a new one.
            (Scheme::Digest(had), Some(new)) if had.nonce == new.nonce => false,
            (_, Some(new)) => {
                *scheme = Scheme::Digest(new);
                true
            }
            (_, None) if sent => false,
            (_, None) => {
                *scheme = Scheme::Basic;
                true
            }
        }
    }
}

/// An address for the log, without a user name in it.
fn shown(url: &Url) -> String {
    format!("{}{}", url.host_str().unwrap_or_default(), url.path())
}

/// Whether a redirect may be followed with the sign-in: never from TLS to
/// none, and without TLS only on the same server.
fn may_follow(from: &Url, to: &Url) -> bool {
    match to.scheme() {
        "https" => true,
        "http" => from.scheme() == "http" && from.host_str() == to.host_str(),
        _ => false,
    }
}

/// The path and query of a request, as Digest signs them.
fn target(url: &Url) -> String {
    match url.query() {
        Some(q) => format!("{}?{q}", url.path()),
        None => url.path().to_string(),
    }
}

fn transport_failure(url: &Url, t: &ureq::Transport) -> Failure {
    let text = t.to_string().to_lowercase();
    if text.contains("certificate") {
        return Failure::Offline(i18n("The server’s certificate could not be verified."));
    }
    Failure::Offline(i18n_f(
        "Could not connect to {server}.",
        &[("server", url.host_str().unwrap_or_default())],
    ))
}

/// What a server said no with: its own words when there are some short ones
/// (SabreDAV's `s:message`, Graph's `error.message`), else the status.
pub(super) fn http_error(status: u16, body: &str) -> String {
    let said = super::xml::parse(body)
        .ok()
        .and_then(|root| {
            root.children
                .iter()
                .map(|c| c.text.trim().to_string())
                .find(|t| t.contains(' '))
        })
        .or_else(|| {
            serde_json::from_str::<serde_json::Value>(body)
                .ok()
                .and_then(|v| v["error"]["message"].as_str().map(str::to_string))
        })
        .filter(|t| !t.is_empty() && t.chars().count() <= 200);
    match said {
        Some(said) => i18n_f(
            "The server answered {status}: {message}",
            &[("status", &status.to_string()), ("message", &said)],
        ),
        None => i18n_f(
            "The server answered {status}.",
            &[("status", &status.to_string())],
        ),
    }
}

impl Challenge {
    /// A `WWW-Authenticate` value that asks for Digest, in a way Hylki can
    /// answer.
    fn read(header: &str) -> Option<Challenge> {
        // Servers put several challenges in one header, too.
        let at = header.to_ascii_lowercase().find("digest ")?;
        let mut c = Challenge::default();
        for (key, value) in params(&header[at + 7..]) {
            match key.as_str() {
                "realm" => c.realm = value,
                "nonce" => c.nonce = value,
                "opaque" => c.opaque = value,
                "algorithm" => c.algorithm = value,
                "qop" => {
                    c.qop = value
                        .split(',')
                        .any(|q| q.trim().eq_ignore_ascii_case("auth"))
                }
                _ => {}
            }
        }
        (!c.nonce.is_empty() && c.hash("").is_some()).then_some(c)
    }

    fn hash(&self, text: &str) -> Option<String> {
        let upper = self.algorithm.to_ascii_uppercase();
        let kind = match upper.trim_end_matches("-SESS") {
            "" | "MD5" => glib::ChecksumType::Md5,
            "SHA-256" => glib::ChecksumType::Sha256,
            _ => return None,
        };
        glib::compute_checksum_for_data(kind, text.as_bytes()).map(|s| s.to_string())
    }

    fn answer(
        &self,
        method: &str,
        uri: &str,
        user: &str,
        password: &str,
        cnonce: &str,
    ) -> Option<String> {
        let nc = format!("{:08x}", self.count);
        let mut a1 = self.hash(&format!("{user}:{}:{password}", self.realm))?;
        if self.algorithm.to_ascii_uppercase().ends_with("-SESS") {
            a1 = self.hash(&format!("{a1}:{}:{cnonce}", self.nonce))?;
        }
        let a2 = self.hash(&format!("{method}:{uri}"))?;
        let response = if self.qop {
            self.hash(&format!("{a1}:{}:{nc}:{cnonce}:auth:{a2}", self.nonce))?
        } else {
            self.hash(&format!("{a1}:{}:{a2}", self.nonce))?
        };
        let quoted = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let mut out = format!(
            "Digest username=\"{}\", realm=\"{}\", nonce=\"{}\", uri=\"{uri}\", response=\"{response}\"",
            quoted(user),
            quoted(&self.realm),
            self.nonce
        );
        if !self.algorithm.is_empty() {
            out.push_str(&format!(", algorithm={}", self.algorithm));
        }
        if self.qop {
            out.push_str(&format!(", qop=auth, nc={nc}, cnonce=\"{cnonce}\""));
        }
        if !self.opaque.is_empty() {
            out.push_str(&format!(", opaque=\"{}\"", self.opaque));
        }
        Some(out)
    }
}

/// `key=value, key="quoted, value"` pairs, the keys in lower case.
fn params(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = text.trim_start();
    while let Some((key, after)) = rest.split_once('=') {
        let key = key
            .trim_matches(|c: char| c == ',' || c.is_whitespace())
            .to_ascii_lowercase();
        let after = after.trim_start();
        let value;
        if let Some(quoted) = after.strip_prefix('"') {
            let mut text = String::new();
            let mut end = quoted.len();
            let mut escaped = false;
            for (i, c) in quoted.char_indices() {
                match c {
                    _ if escaped => {
                        text.push(c);
                        escaped = false;
                    }
                    '\\' => escaped = true,
                    '"' => {
                        end = i + 1;
                        break;
                    }
                    _ => text.push(c),
                }
            }
            value = text;
            rest = &quoted[end..];
        } else {
            let end = after.find(',').unwrap_or(after.len());
            value = after[..end].trim().to_string();
            rest = &after[end..];
        }
        out.push((key, value));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The worked example of RFC 2617, section 3.5.
    #[test]
    fn answers_a_digest_challenge() {
        let mut c = Challenge::read(
            "Basic realm=\"x\", Digest realm=\"testrealm@host.com\", qop=\"auth,auth-int\", \
             nonce=\"dcd98b7102dd2f0e8b11d0f600bfb0c093\", \
             opaque=\"5ccc069c403ebaf9f0171e9517f40e41\"",
        )
        .unwrap();
        c.count = 1;
        let a = c
            .answer(
                "GET",
                "/dir/index.html",
                "Mufasa",
                "Circle Of Life",
                "0a4f113b",
            )
            .unwrap();
        assert!(
            a.contains("response=\"6629fae49393a05397450978507c4ef1\""),
            "{a}"
        );
        assert!(a.contains("nc=00000001") && a.contains("opaque=\"5ccc069c"));
        assert!(Challenge::read("Basic realm=\"x\"").is_none());
        assert!(Challenge::read("Digest realm=\"x\", nonce=\"1\", algorithm=TOTAL").is_none());
    }

    #[test]
    fn a_password_waits_to_be_asked_for_without_tls() {
        let http = Http::new(
            SignIn::Password {
                user: "ann".into(),
                password: "pw".into(),
            },
            false,
        )
        .unwrap();
        let plain = Url::parse("http://dav.example.org/").unwrap();
        let tls = Url::parse("https://dav.example.org/").unwrap();
        assert!(http.authorization("GET", &plain).is_none());
        assert_eq!(
            http.authorization("GET", &tls).as_deref(),
            Some("Basic YW5uOnB3")
        );
        assert!(http.take_challenge(&["Basic realm=\"x\"".into()], false));
        assert!(http.authorization("GET", &plain).is_some());
        // Sent and turned down: the password is wrong.
        assert!(!http.take_challenge(&["Basic realm=\"x\"".into()], true));
        // A token never goes out in the clear.
        let http = Http::new(SignIn::Token("t".into()), false).unwrap();
        assert!(http.authorization("GET", &plain).is_none());
        assert!(!http.take_challenge(&["Basic realm=\"x\"".into()], true));
    }

    #[test]
    fn redirects_never_leave_tls() {
        let u = |s: &str| Url::parse(s).unwrap();
        assert!(may_follow(&u("https://a.org/"), &u("https://b.org/dav")));
        assert!(may_follow(&u("http://a.org/"), &u("https://a.org/dav")));
        assert!(may_follow(&u("http://a.org/"), &u("http://a.org/dav")));
        assert!(!may_follow(&u("https://a.org/"), &u("http://a.org/dav")));
        assert!(!may_follow(&u("http://a.org/"), &u("http://b.org/dav")));
    }

    #[test]
    fn the_servers_own_words_are_shown() {
        let sabre =
            "<?xml version=\"1.0\"?><d:error xmlns:d=\"DAV:\" xmlns:s=\"http://sabredav.org/ns\">\
                     <s:exception>Sabre\\DAV\\Exception\\Forbidden</s:exception>\
                     <s:message>This book is read only</s:message></d:error>";
        assert_eq!(
            http_error(403, sabre),
            "The server answered 403: This book is read only"
        );
        assert_eq!(
            http_error(400, "{\"error\":{\"message\":\"Too many phones\"}}"),
            "The server answered 400: Too many phones"
        );
        assert_eq!(http_error(500, "<html>"), "The server answered 500.");
    }
}
