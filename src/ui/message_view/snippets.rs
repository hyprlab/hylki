//! Small HTML pieces of a card: action buttons, inline icons, recipients,
//! attachment and tag chips, and the banner containers.

use super::html::attr_escape;
use super::types::CardAttachment;
use crate::encoding::escape_html;
use crate::i18n::i18n;
use crate::models::Message;
use relm4::prelude::*;

/// A template card's banner (#360): what the message is, and its two uses.
pub(super) fn template_row_html(key: (u32, u32)) -> String {
    let button = |verb: &str, label: &str, title: &str| {
        format!(
            "<button type=\"button\" class=\"hylki-unsub-btn hylki-tpl-btn\" data-key=\"{}:{}\" \
             data-tpl=\"{verb}\" title=\"{}\">{}</button>",
            key.0,
            key.1,
            attr_escape(title),
            escape_html(label),
        )
    };
    format!(
        "<div class=\"hylki-unsub hylki-tpl\"><span class=\"hylki-unsub-text\">{}</span>{}{}</div>",
        escape_html(&i18n("This message is a template.")),
        button(
            "edit",
            &i18n("Edit Template"),
            &i18n("Change the template itself")
        ),
        button(
            "use",
            &i18n("Use Template"),
            &i18n("Start a new message from a copy of the template")
        ),
    )
}

/// A card's Unsubscribe banner: the container, always emitted so a verdict
/// arriving later can be patched into it (empty, it is hidden by the
/// stylesheet). `inner` is what [`MessageView::unsub_inner_html`] rendered.
pub(super) fn unsub_row_html(key: (u32, u32), inner: &str) -> String {
    format!(
        "<div class=\"hylki-unsub\" data-key=\"{}:{}\">{inner}</div>",
        key.0, key.1
    )
}

/// A card's attachment row (#213): the container, always emitted so a later
/// arrival can be patched into it (an empty row is hidden by the stylesheet).
pub(super) fn att_row_html(key: (u32, u32), atts: Option<&[CardAttachment]>) -> String {
    format!(
        "<div class=\"hylki-atts\" data-key=\"{}:{}\">{}</div>",
        key.0,
        key.1,
        att_chips_html(key, None, atts.unwrap_or(&[]))
    )
}

/// The chips for one card's attachments (#213): the gallery's type icon in
/// its color, the name, the size, and a save button. The chip opens the
/// file; both post the message key and the attachment's index back. The
/// files of a message attached to the card's (#778) give `carrier`, that
/// message's own index, ahead of theirs.
pub(super) fn att_chips_html(
    key: (u32, u32),
    carrier: Option<usize>,
    atts: &[CardAttachment],
) -> String {
    use crate::ui::thumbnails::{icon_color_class, icon_for};
    let mut out = String::new();
    for (idx, a) in atts.iter().enumerate() {
        let idx = match carrier {
            Some(c) => format!("{c}.{idx}"),
            None => idx.to_string(),
        };
        let icon = icon_for(&a.name);
        out.push_str(&format!(
            "<span class=\"hylki-attw\">\
             <button type=\"button\" class=\"hylki-attc {cls}\" data-key=\"{aid}:{id}\" \
             data-idx=\"{idx}\" title=\"{open}\">{svg}\
             <span class=\"hylki-attn\">{name}</span>\
             <span class=\"hylki-attz\">{size}</span></button>\
             <button type=\"button\" class=\"hylki-attsave\" data-key=\"{aid}:{id}\" \
             data-idx=\"{idx}\" title=\"{save}\">{dl}</button></span>",
            cls = icon_color_class(&a.name),
            aid = key.0,
            id = key.1,
            open = gtk::glib::markup_escape_text(&i18n("Open")),
            svg = inline_icon_svg(icon),
            // The name comes from the sender: text content, escaped like
            // every other header field.
            name = escape_html(&a.name),
            size = crate::models::human_size(a.size),
            save = gtk::glib::markup_escape_text(&i18n("Save\u{2026}")),
            dl = inline_icon_svg("folder-download-symbolic"),
        ));
    }
    out
}

/// The tag chips of a card header (#71): one pill per keyword naming a tag,
/// colored inline (the document has no access to the app's stylesheet).
pub(super) fn tag_chips_html(
    tags: &[crate::config::Tag],
    keywords: &[String],
    labels: &[String],
) -> String {
    let mut out = String::new();
    for pill in crate::models::pills(keywords, labels, tags) {
        match pill {
            crate::models::Pill::Tag(t) => out.push_str(&format!(
                "<span class=\"hylki-tag\" style=\"background:{bg};color:{fg}\">{name}</span>",
                bg = gtk::glib::markup_escape_text(&t.color),
                fg = crate::color::readable_text(&t.color),
                name = gtk::glib::markup_escape_text(&t.name),
            )),
            crate::models::Pill::Label(name) => {
                let color = crate::config::TAG_COLORS[crate::models::label_hue(&name)];
                out.push_str(&format!(
                    "<span class=\"hylki-tag hylki-label\" style=\"background:{color};color:{fg}\" title=\"{name}\">{name}</span>",
                    fg = crate::color::readable_text(color),
                    name = gtk::glib::markup_escape_text(&name),
                ))
            }
        }
    }
    out
}

/// The OpenPGP chip's lock (#133), named in full here so
/// `tools/gen-icon-gresource.sh` (which scans for the prefixed literal)
/// bundles it; the chip draws it inline through `inline_icon_svg`.
#[allow(dead_code)]
const PGP_LOCK_ICON: &str = "channel-secure-symbolic";

/// An embedded symbolic icon's SVG, inlined for the wrapper document (its
/// paths carry no fill, so the document's `fill:currentColor` recolors it);
/// empty when the resource bundle isn't registered (tests).
pub(super) fn inline_icon_svg(icon: &str) -> String {
    let path = format!("/co/hyprlab/Hylki/icons/scalable/actions/{icon}.svg");
    gtk::gio::resources_lookup_data(&path, gtk::gio::ResourceLookupFlags::NONE)
        .ok()
        .and_then(|b| String::from_utf8(b.to_vec()).ok())
        .map(|s| {
            s.replacen("<?xml version=\"1.0\" encoding=\"UTF-8\"?>", "", 1)
                .trim()
                .to_string()
        })
        .unwrap_or_default()
}

/// Whether a message body paints a background of its own. The colon/equals
/// forms keep prose that merely mentions "background" from counting.
pub(super) fn paints_own_background(body: &str) -> bool {
    let lower = body.to_ascii_lowercase();
    [
        "background:",
        "background-color:",
        "background-image:",
        "bgcolor=",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

/// How many addresses a message's To, Cc and Bcc headers name.
pub(super) fn recipient_count(m: &Message) -> usize {
    [m.to.as_str(), m.cc.as_str(), m.bcc.as_str()]
        .iter()
        .flat_map(|s| s.split(','))
        .filter(|a| !a.trim().is_empty())
        .count()
}

/// The collapsible To/Cc/Bcc block inside a conversation card's header.
/// Starts hidden; the header's recipients chip toggles it. Empty when the
/// message names no recipients at all. Bcc is there only on the sender's own
/// copy (#476).
pub(super) fn recipients_html(m: &Message, always_shown: bool) -> String {
    let lines: String = [
        (i18n("To:"), m.to.trim()),
        (i18n("Cc:"), m.cc.trim()),
        (i18n("Bcc:"), m.bcc.trim()),
    ]
    .iter()
    .map(|(label, list)| addr_line(label, list))
    .collect();
    if lines.is_empty() {
        return String::new();
    }
    let hidden = if always_shown { "" } else { " hidden" };
    format!("<div class=\"hylki-rcpt\"{hidden}>{lines}</div>")
}

/// One labelled line of the recipients block: `To:` and its people, each a
/// `.hylki-mail` span (click composes to it, right-click offers copy/new
/// message) keyed by its bare address. Empty for an empty header.
fn addr_line(label: &str, list: &str) -> String {
    let mut parts = String::new();
    for entry in split_addr_list(list) {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let mail = entry
            .rfind('<')
            .and_then(|s| entry[s + 1..].find('>').map(|e| &entry[s + 1..s + 1 + e]))
            .unwrap_or(entry)
            .trim();
        if !parts.is_empty() {
            parts.push_str(", ");
        }
        // A saved contact by its saved name alone (#541): the address
        // is in the right-click menu. A Duck Address relay shows the
        // address behind it, marked (#708).
        let duck = crate::contacts::shown_duck(mail);
        let text = match (crate::contacts::contact_name(mail), &duck) {
            (Some(saved), _) => escape_html(&saved),
            (None, Some(original)) => escape_html(&entry.replace(mail, original)),
            (None, None) => escape_html(entry),
        };
        parts.push_str(&format!(
            "<span class=\"hylki-mail\" data-mail=\"{}\">{text}{}</span>",
            escape_html(mail).replace('"', "&quot;"),
            duck_mark_html(mail, duck.is_some())
        ));
    }
    if parts.is_empty() {
        return String::new();
    }
    format!("<div><b>{}</b> {parts}</div>", escape_html(label))
}

/// Who mail you sent went to, for the top of its card (#724): the first of
/// To, Cc and Bcc that names anyone, its label, and its people as (name,
/// address) pairs.
pub(super) struct SentTo {
    pub(super) label: String,
    pub(super) people: Vec<(String, String)>,
    /// Which header it is, so the block below leaves it out.
    which: usize,
}

pub(super) fn sent_to(m: &Message) -> Option<SentTo> {
    [
        (i18n("To:"), &m.to),
        (i18n("Cc:"), &m.cc),
        (i18n("Bcc:"), &m.bcc),
    ]
    .into_iter()
    .enumerate()
    .find_map(|(which, (label, list))| {
        let people: Vec<(String, String)> = crate::worker::parse_recipients(list)
            .into_iter()
            .filter(|(_, addr)| !addr.trim().is_empty())
            .collect();
        (!people.is_empty()).then_some(SentTo {
            label,
            people,
            which,
        })
    })
}

/// The block under a sent card's header (#724), always open: the account
/// it went from, then whichever of Cc and Bcc the top line left out.
/// `seal` is the sender-authentication marks, which belong with the sender.
pub(super) fn sent_from_html(m: &Message, top: &SentTo, seal: &str) -> String {
    let name = m.shown_from_name();
    let addr = sender_addr_html(m);
    let from = if name.trim().is_empty() {
        format!("{addr}{seal}")
    } else {
        format!("{} {addr}{seal}", escape_html(&name))
    };
    let mut lines = format!(
        "<div class=\"hylki-sent-from\"><b>{}</b> {from}</div>",
        escape_html(&i18n("From:"))
    );
    for (which, (label, list)) in [
        (i18n("To:"), m.to.trim()),
        (i18n("Cc:"), m.cc.trim()),
        (i18n("Bcc:"), m.bcc.trim()),
    ]
    .iter()
    .enumerate()
    {
        if which != top.which {
            lines.push_str(&addr_line(label, list));
        }
    }
    format!("<div class=\"hylki-rcpt\">{lines}</div>")
}

/// A bare address on a card's header, with no angle brackets around it.
/// `data-addr` feeds the hover reveal's ::after overlay; `data-mail` (the
/// bare address) drives click-to-compose and the copy menu. Fully
/// entity-escaped (&<>"), so an attacker-controlled address can't smuggle
/// markup through the attributes. A Duck Address relay (#708) shows the
/// address behind it, while `data-mail` keeps the relay so replies still go
/// through it.
pub(super) fn addr_html(shown: &str) -> String {
    let esc = |s: &str| escape_html(s).replace('"', "&quot;");
    let duck = crate::contacts::shown_duck(shown);
    let text = duck.as_deref().unwrap_or(shown);
    format!(
        "<span class=\"hylki-addr hylki-mail\" data-mail=\"{0}\" \
             data-addr=\"{1}\">{1}{2}</span>",
        esc(shown),
        esc(text),
        duck_mark_html(shown, duck.is_some())
    )
}

/// The sender's address beside the name on a card's header. When the card
/// names the Reply-To sender (#641), the From address follows as "via …",
/// so who actually sent the mail stays on screen.
pub(super) fn sender_addr_html(m: &Message) -> String {
    let shown = m.shown_from_addr();
    if shown.is_empty() {
        return String::new();
    }
    if !m.shows_reply_to() || m.from_addr.trim().is_empty() {
        return addr_html(shown);
    }
    let esc = |s: &str| escape_html(s).replace('"', "&quot;");
    // The translation decides where the address sits; only the text around
    // it is escaped, and the address goes in as a link of its own.
    let via = i18n("via {sender}");
    let from = m.from_addr.trim();
    let reveal = esc(&via.replace("{sender}", from));
    let via = escape_html(&via).replace(
        "{sender}",
        &format!(
            "<span class=\"hylki-mail\" data-mail=\"{0}\">{0}</span>",
            esc(from)
        ),
    );
    format!(
        "<span class=\"hylki-addr\" data-addr=\"{0} {reveal}\">\
             <span class=\"hylki-mail\" data-mail=\"{0}\">{0}</span> {via}</span>",
        esc(shown)
    )
}

/// The `duck.com` mark after an address shown in place of the Duck Address
/// relay `relay` (#708), which its tooltip spells out. Empty when `shown`
/// is false.
pub(super) fn duck_mark_html(relay: &str, shown: bool) -> String {
    if !shown {
        return String::new();
    }
    format!(
        " <span class=\"hylki-duck\" title=\"{}\">duck.com</span>",
        escape_html(relay.trim()).replace('"', "&quot;")
    )
}

/// Split an address-list header on commas, honouring double-quoted display
/// names (`"Doe, Jane" <j@x>` stays one entry).
pub(super) fn split_addr_list(list: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut in_quotes = false;
    for (i, c) in list.char_indices() {
        match c {
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                out.push(&list[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&list[start..]);
    out
}
