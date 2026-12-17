//! Color or One Color: the segmented control every emoji chooser in the app
//! carries beside its search field (#821).
//!
//! It says how the chooser shows its emoji and how the one picked comes
//! out ([`crate::ui::plain_emoji::styled`]). The last choice is remembered
//! (state.toml) and every chooser opens on it, unless it is choosing for
//! something that already has an emoji, which it then opens on.
//!
//! GTK's chooser has no place for a control of its own, so this one goes
//! in its search bar, and its emoji labels are given Noto Emoji's
//! attributes for One Color. The chooser fills its sections a few at a
//! time after it is made, and builds a skin-tone popover on demand, so
//! while it is on screen the labels are looked over again every so often
//! for new ones.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::glib;

use crate::i18n::i18n;

/// The size GTK draws a chooser's emoji at (PANGO_SCALE_X_LARGE).
const LABEL_SCALE: f64 = 1.44;

/// How often an open chooser's labels are looked over for new ones.
const LOOK_AGAIN: Duration = Duration::from_millis(400);

/// Which look a label was last given, so a look-over touches only the
/// labels that changed or are new.
const STYLED: &str = "hylki-emoji-styled";

/// The toggle names.
const COLOR: &str = "color";
const ONE_COLOR: &str = "one-color";

thread_local! {
    /// The remembered choice, read from state.toml when first asked.
    static ONE: Cell<Option<bool>> = const { Cell::new(None) };
}

/// Whether the last choice was One Color.
pub(crate) fn one_color() -> bool {
    ONE.with(|o| {
        if let Some(v) = o.get() {
            return v;
        }
        let v = crate::config::load_emoji_one_color();
        o.set(Some(v));
        v
    })
}

fn remember(one: bool) {
    if one_color() != one {
        ONE.with(|o| o.set(Some(one)));
        crate::config::save_emoji_one_color(one);
    }
}

/// A chooser's control, kept on it to read and set.
const CONTROL: &str = "hylki-emoji-style";

/// A chooser's control and whether a change to it is the app's own.
#[derive(Clone)]
struct Control {
    group: adw::ToggleGroup,
    quiet: Rc<Cell<bool>>,
}

/// Give `chooser` the Color / One Color control, set to `one`. `on_change`
/// hears each change the user makes, after it is remembered.
pub(crate) fn add_control(
    chooser: &gtk::EmojiChooser,
    one: bool,
    on_change: impl Fn(bool) + 'static,
) {
    if one {
        crate::ui::plain_emoji::ensure_font();
    }
    let group = adw::ToggleGroup::new();
    group.set_homogeneous(true);
    group.set_valign(gtk::Align::Center);
    for (name, label) in [(COLOR, i18n("Color")), (ONE_COLOR, i18n("One Color"))] {
        group.add(adw::Toggle::builder().name(name).label(label).build());
    }
    group.set_active_name(Some(if one { ONE_COLOR } else { COLOR }));
    match search_bar(chooser) {
        Some(bar) => {
            bar.set_spacing(6);
            bar.append(&group);
        }
        // A GTK that has moved its search bar: the control goes on top.
        None => {
            if let Some(content) = chooser.child().and_downcast::<gtk::Box>() {
                group.set_margin_bottom(6);
                content.prepend(&group);
            }
        }
    }
    let quiet = Rc::new(Cell::new(false));
    unsafe {
        chooser.set_data(
            CONTROL,
            Control {
                group: group.clone(),
                quiet: quiet.clone(),
            },
        )
    };

    let shown_one = Rc::new(Cell::new(one));
    let weak = chooser.downgrade();
    let on_change = Rc::new(on_change);
    {
        let shown_one = shown_one.clone();
        group.connect_active_name_notify(move |g| {
            let one = g.active_name().as_deref() == Some(ONE_COLOR);
            if shown_one.replace(one) == one {
                return;
            }
            if one {
                crate::ui::plain_emoji::ensure_font();
            }
            if let Some(chooser) = weak.upgrade() {
                restyle(chooser.upcast_ref(), one);
            }
            if !quiet.get() {
                remember(one);
                on_change(one);
            }
        });
    }

    // Look the labels over while the chooser is open; they are only drawn
    // then, so a closed one needs nothing.
    let timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::default();
    {
        let (timer, shown_one) = (timer.clone(), shown_one.clone());
        chooser.connect_map(move |c| {
            restyle(c.upcast_ref(), shown_one.get());
            let weak = c.downgrade();
            let shown_one = shown_one.clone();
            let id = glib::timeout_add_local(LOOK_AGAIN, move || {
                let Some(c) = weak.upgrade() else {
                    return glib::ControlFlow::Break;
                };
                restyle(c.upcast_ref(), shown_one.get());
                glib::ControlFlow::Continue
            });
            if let Some(old) = timer.replace(Some(id)) {
                old.remove();
            }
        });
    }
    chooser.connect_unmap(move |_| {
        if let Some(id) = timer.take() {
            id.remove();
        }
    });
}

/// Set `chooser`'s control to `one`, as for a chooser opened on something
/// that has an emoji already. Not a change the user made: nothing is
/// remembered or reported.
pub(crate) fn set_shown(chooser: &gtk::EmojiChooser, one: bool) {
    // SAFETY: the control stored by `add_control`, of that type.
    let Some(control) = (unsafe { chooser.data::<Control>(CONTROL) }) else {
        return;
    };
    let control = unsafe { control.as_ref() }.clone();
    control.quiet.set(true);
    control
        .group
        .set_active_name(Some(if one { ONE_COLOR } else { COLOR }));
    control.quiet.set(false);
}

/// Whether `chooser`'s control shows One Color.
pub(crate) fn shown(chooser: &gtk::EmojiChooser) -> bool {
    // SAFETY: the control stored by `add_control`, of that type.
    unsafe { chooser.data::<Control>(CONTROL) }
        .map(|c| unsafe { c.as_ref() }.group.active_name().as_deref() == Some(ONE_COLOR))
        .unwrap_or_else(one_color)
}

/// The chooser's search bar: the horizontal box holding its search entry.
fn search_bar(chooser: &gtk::EmojiChooser) -> Option<gtk::Box> {
    fn find(w: &gtk::Widget) -> Option<gtk::Box> {
        if w.is::<gtk::SearchEntry>() {
            return w
                .parent()
                .and_downcast::<gtk::Box>()
                .filter(|b| b.orientation() == gtk::Orientation::Horizontal);
        }
        let mut child = w.first_child();
        while let Some(c) = child {
            if let Some(found) = find(&c) {
                return Some(found);
            }
            child = c.next_sibling();
        }
        None
    }
    find(chooser.upcast_ref())
}

/// Give every emoji label under `widget` the look `one` asks for. A label
/// Noto Emoji cannot draw keeps its color.
fn restyle(widget: &gtk::Widget, one: bool) {
    let mut child = widget.first_child();
    while let Some(c) = child {
        if let Some(label) = c.downcast_ref::<gtk::Label>() {
            if c.parent().is_some_and(|p| p.css_name() == "emoji") {
                style_label(label, one);
            }
        } else {
            restyle(&c, one);
        }
        child = c.next_sibling();
    }
}

fn style_label(label: &gtk::Label, one: bool) {
    // SAFETY: a bool flag under a key only this module uses.
    let styled = unsafe { label.data::<bool>(STYLED).map(|p| *p.as_ref()) };
    if styled == Some(one) {
        return;
    }
    unsafe { label.set_data(STYLED, one) };
    let color = || {
        let attrs = gtk::pango::AttrList::new();
        attrs.insert(gtk::pango::AttrFloat::new_scale(LABEL_SCALE));
        attrs
    };
    if !one {
        label.set_attributes(Some(&color()));
        return;
    }
    label.set_attributes(Some(&crate::ui::plain_emoji::label_attributes(LABEL_SCALE)));
    if label.layout().unknown_glyphs_count() > 0 {
        label.set_attributes(Some(&color()));
    }
}
