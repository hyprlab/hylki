//! The HTML tree the Markdown writer and `plain_text` walk.

use super::writer::is_block;

/// A parsed element.
#[derive(Debug)]
pub(super) struct Elem {
    pub(super) name: String,
    pub(super) attrs: Vec<(String, String)>,
    pub(super) children: Vec<Node>,
}

#[derive(Debug)]
pub(super) enum Node {
    Text(String),
    Elem(Elem),
}

impl Elem {
    pub(super) fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// Parse HTML into a forest the way a browser would (html5ever): unknown
/// tags, unclosed tags and stray closers are all survivable, because this
/// runs over mail bodies and hand-written source, not validated documents.
/// Only the body's content is kept; `<script>`, `<style>` and comments never
/// become text.
pub(super) fn parse(html: &str) -> Vec<Node> {
    use html5ever::tendril::TendrilSink;
    use markup5ever_rcdom::{Handle, NodeData, RcDom};

    fn element_named(parent: &Handle, tag: &str) -> Option<Handle> {
        parent
            .children
            .borrow()
            .iter()
            .find(
                |c| matches!(&c.data, NodeData::Element { name, .. } if name.local.as_ref() == tag),
            )
            .cloned()
    }
    fn children(parent: &Handle) -> Vec<Node> {
        parent
            .children
            .borrow()
            .iter()
            .filter_map(convert)
            .collect()
    }
    fn convert(handle: &Handle) -> Option<Node> {
        match &handle.data {
            NodeData::Text { contents } => Some(Node::Text(contents.borrow().to_string())),
            NodeData::Element { name, attrs, .. } => {
                let tag = name.local.to_string();
                if tag == "script" || tag == "style" {
                    return None;
                }
                let attrs = attrs
                    .borrow()
                    .iter()
                    .map(|a| (a.name.local.to_string(), a.value.to_string()))
                    .collect();
                Some(Node::Elem(Elem {
                    name: tag,
                    attrs,
                    children: children(handle),
                }))
            }
            _ => None,
        }
    }

    let dom = html5ever::parse_document(RcDom::default(), Default::default()).one(html);
    element_named(&dom.document, "html")
        .and_then(|root| element_named(&root, "body"))
        .map(|body| children(&body))
        .unwrap_or_default()
}

/// An HTML body as plain text, for list previews: its words, a line break
/// for each block and `<br>`, whitespace collapsed as a browser does
/// outside `<pre>`, each line trimmed, and at most one blank line in a row.
pub(crate) fn plain_text(html: &str) -> String {
    text_content(html, false)
}

/// A readable offline copy also needs indentation, link destinations and
/// image descriptions. Previews omit these to keep the list compact.
pub(crate) fn offline_text(html: &str) -> String {
    text_content(html, true)
}

fn text_content(html: &str, offline: bool) -> String {
    fn walk(nodes: &[Node], pre: bool, offline: bool, out: &mut String) {
        for node in nodes {
            match node {
                Node::Text(t) if pre => out.push_str(t),
                Node::Text(t) => {
                    let mut last_space = out.ends_with([' ', '\n']);
                    for c in t.chars() {
                        let space = c.is_whitespace();
                        if !(space && last_space) {
                            out.push(if space { ' ' } else { c });
                        }
                        last_space = space;
                    }
                }
                Node::Elem(e) if e.name == "br" => out.push('\n'),
                Node::Elem(e) => {
                    let block = is_block(&e.name);
                    if block && !out.is_empty() && !out.ends_with('\n') {
                        out.push('\n');
                    }
                    let plain = offline && e.attr("class") == Some("hylki-plain");
                    let start = out.len();
                    walk(&e.children, pre || plain || e.name == "pre", offline, out);
                    if offline && e.name == "img" {
                        out.push_str(e.attr("alt").unwrap_or_default());
                    }
                    if offline && e.name == "a" {
                        let href = e.attr("href").unwrap_or_default().trim();
                        let text = out[start..].trim();
                        if !text.is_empty()
                            && text != href
                            && (href.starts_with("https://") || href.starts_with("http://"))
                        {
                            out.push_str(" (");
                            out.push_str(href);
                            out.push(')');
                        }
                    }
                    if block {
                        out.push_str(if e.name == "p" { "\n\n" } else { "\n" });
                    }
                }
            }
        }
    }
    let mut text = String::new();
    let pre = offline && crate::mail::quote::body_is_pre_wrap(html);
    walk(&parse(html), pre, offline, &mut text);
    let mut out = String::new();
    let mut blank = false;
    for line in text.lines() {
        let space = |c| c == ' ' || c == '\u{a0}';
        let line = if offline {
            line.trim_end_matches(space)
        } else {
            line.trim_matches(space)
        };
        if line.is_empty() {
            if !blank && !out.is_empty() {
                out.push('\n');
            }
            blank = true;
        } else {
            out.push_str(line);
            out.push('\n');
            blank = false;
        }
    }
    if offline {
        out.trim_end().to_string()
    } else {
        out.trim().to_string()
    }
}
