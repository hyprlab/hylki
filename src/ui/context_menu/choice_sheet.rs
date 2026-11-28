//! Drop-downs and choice rows on a phone (#728): a tap opens their choices
//! as a sheet of rows, the chosen one ticked, in place of the desktop list
//! that drops from the button.
//!
//! Wired by walking a widget tree (`wire_within`), so the window and every
//! dialog over it are covered without each drop-down being named.

use adw::prelude::*;
use gtk::glib;

use super::{sheet, MenuEntry};

/// The class a wired drop-down or row carries, so a walk wires it once.
const WIRED: &str = "choice-sheet";

/// Wire every drop-down and choice row in `root`'s tree.
pub(crate) fn wire_within(root: &impl IsA<gtk::Widget>) {
    let mut stack = vec![root.clone().upcast::<gtk::Widget>()];
    while let Some(w) = stack.pop() {
        if let Some(d) = w.downcast_ref::<gtk::DropDown>() {
            wire(d.upcast_ref());
        } else if let Some(r) = w.downcast_ref::<adw::ComboRow>() {
            wire(r.upcast_ref());
        }
        let mut c = w.first_child();
        while let Some(x) = c {
            c = x.next_sibling();
            stack.push(x);
        }
    }
}

/// Wire the window's own tree now, and each dialog's as it comes up.
pub(crate) fn wire_window(window: &adw::ApplicationWindow) {
    wire_within(window);
    // HYLKI_SHOWCASE_CHOICE=<n> opens the nth drop-down on screen as a
    // sheet at 7 s, as a tap on a phone would.
    if let Some(n) = std::env::var("HYLKI_SHOWCASE_CHOICE")
        .ok()
        .and_then(|n| n.parse::<usize>().ok())
    {
        let window = window.clone();
        glib::timeout_add_local_once(std::time::Duration::from_secs(7), move || {
            let mut found = Vec::new();
            let mut stack = vec![window.upcast::<gtk::Widget>()];
            while let Some(w) = stack.pop() {
                if w.has_css_class(WIRED) && w.is_drawable() {
                    found.push(w.clone());
                }
                let mut c = w.last_child();
                while let Some(x) = c {
                    c = x.prev_sibling();
                    stack.push(x);
                }
            }
            if let Some(w) = found.get(n) {
                show(w);
            }
        });
    }
    window.connect_visible_dialog_notify(|w| {
        let Some(dialog) = w.visible_dialog() else {
            return;
        };
        wire_within(&dialog);
        // Rows a dialog builds once it is up (a page shown later).
        dialog.connect_map(wire_within);
    });
}

fn wire(widget: &gtk::Widget) {
    if widget.has_css_class(WIRED) {
        return;
    }
    widget.add_css_class(WIRED);
    let tap = gtk::GestureClick::new();
    // Ahead of the drop-down's own button and of a list's row activation.
    tap.set_propagation_phase(gtk::PropagationPhase::Capture);
    tap.connect_pressed(|g, _, _, _| {
        let Some(w) = g.widget() else {
            return;
        };
        if !sheet::wanted(&w) || !w.is_sensitive() {
            return;
        }
        g.set_state(gtk::EventSequenceState::Claimed);
        let w = w.clone();
        // After the press, so the release lands on nothing.
        glib::idle_add_local_once(move || show(&w));
    });
    widget.add_controller(tap);
}

/// The choices of a drop-down or a choice row, and how to pick one.
fn show(w: &gtk::Widget) {
    let (model, selected, expression, title) = if let Some(d) = w.downcast_ref::<gtk::DropDown>() {
        (d.model(), d.selected(), d.expression(), None)
    } else if let Some(r) = w.downcast_ref::<adw::ComboRow>() {
        (r.model(), r.selected(), r.expression(), Some(r.title().to_string()))
    } else {
        return;
    };
    let Some(model) = model else {
        return;
    };
    let mut entries = Vec::new();
    for i in 0..model.n_items() {
        let Some(item) = model.item(i) else {
            continue;
        };
        let label = item
            .downcast_ref::<gtk::StringObject>()
            .map(|s| s.string().to_string())
            .or_else(|| {
                expression
                    .as_ref()
                    .and_then(|e| e.evaluate(Some(&item)))
                    .and_then(|v| v.get::<String>().ok())
            })
            .unwrap_or_default();
        let weak = w.downgrade();
        entries.push(
            MenuEntry::new(label, move || {
                let Some(w) = weak.upgrade() else {
                    return;
                };
                if let Some(d) = w.downcast_ref::<gtk::DropDown>() {
                    d.set_selected(i);
                } else if let Some(r) = w.downcast_ref::<adw::ComboRow>() {
                    r.set_selected(i);
                }
            })
            .checked(i == selected),
        );
    }
    sheet::show(w, title.as_deref().filter(|t| !t.is_empty()), vec![entries]);
}
