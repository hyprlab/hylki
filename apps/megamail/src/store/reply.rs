//! A reply follows message headers, never addresses found in the body.
use megamail_core::worker::{invalid_recipient, parse_recipients};
use std::collections::HashSet;

#[derive(Debug, PartialEq)]
pub struct Recipients {
    pub to: String,
    pub cc: String,
    pub redirected: bool,
}

pub fn recipients(
    from: &str,
    reply_to: &str,
    to: &str,
    cc: &str,
    own: &[String],
    all: bool,
) -> Result<Recipients, &'static str> {
    let mut seen: HashSet<_> = own.iter().map(|s| s.trim().to_ascii_lowercase()).collect();
    let sender = from.trim().to_ascii_lowercase();
    let sent_by_me = seen.contains(&sender);
    let mut external = |header: &str| {
        if header.contains(['\r', '\n']) || invalid_recipient(header).is_some() {
            return Err("Invalid recipient header. Choose the recipient manually.");
        }
        Ok(parse_recipients(header)
            .into_iter()
            .map(|(_, address)| address)
            .filter(|a| seen.insert(a.to_ascii_lowercase()))
            .collect::<Vec<_>>())
    };
    let explicit = !reply_to.trim().is_empty();
    let targets = if explicit {
        external(reply_to)?
    } else if sent_by_me {
        external(to)?
    } else {
        external(from)?
    };
    if targets.is_empty() {
        return Err("No external reply address. Choose the recipient manually.");
    }
    let redirected = explicit && (targets.len() != 1 || !targets[0].eq_ignore_ascii_case(&sender));
    let copies = if all {
        let mut copies = external(to)?;
        copies.extend(external(cc)?);
        copies.join(", ")
    } else {
        String::new()
    };
    Ok(Recipients {
        to: targets.join(", "),
        cc: copies,
        redirected,
    })
}

pub fn references(prior: &str, parent: &str) -> String {
    let parent = parent.trim().trim_matches(['<', '>']);
    if parent.is_empty() {
        return String::new();
    }
    prior
        .split_whitespace()
        .map(|id| id.trim_matches(['<', '>']))
        .filter(|id| !id.is_empty() && *id != parent)
        .chain([parent])
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn quote(date: &str, sender: &str, body: &str) -> String {
    let mut result = format!(
        "\n\n> On {}, {} wrote:",
        date.replace(['\n', '\r'], " "),
        sender.replace(['\n', '\r'], " ")
    );
    for line in body.lines() {
        result.push_str("\n> ");
        result.push_str(line);
    }
    result
}

pub fn split_quote(body: &str) -> (&str, Option<&str>) {
    if let Some((answer, quote)) = body.rsplit_once("\n\n> On ")
        && quote.lines().next().is_some_and(|s| s.ends_with(" wrote:"))
        && quote.lines().skip(1).all(|s| s.starts_with('>'))
    {
        return (answer, Some(&body[answer.len() + 2..]));
    }
    (body, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relay_targets_only_header_and_excludes_aliases_from_copies() {
        let own: [String; 2] = ["desk@example.org".into(), "alias@example.org".into()];
        let r = recipients(
            &own[0],
            "\"Last, First\" <client@example.net>",
            &own[0],
            "ALIAS@example.org, CLIENT@example.net, bob@example.net, Bob@example.net",
            &own,
            true,
        )
        .unwrap();
        assert_eq!(
            r,
            Recipients {
                to: "client@example.net".into(),
                cc: "bob@example.net".into(),
                redirected: true
            }
        );
        assert!(recipients(&own[0], "", &own[1], "", &own, false).is_err());
        assert!(recipients("sender@example.org", "malformed", "", "", &own, false).is_err());
        assert_eq!(
            recipients(&own[1], "", "client@example.org", "", &own, false)
                .unwrap()
                .to,
            "client@example.org"
        );
        assert_eq!(references("<a> b c", "c"), "a b c");
    }
}
