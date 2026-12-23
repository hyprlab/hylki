//! Widgets that name a key and must follow it when Settings changes it.

use std::cell::RefCell;

use gtk::glib;
use gtk::prelude::*;

use super::held::{held_is_default, held_key, install};
use super::Shortcut;

struct Follower {
    widget: glib::WeakRef<gtk::Widget>,
    show: Box<dyn Fn(&gtk::Widget)>,
}

thread_local! {
    static FOLLOWERS: RefCell<Vec<Follower>> = const { RefCell::new(Vec::new()) };
}

/// Run `show` for `widget` now and after every change of the keys, for as
/// long as the widget is there.
pub(crate) fn follow<W: IsA<gtk::Widget>>(widget: &W, show: impl Fn(&W) + 'static) {
    show(widget);
    FOLLOWERS.with(|f| {
        let mut f = f.borrow_mut();
        f.retain(|x| x.widget.upgrade().is_some());
        f.push(Follower {
            widget: widget.upcast_ref::<gtk::Widget>().downgrade(),
            show: Box::new(move |w| {
                if let Some(w) = w.downcast_ref::<W>() {
                    show(w);
                }
            }),
        });
    });
}

/// A tooltip that names `action`'s key: `with_default` as translated while
/// the key is the one it came with, else `plain` and the key it has now.
pub(crate) fn keys_tooltip(
    widget: &impl IsA<gtk::Widget>,
    action: Shortcut,
    with_default: String,
    plain: String,
) {
    follow(widget, move |w| {
        let text = if held_is_default(action) {
            with_default.clone()
        } else if let Some(key) = held_key(action) {
            format!("{plain} ({})", key.label())
        } else {
            plain.clone()
        };
        w.set_tooltip_text(Some(&text));
    });
}

/// The keys were changed: GTK's accelerators and what names a key follow.
pub(crate) fn keys_changed() {
    install();
    // Taken out while they run, in case one adds another.
    let followers = FOLLOWERS.take();
    for f in &followers {
        if let Some(w) = f.widget.upgrade() {
            (f.show)(&w);
        }
    }
    FOLLOWERS.with(|f| f.borrow_mut().extend(followers));
}
