//! A find bar built like the reader's (#103): the search, the count, the
//! previous and next buttons and the close button, over whatever does the
//! searching. The Message Source window (#658) and the composer (#825)
//! both use it.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;

use crate::i18n::i18n;

/// Where the keyboard goes when the bar closes.
pub(crate) enum FocusBack {
    /// It had already left the bar, for the text or anywhere else: it
    /// stays there.
    Stays,
    /// To the widget it was on when the bar opened.
    To(gtk::Widget),
    /// To the text that was searched, there being nothing else to go to.
    Text,
}

/// What the bar searches.
pub(crate) trait FindEngine {
    /// Mark every match of `query` and go to the first. The count goes on
    /// `count` with [`super::source_find::count_label`], now or once known.
    fn search(&self, query: &str, count: &gtk::Label);
    /// The next match (`dir` 1) or the one before (-1).
    fn step(&self, dir: i32, count: &gtk::Label);
    /// The bar closed: clear the marks and put the keyboard back.
    fn closed(&self, back: FocusBack);
}

#[derive(Clone)]
pub(crate) struct FindBar {
    pub(crate) revealer: gtk::Revealer,
    entry: gtk::SearchEntry,
    count: gtk::Label,
    engine: Rc<dyn FindEngine>,
    /// Where the keyboard was when find opened, to hand it back on close.
    focus_back: Rc<RefCell<Option<gtk::glib::WeakRef<gtk::Widget>>>>,
}

impl FindBar {
    /// The bar, hidden, for `engine`. `bottom` when it sits below the text,
    /// as the reader's does with Settings' find bar at the bottom.
    pub(crate) fn new(engine: Rc<dyn FindEngine>, bottom: bool) -> Self {
        let entry = gtk::SearchEntry::builder()
            .hexpand(true)
            .placeholder_text(i18n("Find in message"))
            .build();
        let count = gtk::Label::new(None);
        count.add_css_class("dim-label");
        let button = |icon: &str, tip: String| {
            let b = gtk::Button::from_icon_name(icon);
            b.set_tooltip_text(Some(&tip));
            b.add_css_class("flat");
            b
        };
        let prev = button("pan-up-symbolic", i18n("Previous match"));
        let next = button("pan-down-symbolic", i18n("Next match"));
        let close = button("window-close-symbolic", i18n("Close find"));

        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        row.add_css_class("reader-find");
        if bottom {
            row.add_css_class("bottom");
        }
        row.append(&entry);
        row.append(&count);
        row.append(&prev);
        row.append(&next);
        row.append(&close);

        let revealer = gtk::Revealer::builder()
            .transition_type(if bottom {
                gtk::RevealerTransitionType::SlideUp
            } else {
                gtk::RevealerTransitionType::SlideDown
            })
            .child(&row)
            .build();

        let bar = Self {
            revealer,
            entry: entry.clone(),
            count,
            engine,
            focus_back: Rc::default(),
        };

        let b = bar.clone();
        entry.connect_search_changed(move |e| b.engine.search(e.text().trim(), &b.count));
        let b = bar.clone();
        entry.connect_activate(move |_| b.step(1));
        // Ctrl+G and Ctrl+Shift+G, which a search entry binds itself.
        let b = bar.clone();
        entry.connect_next_match(move |_| b.step(1));
        let b = bar.clone();
        entry.connect_previous_match(move |_| b.step(-1));
        let b = bar.clone();
        entry.connect_stop_search(move |_| b.close());
        let b = bar.clone();
        let focus = gtk::EventControllerFocus::new();
        focus.connect_leave(move |_| {
            let b2 = b.clone();
            crate::ui::close_if_focus_left_row(&b.entry, move || b2.close());
        });
        entry.add_controller(focus);
        let b = bar.clone();
        prev.connect_clicked(move |_| b.step(-1));
        let b = bar.clone();
        next.connect_clicked(move |_| b.step(1));
        let b = bar.clone();
        close.connect_clicked(move |_| b.close());
        bar
    }

    pub(crate) fn is_open(&self) -> bool {
        self.revealer.reveals_child()
    }

    /// Whether the keyboard is in the bar.
    pub(crate) fn has_focus(&self) -> bool {
        self.entry
            .root()
            .and_then(|r| r.focus())
            .is_some_and(|f| f.is_ancestor(&self.revealer))
    }

    /// Ctrl+F: open the bar, or close it from inside it. Open with the
    /// keyboard elsewhere, the keyboard comes back to it.
    pub(crate) fn toggle(&self) {
        if !self.is_open() {
            self.open();
        } else if self.has_focus() {
            self.close();
        } else {
            self.entry.grab_focus();
        }
    }

    pub(crate) fn open(&self) {
        let back = self.entry.root().and_then(|r| r.focus());
        *self.focus_back.borrow_mut() = back.map(|w| w.downgrade());
        self.revealer.set_reveal_child(true);
        let entry = self.entry.clone();
        gtk::glib::idle_add_local_once(move || {
            entry.grab_focus();
        });
    }

    pub(crate) fn close(&self) {
        if !self.is_open() {
            return;
        }
        let back = self.focus_back.borrow_mut().take();
        let back = if !self.has_focus() {
            FocusBack::Stays
        } else {
            match back.and_then(|w| w.upgrade()) {
                Some(w) if w.is_mapped() && !w.is_ancestor(&self.revealer) => FocusBack::To(w),
                _ => FocusBack::Text,
            }
        };
        // Before the entry empties, which searches again for nothing.
        self.revealer.set_reveal_child(false);
        self.engine.closed(back);
        self.entry.set_text("");
        self.count.set_label("");
    }

    fn step(&self, dir: i32) {
        self.engine.step(dir, &self.count);
    }
}
