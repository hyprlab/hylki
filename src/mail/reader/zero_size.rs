//! What a message keeps at a zero font size when the reader's own font is
//! laid over it (#56). That font sets one size on everything, so text the
//! sender's layout never shows came into view, and with it the spaces a
//! layout sets to nothing so its columns fit side by side (#826).

use super::walk::Sheet;
use html5ever::tendril::TendrilSink;
use html5ever::{ns, Attribute, LocalName, QualName};
use markup5ever_rcdom::{NodeData, RcDom, SerializableHandle};

/// The attribute on every element whose text has no size.
pub(crate) const NO_SIZE_ATTR: &str = "data-hylki-no-size";

/// `doc` with [`NO_SIZE_ATTR`] on each element Reader View finds at a zero
/// font size. A message with none comes back as it was, not written anew.
pub(crate) fn mark_zero_sizes(doc: &str) -> String {
    let dom = html5ever::parse_document(RcDom::default(), Default::default()).one(doc);
    let sheet = Sheet::of(&dom.document);
    let mut marked = false;
    // A list, not recursion: nothing limits how deep a sender nests.
    let mut open = vec![(dom.document.clone(), false)];
    while let Some((node, inherited)) = open.pop() {
        let mut no_size = inherited;
        if let NodeData::Element { name, attrs, .. } = &node.data {
            no_size = sheet.no_size(&name.local.to_ascii_lowercase(), &attrs.borrow(), inherited);
            if no_size {
                marked = true;
                attrs.borrow_mut().push(Attribute {
                    name: QualName::new(None, ns!(), LocalName::from(NO_SIZE_ATTR)),
                    value: "".into(),
                });
            }
        }
        for child in node.children.borrow().iter() {
            open.push((child.clone(), no_size));
        }
    }
    if !marked {
        return doc.to_string();
    }
    let mut out = Vec::with_capacity(doc.len());
    let document: SerializableHandle = dom.document.clone().into();
    match html5ever::serialize(&mut out, &document, Default::default()) {
        Ok(()) => String::from_utf8_lossy(&out).into_owned(),
        Err(_) => doc.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zero_size_is_marked_down_to_what_sets_its_own() {
        let doc = mark_zero_sizes(
            "<div style=\"font-size:0px\">%%=<table><tr><td>x</td></tr></table>\
             <p style=\"font-size:16px\">Shown <b>bold</b></p><p class=\"big\">Styled</p>\
             <font size=\"2\">Sized</font></div><p>After</p>",
        );
        let at = |tag: &str| doc.contains(&format!("<{tag} {NO_SIZE_ATTR}=\"\">"));
        assert!(at("div style=\"font-size:0px\""), "{doc}");
        assert!(at("table") && at("td"), "{doc}");
        for whole in [
            "<p style=\"font-size:16px\">Shown <b>bold</b></p>",
            "<p class=\"big\">Styled</p>",
            "<font size=\"2\">Sized</font>",
            "<p>After</p>",
        ] {
            assert!(doc.contains(whole), "{whole} in {doc}");
        }
    }

    #[test]
    fn a_message_without_one_is_not_rewritten() {
        let doc = "<P style='font-size:0.9em'>As <b>written</P>";
        assert_eq!(mark_zero_sizes(doc), doc);
    }

    #[test]
    fn deep_nesting_is_no_trouble() {
        let doc = format!("<div style=\"font-size:0\">{}x", "<i>".repeat(200_000));
        assert!(mark_zero_sizes(&doc).contains(NO_SIZE_ATTR));
    }

    /// `HYLKI_ZERO_SIZE_PROBE=<folder> cargo test zero_size::tests::probe -- --ignored --nocapture`
    /// marks every cached body dumped there and says which ones read back as
    /// anything but the same message with the marks on.
    #[test]
    #[ignore]
    fn probe() {
        let Ok(folder) = std::env::var("HYLKI_ZERO_SIZE_PROBE") else {
            return;
        };
        let read = |doc: &str| {
            let dom = html5ever::parse_document(RcDom::default(), Default::default()).one(doc);
            let mut out = Vec::new();
            let document: SerializableHandle = dom.document.clone().into();
            html5ever::serialize(&mut out, &document, Default::default()).unwrap();
            String::from_utf8(out).unwrap()
        };
        let (mut all, mut marked) = (0, 0);
        for file in std::fs::read_dir(folder).unwrap().flatten() {
            let body = std::fs::read_to_string(file.path()).unwrap();
            let doc = mark_zero_sizes(&body);
            all += 1;
            if doc == body {
                continue;
            }
            marked += 1;
            let bare = read(&doc).replace(&format!(" {NO_SIZE_ATTR}=\"\""), "");
            if bare != read(&body) {
                println!("differs: {}", file.path().display());
            }
        }
        println!("{all} bodies, {marked} marked");
    }
}
