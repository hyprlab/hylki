//! Walking the parsed message: which elements and attributes are kept,
//! which are hidden or decoration, and what each becomes in the output.

use super::{Elem, Out};
use markup5ever_rcdom::{Handle, NodeData};

/// The class and id markers kept on an element: what the wrapper's quote
/// fold and the plain-text sheet look for. Nothing else of the sender's
/// classes survives.
const KEPT_CLASSES: [&str; 6] = [
    "gmail_quote",
    "gmail_signature",
    "moz-signature",
    "hylki-quote-attr",
    "hylki-plain",
    "yahoo_quoted",
];

const KEPT_IDS: [&str; 2] = ["divRplyFwdMsg", "Signature"];

fn attr<'a>(attrs: &'a [html5ever::Attribute], name: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|a| &*a.name.local == name)
        .map(|a| &*a.value)
}

/// Emit `node` and what is under it into `out`. `pre` keeps whitespace as
/// written; `in_link` drops nested links (they are invalid, and a table of
/// links inside a link is a common newsletter mistake); `no_size` says the
/// font size here is zero, so text right here is never seen (#826).
pub(super) fn walk(
    node: &Handle,
    out: &mut Vec<Out>,
    sheet: &Sheet,
    pre: bool,
    in_link: bool,
    no_size: bool,
) {
    match &node.data {
        NodeData::Document => {
            for c in node.children.borrow().iter() {
                walk(c, out, sheet, pre, in_link, no_size);
            }
        }
        // Text at a zero font size: a preheader, or the stray characters a
        // template leaves between the cells of a layout whose cells all set
        // font-size:0 (MJML's way), which the sender's layout never shows.
        // A space stays, so the words either side don't run together.
        NodeData::Text { contents } if no_size => {
            if contents.borrow().chars().any(char::is_whitespace) {
                out.push(Out::Text(" ".into()));
            }
        }
        NodeData::Text { contents } => {
            let text = contents.borrow();
            if pre {
                out.push(Out::Text(text.to_string()));
            } else {
                out.push(Out::Text(collapse_space(&text)));
            }
        }
        NodeData::Element { name, attrs, .. } => {
            let tag: String = (*name.local).to_ascii_lowercase();
            let attrs = attrs.borrow();
            if is_hidden(&attrs) {
                return;
            }
            let no_size = sheet.no_size(&tag, &attrs, no_size);
            let children = |out: &mut Vec<Out>, pre: bool, in_link: bool| {
                for c in node.children.borrow().iter() {
                    walk(c, out, sheet, pre, in_link, no_size);
                }
            };
            let push_elem = |out: &mut Vec<Out>, mut e: Elem, pre: bool, in_link: bool| {
                mark(&mut e, &attrs);
                children(&mut e.kids, pre, in_link);
                out.push(Out::Elem(e));
            };
            match tag.as_str() {
                // Dropped with everything inside: code, styling, chrome and
                // the parts of a page a message has no business carrying.
                "script" | "style" | "head" | "title" | "meta" | "link" | "template"
                | "noscript" | "iframe" | "frame" | "frameset" | "object" | "embed" | "applet"
                | "svg" | "math" | "canvas" | "form" | "input" | "button" | "select"
                | "textarea" | "option" | "datalist" | "map" | "area" | "base" | "audio"
                | "video" | "source" | "track" | "picture" | "o:p" | "xml" => {}
                "br" => out.push(Out::Elem(Elem::new("br"))),
                "hr" => out.push(Out::Elem(Elem::new("hr"))),
                "img" => {
                    if let Some(img) = image(&attrs) {
                        out.push(Out::Elem(img));
                    }
                }
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    let tag: &'static str = match tag.as_str() {
                        "h1" => "h1",
                        "h2" => "h2",
                        "h3" => "h3",
                        "h4" => "h4",
                        "h5" => "h5",
                        _ => "h6",
                    };
                    push_elem(out, Elem::new(tag), pre, in_link);
                }
                "p" => push_elem(out, Elem::new("p"), pre, in_link),
                "ul" | "menu" => push_elem(out, Elem::new("ul"), pre, in_link),
                "ol" => push_elem(out, Elem::new("ol"), pre, in_link),
                "li" => push_elem(out, Elem::new("li"), pre, in_link),
                "dl" => push_elem(out, Elem::new("dl"), pre, in_link),
                "dt" => push_elem(out, Elem::new("dt"), pre, in_link),
                "dd" => push_elem(out, Elem::new("dd"), pre, in_link),
                // The Indent of Hylki's composer (and of other WebKit and
                // Blink editors) is a borderless blockquote, not a quote
                // (#358).
                "blockquote"
                    if attr(&attrs, "style").is_some_and(|s| {
                        s.replace(' ', "")
                            .to_ascii_lowercase()
                            .contains("border:none")
                    }) =>
                {
                    push_elem(out, Elem::new("div"), pre, in_link)
                }
                "blockquote" => {
                    let mut e = Elem::new("blockquote");
                    if attr(&attrs, "type").is_some_and(|t| t.eq_ignore_ascii_case("cite")) {
                        e.attrs.push(("type", "cite".into()));
                    }
                    push_elem(out, e, pre, in_link);
                }
                "pre" | "listing" | "xmp" | "plaintext" => {
                    push_elem(out, Elem::new("pre"), true, in_link)
                }
                "figure" => push_elem(out, Elem::new("figure"), pre, in_link),
                "figcaption" | "caption" => push_elem(out, Elem::new("figcaption"), pre, in_link),
                "table" => {
                    if is_data_table(node) {
                        push_elem(out, Elem::new("table"), pre, in_link);
                    } else {
                        // A layout table: its cells become plain blocks, in
                        // reading order, and the grid is gone.
                        push_elem(out, Elem::new("div"), pre, in_link);
                    }
                }
                "tr" => {
                    if in_data_table(node) {
                        push_elem(out, Elem::new("tr"), pre, in_link);
                    } else {
                        children(out, pre, in_link);
                    }
                }
                "td" | "th" => {
                    if in_data_table(node) {
                        let tag: &'static str = if tag == "th" { "th" } else { "td" };
                        push_elem(out, Elem::new(tag), pre, in_link);
                    } else {
                        push_elem(out, Elem::new("div"), pre, in_link);
                    }
                }
                "thead" | "tbody" | "tfoot" | "colgroup" | "col" => {
                    if tag == "colgroup" || tag == "col" {
                        return;
                    }
                    children(out, pre, in_link);
                }
                "div" | "section" | "article" | "main" | "header" | "footer" | "aside" | "nav"
                | "center" | "address" | "details" | "summary" | "fieldset" | "legend" | "body"
                | "html" => {
                    // A plain-text part keeps its line structure (#181): the
                    // worker wraps it in `.hylki-plain`, and so does this.
                    // (`body_html` puts the class on `<body>` itself for a
                    // plain-text message; that body becomes the div.)
                    let plain = has_class(&attrs, "hylki-plain");
                    if (tag == "body" || tag == "html") && !plain {
                        children(out, pre, in_link);
                    } else {
                        push_elem(out, Elem::new("div"), pre || plain, in_link);
                    }
                }
                "a" => match (in_link, link_href(&attrs)) {
                    (false, Some(href)) => {
                        let mut e = Elem::new("a");
                        e.attrs.push(("href", href));
                        if let Some(t) = attr(&attrs, "title").filter(|t| !t.trim().is_empty()) {
                            e.attrs.push(("title", t.trim().to_string()));
                        }
                        push_elem(out, e, pre, true);
                    }
                    _ => children(out, pre, in_link),
                },
                "strong" | "b" => push_elem(out, Elem::new("strong"), pre, in_link),
                "em" | "i" | "cite" | "var" | "dfn" => {
                    push_elem(out, Elem::new("em"), pre, in_link)
                }
                "u" | "ins" => push_elem(out, Elem::new("u"), pre, in_link),
                "s" | "strike" | "del" => push_elem(out, Elem::new("s"), pre, in_link),
                "sub" => push_elem(out, Elem::new("sub"), pre, in_link),
                "sup" => push_elem(out, Elem::new("sup"), pre, in_link),
                "code" | "kbd" | "samp" | "tt" => push_elem(out, Elem::new("code"), pre, in_link),
                "mark" => push_elem(out, Elem::new("mark"), pre, in_link),
                "small" => push_elem(out, Elem::new("small"), pre, in_link),
                "q" => push_elem(out, Elem::new("q"), pre, in_link),
                "abbr" => {
                    let mut e = Elem::new("abbr");
                    if let Some(t) = attr(&attrs, "title").filter(|t| !t.trim().is_empty()) {
                        e.attrs.push(("title", t.trim().to_string()));
                    }
                    push_elem(out, e, pre, in_link);
                }
                // Everything else — span, font, label, o:p, custom tags —
                // is a container the reader sees through.
                _ => children(out, pre, in_link),
            }
        }
        NodeData::Doctype { .. }
        | NodeData::Comment { .. }
        | NodeData::ProcessingInstruction { .. } => {}
    }
}

/// What the sender's style sheets say about font sizes, read only as far
/// as Reader View needs (#826): which elements a rule could size.
#[derive(Default)]
pub(super) struct Sheet {
    /// Tag names a rule that sets a font size ends on (`p`, `h3`, `td`…).
    tags: Vec<String>,
    /// A rule that sets a font size could land on any element (`*`, a bare
    /// `[attr]` or `:pseudo`).
    any: bool,
}

impl Sheet {
    /// The sheets of the document under `node`.
    pub(super) fn of(node: &Handle) -> Sheet {
        let mut css = String::new();
        style_text(node, &mut css);
        let mut sheet = Sheet::default();
        let css = strip_comments(&css);
        let mut rest = css.as_str();
        // Each `}` closes a rule: its declarations follow the last `{`,
        // its selectors come after the `{` of any @media around it.
        while let Some(close) = rest.find('}') {
            let chunk = &rest[..close];
            rest = &rest[close + 1..];
            let Some(open) = chunk.rfind('{') else {
                continue;
            };
            let sizes = declarations(&chunk[open + 1..])
                .iter()
                .any(|(p, _)| p == "font-size" || p == "font");
            if !sizes {
                continue;
            }
            let selectors = chunk[..open].rsplit('{').next().unwrap_or_default();
            for selector in selectors.split(',') {
                // The element a selector lands on is its last compound.
                let last = selector
                    .trim()
                    .rsplit(|c: char| c.is_whitespace() || matches!(c, '>' | '+' | '~'))
                    .next()
                    .unwrap_or_default();
                let tag: String = last
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                    .collect();
                if !tag.is_empty() {
                    sheet.tags.push(tag.to_ascii_lowercase());
                } else if !last.starts_with(['.', '#']) && !last.is_empty() {
                    sheet.any = true;
                }
            }
        }
        sheet
    }

    /// Whether text right in this element has no size, `inherited` being
    /// the answer for its parent. Its own style beats the sender's style
    /// sheet; without one the zero passes on only where the sheet can't
    /// have set a size: a button under a zero-size cell sets its own by
    /// class.
    pub(super) fn no_size(
        &self,
        tag: &str,
        attrs: &[html5ever::Attribute],
        inherited: bool,
    ) -> bool {
        zero_font(attrs).unwrap_or_else(|| {
            let sized = tag == "font" && attr(attrs, "size").is_some();
            inherited && !sized && !self.may_size(tag, attrs)
        })
    }

    /// Whether a rule could set this element's font size: by its class, its
    /// id or its tag.
    fn may_size(&self, tag: &str, attrs: &[html5ever::Attribute]) -> bool {
        self.any
            || attr(attrs, "class").is_some()
            || attr(attrs, "id").is_some()
            || self.tags.iter().any(|t| t == tag)
    }
}

/// The text of every `<style>` under `node`, one after another.
fn style_text(node: &Handle, into: &mut String) {
    // A list, not recursion: nothing limits how deep a sender nests.
    let mut open = vec![node.clone()];
    while let Some(node) = open.pop() {
        let children = node.children.borrow();
        match &node.data {
            NodeData::Element { name, .. } if (*name.local).eq_ignore_ascii_case("style") => {
                for c in children.iter() {
                    if let NodeData::Text { contents } = &c.data {
                        into.push_str(&contents.borrow());
                        into.push('\n');
                    }
                }
            }
            _ => open.extend(children.iter().rev().cloned()),
        }
    }
}

fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        rest = rest[start + 2..]
            .find("*/")
            .map_or("", |end| &rest[start + 2 + end + 2..]);
    }
    out.push_str(rest);
    out
}

/// Carry the quote/signature/plain markers over, and nothing else.
fn mark(e: &mut Elem, attrs: &[html5ever::Attribute]) {
    if let Some(class) = attr(attrs, "class") {
        let kept: Vec<&str> = class
            .split_ascii_whitespace()
            .filter(|c| KEPT_CLASSES.contains(c))
            .collect();
        if !kept.is_empty() {
            e.attrs.push(("class", kept.join(" ")));
        }
    }
    if let Some(id) = attr(attrs, "id") {
        if KEPT_IDS.contains(&id.trim()) {
            e.attrs.push(("id", id.trim().to_string()));
        }
    }
}

fn has_class(attrs: &[html5ever::Attribute], class: &str) -> bool {
    attr(attrs, "class").is_some_and(|c| c.split_ascii_whitespace().any(|x| x == class))
}

/// Runs of whitespace become one space, as a browser would show them.
fn collapse_space(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        if matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}') {
            if !space {
                out.push(' ');
                space = true;
            }
        } else {
            out.push(c);
            space = false;
        }
    }
    out
}

/// The `style` attribute's declarations, lowercased, as (property, value)
/// with `!important` and surrounding space removed.
fn declarations(style: &str) -> Vec<(String, String)> {
    style
        .split(';')
        .filter_map(|d| {
            let (k, v) = d.split_once(':')?;
            let k = k.trim().to_ascii_lowercase();
            let v = v.to_ascii_lowercase().replace("!important", "");
            Some((k, v.trim().to_string()))
        })
        .collect()
}

/// A CSS length that amounts to nothing: `0`, `0px`, `0.0em`…
fn is_zero_length(v: &str) -> bool {
    let n: String = v
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    !n.is_empty() && n.parse::<f64>().is_ok_and(|n| n == 0.0)
}

/// A length in pixels (a bare number counts as pixels, as HTML attributes
/// do); `None` for anything else (percentages, em…).
fn px(v: &str) -> Option<f64> {
    let v = v.trim();
    let n: String = v
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let rest = v[n.len()..].trim();
    if n.is_empty() || !(rest.is_empty() || rest.eq_ignore_ascii_case("px")) {
        return None;
    }
    n.parse().ok()
}

/// Whether the sender hid this element: preview text a client shows in the
/// list but never in the message, Outlook-only blocks, collapsed spacers.
pub(crate) fn is_hidden(attrs: &[html5ever::Attribute]) -> bool {
    if attr(attrs, "hidden").is_some() {
        return true;
    }
    let Some(style) = attr(attrs, "style") else {
        return false;
    };
    let decls = declarations(style);
    let get = |k: &str| {
        decls
            .iter()
            .rev()
            .find(|(p, _)| p == k)
            .map(|(_, v)| v.as_str())
    };
    if get("display").is_some_and(|v| v == "none")
        || get("visibility").is_some_and(|v| v == "hidden")
        || get("mso-hide").is_some_and(|v| v == "all")
        || get("opacity").is_some_and(|v| v.parse::<f64>().is_ok_and(|n| n == 0.0))
    {
        return true;
    }
    // A zero-size box that clips its content is a preheader by another
    // name. Only with the clipping: a zero font size on its own is how
    // MJML and its like build every column and cell (their children set
    // their own), so it says nothing about what is shown.
    let clipped = get("overflow").is_some_and(|v| v == "hidden");
    clipped
        && (get("max-height").is_some_and(is_zero_length)
            || get("height").is_some_and(is_zero_length)
            || get("width").is_some_and(is_zero_length))
}

/// Whether this element's own style sets its font size to zero, by
/// `font-size` or by the `font` shorthand (`font: 0/0 a`): `None` when it
/// sets none, or one relative to its parent's (which zero times anything
/// keeps).
fn zero_font(attrs: &[html5ever::Attribute]) -> Option<bool> {
    let decls = declarations(attr(attrs, "style")?);
    let size = decls.iter().rev().find_map(|(p, v)| match p.as_str() {
        "font-size" => Some(v.as_str()),
        // The size is the first number, before any `/line-height`, that
        // isn't a weight (`700`: a whole number with no unit).
        "font" => v
            .split_ascii_whitespace()
            .map(|t| t.split('/').next().unwrap_or(t))
            .filter(|t| t.starts_with(|c: char| c.is_ascii_digit() || c == '.'))
            .find(|t| *t == "0" || !t.bytes().all(|c| c.is_ascii_digit())),
        _ => None,
    })?;
    if is_zero_length(size) {
        return Some(true);
    }
    let relative = ["inherit", "unset", "revert", "larger", "smaller"].contains(&size)
        || size.ends_with('%')
        || (size.ends_with("em") && !size.ends_with("rem"))
        || size.ends_with("ex")
        || size.ends_with("ch");
    (!relative).then_some(false)
}

/// A picture worth showing: a real source, and bigger than a tracking pixel.
fn image(attrs: &[html5ever::Attribute]) -> Option<Elem> {
    let src = attr(attrs, "src")?.trim();
    let lower = src.to_ascii_lowercase();
    let allowed = lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("cid:")
        || lower.starts_with("data:image/");
    if !allowed {
        return None;
    }
    let mut width = attr(attrs, "width").and_then(px);
    let mut height = attr(attrs, "height").and_then(px);
    if let Some(style) = attr(attrs, "style") {
        for (k, v) in declarations(style) {
            match k.as_str() {
                "width" => width = px(&v).or(width),
                "height" => height = px(&v).or(height),
                _ => {}
            }
        }
    }
    if width.is_some_and(|w| w <= 2.0) || height.is_some_and(|h| h <= 2.0) {
        return None;
    }
    let mut e = Elem::new("img");
    e.attrs.push(("src", src.to_string()));
    if let Some(alt) = attr(attrs, "alt").map(str::trim).filter(|a| !a.is_empty()) {
        e.attrs.push(("alt", alt.to_string()));
    }
    Some(e)
}

/// The link's target, or `None` when it is not one the reader will follow
/// (no target at all, or a scheme that means code rather than a place).
fn link_href(attrs: &[html5ever::Attribute]) -> Option<String> {
    let href = attr(attrs, "href")?.trim();
    if href.is_empty() || href.starts_with('#') {
        return None;
    }
    let scheme: String = href
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        .collect::<String>()
        .to_ascii_lowercase();
    let has_scheme = href[scheme.len()..].starts_with(':');
    if !has_scheme {
        // Relative to nothing: a message has no page to resolve it against.
        return None;
    }
    if matches!(
        scheme.as_str(),
        "javascript" | "vbscript" | "data" | "file" | "blob"
    ) {
        return None;
    }
    Some(href.to_string())
}

fn element_name(node: &Handle) -> Option<String> {
    match &node.data {
        NodeData::Element { name, .. } => Some((*name.local).to_ascii_lowercase()),
        _ => None,
    }
}

/// Whether a `tr`/`td`/`th` sits in a table the reader keeps as a grid.
fn in_data_table(node: &Handle) -> bool {
    let mut cur = node.parent.take();
    node.parent.set(cur.clone());
    while let Some(weak) = cur {
        let Some(p) = weak.upgrade() else {
            return false;
        };
        if element_name(&p).as_deref() == Some("table") {
            return is_data_table(&p);
        }
        cur = p.parent.take();
        p.parent.set(cur.clone());
    }
    false
}

/// A table that holds data rather than a layout: headed cells, or a real
/// grid of short cells with nothing block-like inside them. A table with
/// one column, one row, or with paragraphs, pictures or other tables in its
/// cells is a layout, and its cells are read one after another.
fn is_data_table(table: &Handle) -> bool {
    let mut rows = 0usize;
    let mut widest = 0usize;
    let mut headed = false;
    let mut blocky = false;
    fn scan(
        node: &Handle,
        rows: &mut usize,
        widest: &mut usize,
        headed: &mut bool,
        blocky: &mut bool,
    ) {
        for c in node.children.borrow().iter() {
            let Some(name) = element_name(c) else {
                continue;
            };
            match name.as_str() {
                "tr" => {
                    *rows += 1;
                    let mut cells = 0;
                    for cell in c.children.borrow().iter() {
                        match element_name(cell).as_deref() {
                            Some("td") | Some("th") => {
                                cells += 1;
                                if element_name(cell).as_deref() == Some("th") {
                                    *headed = true;
                                }
                                if has_block_inside(cell) {
                                    *blocky = true;
                                }
                            }
                            _ => {}
                        }
                    }
                    *widest = (*widest).max(cells);
                }
                "thead" | "tbody" | "tfoot" => scan(c, rows, widest, headed, blocky),
                _ => {}
            }
        }
    }
    scan(table, &mut rows, &mut widest, &mut headed, &mut blocky);
    if blocky {
        return false;
    }
    headed || (rows >= 2 && widest >= 2)
}

fn has_block_inside(node: &Handle) -> bool {
    for c in node.children.borrow().iter() {
        if let Some(name) = element_name(c) {
            if matches!(
                name.as_str(),
                "table"
                    | "div"
                    | "p"
                    | "h1"
                    | "h2"
                    | "h3"
                    | "h4"
                    | "h5"
                    | "h6"
                    | "ul"
                    | "ol"
                    | "img"
                    | "blockquote"
                    | "pre"
                    | "hr"
                    | "center"
            ) {
                return true;
            }
            if has_block_inside(c) {
                return true;
            }
        }
    }
    false
}
