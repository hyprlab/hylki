//! Event notes as Pango markup, for a `gtk::Label`.
//!
//! Google Calendar and others store an event's DESCRIPTION as HTML
//! (`<br>`, `<b>`, `<a href>`), and a label showing it as text shows the tags
//! (#223). The few things a label can draw are kept: weight, slant,
//! underline, strike, monospace, links, line breaks and list bullets.
//! Everything else becomes its text.

use super::dom::{parse, Node};
use super::writer::is_block;

/// Does this DESCRIPTION read as HTML? Only a known tag counts, so notes that
/// merely mention `a < b` or `<name@example.org>` stay text.
pub(crate) fn looks_like_html(text: &str) -> bool {
    const TAGS: &[&str] = &[
        "a", "b", "i", "u", "s", "p", "br", "ul", "ol", "li", "div", "span", "strong", "em", "html",
        "body", "h1", "h2", "h3", "h4", "h5", "h6", "table", "pre", "font", "hr",
    ];
    let lower = text.to_ascii_lowercase();
    lower.match_indices('<').any(|(at, _)| {
        let rest = &lower[at + 1..];
        let rest = rest.strip_prefix('/').unwrap_or(rest);
        let len = rest
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(rest.len());
        let after = rest[len..].chars().next();
        TAGS.contains(&&rest[..len]) && matches!(after, Some(' ' | '>' | '/' | '\t' | '\n'))
    })
}

/// Notes as markup: HTML converted, plain text escaped with its web
/// addresses made links, so both kinds of notes behave the same.
pub(crate) fn notes_markup(text: &str) -> String {
    if looks_like_html(text) {
        html_to_pango(text)
    } else {
        text_to_pango(text.trim())
    }
}

fn esc(s: &str) -> String {
    gtk::glib::markup_escape_text(s).to_string()
}

fn text_to_pango(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = ["https://", "http://"]
        .iter()
        .filter_map(|p| rest.find(p))
        .min()
    {
        out.push_str(&esc(&rest[..at]));
        let tail = &rest[at..];
        let len = tail
            .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"'))
            .unwrap_or(tail.len());
        let url = tail[..len].trim_end_matches(['.', ',', ')', ';', ':', '!', '?']);
        out.push_str(&format!("<a href=\"{}\">{}</a>", esc(url), esc(url)));
        rest = &tail[url.len()..];
    }
    out.push_str(&esc(rest));
    out
}

/// Builds the markup with browser whitespace: runs collapsed, breaks only
/// between visible text, at most one blank line in a row.
struct Writer {
    out: String,
    /// Something visible has been written.
    started: bool,
    /// Line breaks owed before the next visible text.
    breaks: u8,
    space: bool,
}

impl Writer {
    fn block(&mut self, n: u8) {
        self.breaks = self.breaks.max(n);
        self.space = false;
    }

    fn visible(&mut self, s: &str) {
        self.flush();
        self.started = true;
        self.out.push_str(&esc(s));
    }

    fn text(&mut self, t: &str, pre: bool) {
        if pre {
            for (i, line) in t.split('\n').enumerate() {
                if i > 0 {
                    self.breaks += 1;
                }
                if !line.is_empty() {
                    self.visible(line);
                }
            }
            return;
        }
        let words = t.split(|c: char| c.is_whitespace() && c != '\u{a0}');
        for (i, word) in words.enumerate() {
            if i > 0 {
                self.space = true;
            }
            if !word.is_empty() {
                self.visible(word);
            }
        }
    }

    fn walk(&mut self, nodes: &[Node], pre: bool) {
        for node in nodes {
            let e = match node {
                Node::Text(t) => {
                    self.text(t, pre);
                    continue;
                }
                Node::Elem(e) => e,
            };
            let name = e.name.as_str();
            match name {
                "br" => {
                    self.breaks = (self.breaks + 1).min(2);
                    self.space = false;
                    continue;
                }
                "hr" => {
                    self.block(2);
                    continue;
                }
                "img" => continue,
                _ => {}
            }
            let block = is_block(name);
            if block {
                self.block(if name == "p" { 2 } else { 1 });
            }
            if name == "li" {
                self.visible("• ");
                self.space = false;
            }
            if matches!(name, "td" | "th") {
                self.space = true;
            }
            let tag = match name {
                "b" | "strong" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "th" => Some("b"),
                "i" | "em" | "cite" | "var" => Some("i"),
                "u" | "ins" => Some("u"),
                "s" | "strike" | "del" => Some("s"),
                "code" | "tt" | "kbd" | "samp" => Some("tt"),
                "sub" | "sup" | "small" | "big" => Some(name),
                _ => None,
            };
            let href = (name == "a")
                .then(|| e.attr("href"))
                .flatten()
                .map(str::trim)
                .filter(|h| {
                    let h = h.to_ascii_lowercase();
                    h.starts_with("https://") || h.starts_with("http://") || h.starts_with("mailto:")
                });
            // Opening a tag owes the pending break first, so the break never
            // lands inside the tag's text.
            if tag.is_some() || href.is_some() {
                self.flush();
            }
            if let Some(h) = href {
                self.out.push_str(&format!("<a href=\"{}\">", esc(h)));
            } else if let Some(t) = tag {
                self.out.push_str(&format!("<{t}>"));
            }
            if name == "ol" {
                self.walk_numbered(&e.children, pre);
            } else {
                self.walk(&e.children, pre || name == "pre");
            }
            if href.is_some() {
                self.out.push_str("</a>");
            } else if let Some(t) = tag {
                self.out.push_str(&format!("</{t}>"));
            }
            if block {
                self.block(if name == "p" { 2 } else { 1 });
            }
        }
    }

    /// An `<ol>`'s children, its items numbered instead of bulleted.
    fn walk_numbered(&mut self, nodes: &[Node], pre: bool) {
        let mut number = 0;
        for node in nodes {
            match node {
                Node::Elem(e) if e.name == "li" => {
                    number += 1;
                    self.block(1);
                    self.visible(&format!("{number}. "));
                    self.space = false;
                    self.walk(&e.children, pre);
                    self.block(1);
                }
                other => self.walk(std::slice::from_ref(other), pre),
            }
        }
    }

    /// Write owed breaks or a space now, ahead of an opening tag.
    fn flush(&mut self) {
        if !self.started {
            self.breaks = 0;
            self.space = false;
            return;
        }
        if self.breaks > 0 {
            self.out.push_str(&"\n".repeat(self.breaks.min(2).into()));
        } else if self.space {
            self.out.push(' ');
        }
        self.breaks = 0;
        self.space = false;
    }
}

fn html_to_pango(html: &str) -> String {
    let mut w = Writer {
        out: String::new(),
        started: false,
        breaks: 0,
        space: false,
    };
    w.walk(&parse(html), false);
    w.out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_tags_make_html() {
        assert!(looks_like_html("<i>Made by</i> <a href=\"https://x\">x</a>"));
        assert!(looks_like_html("line one<br>line two"));
        assert!(looks_like_html("<BR/>"));
        assert!(!looks_like_html("Call <ada@example.org> if a < b"));
        assert!(!looks_like_html("bring <notes>"));
    }

    #[test]
    fn google_notes_become_markup() {
        let html = "<i>This event was created by <a href=\"https://app.reclaim.ai/signup?utm_source=calendar&amp;utm_medium=x\">Reclaim</a>.</i><br><br>Agenda:<ul><li>one</li><li>two</li></ul>";
        assert_eq!(
            notes_markup(html),
            "<i>This event was created by <a href=\"https://app.reclaim.ai/signup?utm_source=calendar&amp;utm_medium=x\">Reclaim</a>.</i>\n\nAgenda:\n• one\n• two"
        );
    }

    #[test]
    fn ordered_lists_are_numbered() {
        assert_eq!(html_to_pango("<ol><li>a</li><li>b</li></ol>"), "1. a\n2. b");
    }

    #[test]
    fn markup_characters_are_escaped_and_unsafe_links_dropped() {
        assert_eq!(
            html_to_pango("<p>a &lt; b &amp; c</p><a href=\"javascript:x\">bad</a>"),
            "a &lt; b &amp; c\n\nbad"
        );
    }

    #[test]
    fn plain_notes_keep_their_lines_and_link_addresses() {
        assert_eq!(
            notes_markup("Room 2 & 3\nJoin https://meet.example.org/abc."),
            "Room 2 &amp; 3\nJoin <a href=\"https://meet.example.org/abc\">https://meet.example.org/abc</a>."
        );
    }

    #[test]
    fn every_result_parses_as_markup() {
        for html in [
            "<b>bold <i>both</b> slant</i>",
            "<p><a href=\"https://x\"><b>x</b></a></p><table><tr><th>A</th><td>1</td></tr></table>",
            "<pre>a\n  b</pre><h2>Head</h2>text",
        ] {
            let m = html_to_pango(html);
            // `<a>` is GtkLabel's own addition to Pango markup, so Pango is
            // handed the rest.
            let mut bare = m.replace("</a>", "");
            while let Some(at) = bare.find("<a href=") {
                let end = at + bare[at..].find('>').unwrap();
                bare.replace_range(at..=end, "");
            }
            assert!(gtk::pango::parse_markup(&bare, '\0').is_ok(), "{m}");
        }
    }
}
