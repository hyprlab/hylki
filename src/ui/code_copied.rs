//! The small window a notification's Copy Code button opens.
//!
//! GNOME (mutter) hands the clipboard only to the program whose window has
//! the keyboard, so a button that shows nothing cannot copy anything there.
//! This window takes the keyboard with the activation token the click came
//! with, copies the code once it has it, says so, and closes again; the
//! window that was in front before gets the keyboard back. Should the
//! keyboard never come, the window stays, with the code to copy by hand,
//! rather than claim a copy that did not happen.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;

use crate::i18n::i18n;

/// How long "Code copied" stays up.
const SHOWN: Duration = Duration::from_millis(1200);
/// How long the window waits for the keyboard before it gives up copying.
const FOCUS_WAIT: Duration = Duration::from_secs(3);

/// Open the window and copy `code` from it. Call it from the action's own
/// handler: GTK holds the click's activation token only until the next
/// emission, and presenting the window is what spends it.
pub(crate) fn copy_with_window(code: &str) {
    let window = adw::Window::builder()
        .application(&relm4::main_application())
        .title(i18n("Verification Code"))
        .default_width(320)
        .resizable(false)
        .build();

    let icon = gtk::Image::from_icon_name("edit-copy-symbolic");
    icon.set_pixel_size(48);
    icon.add_css_class("dim-label");
    let status = gtk::Label::new(Some(&i18n("Copying the code…")));
    status.add_css_class("title-2");
    status.set_wrap(true);
    status.set_justify(gtk::Justification::Center);
    let code_label = gtk::Label::new(Some(code));
    code_label.add_css_class("title-1");
    code_label.add_css_class("monospace");

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(12);
    content.set_margin_bottom(30);
    content.set_margin_start(30);
    content.set_margin_end(30);
    content.append(&icon);
    content.append(&status);
    content.append(&code_label);

    let header = adw::HeaderBar::new();
    header.set_show_title(false);
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&content));
    window.set_content(Some(&toolbar));

    let escape = gtk::ShortcutController::new();
    escape.add_shortcut(gtk::Shortcut::new(
        gtk::ShortcutTrigger::parse_string("Escape"),
        Some(gtk::CallbackAction::new(|widget, _| {
            if let Some(w) = widget.downcast_ref::<gtk::Window>() {
                w.close();
            }
            gtk::glib::Propagation::Stop
        })),
    ));
    window.add_controller(escape);

    // Copied once the window has the keyboard: before that, the compositor
    // would refuse the clipboard to it as it did to the notification.
    let copied = Rc::new(Cell::new(false));
    {
        let (copied, status, icon) = (copied.clone(), status.clone(), icon.clone());
        let code = code.to_string();
        window.connect_is_active_notify(move |w| {
            if !w.is_active() || copied.get() {
                return;
            }
            copied.set(true);
            w.clipboard().set_text(&code);
            tracing::info!("verification code: copied from its own window");
            status.set_label(&i18n("Code copied"));
            icon.set_icon_name(Some("object-select-symbolic"));
            let w = w.clone();
            gtk::glib::timeout_add_local_once(SHOWN, move || w.close());
        });
    }
    {
        let (window, copied) = (window.downgrade(), copied.clone());
        gtk::glib::timeout_add_local_once(FOCUS_WAIT, move || {
            let Some(window) = window.upgrade() else {
                return;
            };
            if copied.get() {
                return;
            }
            tracing::warn!("verification code: its window never got the keyboard; not copied");
            status.set_label(&i18n(
                "The code could not be copied. Select it to copy it by hand.",
            ));
            code_label.set_selectable(true);
            window.present();
        });
    }

    crate::desktop::session::present_window(&window);
}
