//! Settings at a phone's width: what the pages do once the window is
//! `tight` (see `preferences/init_layout`). Rows and headings laid out for a
//! desktop leave a name a few letters there, and at a larger text size they
//! hold the window wider than the screen (#728).

use adw::prelude::*;
use gtk::glib;
use std::cell::RefCell;
use std::rc::Rc;

/// The class of a Settings window as narrow as a phone.
pub(crate) const CLASS: &str = "tight";

/// Buttons or a value wider than this go under the words they are beside in a
/// tight window: half of what a page has on the narrowest phone.
const BESIDE_MAX: i32 = 168;
/// What a page has on the narrowest phone.
const PAGE_WIDTH: i32 = 336;

fn is_tight(w: &impl IsA<gtk::Widget>) -> bool {
    w.root().is_some_and(|root| root.has_css_class(CLASS))
}

/// Which way words and `beside`, what stands at their end, go in a tight
/// window or a wider one. `words` is the width the words cannot do without.
fn way(beside: &impl IsA<gtk::Widget>, words: i32, tight: bool) -> gtk::Orientation {
    let beside = beside.measure(gtk::Orientation::Horizontal, -1).1;
    if tight && (beside > BESIDE_MAX || words + beside > PAGE_WIDTH) {
        gtk::Orientation::Vertical
    } else {
        gtk::Orientation::Horizontal
    }
}

/// Call `apply` with whether the window `widget` is in is tight, now and
/// each time that changes, and when the widget is shown again: the text size
/// may have changed meanwhile.
pub(crate) fn follow<W: IsA<gtk::Widget>>(widget: &W, apply: impl Fn(&W, bool) + 'static) {
    let apply = Rc::new(apply);
    // The window's handler, dropped when the widget leaves it: lists are
    // rebuilt often and the window stays.
    let handler: RefCell<Option<(glib::WeakRef<gtk::Root>, glib::SignalHandlerId)>> =
        RefCell::default();
    let on_root = apply.clone();
    let rooted = move |w: &W| {
        if let Some((window, id)) = handler.take() {
            if let Some(window) = window.upgrade() {
                window.disconnect(id);
            }
        }
        let Some(window) = w.root() else {
            return;
        };
        let (weak, apply) = (w.downgrade(), on_root.clone());
        let id = window.connect_css_classes_notify(move |_| {
            if let Some(w) = weak.upgrade() {
                apply(&w, is_tight(&w));
            }
        });
        handler.replace(Some((window.downgrade(), id)));
        on_root(w, is_tight(w));
    };
    rooted(widget);
    widget.connect_root_notify(rooted);
    widget.connect_map(move |w| apply(w, is_tight(w)));
}

/// Take `widget` out of a row in a tight window.
pub(crate) fn hide(widget: &impl IsA<gtk::Widget>) {
    follow(widget, |w, tight| w.set_visible(!tight));
}

/// Let a row's name or address go on to a second line in a tight window,
/// rather than be cut short on the first.
pub(crate) fn two_lines(label: &gtk::Label) {
    label.set_xalign(0.0);
    label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    // An address broken in two must not look like one with a hyphen in it.
    let plain = gtk::pango::AttrList::new();
    plain.insert(gtk::pango::AttrInt::new_insert_hyphens(false));
    label.set_attributes(Some(&plain));
    let text = label.label();
    follow(label, move |label, tight| {
        if tight {
            label.set_label(&with_breaks(&text));
        } else {
            label.set_label(&text);
        }
        label.set_wrap(tight);
        label.set_lines(if tight { 2 } else { -1 });
    });
}

/// `text` with a place to break its line after each `@` and `.` inside a
/// word, where an address reads best in two.
fn with_breaks(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    let mut rest = text.chars().peekable();
    while let Some(c) = rest.next() {
        out.push(c);
        if matches!(c, '@' | '.') && rest.peek().is_some_and(|n| n.is_alphanumeric()) {
            out.push('\u{200b}');
        }
    }
    out
}

/// Keep the whole of a shortening label's text in sight, up to `most`
/// pixels: beside a long subtitle a combo row's value is otherwise squeezed
/// to a letter.
pub(crate) fn hold_width(label: &gtk::Label, most: i32) {
    label.set_width_request(-1);
    let natural = label.measure(gtk::Orientation::Horizontal, -1).1;
    label.set_width_request(natural.min(most));
}

/// Every widget of type `T` in `root`, `root` itself included.
pub(crate) fn all<T: IsA<gtk::Widget>>(root: &gtk::Widget) -> Vec<T> {
    let mut found: Vec<T> = root.downcast_ref::<T>().cloned().into_iter().collect();
    let mut child = root.first_child();
    while let Some(c) = child {
        found.extend(all::<T>(&c));
        child = c.next_sibling();
    }
    found
}

/// Let the words of the buttons in `w` be cut short once they are under the
/// words they belong to: there only a page narrower than they are does it.
fn shrink_buttons(w: &gtk::Widget, way: gtk::Orientation) {
    for button in all::<gtk::Button>(w) {
        button.set_can_shrink(way == gtk::Orientation::Vertical);
    }
}

/// Put the buttons of `group`'s heading under it in a tight window, unless
/// they are narrow enough to leave the words room.
pub(crate) fn stack_heading(group: &adw::PreferencesGroup) {
    let Some(suffix) = group.header_suffix() else {
        return;
    };
    let (margin, align) = (suffix.margin_start(), suffix.halign());
    follow(&suffix, move |suffix, tight| {
        let Some(heading) = suffix.parent().and_downcast::<gtk::Box>() else {
            return;
        };
        // The title does not wrap; the description under it does.
        let title = all::<gtk::Label>(heading.upcast_ref())
            .into_iter()
            .find(|l| l.has_css_class("heading"))
            .map_or(0, |l| l.measure(gtk::Orientation::Horizontal, -1).1);
        // As it stands beside the title, whatever it has now.
        suffix.set_margin_start(margin);
        let way = way(suffix, title, tight);
        let (margin, top, align) = match way {
            gtk::Orientation::Vertical => (0, 6, gtk::Align::Start),
            _ => (margin, 0, align),
        };
        heading.set_orientation(way);
        shrink_buttons(suffix, way);
        suffix.set_margin_start(margin);
        suffix.set_margin_top(top);
        suffix.set_halign(align);
    });
}

/// Put `row`'s value or buttons under its title in a tight window, unless
/// they are narrow enough to leave the title room.
pub(crate) fn stack_row(row: &impl IsA<adw::ActionRow>) {
    let row = row.upcast_ref::<adw::ActionRow>();
    let part = |class: &str| {
        all::<gtk::Box>(row.upcast_ref())
            .into_iter()
            .find(|b| b.has_css_class(class))
    };
    let (Some(header), Some(suffixes)) = (part("header"), part("suffixes")) else {
        tracing::warn!("settings: a row without the parts to stack");
        return;
    };
    let apply = {
        let suffixes = suffixes.downgrade();
        move |_: &adw::ActionRow, tight: bool| {
            if let Some(suffixes) = suffixes.upgrade() {
                let way = way(&suffixes, 0, tight);
                header.set_orientation(way);
                shrink_buttons(suffixes.upcast_ref(), way);
                let under = way == gtk::Orientation::Vertical;
                suffixes.set_margin_bottom(if under { 6 } else { 0 });
            }
        }
    };
    let apply = Rc::new(apply);
    let followed = apply.clone();
    follow(row, move |row, tight| followed(row, tight));
    // Another value, or a button that comes or goes, may need the room.
    let again = {
        let row = row.downgrade();
        move || {
            let (row, apply) = (row.clone(), apply.clone());
            glib::idle_add_local_once(move || {
                if let Some(row) = row.upgrade() {
                    apply(&row, is_tight(&row));
                }
            });
        }
    };
    if let Some(combo) = row.downcast_ref::<adw::ComboRow>() {
        let again = again.clone();
        combo.connect_selected_item_notify(move |_| again());
    }
    let mut child = suffixes.first_child();
    while let Some(c) = child {
        let again = again.clone();
        c.connect_visible_notify(move |_| again());
        child = c.next_sibling();
    }
}

/// The narrowest phone.
const PHONE_WIDTH: i32 = 360;

/// Make room in a header bar with `first` at its end and `second` before it:
/// in a tight window where their words do not fit, `second` shows `icon`, and
/// where that is not enough the title goes.
pub(crate) fn spare_header(
    header: &adw::HeaderBar,
    first: &gtk::Button,
    second: &gtk::Button,
    icon: &'static str,
) {
    let words = second.label().unwrap_or_default();
    let (first, second) = (first.downgrade(), second.downgrade());
    follow(header, move |header, tight| {
        let (Some(first), Some(second)) = (first.upgrade(), second.upgrade()) else {
            return;
        };
        // Measured with everything whole, whatever shows now.
        header.set_show_title(true);
        second.set_label(&words);
        second.set_tooltip_text(None);
        first.set_can_shrink(false);
        let fits = || header.measure(gtk::Orientation::Horizontal, -1).0 <= PHONE_WIDTH;
        if tight && !fits() {
            second.set_icon_name(icon);
            second.set_tooltip_text(Some(&words));
            header.set_show_title(fits());
        }
        first.set_can_shrink(tight);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_breaks_after_its_at_and_dots() {
        assert_eq!(
            with_breaks("jane.doe@mail.example.org"),
            "jane.\u{200b}doe@\u{200b}mail.\u{200b}example.\u{200b}org"
        );
        // The end of a sentence, and a dot run, are left alone.
        assert_eq!(with_breaks("Not added yet. Or…"), "Not added yet. Or…");
        assert_eq!(with_breaks("Wait..."), "Wait...");
    }
}
