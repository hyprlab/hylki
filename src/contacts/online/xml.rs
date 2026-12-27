//! The XML of WebDAV: a small tree read from a server's answer, and the
//! parts of a multistatus the address books need.

use quick_xml::events::Event;
use quick_xml::name::ResolveResult;
use quick_xml::NsReader;

pub(super) const DAV: &str = "DAV:";
pub(super) const CARDDAV: &str = "urn:ietf:params:xml:ns:carddav";
pub(super) const CALSERVER: &str = "http://calendarserver.org/ns/";

/// Deeper than any answer goes: a server's nonsense must not exhaust memory.
const MAX_DEPTH: usize = 64;

#[derive(Debug, Clone, Default)]
pub(super) struct Element {
    ns: String,
    name: String,
    pub(super) text: String,
    pub(super) children: Vec<Element>,
}

impl Element {
    pub(super) fn is(&self, ns: &str, name: &str) -> bool {
        self.ns == ns && self.name == name
    }

    pub(super) fn child(&self, ns: &str, name: &str) -> Option<&Element> {
        self.children.iter().find(|c| c.is(ns, name))
    }

    pub(super) fn all<'a>(
        &'a self,
        ns: &'a str,
        name: &'a str,
    ) -> impl Iterator<Item = &'a Element> + 'a {
        self.children.iter().filter(move |c| c.is(ns, name))
    }

    /// The trimmed text of a child, empty without one.
    pub(super) fn text_of(&self, ns: &str, name: &str) -> String {
        self.child(ns, name)
            .map(|c| c.text.trim().to_string())
            .unwrap_or_default()
    }

    /// The addresses in a property that holds `href`s.
    pub(super) fn hrefs(&self) -> Vec<String> {
        self.all(DAV, "href")
            .map(|h| h.text.trim().to_string())
            .filter(|h| !h.is_empty())
            .collect()
    }
}

/// Read a document into its root element.
pub(super) fn parse(text: &str) -> Result<Element, String> {
    let mut reader = NsReader::from_str(text);
    let mut stack: Vec<Element> = vec![Element::default()];
    loop {
        let (ns, event) = reader.read_resolved_event().map_err(|e| e.to_string())?;
        let ns = match ns {
            ResolveResult::Bound(n) => String::from_utf8_lossy(n.as_ref()).into_owned(),
            _ => String::new(),
        };
        let add = |stack: &mut Vec<Element>, text: &str| {
            if let Some(top) = stack.last_mut() {
                top.text.push_str(text);
            }
        };
        let made = |local: &[u8]| Element {
            ns: ns.clone(),
            name: String::from_utf8_lossy(local).into_owned(),
            ..Element::default()
        };
        match event {
            Event::Start(e) => {
                if stack.len() > MAX_DEPTH {
                    return Err("the answer is nested too deeply".into());
                }
                stack.push(made(e.local_name().as_ref()));
            }
            Event::Empty(e) => {
                let e = made(e.local_name().as_ref());
                if let Some(top) = stack.last_mut() {
                    top.children.push(e);
                }
            }
            Event::End(_) => {
                let done = stack.pop().ok_or("an element ends that never began")?;
                stack
                    .last_mut()
                    .ok_or("an element ends that never began")?
                    .children
                    .push(done);
            }
            Event::Text(t) => add(&mut stack, &t.decode().map_err(|e| e.to_string())?),
            Event::CData(t) => add(&mut stack, &t.decode().map_err(|e| e.to_string())?),
            Event::GeneralRef(r) => {
                if let Some(c) = r.resolve_char_ref().map_err(|e| e.to_string())? {
                    add(&mut stack, c.encode_utf8(&mut [0; 4]));
                } else {
                    let name = r.decode().map_err(|e| e.to_string())?;
                    // An entity a document defines for itself is left out.
                    if let Some(text) = quick_xml::escape::resolve_predefined_entity(&name) {
                        add(&mut stack, text);
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if stack.len() != 1 {
        return Err("the answer ends too early".into());
    }
    stack
        .pop()
        .and_then(|mut root| root.children.pop())
        .ok_or_else(|| "the answer is empty".into())
}

/// One resource in a multistatus.
#[derive(Debug, Clone)]
pub(super) struct Resource {
    pub(super) href: String,
    /// The status of the whole resource, when it has one of its own.
    pub(super) status: Option<u16>,
    /// The properties the server had.
    pub(super) props: Element,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Multistatus {
    pub(super) resources: Vec<Resource>,
    /// Where a sync-collection report got to.
    pub(super) sync_token: String,
}

/// `HTTP/1.1 404 Not Found` gives 404.
fn status_code(line: &str) -> Option<u16> {
    line.split_whitespace().nth(1)?.parse().ok()
}

pub(super) fn multistatus(text: &str) -> Result<Multistatus, String> {
    let root = parse(text)?;
    if !root.is(DAV, "multistatus") {
        return Err("the answer is not a multistatus".into());
    }
    let resources = root
        .all(DAV, "response")
        .map(|r| {
            let mut props = Element::default();
            for stat in r.all(DAV, "propstat") {
                // Without a status, the properties are there.
                let ok = status_code(&stat.text_of(DAV, "status")).is_none_or(|c| c / 100 == 2);
                if let (true, Some(p)) = (ok, stat.child(DAV, "prop")) {
                    props.children.extend(p.children.iter().cloned());
                }
            }
            Resource {
                href: r.text_of(DAV, "href"),
                status: status_code(&r.text_of(DAV, "status")),
                props,
            }
        })
        .collect();
    Ok(Multistatus {
        resources,
        sync_token: root.text_of(DAV, "sync-token"),
    })
}

/// Text put in a request.
pub(super) fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_multistatus_whatever_the_prefixes() {
        let text = r#"<?xml version="1.0"?>
<d:multistatus xmlns:d="DAV:" xmlns:card="urn:ietf:params:xml:ns:carddav">
 <d:response><d:href>/dav/a%20b.vcf</d:href>
  <d:propstat><d:prop><d:getetag>&quot;1&quot;</d:getetag>
   <card:address-data>BEGIN:VCARD&#13;
FN:Ann &amp; Bob&#xD;
END:VCARD</card:address-data></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>
  <d:propstat><d:prop><d:displayname/></d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat>
 </d:response>
 <d:response><d:href>/dav/gone.vcf</d:href><d:status>HTTP/1.1 404 Not Found</d:status></d:response>
 <d:sync-token>http://x/2</d:sync-token>
</d:multistatus>"#;
        let m = multistatus(text).unwrap();
        assert_eq!(m.sync_token, "http://x/2");
        assert_eq!(m.resources.len(), 2);
        let a = &m.resources[0];
        assert_eq!(a.href, "/dav/a%20b.vcf");
        assert_eq!(a.props.text_of(DAV, "getetag"), "\"1\"");
        assert!(a.props.child(DAV, "displayname").is_none());
        assert_eq!(
            a.props.text_of(CARDDAV, "address-data"),
            "BEGIN:VCARD\r\nFN:Ann & Bob\r\nEND:VCARD"
        );
        assert_eq!(m.resources[1].status, Some(404));
    }

    #[test]
    fn a_card_in_cdata_and_a_default_namespace() {
        let text = r#"<multistatus xmlns="DAV:"><response><href>/x</href><propstat><prop>
<C:address-data xmlns:C="urn:ietf:params:xml:ns:carddav"><![CDATA[NOTE:a<b]]></C:address-data>
</prop><status>HTTP/1.1 200 OK</status></propstat></response></multistatus>"#;
        let m = multistatus(text).unwrap();
        assert_eq!(
            m.resources[0].props.text_of(CARDDAV, "address-data"),
            "NOTE:a<b"
        );
    }

    #[test]
    fn a_web_page_or_a_cut_answer_is_an_error() {
        assert!(multistatus("<html><body>Sign in</body></html>").is_err());
        assert!(multistatus("<d:multistatus xmlns:d=\"DAV:\"><d:response>").is_err());
        assert!(multistatus("").is_err());
        let deep = "<a>".repeat(200);
        assert!(parse(&deep).is_err());
    }
}
