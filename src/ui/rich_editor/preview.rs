//! The rendered preview of a Markdown or HTML message, shown in place of the
//! editor: a look at the message, not a second editor.

use gtk::prelude::*;
use webkit6::prelude::*;

use super::documents::preview_document;
use super::setup::{when_drawn, UNSEEN};
use super::{fade_in, RichEditor};

const BASE: &str = "https://hylki.localhost/preview";

impl RichEditor {
    /// Show `html` rendered in place of the editor, or go back to editing.
    /// The preview is read-only and runs no scripts.
    pub(in crate::ui) fn show_preview(&self, html: Option<&str>) {
        let Some(html) = html else {
            self.stack.set_visible_child_name("edit");
            return;
        };
        *self.preview_html.borrow_mut() = html.to_string();
        // Taken out first: a `match` on `borrow()` holds that borrow for the
        // whole match, and the arm below needs `borrow_mut()`.
        let existing = self.preview.borrow().clone();
        if existing.is_none() {
            let v = self.build_preview();
            self.stack.add_named(&v, Some("preview"));
            *self.preview.borrow_mut() = Some(v);
        }
        self.draw_preview();
        self.stack.set_visible_child_name("preview");
    }

    /// Draw the open preview again, in the editor's current scheme. One
    /// still waiting for its first frame draws the message after it.
    pub(super) fn draw_preview(&self) {
        let preview = self.preview.borrow().clone();
        if let Some(view) = preview.filter(|v| !waiting(v)) {
            load(
                &view,
                &self.preview_html.borrow(),
                &self.image_policy,
                self.is_dark(),
            );
        }
    }

    /// A view is black until its first frame (#831), and only a script can
    /// tell when that is out, which the message must never be able to run.
    /// So the view opens on an empty page of our own, and the message goes
    /// in once that page is drawn and scripts are off for good.
    fn build_preview(&self) -> webkit6::WebView {
        let settings = crate::ui::message_view::private_settings();
        settings.set_enable_javascript(true);
        // Nothing in a page runs even while ours is up, only what we call.
        settings.set_enable_javascript_markup(false);
        let v = webkit6::WebView::builder()
            .web_context(&crate::ui::message_view::shared_web_context())
            .settings(&settings)
            .build();
        crate::desktop::memory_report::register_web_view(&v, "editor preview");
        crate::ui::message_view::keep_tab_out_of_key_translator(&v);
        v.set_zoom_level(self.zoom.get());
        v.set_opacity(UNSEEN);
        let html = self.preview_html.clone();
        let policy = self.image_policy.clone();
        let pick = self.dark_pick.clone();
        v.connect_load_changed(move |v, ev| {
            if ev != webkit6::LoadEvent::Finished || !waiting(v) {
                return;
            }
            let (weak, html) = (v.downgrade(), html.clone());
            let (policy, pick) = (policy.clone(), pick.clone());
            let open = move || {
                let Some(v) = weak.upgrade().filter(waiting) else {
                    return;
                };
                if let Some(s) = WebViewExt::settings(&v) {
                    s.set_enable_javascript(false);
                }
                let dark = pick
                    .get()
                    .unwrap_or_else(|| adw::StyleManager::default().is_dark());
                load(&v, &html.borrow(), &policy, dark);
                fade_in(&v);
            };
            when_drawn(v, std::rc::Rc::new(open));
        });
        load(&v, "", &self.image_policy, self.is_dark());
        v
    }
}

/// Whether the view is still on its empty first page: the only one that is
/// loaded with scripts on.
fn waiting(view: &webkit6::WebView) -> bool {
    WebViewExt::settings(view).is_some_and(|s| s.enables_javascript())
}

/// Load `html` as a preview on the editor's ground. The surface is opaque for
/// the same NVIDIA reason as the editor's own (see rich_editor/setup.rs).
fn load(view: &webkit6::WebView, html: &str, image_policy: &str, dark: bool) {
    let (ground, _, _) = crate::ui::message_view::theme_grounds_for(view, dark);
    view.set_background_color(&crate::ui::message_view::ground_rgba(&ground));
    crate::desktop::web_fonts::load_html(
        view,
        &preview_document(html, view, image_policy, dark),
        Some(BASE),
    );
}
