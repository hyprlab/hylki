//! The links in the text being written: opened with Ctrl+click or from the
//! menu, copied, and taken off. `links.js` makes them as addresses are
//! typed.

use gtk::prelude::*;
use webkit6::prelude::*;

use crate::i18n::i18n;
use crate::ui::message_view::{is_launchable_uri, link_to_open};

use super::exec;

/// Open what Ctrl+click posts, and never let a link replace the message:
/// a navigation here would take the text with it.
pub(super) fn connect(webview: &webkit6::WebView, ucm: &webkit6::UserContentManager) {
    let weak = webview.downgrade();
    ucm.connect_script_message_received(Some("hylkiLink"), move |_, value| {
        if let Some(v) = weak.upgrade() {
            open(&v, &value.to_str());
        }
    });
    webview.connect_decide_policy(|_, decision, _| {
        let clicked = decision
            .downcast_ref::<webkit6::NavigationPolicyDecision>()
            .and_then(|d| d.navigation_action())
            .is_some_and(|mut a| a.navigation_type() == webkit6::NavigationType::LinkClicked);
        if clicked {
            decision.ignore();
        }
        clicked
    });
}

fn open(view: &webkit6::WebView, uri: &str) {
    if is_launchable_uri(uri) {
        let window = view.root().and_downcast::<gtk::Window>();
        crate::ui::launch::open_link(&link_to_open(uri), window.as_ref());
    }
}

/// Put the link's own entries at the top of the menu, in place of WebKit's,
/// whose Open Link would load the page over the message.
pub(super) fn lead_menu(
    menu: &webkit6::ContextMenu,
    view: &webkit6::WebView,
    hit: &webkit6::HitTestResult,
) {
    use webkit6::ContextMenuAction as A;
    if !hit.context_is_link() {
        return;
    }
    for item in menu.items() {
        if matches!(
            item.stock_action(),
            A::OpenLink | A::OpenLinkInNewWindow | A::DownloadLinkToDisk | A::CopyLinkToClipboard
        ) {
            menu.remove(&item);
        }
    }
    let uri = hit.link_uri().map(|u| u.to_string()).unwrap_or_default();
    let mut at = 0;
    let mut add = |name: &str, label: String, run: Box<dyn Fn(&webkit6::WebView)>| {
        let action = gtk::gio::SimpleAction::new(name, None);
        let v = view.clone();
        action.connect_activate(move |_, _| run(&v));
        menu.insert(
            &webkit6::ContextMenuItem::from_gaction(&action, &label, None),
            at,
        );
        at += 1;
    };
    if is_launchable_uri(&uri) {
        let to = uri.clone();
        add(
            "hylki-link-open",
            i18n("Open Link"),
            Box::new(move |v| open(v, &to)),
        );
    }
    add(
        "hylki-link-copy",
        i18n("Copy Link Address"),
        Box::new(move |v| v.clipboard().set_text(&uri)),
    );
    add(
        "hylki-link-remove",
        i18n("Remove Link"),
        Box::new(|v| exec(v, "window.__hylkiUnlink()")),
    );
    menu.insert(&webkit6::ContextMenuItem::new_separator(), at);
}
