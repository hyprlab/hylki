//! Quoting only the text selected in the reader (#775).

use std::collections::{HashMap, HashSet};

use super::{escaped_lines, trim_empty_blocks};

/// The quoted block for a reply or a forward of part of a message: the
/// attribution line, then `selection`, the HTML the reader's page wrote out
/// for the selected text.
///
/// The attribution is marked `data-hylki-part`, which the editor opens
/// unfolded: the part was picked to be seen. An attribute rather than a
/// class, as the composer finds the quote by the exact `class`.
pub(crate) fn quoted_selection(attribution: &str, selection: &str) -> String {
    format!(
        "<p class=\"hylki-quote-attr\" data-hylki-part=\"\">{}</p><blockquote>{}</blockquote>",
        escaped_lines(attribution),
        trim_empty_blocks(&sanitized(selection))
    )
}

/// The selection cut down to what the page's script writes. It was made from
/// untrusted mail, inside a page showing it, so nothing is taken on trust.
fn sanitized(html: &str) -> String {
    let tags = HashSet::from([
        "p",
        "div",
        "span",
        "br",
        "hr",
        "ul",
        "ol",
        "li",
        "dl",
        "dt",
        "dd",
        "blockquote",
        "pre",
        "code",
        "table",
        "caption",
        "thead",
        "tbody",
        "tfoot",
        "tr",
        "td",
        "th",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "a",
        "b",
        "i",
        "u",
        "s",
        "sub",
        "sup",
    ]);
    ammonia::Builder::default()
        .tags(tags)
        .tag_attributes(HashMap::from([
            ("a", HashSet::from(["href"])),
            ("ol", HashSet::from(["start"])),
            ("td", HashSet::from(["colspan", "rowspan"])),
            ("th", HashSet::from(["colspan", "rowspan"])),
        ]))
        .generic_attributes(HashSet::from(["dir", "style"]))
        .url_schemes(HashSet::from(["http", "https", "mailto"]))
        .url_relative(ammonia::UrlRelative::Deny)
        .attribute_filter(|_, attribute, value| {
            (attribute != "style" || value == "white-space:pre-wrap").then(|| value.into())
        })
        .clean(html)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selection_is_quoted_under_its_attribution() {
        assert_eq!(
            quoted_selection("On <d>, A wrote:", "<p>one <b>two</b></p><p><br></p>"),
            "<p class=\"hylki-quote-attr\" data-hylki-part=\"\">On &lt;d&gt;, A wrote:</p>\
             <blockquote><p>one <b>two</b></p></blockquote>"
        );
    }

    /// Structure stays: a list's numbering, a table's spans, the spaces of
    /// plain text.
    #[test]
    fn structure_survives() {
        for html in [
            "<ol start=\"3\"><li>three</li></ol>",
            "<table><tbody><tr><td colspan=\"2\">x</td></tr></tbody></table>",
            "<div style=\"white-space:pre-wrap\">a   b<br>  c</div>",
        ] {
            assert_eq!(sanitized(html), html);
        }
    }

    /// A page that was got at still puts nothing live in the composer.
    #[test]
    fn nothing_else_gets_through() {
        let out = sanitized(
            "<p style=\"color:red\" onclick=\"x()\" class=\"y\">a</p><script>x()</script>\
             <img src=\"https://t.example/p.gif\"><a href=\"javascript:x()\">b</a>\
             <a href=\"/c\">c</a><span style=\"white-space:pre-wrap;color:red\">d</span>",
        );
        for bad in ["style", "onclick", "class", "script", "img", "x()", "href"] {
            assert!(!out.contains(bad), "{bad} in {out}");
        }
    }
}
