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
/// And what a row on it has for its title and what is beside that.
const ROW_WIDTH: i32 = 296;
/// Less than this beside a title stays there, whatever the title: a switch,
/// an arrow, two small buttons.
const BESIDE_MIN: i32 = 100;
/// What a row's subtitle wants, to be read as sentences.
const SUBTITLE_WIDTH: i32 = 180;
/// The pixels of a combo row's value that are always shown: all a phone has
/// for it under the row's title.
pub(crate) const VALUE_WIDTH: i32 = 250;

fn is_tight(w: &impl IsA<gtk::Widget>) -> bool {
    w.root().is_some_and(|root| root.has_css_class(CLASS))
}

/// The width `w` asks for, given all it wants.
fn natural_width(w: &impl IsA<gtk::Widget>) -> i32 {
    w.measure(gtk::Orientation::Horizontal, -1).1
}

/// Which way words and `beside`, what stands at their end, go in a tight
/// window: `words` is the width the words cannot do without, `room` what
/// there is for both.
fn way(beside: &impl IsA<gtk::Widget>, words: i32, room: i32) -> gtk::Orientation {
    let beside = natural_width(beside);
    if beside > BESIDE_MAX || (beside > BESIDE_MIN && words + beside > room) {
        gtk::Orientation::Vertical
    } else {
        gtk::Orientation::Horizontal
    }
}

/// The widest of `label`'s words: narrower than that, it breaks inside one.
/// An address is not counted, which breaks well enough.
fn widest_word(label: &gtk::Label) -> i32 {
    label
        .text()
        .split_whitespace()
        .filter(|word| !word.contains('@'))
        .map(|word| label.create_pango_layout(Some(word)).pixel_size().0)
        .max()
        .unwrap_or(0)
}

/// Whether `w` is met for the first time by the function that `mark` stands
/// for: a page is fitted again when rows are added to it.
fn first_time(w: &impl IsA<gtk::Widget>, mark: &str) -> bool {
    let first = !w.has_css_class(mark);
    w.add_css_class(mark);
    first
}

/// Have every heading and row in `root` make do with a tight window: wide
/// values and buttons go under the words, and long titles wrap. Call it once
/// a page is built, and again for rows that come later.
pub(crate) fn fit(root: &impl IsA<gtk::Widget>) {
    let root = root.upcast_ref::<gtk::Widget>();
    for group in all::<adw::PreferencesGroup>(root) {
        wrap_title(&group);
        stack_heading(&group);
    }
    for row in all::<adw::ActionRow>(root) {
        if row.is::<adw::SwitchRow>() {
            continue;
        }
        if let Some(combo) = row.downcast_ref::<adw::ComboRow>() {
            // One with a list of its own has a value of its own too.
            if combo.list_factory().is_none() {
                // The list that drops down keeps the look it has.
                combo.set_list_factory(combo.factory().as_ref());
                combo.set_factory(Some(&value_factory(Some(VALUE_WIDTH))));
            }
        }
        stack_row(&row);
    }
    // A button on the page itself, under or over its rows.
    for button in all::<gtk::Button>(root) {
        let inside = |class: &str| {
            std::iter::successors(button.parent(), |w| w.parent()).any(|w| w.has_css_class(class))
        };
        if button.label().is_some() && !inside("tight-row") && !inside("tight-heading") {
            follow(&button, |button, tight| wrap_button(button, tight));
        }
    }
}

/// Let a button's words go on to a second line, or keep them on one.
fn wrap_button(button: &gtk::Button, wrap: bool) {
    if let Some(words) = button.child().and_downcast::<gtk::Label>() {
        words.set_wrap(wrap);
        words.set_justify(gtk::Justification::Center);
    }
}

/// [`fit`] whatever page `slot` is given, each time.
pub(crate) fn fit_slot(slot: &adw::Bin) {
    slot.connect_child_notify(|slot| fit(slot));
}

/// Let a group's title go on to another line in a tight window.
fn wrap_title(group: &adw::PreferencesGroup) {
    let title = all::<gtk::Label>(group.upcast_ref())
        .into_iter()
        .find(|l| l.has_css_class("heading") && l.label() == group.title());
    let Some(title) = title.filter(|t| first_time(t, "tight-title")) else {
        return;
    };
    let ellipsize = title.ellipsize();
    follow(&title, move |title, tight| {
        title.set_wrap(tight);
        title.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        title.set_ellipsize(if tight {
            gtk::pango::EllipsizeMode::None
        } else {
            ellipsize
        });
    });
}

/// The factory for a `ComboRow`'s own value: whole beside a long subtitle,
/// which the stock one lets squeeze it to a letter. Past `most` pixels it is
/// cut short, so that a long folder name does not hold the page wide; with
/// `None` only a tight window does that.
pub(crate) fn value_factory(most: Option<i32>) -> gtk::SignalListItemFactory {
    let show = move |label: &gtk::Label, tight: bool| {
        if let Some(most) = most.or(tight.then_some(VALUE_WIDTH)) {
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            // A phone shows the rest of it on the next lines.
            label.set_wrap(tight);
            label.set_lines(if tight { 3 } else { -1 });
            hold_width(label, most);
        } else {
            label.set_ellipsize(gtk::pango::EllipsizeMode::None);
            label.set_wrap(false);
            label.set_lines(-1);
            label.set_width_request(-1);
        }
    };
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(move |_, item| {
        if let Some(item) = item.downcast_ref::<gtk::ListItem>() {
            let label = gtk::Label::new(None);
            label.set_xalign(0.0);
            // Its font is known once it is on screen.
            follow(&label, show);
            item.set_child(Some(&label));
        }
    });
    factory.connect_bind(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        if let (Some(label), Some(s)) = (
            item.child().and_downcast::<gtk::Label>(),
            item.item().and_downcast::<gtk::StringObject>(),
        ) {
            label.set_label(&s.string());
            show(&label, is_tight(&label));
        }
    });
    factory
}

/// Put `beside` under the other words in `line` in a tight window, unless
/// it is narrow enough to leave them room.
pub(crate) fn stack_line(line: &gtk::Box, beside: &impl IsA<gtk::Widget>) {
    let beside = beside.upcast_ref::<gtk::Widget>().downgrade();
    follow(line, move |line, tight| {
        let Some(beside) = beside.upgrade() else {
            return;
        };
        let words = line.first_child().map_or(0, |w| natural_width(&w));
        line.set_orientation(if tight {
            way(&beside, words, ROW_WIDTH)
        } else {
            gtk::Orientation::Horizontal
        });
    });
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
    no_hyphens(label);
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

/// An address broken in two must not look like one with a hyphen in it.
fn no_hyphens(label: &gtk::Label) {
    let plain = gtk::pango::AttrList::new();
    plain.insert(gtk::pango::AttrInt::new_insert_hyphens(false));
    label.set_attributes(Some(&plain));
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
    label.set_width_request(natural_width(label).min(most));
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

/// The class of a line of buttons that [`ease_buttons`] turned on end.
const PILED: &str = "tight-piled";

/// Let the words of the buttons in `w` wrap once they are under the words
/// they belong to: there only a page narrower than they are makes them. A
/// font's name is cut short instead.
fn ease_buttons(w: &gtk::Widget, way: gtk::Orientation) {
    let under = way == gtk::Orientation::Vertical;
    for button in all::<gtk::Button>(w) {
        wrap_button(&button, under);
    }
    // Two that are too wide side by side even so go over each other.
    for line in all::<gtk::Box>(w) {
        if line.has_css_class(PILED) {
            line.remove_css_class(PILED);
            line.set_orientation(gtk::Orientation::Horizontal);
        }
        let least = line.measure(gtk::Orientation::Horizontal, -1).0;
        if under
            && line.orientation() == gtk::Orientation::Horizontal
            && only_buttons(&line)
            && least > ROW_WIDTH
        {
            line.add_css_class(PILED);
            line.set_orientation(gtk::Orientation::Vertical);
        }
    }
    for font in all::<gtk::FontDialogButton>(w) {
        if let Some(name) = all::<gtk::Label>(font.upcast_ref()).first() {
            name.set_ellipsize(if under {
                gtk::pango::EllipsizeMode::End
            } else {
                gtk::pango::EllipsizeMode::None
            });
        }
    }
}

/// Whether `line` has two or more buttons and nothing else.
fn only_buttons(line: &gtk::Box) -> bool {
    let mut parts = std::iter::successors(line.first_child(), |w| w.next_sibling());
    line.first_child() != line.last_child()
        && parts.all(|w| w.is::<gtk::Button>() || w.is::<gtk::MenuButton>())
}

/// Put the buttons of `group`'s heading under it in a tight window, unless
/// they are narrow enough to leave the words room.
pub(crate) fn stack_heading(group: &adw::PreferencesGroup) {
    let Some(suffix) = group
        .header_suffix()
        .filter(|s| first_time(s, "tight-heading"))
    else {
        return;
    };
    let (margin, align) = (suffix.margin_start(), suffix.halign());
    follow(&suffix, move |suffix, tight| {
        let Some(heading) = suffix.parent().and_downcast::<gtk::Box>() else {
            return;
        };
        // As it stands beside the title, whatever it has now.
        suffix.set_margin_start(margin);
        let way = if tight {
            let title = all::<gtk::Label>(heading.upcast_ref())
                .into_iter()
                .find(|l| l.has_css_class("heading"))
                .map_or(0, |title| natural_width(&title));
            way(suffix, title, PAGE_WIDTH)
        } else {
            gtk::Orientation::Horizontal
        };
        let (margin, top, align) = match way {
            gtk::Orientation::Vertical => (0, 6, gtk::Align::Start),
            _ => (margin, 0, align),
        };
        heading.set_orientation(way);
        ease_buttons(suffix, way);
        suffix.set_margin_start(margin);
        suffix.set_margin_top(top);
        suffix.set_halign(align);
    });
}

/// Put `row`'s value or buttons under its title in a tight window, unless
/// they are narrow enough to leave the title room.
pub(crate) fn stack_row(row: &impl IsA<adw::ActionRow>) {
    let row = row.upcast_ref::<adw::ActionRow>();
    if !first_time(row, "tight-row") {
        return;
    }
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
        // A subtitle kept to one line by choice has the room for it there.
        let one_line = row.subtitle_lines() == 1;
        move |row: &adw::ActionRow, tight: bool| {
            if one_line {
                row.set_subtitle_lines(if tight { 3 } else { 1 });
            }
            if let Some(suffixes) = suffixes.upgrade() {
                let way = if tight {
                    let labels = all::<gtk::Label>(header.upcast_ref());
                    let words = |class: &str| {
                        labels
                            .iter()
                            .find(|l| l.has_css_class(class) && !l.label().is_empty())
                    };
                    if let Some(address) = words("title").filter(|l| l.text().contains('@')) {
                        no_hyphens(address);
                    }
                    let title = words("title").map_or(0, widest_word);
                    let subtitle = words("subtitle").map_or(0, |_| SUBTITLE_WIDTH);
                    way(&suffixes, title.max(subtitle), ROW_WIDTH)
                } else {
                    gtk::Orientation::Horizontal
                };
                header.set_orientation(way);
                ease_buttons(suffixes.upcast_ref(), way);
                let under = way == gtk::Orientation::Vertical;
                suffixes.set_margin_bottom(if under { 6 } else { 0 });
                // The arrow of a row that opens something stays at its end.
                if let Some(arrow) = suffixes.last_child().and_downcast::<gtk::Image>() {
                    arrow.set_hexpand(under);
                    arrow.set_halign(if under {
                        gtk::Align::End
                    } else {
                        gtk::Align::Fill
                    });
                }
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

/// Make room in an editor's header bar, with `save` at its end and `remove`
/// before it: in a tight window where their words do not fit, `remove` shows
/// a trash can, and where that is not enough the title goes.
pub(crate) fn spare_header(header: &adw::HeaderBar, save: &gtk::Button, remove: &gtk::Button) {
    let words = remove.label().unwrap_or_default();
    let (save, remove) = (save.downgrade(), remove.downgrade());
    follow(header, move |header, tight| {
        let (Some(save), Some(remove)) = (save.upgrade(), remove.upgrade()) else {
            return;
        };
        // Measured with everything whole, whatever shows now.
        header.set_show_title(true);
        remove.set_label(&words);
        remove.set_tooltip_text(None);
        save.set_can_shrink(false);
        if tight && !header_fits(header) {
            remove.set_icon_name("user-trash-symbolic");
            remove.set_tooltip_text(Some(&words));
            header.set_show_title(header_fits(header));
        }
        save.set_can_shrink(tight);
    });
}

/// Make room in a header bar with only `save` at its end: in a tight window
/// where the two do not fit, the title goes.
pub(crate) fn spare_title(header: &adw::HeaderBar, save: &gtk::Button) {
    let save = save.downgrade();
    follow(header, move |header, tight| {
        let Some(save) = save.upgrade() else {
            return;
        };
        header.set_show_title(true);
        save.set_can_shrink(false);
        header.set_show_title(!tight || header_fits(header));
        save.set_can_shrink(tight);
    });
}

/// Whether the narrowest phone has room for everything in `header`.
fn header_fits(header: &adw::HeaderBar) -> bool {
    header.measure(gtk::Orientation::Horizontal, -1).0 <= PHONE_WIDTH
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
