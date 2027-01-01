//! The two message dialogs written the same way all over the app: a notice
//! with only OK, and the question asked before something that cannot be
//! taken back.
//!
//! They are `adw::MessageDialog`, deprecated in libadwaita 1.6 for
//! `adw::AlertDialog`; that one is a sheet inside the window rather than a
//! window of its own, which would change how every dialog looks, so the
//! deprecation is allowed where a dialog is built.

use std::cell::RefCell;

use adw::prelude::*;

use crate::i18n::i18n;

/// The large heading never wraps on its own, and one wider than the
/// dialog's 372 sp sent libadwaita to a dialog as wide as the body's single
/// line, twice the width GNOME gives one (#676). A heading wider than
/// [`HEADING_WIDTH`] wraps, to lines of this many characters. Only one that
/// has to: libadwaita gives a wrapping heading the height of its lines at
/// this width, so one that fits on a line sat in the room of two, with space
/// above and below it.
const HEADING_MAX_CHARS: i32 = 24;
/// The dialog's width when its text is long.
const DIALOG_WIDTH: i32 = 372;
/// The room a heading has: the dialog's 372 less 24 each side.
const HEADING_WIDTH: i32 = DIALOG_WIDTH - 48;

/// An `adw::MessageDialog` that keeps the narrow GNOME width whatever the
/// length of its heading. Every message dialog in the app is made here.
#[allow(deprecated)] // adw::MessageDialog, see the module comment
pub(crate) fn message_dialog(
    parent: Option<&impl IsA<gtk::Window>>,
    heading: Option<&str>,
    body: Option<&str>,
) -> adw::MessageDialog {
    // An empty body would still leave its gap under the heading.
    let body = body.filter(|b| !b.is_empty());
    let dialog = adw::MessageDialog::new(parent, heading, body);
    // The template's large heading is the one label with this class; the
    // small one beside it, for narrow parents, already wraps.
    let mut pending: Vec<gtk::Widget> = vec![dialog.clone().upcast()];
    let mut responses = None;
    while let Some(w) = pending.pop() {
        if let Some(label) = w.downcast_ref::<gtk::Label>() {
            if label.has_css_class("title-2") {
                let (_, one_line, _, _) = label.measure(gtk::Orientation::Horizontal, -1);
                if one_line > HEADING_WIDTH {
                    label.set_wrap(true);
                    label.set_max_width_chars(HEADING_MAX_CHARS);
                }
            }
        }
        if w.has_css_class("response-area") {
            responses = Some(w.clone());
        }
        let mut child = w.first_child();
        while let Some(c) = child {
            child = c.next_sibling();
            pending.push(c);
        }
    }
    // Buttons too wide for a row at the dialog's width (three, as a rule)
    // make libadwaita open it as wide as their row, but with the height it
    // has at its own width, where they stack: the stacked buttons' height
    // was left as empty space around the body. The window is given the
    // height of the width it opens at, before its size is settled.
    if let Some(responses) = responses.map(|r| r.downgrade()) {
        dialog.connect_realize(move |dialog| {
            let Some(responses) = responses.upgrade() else {
                return;
            };
            let (_, row, _, _) = responses.measure(gtk::Orientation::Horizontal, -1);
            let mut width = row;
            if let Some(parent) = dialog.transient_for().filter(|p| p.width() > 0) {
                width = width.min(parent.width());
            }
            if width <= DIALOG_WIDTH {
                return;
            }
            let (_, height, _, _) = dialog.measure(gtk::Orientation::Vertical, width);
            dialog.set_default_size(width, height);
        });
    }
    dialog
}

/// Answer every question open over `parent` with its Cancel: what it asks
/// about is no longer what it was when it opened (#930).
#[allow(deprecated)] // adw::MessageDialog, see the module comment
pub(crate) fn cancel_questions(parent: &impl IsA<gtk::Window>) {
    for window in gtk::Window::list_toplevels() {
        let Ok(dialog) = window.downcast::<adw::MessageDialog>() else {
            continue;
        };
        if dialog.is_visible() && dialog.transient_for().as_ref() == Some(parent.upcast_ref()) {
            dialog.close();
        }
    }
}

/// Asks before something that cannot be undone: Cancel, which is also the
/// default and what closing the dialog means, or the destructive
/// `response` labelled `label`, which runs `on_confirm` once.
#[allow(deprecated)] // adw::MessageDialog, see the module comment
pub(crate) fn confirm_destructive(
    parent: Option<&gtk::Window>,
    heading: &str,
    body: &str,
    response: &'static str,
    label: &str,
    on_confirm: impl FnOnce() + 'static,
) -> adw::MessageDialog {
    confirm_destructive_with(parent, heading, body, None, response, label, on_confirm)
}

/// [`confirm_destructive`] with `extra` under the body. It is put there
/// before the dialog opens: one added after has the dialog sized without it,
/// and the heading and body spread out over the room it then takes.
#[allow(deprecated)] // adw::MessageDialog, see the module comment
pub(crate) fn confirm_destructive_with(
    parent: Option<&gtk::Window>,
    heading: &str,
    body: &str,
    extra: Option<&gtk::Widget>,
    response: &'static str,
    label: &str,
    on_confirm: impl FnOnce() + 'static,
) -> adw::MessageDialog {
    let dialog = message_dialog(parent, Some(heading), Some(body));
    if extra.is_some() {
        dialog.set_extra_child(extra);
    }
    dialog.add_response("cancel", &i18n("Cancel"));
    dialog.add_response(response, label);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    dialog.set_response_appearance(response, adw::ResponseAppearance::Destructive);
    let on_confirm = RefCell::new(Some(on_confirm));
    dialog.connect_response(None, move |_, resp| {
        if resp == response {
            if let Some(f) = on_confirm.borrow_mut().take() {
                f();
            }
        }
    });
    dialog.present();
    dialog
}

/// A message with only an OK button, over `parent`.
#[allow(deprecated)] // adw::MessageDialog, see the module comment
pub(super) fn alert(parent: Option<&gtk::Window>, heading: &str, body: &str) {
    let dialog = message_dialog(parent, Some(heading), Some(body));
    dialog.add_response("ok", &i18n("OK"));
    dialog.present();
}

/// [`alert`] with a terminal command under the text, in a field with a
/// Copy button, for a fix only the user can make (#792).
#[allow(deprecated)] // adw::MessageDialog, see the module comment
pub(crate) fn alert_with_command(
    parent: Option<&gtk::Window>,
    heading: &str,
    body: &str,
    command: &str,
) {
    let dialog = message_dialog(parent, Some(heading), Some(body));
    dialog.set_extra_child(Some(&super::carry_over::command_row(command)));
    dialog.add_response("ok", &i18n("OK"));
    dialog.present();
}
