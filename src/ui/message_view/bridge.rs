//! The page's side of the JS bridge: every message the wrapper document
//! posts to the `"hylki"` handler, as `verb:account:id[:extra]`, parsed into
//! what the reader should do with it. The page only ever posts what this
//! document put there, but the message is still parsed strictly: a verb it
//! does not know, a key that is not two numbers, or an `extra` that does not
//! parse is dropped. `extra` is everything after the third colon, so it may
//! itself contain colons.

use super::types::{ChipAction, InviteAction, MessageViewInput, SelectMode};

/// What one page message asks for.
#[derive(Debug)]
pub(super) enum Bridge {
    /// An input for the reader itself.
    Input(MessageViewInput),
    /// Text for the clipboard, written straight away (the copy verbs).
    Clipboard(String),
}

/// Parse one page message; `None` when it is malformed or asks for nothing.
pub(super) fn parse_bridge(msg: &str) -> Option<Bridge> {
    let mut parts = msg.splitn(4, ':');
    let (Some(verb), Some(a), Some(i)) = (parts.next(), parts.next(), parts.next()) else {
        return None;
    };
    let extra = parts.next();
    let (Ok(account_id), Ok(id)) = (a.parse::<u32>(), i.parse::<u32>()) else {
        return None;
    };
    // `extra` as a non-empty trimmed address (the address menu's verbs).
    let address = || extra.map(str::trim).filter(|a| !a.is_empty());
    // `extra` as an attached message's index and one of its files'.
    let place = extra.and_then(|x| x.trim().split_once('.'));
    let input = match verb {
        // Every message frame has loaded and been sized, and the page has
        // been drawn at its open scroll: there is something worth revealing.
        "ready" => MessageViewInput::Rendered,
        "desel" => MessageViewInput::ClearCards,
        "selall" => MessageViewInput::SelectAllCards,
        // Ctrl+C over a body frame the engine would not copy from itself:
        // the selected text, for the clipboard.
        "copy" => {
            let text = extra.filter(|t| !t.is_empty())?;
            return Some(Bridge::Clipboard(text.to_string()));
        }
        // An address was clicked (or "New Message" picked from its little
        // menu): compose to it. `extra` is the bare address.
        "composeto" => MessageViewInput::ComposeTo(address()?.to_string()),
        // "Add to Contacts" from the address menu.
        "addcontact" => MessageViewInput::AddContact {
            account_id,
            id,
            email: address()?.to_string(),
        },
        // "Copy Address" from the address menu.
        "copyaddr" => return Some(Bridge::Clipboard(address()?.to_string())),
        // The header's verification seal was clicked; extra is the seal's
        // own rect plus the page's innerWidth. The rect is in CSS pixels:
        // under a GNOME text scaling factor other than 1.0 WebKit zooms the
        // page, so CSS pixels no longer match widget pixels; innerWidth lets
        // the receiver recover the real ratio.
        "senderinfo" => {
            let [x, y, w, h, vw] = numbers(extra)[..] else {
                return None;
            };
            MessageViewInput::SenderInfoAt {
                account_id,
                id,
                rect: (x, y, w, h),
                page_width: vw,
            }
        }
        "sel" => {
            let mode = match extra {
                Some("t") => SelectMode::Toggle,
                Some("r") => SelectMode::Range,
                _ => SelectMode::Plain,
            };
            MessageViewInput::CardClicked {
                account_id,
                id,
                mode,
            }
        }
        "size" => {
            let Some(Ok(height)) = extra.map(|h| h.parse::<u32>()) else {
                return None;
            };
            MessageViewInput::FrameSized {
                account_id,
                id,
                height,
            }
        }
        "open" => MessageViewInput::OpenHeader { account_id, id },
        "seen" => MessageViewInput::MarkSeen { account_id, id },
        "unsub" => MessageViewInput::Unsubscribe { account_id, id },
        // A card's read receipt banner (#520); `extra` is the button.
        "mdn" => MessageViewInput::ReceiptAnswer {
            account_id,
            id,
            send: extra.map(str::trim) == Some("send"),
        },
        // A card's template banner (#360); `extra` is the button.
        "tpl" => MessageViewInput::TemplateAction {
            account_id,
            id,
            edit: extra.map(str::trim) == Some("edit"),
        },
        // A card's invitation banner (#223); `extra` is which button was
        // pressed.
        "invite" => {
            use crate::models::Rsvp;
            let action = match extra.map(str::trim) {
                Some("yes") => InviteAction::Answer(Rsvp::Accepted),
                Some("maybe") => InviteAction::Answer(Rsvp::Tentative),
                Some("no") => InviteAction::Answer(Rsvp::Declined),
                Some("cal") => InviteAction::AddToCalendar,
                _ => return None,
            };
            MessageViewInput::InviteAction {
                account_id,
                id,
                action,
            }
        }
        // An attached message's header opened or closed it (#778).
        "attfold" => {
            let (index, closed) = extra?.split_once(',')?;
            MessageViewInput::AttachedFolded {
                account_id,
                id,
                index: index.parse().ok()?,
                closed: closed == "1",
            }
        }
        // A card's attachment chip (#213, #625); `extra` is the index, and
        // for a file of an attached message (#778) that message's, a dot
        // and the file's.
        // The page cannot know a preview's event time; the reader fills
        // it in from its own key controller.
        "attopen" | "attsave" | "attprev" => MessageViewInput::AttachmentAction {
            account_id,
            id,
            index: match place {
                Some((message, _)) => message.parse().ok()?,
                None => extra.and_then(|x| x.trim().parse().ok()).unwrap_or(0),
            },
            inner: match place {
                Some((_, file)) => Some(file.parse().ok()?),
                None => None,
            },
            action: match verb {
                "attsave" => ChipAction::Save,
                "attprev" => ChipAction::Preview(0),
                _ => ChipAction::Open,
            },
        },
        "found" => {
            let (current, total) = extra
                .and_then(|e| e.split_once(','))
                .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
                .unwrap_or((0, 0));
            MessageViewInput::FindCounted { current, total }
        }
        // The ⋯: the card's menu at the button's bottom-left corner. The
        // page width comes with it, the rect being in CSS pixels (see
        // "senderinfo").
        "cardmenu" => {
            let [x, y, vw] = numbers(extra)[..] else {
                return None;
            };
            MessageViewInput::CardMenuFrom {
                account_id,
                id,
                x,
                y,
                page_width: vw,
            }
        }
        // A card's translation banner's button (#327).
        "tr" => MessageViewInput::Translate { account_id, id },
        // A header folded or opened its card (#326).
        "fold" => MessageViewInput::Folded {
            account_id,
            id,
            folded: extra == Some("1"),
        },
        // "scrollat:<aid>:<id>:<offset>": the topmost visible card.
        "scrollat" => {
            let Some(Ok(offset)) = extra.map(|o| o.parse::<u32>()) else {
                return None;
            };
            MessageViewInput::ScrollAnchor {
                account_id,
                id,
                offset,
            }
        }
        _ => return None,
    };
    Some(Bridge::Input(input))
}

/// `extra` as comma-separated numbers; the ones that do not parse are
/// skipped, so a caller matching on the count rejects a garbled list.
fn numbers(extra: Option<&str>) -> Vec<f64> {
    extra
        .map(|e| e.split(',').filter_map(|n| n.parse().ok()).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(msg: &str) -> String {
        format!("{:?}", parse_bridge(msg))
    }

    #[test]
    fn malformed_messages_are_dropped() {
        for msg in [
            "",
            "ready",
            "ready:1",
            "ready:x:2",
            "ready:1:-2",
            "nosuchverb:1:2",
            "size:1:2",
            "size:1:2:tall",
            "senderinfo:1:2:1,2,3,4",
            "senderinfo:1:2:1,2,x,4,5",
            "cardmenu:1:2:1,2",
            "cardmenu:1:2:1,2,3,4",
            "scrollat:1:2",
            "invite:1:2:perhaps",
            "invite:1:2",
            "copy:1:2",
            "copy:1:2:",
            "composeto:1:2:  ",
            "addcontact:1:2",
            "copyaddr:1:2: ",
            "attopen:1:2:3.x",
            "attfold:1:2:3",
            "attfold:1:2:x,1",
        ] {
            assert_eq!(parsed(msg), "None", "{msg}");
        }
    }

    #[test]
    fn every_verb_maps_as_today() {
        let cases = [
            ("ready:0:0", "Some(Input(Rendered))"),
            ("desel:1:2", "Some(Input(ClearCards))"),
            ("selall:1:2", "Some(Input(SelectAllCards))"),
            ("copy:1:2: a:b ", "Some(Clipboard(\" a:b \"))"),
            ("composeto:1:2: x@y ", "Some(Input(ComposeTo(\"x@y\")))"),
            ("addcontact:1:2:x@y", "Some(Input(AddContact { account_id: 1, id: 2, email: \"x@y\" }))"),
            ("copyaddr:1:2: x@y", "Some(Clipboard(\"x@y\"))"),
            (
                "senderinfo:1:2:1,2.5,3,4,800",
                "Some(Input(SenderInfoAt { account_id: 1, id: 2, rect: (1.0, 2.5, 3.0, 4.0), page_width: 800.0 }))",
            ),
            (
                "sel:1:2:t",
                "Some(Input(CardClicked { account_id: 1, id: 2, mode: Toggle }))",
            ),
            (
                "sel:1:2:r",
                "Some(Input(CardClicked { account_id: 1, id: 2, mode: Range }))",
            ),
            (
                "sel:1:2:x",
                "Some(Input(CardClicked { account_id: 1, id: 2, mode: Plain }))",
            ),
            (
                "sel:1:2",
                "Some(Input(CardClicked { account_id: 1, id: 2, mode: Plain }))",
            ),
            (
                "size:1:2:640",
                "Some(Input(FrameSized { account_id: 1, id: 2, height: 640 }))",
            ),
            ("open:1:2", "Some(Input(OpenHeader { account_id: 1, id: 2 }))"),
            ("seen:1:2", "Some(Input(MarkSeen { account_id: 1, id: 2 }))"),
            ("unsub:1:2", "Some(Input(Unsubscribe { account_id: 1, id: 2 }))"),
            (
                "mdn:1:2:send",
                "Some(Input(ReceiptAnswer { account_id: 1, id: 2, send: true }))",
            ),
            (
                "mdn:1:2:ignore",
                "Some(Input(ReceiptAnswer { account_id: 1, id: 2, send: false }))",
            ),
            (
                "tpl:1:2: edit ",
                "Some(Input(TemplateAction { account_id: 1, id: 2, edit: true }))",
            ),
            (
                "tpl:1:2:use",
                "Some(Input(TemplateAction { account_id: 1, id: 2, edit: false }))",
            ),
            (
                "invite:1:2:yes",
                "Some(Input(InviteAction { account_id: 1, id: 2, action: Answer(Accepted) }))",
            ),
            (
                "invite:1:2: maybe",
                "Some(Input(InviteAction { account_id: 1, id: 2, action: Answer(Tentative) }))",
            ),
            (
                "invite:1:2:no",
                "Some(Input(InviteAction { account_id: 1, id: 2, action: Answer(Declined) }))",
            ),
            (
                "invite:1:2:cal",
                "Some(Input(InviteAction { account_id: 1, id: 2, action: AddToCalendar }))",
            ),
            (
                "attopen:1:2: 3",
                "Some(Input(AttachmentAction { account_id: 1, id: 2, index: 3, inner: None, action: Open }))",
            ),
            (
                "attsave:1:2:x",
                "Some(Input(AttachmentAction { account_id: 1, id: 2, index: 0, inner: None, action: Save }))",
            ),
            (
                "attprev:1:2:1",
                "Some(Input(AttachmentAction { account_id: 1, id: 2, index: 1, inner: None, action: Preview(0) }))",
            ),
            (
                "attsave:1:2:3.4",
                "Some(Input(AttachmentAction { account_id: 1, id: 2, index: 3, inner: Some(4), action: Save }))",
            ),
            (
                "attfold:1:2:3,1",
                "Some(Input(AttachedFolded { account_id: 1, id: 2, index: 3, closed: true }))",
            ),
            (
                "found:1:2:3,9",
                "Some(Input(FindCounted { current: 3, total: 9 }))",
            ),
            (
                "found:1:2:3",
                "Some(Input(FindCounted { current: 0, total: 0 }))",
            ),
            (
                "cardmenu:1:2:10,20,800",
                "Some(Input(CardMenuFrom { account_id: 1, id: 2, x: 10.0, y: 20.0, page_width: 800.0 }))",
            ),
            ("tr:1:2", "Some(Input(Translate { account_id: 1, id: 2 }))"),
            (
                "fold:1:2:1",
                "Some(Input(Folded { account_id: 1, id: 2, folded: true }))",
            ),
            (
                "fold:1:2:0",
                "Some(Input(Folded { account_id: 1, id: 2, folded: false }))",
            ),
            (
                "scrollat:1:2:120",
                "Some(Input(ScrollAnchor { account_id: 1, id: 2, offset: 120 }))",
            ),
        ];
        for (msg, want) in cases {
            assert_eq!(parsed(msg), want, "{msg}");
        }
    }
}
