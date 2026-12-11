//! Desktop (system) notifications via GNotification.
//!
//! Uses the running `gtk::Application`'s `send_notification`, which routes through
//! the desktop notification portal automatically under Flatpak. The click actions
//! ([`PRESENT_ACTION`], [`OPEN_MESSAGE_ACTION`]) are registered on the application
//! in `app/notifications.rs` (they need the app's message channel to navigate).

use crate::i18n::{i18n, i18n_f};
use gtk::gio;
use gtk::prelude::*;

/// App action (bare name) that raises the main window. Used by error alerts.
pub(crate) const PRESENT_ACTION: &str = "present-window";
/// App action (bare name) that raises the window and opens a specific message.
/// Its target is a `(account_id, folder_id, message_id)` `(uuu)` variant.
pub(crate) const OPEN_MESSAGE_ACTION: &str = "open-message";
/// Notification button actions (#38): act on the notified message without
/// raising the window. Same `(uuu)` target as [`OPEN_MESSAGE_ACTION`].
pub(crate) const MARK_READ_ACTION: &str = "notify-mark-read";
pub(crate) const ARCHIVE_ACTION: &str = "notify-archive";
pub(crate) const DELETE_ACTION: &str = "notify-delete";
/// These two raise the window as well: a composer needs it.
pub(crate) const REPLY_ACTION: &str = "notify-reply";
pub(crate) const FORWARD_ACTION: &str = "notify-forward";
pub(crate) const SPAM_ACTION: &str = "notify-spam";
/// The verification code's button: copies the code from a small window of
/// its own (`crate::ui::code_copied`), not the main one. Its target is
/// `(account_id, folder_id, message_id, code)`, `(uuus)`.
pub(crate) const COPY_CODE_ACTION: &str = "notify-copy-code";
/// App action (bare name) that raises the window and the newest composer:
/// the click on a "message ready" alert ([`compose_ready`]).
pub(crate) const PRESENT_COMPOSE_ACTION: &str = "present-compose";

const COMPOSE_READY_ID: &str = "vireo-compose-ready";
/// Whether a [`compose_ready`] alert is (or may be) showing, so that
/// withdrawing it costs nothing on the focus changes where there is none.
static COMPOSE_READY_POSTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Build the (title, body) for a new-mail notification. `others` is how many
/// *additional* new messages arrived beyond the newest one shown.
///
/// With `show_content` off, neither the sender nor the subject appears: a
/// notification is drawn on the lock screen by default on GNOME, where a shoulder
/// is all it takes to read who is writing to you about what.
fn compose_new_mail(
    from: &str,
    subject: &str,
    others: usize,
    show_content: bool,
) -> (String, String) {
    if !show_content {
        return (
            if others == 0 {
                i18n("New message")
            } else {
                format!("{} new messages", others + 1)
            },
            String::new(),
        );
    }
    if others == 0 {
        (
            if from.is_empty() {
                i18n("New message")
            } else {
                from.to_string()
            },
            subject.to_string(),
        )
    } else {
        (
            format!("{} new messages", others + 1),
            // Lead with the newest so the summary is still informative.
            if subject.is_empty() {
                from.to_string()
            } else {
                format!("{from} — {subject}")
            },
        )
    }
}

/// Notification id for an account's new-mail toast (one per account, so a later
/// batch replaces the previous rather than stacking).
fn mail_id(account_id: u32) -> String {
    format!("hylki-mail-{account_id}")
}

/// What a new-mail notification is about: the newest message, and how many
/// came with it.
#[derive(Clone, Debug)]
pub(crate) struct MailNotice {
    pub(crate) account_id: u32,
    /// The folder the click opens, and the buttons act in.
    pub(crate) folder_id: u32,
    pub(crate) message_id: u32,
    /// The message's UID in that folder: its body, fetched after the
    /// notification went up, is matched by it.
    pub(crate) uid: u32,
    pub(crate) from: String,
    pub(crate) from_addr: String,
    pub(crate) subject: String,
    /// How many *other* new messages arrived with it.
    pub(crate) others: usize,
    /// Whether the message still sits in `folder_id` (as opposed to having
    /// been filed elsewhere by a mail filter, where `folder_id` is only the
    /// folder to show); the action buttons need that to act on the right
    /// message.
    pub(crate) in_place: bool,
    /// The verification code it delivers, when one was found.
    pub(crate) code: Option<String>,
    /// Posted for its code alone, Desktop notifications being off: no
    /// sound and none of the user's buttons, which that switch dims.
    pub(crate) code_only: bool,
}

thread_local! {
    /// The notification up for each account, as it was posted: the body
    /// of its message may still bring a verification code, and the
    /// notification is then posted again with it.
    static NOTICES: std::cell::RefCell<std::collections::HashMap<u32, MailNotice>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Post (or replace) the new-mail notification for an account. Clicking it
/// opens the newest message in the main window.
pub(crate) fn new_mail(notice: MailNotice) {
    post_mail(notice, true);
}

/// The message whose body may still bring a code for the notification up
/// for this account, as `(folder_id, uid, from_addr, subject)`: only a
/// notification about one message, that has no code yet.
pub(crate) fn code_wanted(account_id: u32) -> Option<(u32, u32, String, String)> {
    NOTICES.with(|n| {
        n.borrow()
            .get(&account_id)
            .filter(|n| n.others == 0 && n.code.is_none())
            .map(|n| (n.folder_id, n.uid, n.from_addr.clone(), n.subject.clone()))
    })
}

/// How long a message waits for its body to bring a code worth a
/// notification of its own: codes expire within minutes.
const AWAIT_CODE_FOR: std::time::Duration = std::time::Duration::from_secs(15 * 60);

thread_local! {
    /// New mail with no code in what was downloaded yet, Desktop
    /// notifications being off: a code in its body, when the body comes
    /// in, is notified then. By (account, folder, UID).
    static AWAITED: std::cell::RefCell<std::collections::HashMap<(u32, u32, u32), (MailNotice, std::time::Instant)>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Keep a new message whose body may yet bring a code (see [`AWAITED`]).
pub(crate) fn await_code(notice: MailNotice) {
    AWAITED.with(|a| {
        let mut a = a.borrow_mut();
        a.retain(|_, (_, since)| since.elapsed() < AWAIT_CODE_FOR);
        a.insert(
            (notice.account_id, notice.folder_id, notice.uid),
            (notice, std::time::Instant::now()),
        );
    });
}

/// The message whose body just came in, if it was waiting for a code: it
/// waits no longer either way.
pub(crate) fn take_awaited(account_id: u32, folder_id: u32, uid: u32) -> Option<MailNotice> {
    AWAITED
        .with(|a| a.borrow_mut().remove(&(account_id, folder_id, uid)))
        .filter(|(_, since)| since.elapsed() < AWAIT_CODE_FOR)
        .map(|(notice, _)| notice)
}

/// The body of the notified message brought a verification code: post the
/// notification again, with the code and its button, and without a second
/// sound.
pub(crate) fn add_code(account_id: u32, folder_id: u32, uid: u32, code: String) {
    let notice = NOTICES.with(|n| {
        n.borrow()
            .get(&account_id)
            .filter(|n| n.folder_id == folder_id && n.uid == uid && n.code.is_none())
            .cloned()
    });
    if let Some(mut notice) = notice {
        tracing::info!("notification: a verification code turned up in the body");
        notice.code = Some(code);
        post_mail(notice, false);
    }
}

fn post_mail(notice: MailNotice, with_sound: bool) {
    let MailNotice {
        account_id,
        folder_id,
        message_id,
        others,
        in_place,
        ..
    } = notice;
    let with_sound = with_sound && !notice.code_only;
    let show_content = crate::config::load_privacy().notification_content;
    let (title, mut body) = compose_new_mail(&notice.from, &notice.subject, others, show_content);
    // Only on a notification about one message: on a summary of several,
    // which message the code is from would be anybody's guess.
    let code = notice.code.as_deref().filter(|_| others == 0);
    if let Some(code) = code.filter(|_| show_content) {
        // First, where a banner cut short still shows it. Hidden with the
        // rest of the content: GNOME draws notifications on the lock screen.
        let line = i18n_f("Verification code: {code}", &[("code", code)]);
        body = if body.is_empty() {
            line
        } else {
            format!("{line}\n{body}")
        };
    }
    let n = gio::Notification::new(&title);
    if !body.is_empty() {
        n.set_body(Some(&body));
    }
    n.set_priority(gio::NotificationPriority::Normal);
    let target = (account_id, folder_id, message_id).to_variant();
    n.set_default_action_and_target_value(&format!("app.{OPEN_MESSAGE_ACTION}"), Some(&target));
    let mut room = crate::config::NotificationButtons::MAX;
    // The code's button comes first and takes the place of the last of
    // the user's three. It needs nothing of where the message is.
    if let Some(code) = code {
        let copy_target = (account_id, folder_id, message_id, code.to_string()).to_variant();
        n.add_button_with_target_value(
            &i18n("Copy Code"),
            &format!("app.{COPY_CODE_ACTION}"),
            Some(&copy_target),
        );
        room -= 1;
    }
    // Action buttons (#38), only when the notification covers exactly one
    // message — on a "3 new messages" summary, "Mark as Read" acting on just
    // the newest would do less than it says — and only when that message is
    // still where the buttons will look for it. Which appear, up to three,
    // is the user's choice (#244).
    if others == 0 && in_place && !notice.code_only {
        use crate::config::NotificationButton;
        let buttons = crate::config::load_notification_buttons();
        for button in NotificationButton::ALL
            .into_iter()
            .filter(|b| buttons.get(*b))
            .take(room)
        {
            let (label, action) = match button {
                NotificationButton::MarkRead => (i18n("Mark as Read"), MARK_READ_ACTION),
                NotificationButton::Archive => (i18n("Archive"), ARCHIVE_ACTION),
                NotificationButton::Delete => (i18n("Delete"), DELETE_ACTION),
                NotificationButton::Reply => (i18n("Reply"), REPLY_ACTION),
                NotificationButton::Forward => (i18n("Forward"), FORWARD_ACTION),
                NotificationButton::Spam => (i18n("Mark as Spam"), SPAM_ACTION),
            };
            n.add_button_with_target_value(&label, &format!("app.{action}"), Some(&target));
        }
    }
    let face_addr = notice.from_addr.clone();
    NOTICES.with(|m| m.borrow_mut().insert(account_id, notice));
    let serial = next_mail_serial(account_id);
    WAITING.with(|w| w.borrow_mut().insert(account_id, (folder_id, message_id)));
    let post = move |icon: Option<gio::Icon>| {
        // A later batch, or the mail read meanwhile, has the last word.
        if MAIL_SERIAL.with(|m| m.borrow().get(&account_id) != Some(&serial)) {
            return;
        }
        WAITING.with(|w| w.borrow_mut().remove(&account_id));
        if let Some(icon) = icon {
            n.set_icon(&icon);
        }
        send_mail(account_id, &n);
        POSTED.with(|p| p.borrow_mut().insert(account_id, (folder_id, message_id)));
        if with_sound {
            sound_for_new_mail();
        }
    };
    // The sender's face (#693), beside the sender's name: hidden content
    // hides who wrote. A summary of several messages names its newest
    // sender, so it wears that sender's face: mail waiting at startup comes
    // as summaries, and was left faceless while the list showed faces.
    if show_content {
        crate::desktop::notify_face::with_face(&face_addr, post);
    } else {
        post(None);
    }
}

/// Post an account's new-mail notification, in place of the one up for it:
/// an earlier batch's, or this one before its code came in.
///
/// Through the portal the one up is taken down first. Plasma's portal does
/// not replace a notification posted again under its id: the first stays on
/// screen beside the second, and can no longer be withdrawn (#693). GNOME's
/// takes the old one down itself, so nothing changes there. Outside the
/// Flatpak the desktop updates the notification where it is, which is left
/// to it.
fn send_mail(account_id: u32, n: &gio::Notification) {
    let up = POSTED.with(|p| p.borrow().contains_key(&account_id));
    if up && crate::desktop::platform::is_flatpak() {
        relm4::main_application().withdraw_notification(&mail_id(account_id));
    }
    send(&mail_id(account_id), n);
}

thread_local! {
    /// The newest new-mail notification asked for, by account: one waiting
    /// for its sender's face must not land over a newer one, nor come back
    /// once the mail it is about has been read.
    static MAIL_SERIAL: std::cell::RefCell<std::collections::HashMap<u32, u64>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

fn next_mail_serial(account_id: u32) -> u64 {
    MAIL_SERIAL.with(|m| {
        let mut m = m.borrow_mut();
        let serial = m.get(&account_id).map_or(0, |s| s.wrapping_add(1));
        m.insert(account_id, serial);
        serial
    })
}

/// The sound for new mail, if Settings asks for one and the desktop does
/// not ask for quiet. Part of [`new_mail`]; on its own while the window is
/// in front, where no notification is posted (#337).
pub(crate) fn sound_for_new_mail() {
    match crate::config::new_mail_sound() {
        None => tracing::debug!("new-mail sound: switched off"),
        Some(_) if crate::desktop::session::quiet() => {
            tracing::info!("new-mail sound: not played, Do Not Disturb is on");
        }
        Some(sound) => play_sound(&sound, false),
    }
}

thread_local! {
    /// What each account's new-mail notification points at, (folder,
    /// message id), while it is up: once that mail is read, or its folder
    /// has nothing unread, the notification is stale (#333).
    static POSTED: std::cell::RefCell<std::collections::HashMap<u32, (u32, u32)>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

thread_local! {
    /// The same for a notification asked for and not up yet, waiting for
    /// its sender's face: mail read meanwhile is not announced.
    static WAITING: std::cell::RefCell<std::collections::HashMap<u32, (u32, u32)>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// The (folder, message id) an account's new-mail notification points at,
/// if one is up or about to be: the newest asked for.
pub(crate) fn posted_for(account_id: u32) -> Option<(u32, u32)> {
    WAITING
        .with(|w| w.borrow().get(&account_id).copied())
        .or_else(|| POSTED.with(|p| p.borrow().get(&account_id).copied()))
}

thread_local! {
    /// The sound playing, its number and when it started, held until it
    /// ends: a dropped player stops mid-play.
    static SOUND: std::cell::RefCell<Option<(crate::desktop::sound::Player, u64, std::time::Instant)>> =
        const { std::cell::RefCell::new(None) };
    /// The number the next sound gets, so a late end cannot let go of the
    /// sound that replaced it.
    static SOUND_SERIAL: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How long a playing sound holds off the next one. Notifications from
/// accounts syncing together land within a second or two of each other; a
/// sound that has not ended after this never will (#337), and must not
/// silence every sound after it.
const HOLD_OFF: std::time::Duration = std::time::Duration::from_secs(10);

/// Play the new-mail sound (#292). The notification itself goes through the
/// portal, which has no way to carry a sound of the app's choosing, so the
/// app plays it. Several accounts syncing at once post several
/// notifications; a sound still playing is left to finish rather than
/// stacked with copies of itself. `restart` is Settings' Play button, which
/// starts over.
///
/// Every step is logged: the sound is the one thing a notification does that
/// leaves no trace on screen, so an exported log is all there is to go on
/// when someone hears nothing (#337).
pub(crate) fn play_sound(sound: &crate::config::SoundSource, restart: bool) {
    SOUND.with(|slot| {
        let mut slot = slot.borrow_mut();
        if !restart {
            if let Some((_, _, since)) = slot.as_ref() {
                let age = since.elapsed();
                if age < HOLD_OFF {
                    tracing::info!(
                        "new-mail sound: skipped, the previous one has been playing for {:.1} s",
                        age.as_secs_f32()
                    );
                    return;
                }
                tracing::warn!(
                    "new-mail sound: the previous one has said playing for {:.0} s without ending; playing anyway",
                    age.as_secs_f32()
                );
            }
        }
        // Stop the old one before the new one opens its audio stream.
        *slot = None;
        let (uri, what) = match sound {
            crate::config::SoundSource::Resource(path) => {
                let name = path.rsplit('/').next().unwrap_or(path).trim_end_matches(".ogg");
                (format!("resource://{path}"), format!("{name} (built-in)"))
            }
            crate::config::SoundSource::File(path) => (
                gio::File::for_path(path).uri().to_string(),
                path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned()),
            ),
        };
        tracing::info!(
            "new-mail sound: playing {what} {}",
            if restart { "from Settings" } else { "for new mail" }
        );
        let started = std::time::Instant::now();
        let serial = SOUND_SERIAL.with(|s| {
            let n = s.get().wrapping_add(1);
            s.set(n);
            n
        });
        let played = crate::desktop::sound::Player::play(&uri, move |end| {
            match end {
                crate::desktop::sound::End::Finished => tracing::info!(
                    "new-mail sound: finished after {:.1} s",
                    started.elapsed().as_secs_f32()
                ),
                crate::desktop::sound::End::Failed(e) => tracing::warn!("new-mail sound: {e}"),
            }
            // Let go of it once it has played, or its audio stream stays
            // open for as long as the app runs. Not from inside the bus
            // signal that is telling us.
            gtk::glib::idle_add_local_once(move || {
                SOUND.with(|slot| {
                    let mut slot = slot.borrow_mut();
                    if slot.as_ref().is_some_and(|(_, n, _)| *n == serial) {
                        *slot = None;
                    }
                });
            });
        });
        match played {
            Ok(player) => *slot = Some((player, serial, started)),
            Err(e) => tracing::warn!("new-mail sound: {e}"),
        }
    });
}

/// Withdraw an account's new-mail notification (once its mail has been read).
pub(crate) fn withdraw_mail(account_id: u32) {
    next_mail_serial(account_id);
    relm4::main_application().withdraw_notification(&mail_id(account_id));
    POSTED.with(|p| p.borrow_mut().remove(&account_id));
    WAITING.with(|w| w.borrow_mut().remove(&account_id));
    NOTICES.with(|n| n.borrow_mut().remove(&account_id));
}

/// Post a genuine error alert (e.g. send/auth failure).
pub(crate) fn error(account_id: u32, title: &str, body: &str) {
    let n = gio::Notification::new(title);
    if !body.is_empty() {
        n.set_body(Some(body));
    }
    n.set_priority(gio::NotificationPriority::High);
    n.set_default_action(&format!("app.{PRESENT_ACTION}"));
    send(&format!("hylki-error-{account_id}"), &n);
}

/// An event's alarm (#715): what, and when or where. One per occurrence
/// and alarm, so a second alarm for the same event replaces the first.
pub(crate) fn event_reminder(id: &str, title: &str, body: &str) {
    let n = gio::Notification::new(title);
    if !body.is_empty() {
        n.set_body(Some(body));
    }
    n.set_priority(gio::NotificationPriority::High);
    n.set_default_action(&format!("app.{PRESENT_ACTION}"));
    send(&format!("hylki-event-{id}"), &n);
}

/// A read receipt came back (#520): who read which message. A click opens
/// the message read, `open` as `(account, folder, message)`, or raises the
/// window when it is not to be found. One per message, so a second reader
/// replaces the first's alert rather than stacking under it.
pub(crate) fn read_receipt(
    message_id: &str,
    title: &str,
    body: &str,
    open: Option<(u32, u32, u32)>,
) {
    let n = gio::Notification::new(title);
    if !body.is_empty() {
        n.set_body(Some(body));
    }
    n.set_priority(gio::NotificationPriority::Normal);
    match open {
        Some(target) => n.set_default_action_and_target_value(
            &format!("app.{OPEN_MESSAGE_ACTION}"),
            Some(&target.to_variant()),
        ),
        None => n.set_default_action(&format!("app.{PRESENT_ACTION}")),
    }
    send(&format!("hylki-receipt-{}", message_id.to_lowercase()), &n);
}

/// A message opened from outside the app (a file manager's "Send by email",
/// a mailto: link) whose window could not come to the front: the desktop's
/// word that it is waiting, with the click that brings it up. Clicking a
/// notification hands the app a fresh activation token, which is exactly
/// what the hand-off lacked.
pub(crate) fn compose_ready(attachments: u32) {
    let n = gio::Notification::new(&i18n("Message ready to send"));
    let body = if attachments == 0 {
        i18n("A new message is open in Hylki.")
    } else {
        crate::i18n::ni18n_f(
            "A new message with {n} file attached is open in Hylki.",
            "A new message with {n} files attached is open in Hylki.",
            attachments,
            &[("n", &attachments.to_string())],
        )
    };
    n.set_body(Some(&body));
    n.set_priority(gio::NotificationPriority::Normal);
    n.set_default_action(&format!("app.{PRESENT_COMPOSE_ACTION}"));
    COMPOSE_READY_POSTED.store(true, std::sync::atomic::Ordering::Relaxed);
    send(COMPOSE_READY_ID, &n);
}

/// A message an AI assistant prepared is open (or waiting to be) in its
/// own window (`crate::mcp`). The click brings it up, as for
/// [`compose_ready`], whose alert this replaces.
pub(crate) fn assistant_ready() {
    let n = gio::Notification::new(&i18n("Message ready"));
    n.set_body(Some(&i18n(
        "An AI agent prepared a message. Check it, then send it.",
    )));
    n.set_priority(gio::NotificationPriority::Normal);
    n.set_default_action(&format!("app.{PRESENT_COMPOSE_ACTION}"));
    COMPOSE_READY_POSTED.store(true, std::sync::atomic::Ordering::Relaxed);
    send(COMPOSE_READY_ID, &n);
}

/// Take down the "message ready" alert once a window of ours has the focus
/// (the user got there by themselves).
pub(crate) fn withdraw_compose_ready() {
    if COMPOSE_READY_POSTED.swap(false, std::sync::atomic::Ordering::Relaxed) {
        relm4::main_application().withdraw_notification(COMPOSE_READY_ID);
    }
}

fn send(id: &str, notification: &gio::Notification) {
    relm4::main_application().send_notification(Some(id), notification);
}

#[cfg(test)]
mod tests {
    use super::{compose_new_mail, posted_for, POSTED, WAITING};

    #[test]
    fn a_notification_waiting_for_its_face_is_the_one_pointed_at() {
        let account = 9001;
        assert_eq!(posted_for(account), None);
        // Asked for and not up yet: mail read now must not be announced.
        WAITING.with(|w| w.borrow_mut().insert(account, (5, 11)));
        assert_eq!(posted_for(account), Some((5, 11)));
        // Ahead of an earlier batch's, still up, which it is about to replace.
        POSTED.with(|p| p.borrow_mut().insert(account, (5, 10)));
        assert_eq!(posted_for(account), Some((5, 11)));
        WAITING.with(|w| w.borrow_mut().remove(&account));
        assert_eq!(posted_for(account), Some((5, 10)));
        POSTED.with(|p| p.borrow_mut().remove(&account));
    }

    #[test]
    fn single_message_shows_sender_and_subject() {
        let (t, b) = compose_new_mail("Alice", "Lunch?", 0, true);
        assert_eq!(t, "Alice");
        assert_eq!(b, "Lunch?");
    }

    #[test]
    fn multiple_messages_summarize_with_count() {
        let (t, b) = compose_new_mail("Bob", "Re: report", 2, true);
        assert_eq!(t, "3 new messages");
        assert_eq!(b, "Bob — Re: report");
    }

    #[test]
    fn content_free_notifications_name_nobody() {
        let (t, b) = compose_new_mail("Alice", "Lunch?", 0, false);
        assert_eq!(t, "New message");
        assert!(b.is_empty());
        let (t, b) = compose_new_mail("Alice", "Lunch?", 2, false);
        assert_eq!(t, "3 new messages");
        assert!(b.is_empty());
    }

    #[test]
    fn missing_sender_falls_back() {
        let (t, _) = compose_new_mail("", "Hi", 0, true);
        assert_eq!(t, "New message");
    }
}
