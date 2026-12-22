//! What a composer opens with when it answers, forwards or resumes a message:
//! recipients, subject, threading headers and the quoted original.

use crate::i18n::{i18n, i18n_f};
use crate::models::Message;
use crate::ui::compose::{ComposePrefill, Original};

use crate::mail::attribution::attribution;
use crate::mail::quote::quoted_original;

/// A reply's subject: the original's, with one "Re:" in front.
pub(super) fn reply_subject(subject: &str) -> String {
    if subject.to_lowercase().starts_with("re:") {
        subject.to_string()
    } else {
        format!("Re: {subject}")
    }
}

/// `header` is the line above the quote as Settings has it, "" for the
/// default (#528). `own` is the account's addresses: a reply to a message the
/// account sent goes to whom that message went to, as Reply All's does, since
/// answering yourself is never what Reply means (#749).
pub(super) fn reply_prefill(m: &Message, own: &[String], header: &str) -> ComposePrefill {
    let subject = reply_subject(&m.subject);
    let attribution = attribution(header, &m.from_name, &m.from_addr, m.timestamp, &m.date);
    // Only the To line: the Cc stays Reply All's to bring along, unless the
    // message went to nobody else.
    let to = match own_message_recipients(m, own) {
        Some((to, _)) if !to.is_empty() => to.join(", "),
        Some((_, cc)) if !cc.is_empty() => cc[0].clone(),
        // A Reply-To header is the sender saying "answer me here instead":
        // a mailing list, a no-reply address with a monitored counterpart. It
        // wins over the From address whenever it is present. A note to self
        // lands here too, and goes back to self.
        _ if !m.reply_to.is_empty() => m.reply_to.clone(),
        _ => crate::worker::header_recipient(&m.from_name, &m.from_addr),
    };
    ComposePrefill {
        to,
        cc: String::new(),
        subject,
        // Who the original went to, so a mail addressed to one of the
        // account's send-as aliases is answered from that alias (#34).
        reply_addressed_to: format!("{}, {}", m.to, m.cc),
        // The original is quoted as it was written, the way a forward quotes
        // it (#52). Flattening it to text collapsed every level of quoting
        // into one bar, so an answer to an answer lost the shape of the
        // conversation it was answering (#248).
        body_html: quoted_original(&attribution, &m.body),
        original: Original::of(&m.body),
        // What makes this a reply rather than a new conversation: In-Reply-To
        // names the parent, References carries the chain it belongs to.
        in_reply_to: m.message_id.clone(),
        references: thread_chain(m),
        ..Default::default()
    }
}

/// Reply-all: To = the original sender (or their Reply-To); Cc = every other
/// recipient of the original, de-duplicated and without any of `own`, the
/// account's addresses (#448). An answer to a message the
/// account sent goes to that message's recipients instead, as other mail
/// programs do: answering yourself is never what Reply All means.
pub(super) fn reply_all_prefill(m: &Message, own: &[String], header: &str) -> ComposePrefill {
    let mut prefill = reply_prefill(m, own, header);
    if let Some((to, mut cc)) = own_message_recipients(m, own) {
        if to.is_empty() && !cc.is_empty() {
            cc.remove(0);
        }
        prefill.cc = cc.join(", ");
        return prefill;
    }
    // Whoever is already in To (the Reply-To address when one exists) must not
    // be repeated in Cc. A From address that is also a recipient stays: a
    // mailing list that rewrites From to its own address, with the author in
    // Reply-To, is only reached through it.
    let to_now = split_recipients(&prefill.to);
    let mut cc: Vec<String> = Vec::new();
    for a in split_recipients(&m.to)
        .into_iter()
        .chain(split_recipients(&m.cc))
    {
        if !is_own_address(&a, own) {
            push_unique(&mut cc, &a, &to_now);
        }
    }
    prefill.cc = cc.join(", ");
    prefill
}

/// For a message the account sent, its To and Cc without the account's own
/// addresses and without repeats; `None` for anyone else's message.
fn own_message_recipients(m: &Message, own: &[String]) -> Option<(Vec<String>, Vec<String>)> {
    if !is_own_address(&m.from_addr, own) {
        return None;
    }
    let mut to: Vec<String> = Vec::new();
    let mut cc: Vec<String> = Vec::new();
    for a in split_recipients(&m.to) {
        if !is_own_address(&a, own) {
            push_unique(&mut to, &a, &[]);
        }
    }
    for a in split_recipients(&m.cc) {
        if !is_own_address(&a, own) {
            push_unique(&mut cc, &a, &to);
        }
    }
    Some((to, cc))
}

fn split_recipients(list: &str) -> Vec<String> {
    crate::worker::split_recipient_list(list)
        .into_iter()
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .map(str::to_string)
        .collect()
}

/// Adds `a` to `list` unless it, or `taken`, already has that address.
fn push_unique(list: &mut Vec<String>, a: &str, taken: &[String]) {
    let b = bare_address(a);
    if !taken
        .iter()
        .chain(list.iter())
        .any(|x| bare_address(x) == b)
    {
        list.push(a.to_string());
    }
}

/// The References chain for a reply to `m`: whatever `m` already referenced,
/// with `m` itself appended, de-duplicated and in order.
fn thread_chain(m: &Message) -> String {
    let mut chain: Vec<&str> = Vec::new();
    for id in m
        .references
        .split_whitespace()
        .chain(std::iter::once(m.message_id.as_str()))
    {
        if !id.is_empty() && !chain.contains(&id) {
            chain.push(id);
        }
    }
    chain.join(" ")
}

/// The address in a recipient as written ("Ana <ana@x.org>" or the bare
/// address), lowercased.
fn bare_address(recipient: &str) -> String {
    let r = recipient.trim();
    let addr = match (r.rfind('<'), r.rfind('>')) {
        (Some(a), Some(b)) if a < b => &r[a + 1..b],
        _ => r,
    };
    addr.trim().trim_matches('"').to_lowercase()
}

/// Whether `recipient` is one of `own` (the account's address and its
/// send-as aliases), a `+tag` form of one included.
fn is_own_address(recipient: &str, own: &[String]) -> bool {
    let addr = bare_address(recipient);
    if addr.is_empty() {
        return false;
    }
    let untagged = match (addr.split_once('@'), addr.find('+')) {
        (Some((local, domain)), Some(_)) => {
            format!("{}@{domain}", local.split('+').next().unwrap_or(local))
        }
        _ => addr.clone(),
    };
    own.iter()
        .map(|o| bare_address(o))
        .any(|o| !o.is_empty() && (o == addr || o == untagged))
}

/// A forward's subject: the original's, with one "Fwd:" in front.
pub(super) fn forward_subject(subject: &str) -> String {
    if subject.to_lowercase().starts_with("fwd:") {
        subject.to_string()
    } else {
        format!("Fwd: {subject}")
    }
}

/// The header a forward quotes the original under, in the app's language
/// (#528). The dashes stay outside the translation: the composer's scripts
/// find the header by them.
pub(super) fn forward_header(m: &Message) -> String {
    [
        format!("---------- {} ----------", i18n("Forwarded message")),
        sender_lines(m),
        i18n_f("Subject: {subject}", &[("subject", &m.subject)]),
    ]
    .join("\n")
}

/// "From:" and "Date:", as a forward's header names them: also what an
/// event or a task made from the message (#564) notes it came from.
pub(super) fn sender_lines(m: &Message) -> String {
    let from = if m.from_name.trim().is_empty() {
        m.from_addr.clone()
    } else {
        format!("{} <{}>", m.from_name, m.from_addr)
    };
    [
        i18n_f("From: {from}", &[("from", &from)]),
        i18n_f("Date: {date}", &[("date", &m.datetime_full())]),
    ]
    .join("\n")
}

pub(super) fn forward_prefill(m: &Message) -> ComposePrefill {
    let subject = forward_subject(&m.subject);
    let header = forward_header(m);
    // Forward the body with its formatting, sanitized (issue #52), so a
    // forwarded invoice still looks like the invoice.
    let body_html = quoted_original(&header, &m.body);
    ComposePrefill {
        to: String::new(),
        cc: String::new(),
        subject,
        body_html,
        original: Original::of(&m.body),
        forwards: m.message_id.clone(),
        // Mail to an alias goes on from that alias, as a reply does (#157).
        reply_addressed_to: format!("{}, {}", m.to, m.cc),
        ..Default::default()
    }
}

/// A message handed back from Send, as a composer's prefill: by the worker
/// when nothing could keep it (#340), or by Undo Send (#434). A file that can
/// no longer be read, the usual reason for the first, is left out: the error
/// just shown names it. `account_email` is the address it was written from
/// when it was not an alias, so it reopens on that and not on the
/// account's default alias (#157).
pub(super) fn unsent_prefill(
    m: crate::worker::OutgoingMessage,
    account_email: &str,
) -> ComposePrefill {
    // Written in plain text, it went with no HTML part (#634).
    let written_plain = m.html.trim().is_empty();
    // Its lines go back in one block, indents kept, as a plain-text
    // draft's do: a paragraph each would come out as blank lines (#635).
    let body_html = if written_plain {
        let text = m.body.trim_end_matches(['\r', '\n']);
        if text.is_empty() {
            String::new()
        } else {
            format!("<div>{}</div>", crate::encoding::text_lines_html(text))
        }
    } else {
        m.html
    };
    let attachments = m
        .attachments
        .iter()
        .map(std::path::PathBuf::from)
        .filter(|p| std::fs::File::open(p).is_ok())
        .collect();
    ComposePrefill {
        to: m.to,
        cc: m.cc,
        bcc: m.bcc,
        subject: m.subject,
        body_html,
        attachments,
        in_reply_to: m.in_reply_to,
        references: m.references,
        forwards: m.forwards,
        draft_origin: m.draft_origin,
        encrypt: m.encrypt,
        smime_encrypt: m.smime_encrypt,
        from_encrypted: false,
        from_smime: false,
        receipt: Some(m.request_receipt),
        importance: m.importance,
        outbox_origin: m.outbox_origin,
        reply_addressed_to: String::new(),
        from_address: m.from_alias.as_deref().map_or_else(
            || account_email.to_string(),
            |f| crate::config::split_identity(f).1,
        ),
        custom_from: m.from_alias.clone().unwrap_or_default(),
        send_at: m.send_at,
        cloud_uploads: Vec::new(),
        inline_files: Vec::new(),
        block_remote_images: false,
        resumed: true,
        no_signature: false,
        // A template that failed to save comes back cut loose from it.
        template: false,
        original: Original::Unknown,
        written_plain,
        typed_html: String::new(),
        assistant: false,
    }
}

/// The first `(name, address)` of a recipient list or identity, as the
/// worker parses them.
pub(super) fn first_recipient(list: &str) -> Option<(String, String)> {
    crate::worker::parse_recipients(list).into_iter().next()
}

/// Write attachments out to a private temp directory: the composer attaches
/// files by path, and these exist only as bytes — in a queued message's
/// stored MIME, or in a cached message being copied.
pub(super) fn stage_attachments(
    dir_name: &str,
    items: &[crate::models::Attachment],
) -> Vec<std::path::PathBuf> {
    if items.is_empty() {
        return Vec::new();
    }
    let dir = std::env::temp_dir().join(dir_name);
    if std::fs::create_dir_all(&dir).is_err() {
        return Vec::new();
    }
    let mut staged = Vec::new();
    for (i, att) in items.iter().enumerate() {
        // The name came out of a message header; keep it to a single
        // path component.
        let safe = att.name.replace(['/', '\\'], "_");
        let name = if safe.trim().is_empty() {
            format!("attachment-{}", i + 1)
        } else {
            safe
        };
        let path = dir.join(&name);
        match std::fs::write(&path, &att.data) {
            Ok(()) => staged.push(path),
            Err(e) => tracing::warn!("could not stage {name} for editing: {e}"),
        }
    }
    staged
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::test_support::msg;

    /// The forward header carries the whole date, not the list's label,
    /// which for today's mail is only a time (#528).
    #[test]
    fn a_forward_names_the_full_date() {
        let mut m = msg(1, 1, 10);
        m.date = "14:03".into();
        m.timestamp = 1_790_000_000;
        m.from_addr = "ada@example.com".into();
        m.subject = "Plans".into();
        let full = crate::datefmt::date_time(m.timestamp);
        m.from_name = "Ada".into();
        assert_eq!(
            forward_header(&m),
            format!(
                "---------- Forwarded message ----------\nFrom: Ada <ada@example.com>\n\
                 Date: {full}\nSubject: Plans"
            )
        );
    }

    /// A sender's Reply-To wins over their From address, and Reply All must
    /// not smuggle the sender back in through Cc.
    #[test]
    fn reply_goes_where_the_sender_asked() {
        let mut m = msg(1, 1, 10);
        m.from_addr = "no-reply@list.example".into();
        m.reply_to = "editor@example.com".into();
        m.to = "me@example.com, other@example.com".into();

        let r = reply_prefill(&m, &[], "");
        assert_eq!(r.to, "editor@example.com");

        let ra = reply_all_prefill(&m, &["me@example.com".to_string()], "");
        assert_eq!(ra.to, "editor@example.com");
        assert_eq!(
            ra.cc, "other@example.com",
            "no sender, no self, no repeat of To"
        );
    }

    /// A list that rewrites From to its own address, with the author in
    /// Reply-To, is still answered by Reply All; Reply goes to the author.
    #[test]
    fn reply_all_keeps_a_list_that_rewrites_from() {
        let own = vec!["me@example.com".to_string()];
        let mut m = msg(1, 1, 10);
        m.from_name = "Ada via team".into();
        m.from_addr = "team@lists.example".into();
        m.reply_to = "ada@example.com".into();
        m.to = "team@lists.example".into();
        assert_eq!(reply_prefill(&m, &own, "").cc, "");
        let ra = reply_all_prefill(&m, &own, "");
        assert_eq!(
            (ra.to.as_str(), ra.cc.as_str()),
            ("ada@example.com", "team@lists.example")
        );
        // The list in Cc, next to the author and the account.
        m.to = "me@example.com, ada@example.com".into();
        m.cc = "Team <Team@lists.example>".into();
        let ra = reply_all_prefill(&m, &own, "");
        assert_eq!(
            (ra.to.as_str(), ra.cc.as_str()),
            ("ada@example.com", "Team <Team@lists.example>")
        );
        // Without a Reply-To the list is in To, and only there.
        m.reply_to = String::new();
        let ra = reply_all_prefill(&m, &own, "");
        assert_eq!(
            (ra.to.as_str(), ra.cc.as_str()),
            ("Ada via team <team@lists.example>", "ada@example.com")
        );
    }

    /// Reply All leaves out every address of the account (#448): an alias,
    /// a "Name <address>" form, a +tag form and another spelling alike.
    #[test]
    fn reply_all_leaves_out_every_own_address() {
        let own = vec![
            "me@example.com".to_string(),
            "Me Alias <alias@example.org>".to_string(),
        ];
        let mut m = msg(1, 1, 10);
        m.from_addr = "ada@example.com".into();
        m.to = "Me <ME@example.com>, alias@example.org, bob@example.com".into();
        m.cc = "me+lists@example.com, carol@example.com, Bob <bob@example.com>".into();
        let ra = reply_all_prefill(&m, &own, "");
        assert_eq!(ra.to, "ada@example.com");
        assert_eq!(ra.cc, "bob@example.com, carol@example.com");
    }

    /// Reply All to a message the account sent answers its recipients, not
    /// the account itself.
    #[test]
    fn reply_all_to_your_own_message_answers_its_recipients() {
        let own = vec!["me@example.com".to_string()];
        let mut m = msg(1, 1, 10);
        m.from_addr = "me@example.com".into();
        m.to = "ada@example.com, me@example.com".into();
        m.cc = "bob@example.com".into();
        let ra = reply_all_prefill(&m, &own, "");
        assert_eq!(ra.to, "ada@example.com");
        assert_eq!(ra.cc, "bob@example.com");
        // Sent only to Cc: the first of them takes To.
        m.to = String::new();
        m.cc = "bob@example.com, carol@example.com".into();
        let ra = reply_all_prefill(&m, &own, "");
        assert_eq!(
            (ra.to.as_str(), ra.cc.as_str()),
            ("bob@example.com", "carol@example.com")
        );
    }

    /// Reply to a message the account sent goes to its To line, not back to
    /// the account (#749); its Cc is left to Reply All.
    #[test]
    fn reply_to_your_own_message_answers_its_recipients() {
        let own = vec!["me@example.com".to_string()];
        let mut m = msg(1, 1, 10);
        m.from_addr = "Me@Example.com".into();
        m.reply_to = "me@example.com".into();
        m.to = "Ada <ada@example.com>, me@example.com".into();
        m.cc = "bob@example.com".into();
        let r = reply_prefill(&m, &own, "");
        assert_eq!(
            (r.to.as_str(), r.cc.as_str()),
            ("Ada <ada@example.com>", "")
        );
        // Sent only to Cc: the first of them takes To.
        m.to = String::new();
        m.cc = "bob@example.com, carol@example.com".into();
        assert_eq!(reply_prefill(&m, &own, "").to, "bob@example.com");
        // A note to self still goes back to self.
        m.to = "me@example.com".into();
        m.cc = String::new();
        assert_eq!(reply_prefill(&m, &own, "").to, "me@example.com");
    }

    /// Without a Reply-To the sender's own address is still the reply target.
    #[test]
    fn a_forward_goes_from_the_address_it_came_to() {
        let mut m = msg(1, 1, 10);
        m.to = "Me <alias@example.com>".into();
        m.cc = "team@example.com".into();
        let prefill = forward_prefill(&m);
        assert!(prefill.reply_addressed_to.contains("alias@example.com"));
        assert!(prefill.reply_addressed_to.contains("team@example.com"));
        assert!(prefill.to.is_empty() && prefill.in_reply_to.is_empty());
    }

    #[test]
    fn reply_falls_back_to_the_sender() {
        let mut m = msg(1, 1, 10);
        m.from_addr = "ada@example.com".into();
        assert_eq!(reply_prefill(&m, &[], "").to, "ada@example.com");
    }

    #[test]
    fn a_reply_or_forward_knows_how_its_original_was_written() {
        let mut m = msg(1, 1, 10);
        m.subject = "Hi".into();
        m.body = crate::worker::extract_body(b"Content-Type: text/plain\r\n\r\nHello\r\n");
        let own = ["me@example.com".to_string()];
        assert_eq!(super::reply_prefill(&m, &[], "").original, Original::Plain);
        assert_eq!(
            super::reply_all_prefill(&m, &own, "").original,
            Original::Plain
        );
        assert_eq!(super::forward_prefill(&m).original, Original::Plain);
        m.body = "<html><body><p>Hello</p></body></html>".into();
        assert_eq!(
            super::reply_prefill(&m, &[], "").original,
            Original::Formatted
        );
        assert_eq!(super::forward_prefill(&m).original, Original::Formatted);
        // A body not loaded yet says nothing either way.
        m.body = String::new();
        assert_eq!(
            super::reply_prefill(&m, &[], "").original,
            Original::Unknown
        );
    }

    #[test]
    fn reply_subject_adds_one_re_whatever_its_case() {
        assert_eq!(reply_subject("Lunch"), "Re: Lunch");
        assert_eq!(reply_subject("re: Lunch"), "re: Lunch");
        assert_eq!(reply_subject("RE:Lunch"), "RE:Lunch");
        assert_eq!(reply_subject("Fwd: Lunch"), "Re: Fwd: Lunch");
        assert_eq!(reply_subject(""), "Re: ");
    }

    #[test]
    fn thread_chain_appends_the_message_once() {
        let mut m = msg(1, 1, 1);
        m.references = "a@x  b@x a@x".into();
        m.message_id = "b@x".into();
        assert_eq!(thread_chain(&m), "a@x b@x");
        m.message_id = String::new();
        m.references = String::new();
        assert_eq!(thread_chain(&m), "");
    }

    #[test]
    fn bare_address_takes_the_angle_part_lowercased() {
        assert_eq!(bare_address(" Ana <Ana@X.org> "), "ana@x.org");
        assert_eq!(bare_address("\"ana@x.org\""), "ana@x.org");
        assert_eq!(bare_address("<>"), "");
        assert_eq!(bare_address("a>b<c"), "a>b<c");
    }

    #[test]
    fn own_address_matches_aliases_and_plus_tags() {
        let own = vec!["Me <me@x.org>".to_string(), "alias@y.org".to_string()];
        assert!(is_own_address("ME@x.org", &own));
        assert!(is_own_address("me+news@x.org", &own));
        assert!(is_own_address("\"Alias\" <alias@y.org>", &own));
        assert!(!is_own_address("other@x.org", &own));
        assert!(!is_own_address("", &own));
        assert!(!is_own_address("me@x.org", &[String::new()]));
    }

    #[test]
    fn unsent_plain_text_opens_plain_with_its_lines() {
        let m = crate::worker::OutgoingMessage {
            from_account_id: 1,
            from_alias: Some("Me <me@x.org>".into()),
            to: "a@x".into(),
            cc: String::new(),
            bcc: String::new(),
            reply_to: String::new(),
            subject: "S".into(),
            body: "one\r\n\r\ntwo <b>\nthree\n\nfour".into(),
            html: " ".into(),
            attachments: vec!["/nonexistent/hylki-test-file".into()],
            in_reply_to: String::new(),
            references: String::new(),
            forwards: String::new(),
            draft_origin: None,
            outbox_origin: Some(7),
            sign: false,
            encrypt: true,
            smime_sign: false,
            smime_encrypt: true,
            send_at: Some(5),
            calendar: None,
            request_receipt: true,
            importance: crate::models::Importance::High,
            receipt_report: None,
            merged: false,
            peer_keys: Vec::new(),
            pgp_key: None,
        };
        let rich = unsent_prefill(
            crate::worker::OutgoingMessage {
                html: "<p>rich</p>".into(),
                ..m.clone()
            },
            "me@x.org",
        );
        assert!(!rich.written_plain);
        assert_eq!(rich.body_html, "<p>rich</p>");
        let p = unsent_prefill(m, "me@x.org");
        // Sent with no HTML part: it was plain text, and opens as such
        // (#634), its lines in one block.
        assert!(p.written_plain);
        assert_eq!(
            p.body_html,
            "<div>one<br><br>two &lt;b&gt;<br>three<br><br>four</div>"
        );
        assert!(p.attachments.is_empty(), "unreadable files are left out");
        assert_eq!(p.from_address, "me@x.org");
        assert_eq!(p.custom_from, "Me <me@x.org>");
        assert!(p.resumed && p.encrypt && p.smime_encrypt && !p.template);
        assert_eq!(p.importance, crate::models::Importance::High);
        assert_eq!((p.outbox_origin, p.send_at), (Some(7), Some(5)));
    }

    /// "Last, First" names stay whole in Reply All, the account's own among
    /// them is left out, and people who share a last name are all kept (#857).
    #[test]
    fn reply_all_keeps_names_with_a_comma() {
        let raw = b"From: Ann Lee <ann@x.example>\r\n\
To: \"Martin, Jason\" <me@x.example>, \"Doe, Jane\" <jane@x.example>\r\n\
Cc: \"Doe, Bob\" <bob@x.example>, \"Doe, Jane\" <JANE@x.example>\r\n\
Subject: s\r\n\r\nb\r\n";
        let mut m = crate::worker::summary_from_raw(1, 1, 1, raw);
        let r = reply_all_prefill(&m, &["me@x.example".into()], "");
        assert_eq!(r.to, "Ann Lee <ann@x.example>");
        assert_eq!(
            r.cc,
            "\"Doe, Jane\" <jane@x.example>, \"Doe, Bob\" <bob@x.example>"
        );
        // No sender address: nobody to answer, not a name with no address.
        m.from_addr.clear();
        m.from_name = "Unknown".into();
        assert_eq!(reply_prefill(&m, &[], "").to, "");
    }
}
