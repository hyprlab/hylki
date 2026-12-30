//! Rendering a fetched message for the reader: the body HTML, the sender
//! check with any OpenPGP verdict, and the attachment list.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::models::{Attachment, SenderCheck};
use crate::worker::render::attachments::extract_attachments;
use crate::worker::render::body::extract_plain;
use crate::worker::{extract_body, wrap_plain, WorkerEvent};

pub(super) mod attachments;
pub(super) mod body;
#[cfg(test)]
mod tests;

/// Settings → Reading → Always display in plain text (#747): mail sent with a
/// plain-text version renders as that. Off, nothing else is parsed.
static PREFER_PLAIN: AtomicBool = AtomicBool::new(false);

pub(crate) fn set_prefer_plain(on: bool) {
    PREFER_PLAIN.store(on, Ordering::Relaxed);
}

/// The body the reader shows for `raw`: its plain-text version when
/// `prefer_plain` and it has one.
fn reader_body(raw: &[u8], prefer_plain: bool) -> String {
    if prefer_plain {
        if let Some(plain) = extract_plain(raw) {
            return plain;
        }
    }
    // The reader uses this prefix only for a reduced copy from disk.
    // A sender must not be able to trigger repeated requests for the original.
    let mut html = extract_body(raw);
    if html.starts_with(crate::cache::REDUCED_BODY) {
        html.insert(0, ' ');
    }
    html
}

/// The body of a message attached to another (#778), which is shown without
/// being opened: GnuPG is never asked.
pub(crate) fn render_attached(raw: &[u8]) -> String {
    reader_body(raw, PREFER_PLAIN.load(Ordering::Relaxed))
}

/// What a raw message renders to: body HTML, the sender check (carrying the
/// OpenPGP or S/MIME verdict, #133, when the message had any), and whether it has
/// attachments. An encrypted message is decrypted through the user's GnuPG
/// here, which may raise the agent's passphrase prompt — so this runs only
/// for an explicit open, never for the background prefetch. `mailbox` is the
/// address of the account the message came to, `None` for a file.
pub(crate) fn render_raw(
    raw: &[u8],
    mailbox: Option<&str>,
) -> (String, SenderCheck, bool) {
    let (body, check, files) = render_with_attachments(raw, mailbox);
    (body, check, !files.is_empty())
}

/// Keep the files we already decode for the paperclip when a download needs both.
pub(super) fn render_with_attachments(
    raw: &[u8],
    mailbox: Option<&str>,
) -> (String, SenderCheck, Vec<Attachment>) {
    let mut check = crate::mail::verify::check_sender(raw);
    let prefer_plain = PREFER_PLAIN.load(Ordering::Relaxed);
    match crate::mail::protected::unwrap_message(raw) {
        Some(mut u) => {
            // Gossip only comes from inside a decrypted message.
            let decrypted = u.inner.as_deref().filter(|_| u.status.decrypted);
            crate::mail::pgp::learn::observe(raw, decrypted, &check, mailbox);
            if check.trust != crate::models::SenderTrust::Pass {
                // The reader does not offer the key of a sender nobody
                // vouched for (see also `Vouchers::gate`).
                u.status.autocrypt = None;
            }
            let body = match &u.inner {
                Some(inner) if u.status.remote_blocked() => {
                    without_remote(&reader_body(inner, prefer_plain))
                }
                Some(inner) => reader_body(inner, prefer_plain),
                None => wrap_plain(&pgp_notice(&u.status)),
            };
            let files = u
                .inner
                .as_deref()
                .map(extract_attachments)
                .unwrap_or_default();
            check.pgp = Some(u.status);
            (body, check, files)
        }
        None => {
            crate::mail::pgp::learn::observe(raw, None, &check, mailbox);
            (
                reader_body(raw, prefer_plain),
                check,
                extract_attachments(raw),
            )
        }
    }
}

/// A body whose remote content is never loaded, whatever the user allows:
/// the addresses are taken out here, so that nothing made from it (the
/// reader, a print, a quote in a reply) has any, and the mark has the reader
/// close the message's frame to the network as well.
fn without_remote(body: &str) -> String {
    format!(
        "{}{NO_REMOTE_MARK}",
        crate::ui::message_view::strip_remote(body)
    )
}

/// What [`without_remote`] leaves at the end of a body.
pub(crate) const NO_REMOTE_MARK: &str = "<!--hylki-no-remote-->";

/// The reader's stand-in for a message that could not be decrypted.
fn pgp_notice(status: &crate::models::PgpStatus) -> String {
    let mut text = status.summary();
    for n in &status.notes {
        text.push('\n');
        text.push_str(n);
    }
    // On a line of its own, so it selects and copies cleanly (#792).
    if let Some(command) = &status.fix_command {
        text.push_str("\n\n");
        text.push_str(command);
    }
    text
}

/// Whether a rendered body may go into the cache: never for anything
/// OpenPGP, or encrypted. An encrypted message's plaintext lives only in the reader, and
/// a failed decryption is retried at the next open. A signed one is fetched
/// and verified afresh each time too, so importing or trusting the sender's
/// key changes the verdict at the next open — a cached verdict would be the
/// keyring as it stood the first time, for ever. S/MIME needs no such care
/// (#847): what is cached is that the signature fits, and how its
/// certificate stands is looked up each time (see `mail::smime::standing`).
pub(super) fn body_cacheable(check: &SenderCheck) -> bool {
    check.pgp.as_ref().is_none_or(status_cacheable)
}

/// A message opened from its raw bytes. A protected body stays in the
/// reader, but the sender verdict and any corrected paperclip still travel
/// with it.
pub(super) fn deliver_body(
    raw: Result<Vec<u8>, String>,
    cache: Option<&crate::cache::Cache>,
    (account_id, mailbox): (u32, &str),
    path: &str,
    uid: u32,
    message_id: u32,
    emit: &impl Fn(WorkerEvent),
) {
    let raw = match raw {
        Ok(raw) => raw,
        Err(e) => {
            emit(WorkerEvent::BodyFailed {
                path: path.to_string(),
                message_id,
            });
            emit(WorkerEvent::net_error(crate::i18n::i18n_f(
                "Could not load message: {e}",
                &[("e", &e)],
            )));
            return;
        }
    };
    let (body, check, has) = render_raw(&raw, Some(mailbox));
    let files = files_found(cache, (account_id, path, uid), message_id, &check, has);
    if let Some(c) = cache {
        if body_cacheable(&check) {
            c.save_body(account_id, path, uid, &body);
        }
        c.save_sender_check(account_id, path, uid, &check);
    }
    emit(WorkerEvent::Body {
        message_id,
        path: path.to_string(),
        body,
    });
    emit(WorkerEvent::SenderChecked {
        message_id,
        path: path.to_string(),
        check,
    });
    if let Some(files) = files {
        emit(files);
    }
}

/// What to say of the files in a message opened out of its encryption or
/// signature, which the list could only guess at from the outside; kept in
/// the cache too. `None` for any other message.
fn files_found(
    cache: Option<&crate::cache::Cache>,
    (account_id, path, uid): (u32, &str, u32),
    message_id: u32,
    check: &crate::models::SenderCheck,
    has: bool,
) -> Option<WorkerEvent> {
    check.pgp.as_ref()?;
    if let Some(c) = cache {
        c.set_has_attachment(account_id, path, uid, has);
    }
    let path = path.to_string();
    Some(if has {
        WorkerEvent::HasAttachments {
            path,
            message_id,
            found: None,
        }
    } else {
        WorkerEvent::NoAttachments { path, message_id }
    })
}

fn status_cacheable(status: &crate::models::PgpStatus) -> bool {
    status.smime.is_some() && !status.encrypted
}
