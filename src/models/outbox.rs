//! Messages waiting in the outbox.

use super::message::Message;
use crate::i18n::{i18n, i18n_f, ni18n_f};

/// A message that could not be sent and is waiting in the Outbox.
///
/// The built MIME bytes are stored rather than the composed fields: a retry has
/// to send exactly what was composed, and the attachments' files may be gone by
/// then — under Flatpak the portal paths handed to the file chooser expire.
/// `from_addr` and `rcpts` are the SMTP envelope, which is not always what the
/// headers say (Bcc is in the envelope only).
#[derive(Debug, Clone)]
pub(crate) struct OutboxItem {
    pub(crate) id: u32,
    pub(crate) account_id: u32,
    /// Envelope sender.
    pub(crate) from_addr: String,
    /// Envelope recipients (To + Cc + Bcc), one per line as stored.
    pub(crate) rcpts: Vec<String>,
    /// Header recipients, for display ("Ada Lovelace, bob@example.com").
    pub(crate) recipients: String,
    pub(crate) subject: String,
    pub(crate) preview: String,
    pub(crate) raw: Vec<u8>,
    /// The account's Sent folder at queue time, appended to once it goes out.
    pub(crate) sent_path: Option<String>,
    /// Unix seconds when it was first queued.
    pub(crate) queued_at: i64,
    pub(crate) attempts: u32,
    /// Why the last attempt failed, shown in the list.
    pub(crate) last_error: String,
    /// Send Later (#145): unix seconds it is due; `None` goes as soon as it can.
    pub(crate) send_at: Option<i64>,
    /// The Message-ID of the message a forward forwards, to mark once it
    /// goes (#454); a reply's original is in its own In-Reply-To.
    pub(crate) forwards: String,
    /// The copy to file in Sent, when it is not `raw` (#847).
    pub(crate) sent_raw: Option<Vec<u8>>,
    /// This is a Bcc recipient's own copy of the message with this id,
    /// which has gone: nothing is filed in Sent for it.
    pub(crate) bcc_of: Option<u32>,
    /// Set only for a message still on its way out (#434), never stored:
    /// what it is doing ("Sending…"), shown instead of how long it waited.
    pub(crate) status: String,
}

impl OutboxItem {
    /// Whether the server turned the message itself down the last time, so
    /// that sending it again as it is gets the same answer. Read from the
    /// reason kept with it, which messages queued by an earlier Hylki have
    /// too: an SMTP 5xx other than a failed sign-in (see `smtp_refused`), or
    /// a JMAP submission refused.
    pub(crate) fn refused(&self) -> bool {
        self.last_error
            .strip_prefix("permanent error (")
            .is_some_and(|code| !code.starts_with("53"))
            || self
                .last_error
                .starts_with(crate::worker::SUBMISSION_REFUSED)
    }

    /// "Waiting since 10 minutes ago" — what the reader shows where a received
    /// message shows its date, since an unsent message has no send time yet.
    pub(crate) fn waiting_label(queued_at: i64) -> String {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(queued_at);
        let secs = (now - queued_at).max(0);
        let ago = match secs {
            s if s < 90 => i18n("just now"),
            s if s < 3600 => ni18n_f(
                "{n} minute ago",
                "{n} minutes ago",
                (s / 60) as u32,
                &[("n", &(s / 60).to_string())],
            ),
            s if s < 7200 => i18n("an hour ago"),
            s if s < 86400 => ni18n_f(
                "{n} hour ago",
                "{n} hours ago",
                (s / 3600) as u32,
                &[("n", &(s / 3600).to_string())],
            ),
            s if s < 172_800 => i18n("yesterday"),
            s => ni18n_f(
                "{n} day ago",
                "{n} days ago",
                (s / 86400) as u32,
                &[("n", &(s / 86400).to_string())],
            ),
        };
        i18n_f("Queued {ago}", &[("ago", &ago)])
    }

    /// The queued message as a list row. Everything the list needs is stored with
    /// the message, so the Outbox reads as an ordinary folder: same list, same
    /// reader, same sorting. `folder_id` is `OUTBOX_FOLDER_ID`, which no real
    /// folder uses, so a row can always be traced back here.
    pub(crate) fn as_message(&self) -> Message {
        Message {
            id: self.id,
            account_id: self.account_id,
            folder_id: OUTBOX_FOLDER_ID,
            uid: self.id,
            // The list's headline column is the sender everywhere else; for
            // unsent mail the useful name is who it is going to.
            from_name: if self.recipients.trim().is_empty() {
                i18n("(no recipients)")
            } else {
                self.recipients.clone()
            },
            from_addr: self.from_addr.clone(),
            reply_to: String::new(),
            reply_to_name: String::new(),
            to: self.recipients.clone(),
            cc: String::new(),
            bcc: String::new(),
            subject: if self.subject.trim().is_empty() {
                i18n("(no subject)")
            } else {
                self.subject.clone()
            },
            // The row's one line of context: how long it has been stuck and what
            // is stopping it, falling back to the body when nothing has failed
            // yet (a message queued while offline never got an error).
            preview: if !self.status.is_empty() {
                self.status.clone()
            } else {
                // A scheduled message says when it goes, until it is due.
                let waiting = match self.send_at {
                    Some(at) if at > crate::datefmt::now() => i18n_f(
                        "Scheduled for {when}",
                        &[("when", &crate::datefmt::date_time(at))],
                    ),
                    _ => Self::waiting_label(self.queued_at),
                };
                let attempts = match self.attempts {
                    0 | 1 => String::new(),
                    n => format!(" · {n} attempts"),
                };
                let reason = if self.last_error.trim().is_empty() {
                    match self.preview.trim() {
                        p if crate::models::preview_is_encrypted(p) => i18n("Encrypted message"),
                        p => p.to_string(),
                    }
                } else {
                    self.last_error.trim().to_string()
                };
                if reason.is_empty() {
                    format!("{waiting}{attempts}")
                } else {
                    format!("{waiting}{attempts} · {reason}")
                }
            },
            body: String::new(),
            date: String::new(),
            timestamp: self.send_at.unwrap_or(self.queued_at),
            // Never dimmed as read: it is still waiting to go out.
            unread: true,
            starred: false,
            answered: false,
            forwarded: false,
            keywords: Vec::new(),
            has_attachment: false,
            message_id: String::new(),
            references: String::new(),
            importance: Default::default(),
            due: 0,
            labels: Vec::new(),
        }
    }
}

/// Folder id for the Outbox's synthetic rows. Real folders are numbered from 1
/// by the worker, so this can't collide.
pub(crate) const OUTBOX_FOLDER_ID: u32 = u32::MAX;
