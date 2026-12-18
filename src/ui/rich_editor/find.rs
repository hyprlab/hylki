//! Find in the text being written (#825): the bar above the body, driving
//! `find.js` in the document.

use std::rc::Rc;

use gtk::prelude::*;
use webkit6::prelude::WebViewExt;

use super::toolbar::js_str;
use crate::ui::find_bar::{FindBar, FindEngine, FocusBack};
use crate::ui::source_find::count_label;

/// The document's side of the bar. Weak: the bar's own signal handlers
/// hold this, and the view is released by the editor's last handle
/// (#221), not by them letting go.
struct EditorFind {
    webview: gtk::glib::WeakRef<webkit6::WebView>,
}

impl EditorFind {
    /// Run `js` and show the count it answers, `current,total`, on `count`.
    fn run(&self, js: &str, count: &gtk::Label) {
        let Some(view) = self.webview.upgrade() else {
            return;
        };
        let count = count.downgrade();
        view.evaluate_javascript(js, None, None, gtk::gio::Cancellable::NONE, move |res| {
            let Some(count) = count.upgrade() else { return };
            let text = res.map(|v| v.to_str().to_string()).unwrap_or_default();
            count.set_label(&count_label(parse_count(&text)));
        });
    }
}

/// `current,total` as the script answers it, or `None` for no search.
fn parse_count(text: &str) -> Option<(u32, u32)> {
    let (cur, total) = text.split_once(',')?;
    Some((cur.trim().parse().ok()?, total.trim().parse().ok()?))
}

impl FindEngine for EditorFind {
    fn search(&self, query: &str, count: &gtk::Label) {
        self.run(&format!("window.__hylkiFind({})", js_str(query)), count);
    }

    fn step(&self, dir: i32, count: &gtk::Label) {
        self.run(&format!("window.__hylkiFindStep({dir})"), count);
    }

    fn closed(&self, back: FocusBack) {
        let Some(view) = self.webview.upgrade() else {
            return;
        };
        let into_text = match back {
            FocusBack::Stays => false,
            FocusBack::To(w) if w != *view.upcast_ref::<gtk::Widget>() && !w.is_ancestor(&view) => {
                w.grab_focus();
                false
            }
            FocusBack::To(_) | FocusBack::Text => {
                view.grab_focus();
                true
            }
        };
        // Back in the text, the match it stopped at is selected, the
        // caret with it (find.js).
        super::exec(&view, &format!("window.__hylkiFindEnd({into_text})"));
    }
}

/// The bar for `webview`, hidden until [`FindBar::open`].
pub(super) fn find_bar(webview: &webkit6::WebView) -> FindBar {
    let engine = EditorFind {
        webview: webview.downgrade(),
    };
    let bar = FindBar::new(Rc::new(engine), false);
    bar.revealer.add_css_class("compose-find");
    // Out of the editor's box while closed, or the box's spacing would
    // leave a gap above the text.
    bar.revealer.set_visible(false);
    bar.revealer.connect_reveal_child_notify(|r| {
        if r.reveals_child() {
            r.set_visible(true);
        }
    });
    bar.revealer.connect_child_revealed_notify(|r| {
        if !r.is_child_revealed() {
            r.set_visible(false);
        }
    });
    bar
}

#[cfg(test)]
mod tests {
    use super::parse_count;

    #[test]
    fn reads_the_scripts_count() {
        assert_eq!(parse_count("2,7"), Some((2, 7)));
        assert_eq!(parse_count("0,0"), Some((0, 0)));
        assert_eq!(parse_count(""), None);
        assert_eq!(parse_count("x"), None);
    }
}
