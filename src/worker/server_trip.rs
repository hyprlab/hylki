//! How a trip to an account's server went, for the sidebar's warning on an
//! account whose mail is not coming in (#915). Only what says something about
//! the account as a whole is reported: signing in, and listing or syncing a
//! folder. One message that could not be loaded is not.

use crate::worker::WorkerEvent;

/// What the last trip to the server came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ServerTrip {
    /// It answered, signed in and all.
    Reached,
    /// It did not, or not with what was asked. The next try may fare better.
    Failed(String),
    /// It turned the sign-in down: trying again changes nothing.
    SignInRefused(String),
}

/// Report a failed trip: the status bar's error, and the account's state.
/// `refused` says the server turned the sign-in itself down.
pub(super) fn trip_failed(emit: &impl Fn(WorkerEvent), refused: bool, text: String) {
    emit(WorkerEvent::Server(if refused {
        ServerTrip::SignInRefused(text.clone())
    } else {
        ServerTrip::Failed(text.clone())
    }));
    emit(WorkerEvent::net_error(text));
}

/// A connection that failed because the server turned the sign-in down.
#[derive(Debug)]
pub(super) struct SignInRefused(pub(super) String);

impl std::fmt::Display for SignInRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SignInRefused {}

/// Whether a server's no to a sign-in is about the moment rather than the
/// name and password: RFC 5530's and RFC 2449/3206's codes for a server that
/// is busy, and the wording used without them.
pub(super) fn refused_for_now(reply: &str) -> bool {
    let r = reply.to_ascii_lowercase();
    [
        "[limit]",
        "[unavailable]",
        "[inuse]",
        "[in-use]",
        "[serverbug]",
        "[login-delay]",
        "[sys/temp]",
        "rate limit",
        "too many",
        "temporar",
        "try again later",
    ]
    .iter()
    .any(|w| r.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_busy_server_is_not_a_refused_sign_in() {
        for reply in [
            "no response: code: None, info: Some(\"[LIMIT] LOGIN Rate limit hit.\")",
            "[UNAVAILABLE] Temporary authentication failure.",
            "-ERR [IN-USE] Mailbox is open elsewhere",
            "-ERR [SYS/TEMP] not now",
            "Too many simultaneous connections",
        ] {
            assert!(refused_for_now(reply), "{reply}");
        }
        for reply in [
            "no response: code: None, info: Some(\"[AUTHENTICATIONFAILED] Invalid credentials\")",
            "-ERR [AUTH] Invalid login",
            "-ERR authorization failed",
        ] {
            assert!(!refused_for_now(reply), "{reply}");
        }
    }
}
