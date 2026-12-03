//! The window a notification's Copy Code button opens.
//!
//! GNOME (mutter) hands the clipboard only to the program whose window has
//! the keyboard, so a button that shows nothing cannot copy anything there.
//! This window takes the keyboard with the activation token the click came
//! with, copies the code once it has it, says so in a toast pill, and closes
//! again; the window that was in front before gets the keyboard back.
//!
//! A Wayland program cannot place its window, so to have the pill at the top
//! of the screen the window is maximized, see-through, and takes clicks only
//! on the pill. Should the keyboard never come, the pill stays with the code
//! and a Copy button, rather than claim a copy that did not happen.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;

use crate::i18n::i18n;

/// How long "Code copied" stays up.
const SHOWN: Duration = Duration::from_millis(1500);
/// How long the pill stays up with a code it could not copy.
const FAILED_SHOWN: Duration = Duration::from_secs(10);
/// How long the window waits for the keyboard before it gives up copying.
const FOCUS_WAIT: Duration = Duration::from_secs(3);
/// How long the pill waits for the window's opening animation.
const SETTLE: Duration = Duration::from_millis(250);
/// The pill's slide in and out, in milliseconds.
const SLIDE_MS: u32 = 200;

/// Open the window and copy `code` from it. Call it from the action's own
/// handler: GTK holds the click's activation token only until the next
/// emission, and presenting the window is what spends it.
pub(crate) fn copy_with_window(code: &str) {
    let window = gtk::Window::builder()
        .application(&relm4::main_application())
        .title(i18n("Verification Code"))
        .decorated(false)
        .build();
    window.add_css_class("code-toast-window");
    window.maximize();

    let status = gtk::Label::new(Some(&i18n("Code copied")));
    status.set_wrap(true);
    let pill = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    pill.add_css_class("code-toast");
    pill.append(&status);
    let revealer = gtk::Revealer::builder()
        .transition_type(gtk::RevealerTransitionType::SlideDown)
        .transition_duration(SLIDE_MS)
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Start)
        .child(&pill)
        .build();
    // A window that draws nothing at all is never put on screen, so it
    // could not take the keyboard: one corner pixel, too faint to see.
    let dot = gtk::Box::builder()
        .css_classes(["code-toast-dot"])
        .halign(gtk::Align::Start)
        .valign(gtk::Align::Start)
        .width_request(1)
        .height_request(1)
        .build();
    let ground = gtk::Overlay::new();
    ground.set_child(Some(&dot));
    ground.add_overlay(&revealer);
    window.set_child(Some(&ground));

    // Nothing to click until the pill shows: the window covers the screen.
    window.connect_realize(|w| fit_input(w, None));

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
    // would refuse the clipboard to it as it did to the notification. After
    // a failed wait, the click on the pill is what brings the keyboard.
    let copied = Rc::new(Cell::new(false));
    {
        let (copied, status, pill, revealer) = (
            copied.clone(),
            status.clone(),
            pill.clone(),
            revealer.clone(),
        );
        let code = code.to_string();
        window.connect_is_active_notify(move |w| {
            if !w.is_active() || copied.get() {
                return;
            }
            copied.set(true);
            w.clipboard().set_text(&code);
            tracing::info!("verification code: copied from its own window");
            status.set_label(&i18n("Code copied"));
            while let Some(extra) = status.next_sibling() {
                pill.remove(&extra);
            }
            let check = gtk::Image::from_icon_name("object-select-symbolic");
            check.add_css_class("code-toast-check");
            pill.prepend(&check);
            // The keyboard comes as the window opens: the pill waits for
            // the desktop's opening animation to finish, or it would ride
            // it. After a failed wait it is already up and only changes.
            let settle = if revealer.reveals_child() {
                Duration::ZERO
            } else {
                SETTLE
            };
            let (w, pill, revealer) = (w.clone(), pill.clone(), revealer.clone());
            gtk::glib::timeout_add_local_once(settle, move || {
                revealer.set_reveal_child(true);
                fit_input(&w, Some(&pill));
                gtk::glib::timeout_add_local_once(SHOWN, move || {
                    revealer.set_reveal_child(false);
                    gtk::glib::timeout_add_local_once(
                        Duration::from_millis(SLIDE_MS.into()),
                        move || w.close(),
                    );
                });
            });
        });
    }
    {
        let window_weak = window.downgrade();
        let code = code.to_string();
        gtk::glib::timeout_add_local_once(FOCUS_WAIT, move || {
            let Some(window) = window_weak.upgrade() else {
                return;
            };
            if copied.get() {
                return;
            }
            tracing::warn!("verification code: its window never got the keyboard; not copied");
            status.set_label(&i18n("The code could not be copied"));
            let code_label = gtk::Label::new(Some(&code));
            code_label.add_css_class("monospace");
            code_label.add_css_class("heading");
            pill.append(&code_label);
            // The click itself gives the window the keyboard, which copies.
            let copy = gtk::Button::with_label(&i18n("Copy"));
            copy.add_css_class("flat");
            pill.append(&copy);
            let close = gtk::Button::from_icon_name("window-close-symbolic");
            close.set_tooltip_text(Some(&i18n("Close")));
            close.add_css_class("flat");
            close.add_css_class("circular");
            {
                let window = window.downgrade();
                close.connect_clicked(move |_| {
                    if let Some(w) = window.upgrade() {
                        w.close();
                    }
                });
            }
            pill.append(&close);
            revealer.set_reveal_child(true);
            fit_input(&window, Some(&pill));
            // A click on any other window raises it over this one and
            // hides the pill, which would then wait unseen for good.
            let (window, revealer, copied) = (window.downgrade(), revealer.clone(), copied.clone());
            gtk::glib::timeout_add_local_once(FAILED_SHOWN, move || {
                let Some(window) = window.upgrade() else {
                    return;
                };
                if copied.get() {
                    return;
                }
                revealer.set_reveal_child(false);
                gtk::glib::timeout_add_local_once(
                    Duration::from_millis(SLIDE_MS.into()),
                    move || window.close(),
                );
            });
        });
    }
    crate::desktop::session::present_window(&window);
}

/// Clicks reach the window only on `pill`, top centre where the revealer
/// puts it; everywhere else they go to what is underneath. No pill, no
/// clicks at all.
fn fit_input(window: &gtk::Window, pill: Option<&gtk::Box>) {
    let Some(surface) = window.surface() else {
        return;
    };
    let rect = pill.map(|pill| {
        let (_, width, _, _) = pill.measure(gtk::Orientation::Horizontal, -1);
        let (_, height, _, _) = pill.measure(gtk::Orientation::Vertical, width);
        let x = ((window.width() - width) / 2).max(0);
        gtk::cairo::RectangleInt::new(x, 0, width, height)
    });
    let region = match rect {
        Some(r) => gtk::cairo::Region::create_rectangle(&r),
        None => gtk::cairo::Region::create(),
    };
    surface.set_input_region(&region);
}
