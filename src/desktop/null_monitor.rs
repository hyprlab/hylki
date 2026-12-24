//! Keep WebKitGTK from aborting when every display goes away on Wayland
//! (a closed lid, an unplugged monitor).
//!
//! The compositor's `wl_surface.enter` can arrive after GTK has dropped the
//! output it names, and then carries none. GTK (4.24.2) does not check, and
//! emits `GdkSurface::enter-monitor` with a NULL monitor. WebKitGTK (2.54.3)
//! adds that to a hash set, which aborts the process on a NULL key.
//!
//! So each window's surface gets a handler that stops such an emission.
//! Handlers run in the order they were connected, and WebKit connects its own
//! as a web view enters a window, or as that window is realized. Ours goes on
//! as the window is made, before it can hold a web view.
//!
//! This can go once GTK or WebKitGTK checks for NULL.

use gtk::gdk;
use gtk::prelude::*;

/// Guard every window, those open now and those still to come.
pub(crate) fn install() {
    let windows = gtk::Window::toplevels();
    let each = |model: &gtk::gio::ListModel, from: u32, count: u32| {
        for i in from..from + count {
            if let Some(w) = model.item(i).and_downcast::<gtk::Window>() {
                guard(&w);
            }
        }
    };
    each(&windows, 0, windows.n_items());
    windows.connect_items_changed(move |model, pos, _, added| each(model, pos, added));
}

fn guard(window: &gtk::Window) {
    if window.is_realized() {
        guard_surface(window);
    }
    // A window realized again has a new surface, so none is guarded twice.
    window.connect_realize(guard_surface);
}

fn guard_surface(window: &gtk::Window) {
    let Some(surface) = window.surface() else {
        return;
    };
    // Not `connect_enter_monitor`, whose callback takes a monitor that is
    // never NULL.
    surface.connect_local("enter-monitor", false, |args| {
        if matches!(args[1].get::<Option<gdk::Monitor>>(), Ok(None)) {
            if let Ok(surface) = args[0].get::<gdk::Surface>() {
                surface.stop_signal_emission_by_name("enter-monitor");
            }
        }
        None
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    /// Send `window` a NULL monitor, which aborts the process if WebKit sees
    /// it, then a real one, which a handler connected last must still get.
    fn check(window: &gtk::Window, monitor: &gdk::Monitor) {
        let surface = window.surface().expect("a realized window");
        let (real, null) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
        let id = surface.connect_local("enter-monitor", false, {
            let (real, null) = (real.clone(), null.clone());
            move |args| {
                let seen = match args[1].get::<Option<gdk::Monitor>>() {
                    Ok(Some(_)) => &real,
                    _ => &null,
                };
                seen.set(seen.get() + 1);
                None
            }
        });
        surface.emit_by_name::<()>("enter-monitor", &[&None::<gdk::Monitor>]);
        assert_eq!((real.get(), null.get()), (0, 0));
        surface.emit_by_name::<()>("enter-monitor", &[&Some(monitor)]);
        assert_eq!((real.get(), null.get()), (1, 0));
        surface.disconnect(id);
    }

    /// Ignored by default: it needs a display and a WebKit process.
    /// `cargo test -- --ignored a_null_monitor_never_reaches_webkit`
    #[test]
    #[ignore = "needs a display and a WebKit process"]
    fn a_null_monitor_never_reaches_webkit() {
        gtk::init().expect("a display");
        let monitor = gdk::Display::default()
            .and_then(|d| d.monitors().item(0))
            .and_downcast::<gdk::Monitor>()
            .expect("a monitor");
        install();

        // The web view is there before the window is realized.
        let first = gtk::Window::new();
        let view = webkit6::WebView::new();
        first.set_child(Some(&view));
        WidgetExt::realize(&first);
        check(&first, &monitor);

        // Realized again, on a new surface.
        WidgetExt::unrealize(&first);
        WidgetExt::realize(&first);
        check(&first, &monitor);

        // The web view moves to a second window, realized before it comes.
        let second = gtk::Window::new();
        WidgetExt::realize(&second);
        first.set_child(gtk::Widget::NONE);
        second.set_child(Some(&view));
        check(&second, &monitor);

        // And back to the first, which WebKit now connects to afresh.
        second.set_child(gtk::Widget::NONE);
        first.set_child(Some(&view));
        check(&first, &monitor);
    }
}
