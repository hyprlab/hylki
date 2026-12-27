//! The text of a card on its way between a server and the book kept here.
//!
//! A card is kept as the server gave it, but for two things the rest of
//! Hylki needs: a UID on every card, and the photo in the card itself where
//! the server only names an address for it. The line that holds such a
//! photo is marked, so the server gets its own line back.

use base64::Engine as _;

use crate::contacts::vcard::{
    insert_after_version, property_name, split_vcard_line, unescape_vcard_text, unfold_vcard,
};

/// The mark on a photo line put in here: what it was fetched from.
const FETCHED: &str = "X-HYLKI-FETCHED";

/// A card's content lines, unfolded, from BEGIN to END.
fn lines(card: &str) -> Vec<String> {
    unfold_vcard(card)
        .lines()
        .map(|l| l.trim_end_matches('\r').to_string())
        .filter(|l| !l.trim().is_empty())
        .collect()
}

fn name_of(line: &str) -> String {
    let prop = split_vcard_line(line).map_or(line, |(p, _)| p);
    property_name(prop).trim().to_ascii_uppercase()
}

/// The UID a card gives itself.
pub(super) fn uid_of(card: &str) -> Option<String> {
    lines(card).iter().find_map(|l| {
        let (prop, value) = split_vcard_line(l)?;
        let value = unescape_vcard_text(value.trim());
        (property_name(prop).trim().eq_ignore_ascii_case("UID") && !value.is_empty())
            .then_some(value)
    })
}

/// A card with a UID: its own, else `uid`.
pub(super) fn with_uid(card: &str, uid: &str) -> String {
    if uid_of(card).is_some() {
        return card.to_string();
    }
    insert_after_version(card, &format!("UID:{uid}"))
}

/// A card with another UID in place of its own, as a contact of its own.
pub(super) fn renamed(card: &str, uid: &str) -> String {
    let kept: Vec<String> = lines(card)
        .into_iter()
        .filter(|l| name_of(l) != "UID")
        .collect();
    insert_after_version(&joined(&kept), &format!("UID:{uid}"))
}

/// The addresses of a card, to find it by.
pub(super) fn emails(card: &str) -> Vec<String> {
    lines(card)
        .iter()
        .filter(|l| name_of(l) == "EMAIL")
        .filter_map(|l| split_vcard_line(l))
        .map(|(_, v)| unescape_vcard_text(v.trim()))
        .filter(|v| !v.is_empty())
        .collect()
}

/// The web address a card's photo is at, when it is not in the card.
pub(super) fn photo_address(card: &str) -> Option<String> {
    lines(card).iter().find_map(|l| {
        let (prop, value) = split_vcard_line(l)?;
        if name_of(l) != "PHOTO" || prop.contains(FETCHED) {
            return None;
        }
        let value = unescape_vcard_text(value.trim());
        let lower = value.to_ascii_lowercase();
        (lower.starts_with("https://") || lower.starts_with("http://")).then_some(value)
    })
}

/// What the photo put in this card was fetched from.
pub(super) fn fetched_from(card: &str) -> Option<String> {
    let line = fetched_line(card)?;
    let (prop, _) = split_vcard_line(&line)?;
    let at = prop.find(FETCHED)? + FETCHED.len() + 2;
    prop.get(at..)?.split('"').next().map(str::to_string)
}

fn fetched_line(card: &str) -> Option<String> {
    lines(card).into_iter().find(|l| {
        name_of(l) == "PHOTO" && split_vcard_line(l).is_some_and(|(p, _)| p.contains(FETCHED))
    })
}

/// A card with `photo` in it, fetched from `from`, in place of the line
/// that named it.
pub(super) fn with_photo(card: &str, photo: &[u8], from: &str) -> String {
    let kind = match crate::models::image_ext(photo) {
        "png" => "PNG",
        "gif" => "GIF",
        _ => "JPEG",
    };
    let line = format!(
        "PHOTO;ENCODING=b;TYPE={kind};{FETCHED}=\"{}\":{}",
        from.replace(['"', '\r', '\n'], ""),
        base64::engine::general_purpose::STANDARD.encode(photo)
    );
    with_photo_line(card, Some(&line))
}

/// The photo put in `old` carried over to `new`, the same card read again,
/// when it is still the one the card names, or, with `apart`, when the card
/// names none because its server keeps photos apart.
pub(super) fn keep_photo(old: &str, new: &str, apart: bool) -> Option<String> {
    let from = fetched_from(old)?;
    let same = match photo_address(new) {
        Some(now) => now == from,
        None => apart,
    };
    same.then(|| fetched_line(old))
        .flatten()
        .map(|l| with_photo_line(new, Some(&l)))
}

/// The card with its photo lines replaced by one, or by none.
fn with_photo_line(card: &str, line: Option<&str>) -> String {
    let mut out: Vec<String> = lines(card)
        .into_iter()
        .filter(|l| name_of(l) != "PHOTO")
        .collect();
    if let Some(l) = line {
        let end = out.iter().rposition(|l| name_of(l) == "END");
        out.insert(end.unwrap_or(out.len()), l.to_string());
    }
    joined(&out)
}

/// The photo the user set in `card`: one in the card that was not fetched.
pub(super) fn own_photo(card: &str) -> Option<Vec<u8>> {
    if fetched_line(card).is_some() {
        return None;
    }
    crate::contacts::vcard::vcard_photo_with(card, false)
}

/// The card as the server gets it: `server` is what it gave, whose own
/// photo line goes back in place of a fetched photo.
pub(super) fn outgoing(card: &str, server: Option<&str>) -> String {
    let mut out = lines(card);
    if let Some(at) = out
        .iter()
        .position(|l| split_vcard_line(l).is_some_and(|(p, _)| p.contains(FETCHED)))
    {
        out.remove(at);
        let theirs = server.map(lines).unwrap_or_default();
        for l in theirs.into_iter().filter(|l| name_of(l) == "PHOTO").rev() {
            out.insert(at, l);
        }
    }
    joined(&out)
}

/// Lines put together as a card is written: folded at 75 bytes, each ended
/// with CRLF (RFC 2426, 2.6).
fn joined(lines: &[String]) -> String {
    let mut out = String::new();
    for l in lines {
        let mut room = 75;
        for c in l.chars() {
            if room < c.len_utf8() {
                out.push_str("\r\n ");
                room = 74;
            }
            out.push(c);
            room -= c.len_utf8();
        }
        out.push_str("\r\n");
    }
    out
}

/// Whether two cards say the same, whatever their order, folding and
/// revision stamps.
pub(super) fn same(a: &str, b: &str) -> bool {
    content(a) == content(b)
}

/// A card's lines but those that change with every save.
fn content(card: &str) -> Vec<String> {
    let mut l: Vec<String> = lines(card)
        .into_iter()
        .filter(|l| !matches!(name_of(l).as_str(), "REV" | "PRODID" | "VERSION"))
        .collect();
    l.sort();
    l
}

/// Changes made here to a card that has changed on the server since: `mine`
/// and `theirs` both come from `base`. The two are put together when they
/// touch different properties; `None` when they touch the same one.
pub(super) fn merged(base: &str, mine: &str, theirs: &str) -> Option<String> {
    let (b, m, t) = (content(base), content(mine), content(theirs));
    let less = |a: &[String], b: &[String]| -> Vec<String> {
        a.iter().filter(|l| !b.contains(l)).cloned().collect()
    };
    let (gone, new) = (less(&b, &m), less(&m, &b));
    let (their_gone, their_new) = (less(&b, &t), less(&t, &b));
    // A name is one thing in two properties.
    let touched = |lines: &[&Vec<String>]| -> std::collections::HashSet<String> {
        lines
            .iter()
            .flat_map(|l| l.iter())
            .map(|l| match name_of(l).as_str() {
                "FN" => "N".to_string(),
                other => other.to_string(),
            })
            .collect()
    };
    // The same change on both sides is no disagreement.
    let same_change = |name: &str| {
        let of = |l: &[String]| -> Vec<String> {
            l.iter().filter(|l| name_of(l) == name).cloned().collect()
        };
        of(&m) == of(&t)
    };
    let mine_touched = touched(&[&gone, &new]);
    let clash = touched(&[&their_gone, &their_new])
        .into_iter()
        .filter(|n| mine_touched.contains(n))
        .any(|n| !(same_change(&n) && (n != "N" || same_change("FN"))));
    if clash {
        return None;
    }
    let mut out: Vec<String> = lines(theirs)
        .into_iter()
        .filter(|l| !gone.contains(l))
        .collect();
    let end = out
        .iter()
        .rposition(|l| name_of(l) == "END")
        .unwrap_or(out.len());
    let add: Vec<String> = new.into_iter().filter(|l| !out.contains(l)).collect();
    out.splice(end..end, add);
    Some(joined(&out))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:a\r\nFN:Ann Lee\r\nN:Lee;Ann;;;\r\n\
                        TEL:1\r\nEMAIL:ann@x.org\r\nREV:1\r\nEND:VCARD\r\n";

    #[test]
    fn a_card_gets_a_uid_only_when_it_has_none() {
        assert_eq!(with_uid(BASE, "z"), BASE);
        let bare = "BEGIN:VCARD\nVERSION:3.0\nFN:Bob\nEND:VCARD\n";
        let card = with_uid(bare, "z");
        assert_eq!(uid_of(&card).as_deref(), Some("z"));
        assert_eq!(uid_of(&renamed(BASE, "q")).as_deref(), Some("q"));
        assert_eq!(renamed(BASE, "q").matches("UID").count(), 1);
    }

    #[test]
    fn a_fetched_photo_is_shown_here_and_the_servers_line_goes_back() {
        let server = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:a\r\nFN:Ann\r\n\
                      PHOTO;VALUE=uri;X-ABCROP-RECTANGLE=\"ABClipRect_1&0&0\":https://gateway.icloud.com/p/1?a=b\r\n\
                      END:VCARD\r\n";
        let from = photo_address(server).unwrap();
        assert_eq!(from, "https://gateway.icloud.com/p/1?a=b");
        let here = with_photo(server, b"\xff\xd8\xffjpegjpeg", &from);
        assert_eq!(fetched_from(&here).as_deref(), Some(from.as_str()));
        assert!(photo_address(&here).is_none());
        assert_eq!(
            crate::contacts::vcard::vcard_photo_with(&here, false).as_deref(),
            Some(&b"\xff\xd8\xffjpegjpeg"[..])
        );
        assert!(own_photo(&here).is_none());
        let back = outgoing(&here, Some(server));
        assert!(same(&back, server), "{back}");
        // Read again with the same photo, it is not fetched twice.
        assert!(same(&keep_photo(&here, server, false).unwrap(), &here));
        let other = server.replace("/p/1", "/p/2");
        assert!(keep_photo(&here, &other, false).is_none());
        // Taken off here, it is not put back.
        let without = with_photo_line(&here, None);
        assert!(!outgoing(&without, Some(server)).contains("PHOTO"));
    }

    #[test]
    fn long_lines_are_folded_between_characters() {
        let card = format!("BEGIN:VCARD\r\nNOTE:{}\r\nEND:VCARD\r\n", "é".repeat(100));
        let out = outgoing(&card, None);
        assert!(out.split("\r\n").all(|l| l.len() <= 75));
        assert!(same(&out, &card));
    }

    #[test]
    fn changes_to_different_properties_are_put_together() {
        let mine = BASE.replace("TEL:1\r\n", "TEL:1\r\nTEL:2\r\n");
        let theirs = BASE.replace("EMAIL:ann@x.org", "EMAIL:ann@y.org");
        let both = merged(BASE, &mine, &theirs).unwrap();
        assert!(
            both.contains("TEL:2") && both.contains("ann@y.org") && !both.contains("ann@x.org")
        );
        assert!(both.trim_end().ends_with("END:VCARD"));
    }

    #[test]
    fn changes_to_the_same_property_are_not() {
        let mine = BASE.replace("TEL:1", "TEL:2");
        let theirs = BASE.replace("TEL:1", "TEL:3");
        assert!(merged(BASE, &mine, &theirs).is_none());
        // A first name here and a last name there make neither name.
        let mine = BASE.replace("FN:Ann Lee", "FN:Anna Lee");
        let theirs = BASE.replace("N:Lee;Ann", "N:Li;Ann");
        assert!(merged(BASE, &mine, &theirs).is_none());
        // The same change on both sides is agreed on.
        let both = BASE.replace("TEL:1", "TEL:2");
        assert!(same(&merged(BASE, &both, &both).unwrap(), &both));
        // Only the server's stamp moved.
        let stamp = BASE.replace("REV:1", "REV:2");
        let mine = BASE.replace("TEL:1", "TEL:2");
        assert!(same(&merged(BASE, &mine, &stamp).unwrap(), &mine));
    }
}
