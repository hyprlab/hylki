//! A row's name line: the sender, or for a conversation the people who
//! wrote in it (#752), as many of them as the row has room for.
//!
//! It holds one label for each way of putting the line, longest first, and
//! shows the first that fits the width it is given, the last one cut short
//! when none does. Choosing at allocation means a row that is resized, or a
//! list dragged wider, shows more names without being filled again; and
//! only the label shown changes, by `set_child_visible`, which is meant for
//! a container's allocation, where changing a label's text is not.

use adw::prelude::*;
use gtk::{glib, subclass::prelude::*};

mod imp {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    pub(crate) struct NameFit {
        pub(super) labels: RefCell<Vec<gtk::Label>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for NameFit {
        const NAME: &'static str = "HylkiNameFit";
        type Type = super::NameFit;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for NameFit {
        fn dispose(&self) {
            for label in self.labels.take() {
                label.unparent();
            }
        }
    }

    impl WidgetImpl for NameFit {
        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let labels = self.labels.borrow();
            let (Some(first), Some(last)) = (labels.first(), labels.last()) else {
                return (0, 0, -1, -1);
            };
            if orientation == gtk::Orientation::Horizontal {
                // As narrow as the shortest line cut short, as wide as the
                // longest whole.
                let (min, ..) = last.measure(orientation, for_size);
                let (_, nat, ..) = first.measure(orientation, for_size);
                (min, nat.max(min), -1, -1)
            } else {
                first.measure(orientation, for_size)
            }
        }

        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            let labels = self.labels.borrow();
            let fits = labels
                .iter()
                .position(|l| l.measure(gtk::Orientation::Horizontal, -1).1 <= width)
                .unwrap_or(labels.len().saturating_sub(1));
            for (i, label) in labels.iter().enumerate() {
                label.set_child_visible(i == fits);
                label.allocate(width, height, baseline, None);
            }
        }
    }
}

glib::wrapper! {
    pub(crate) struct NameFit(ObjectSubclass<imp::NameFit>)
        @extends gtk::Widget;
}

impl NameFit {
    pub(crate) fn new() -> Self {
        let obj: Self = glib::Object::new();
        obj.set_lines(&[String::new()], false);
        obj
    }

    /// The ways of putting the line, longest first; `markup` when they are
    /// Pango markup. Only what changed is set again: a list switch fills
    /// two hundred rows.
    pub(crate) fn set_lines(&self, lines: &[String], markup: bool) {
        let mut labels = self.imp().labels.borrow_mut();
        let classes = labels.first().map(|l| l.css_classes());
        let xalign = labels.first().map_or(0.0, |l| l.xalign());
        while labels.len() > lines.len().max(1) {
            if let Some(label) = labels.pop() {
                label.unparent();
            }
        }
        while labels.len() < lines.len() {
            let label = gtk::Label::new(None);
            label.set_xalign(xalign);
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            if let Some(classes) = &classes {
                let classes: Vec<&str> = classes.iter().map(|c| c.as_str()).collect();
                label.set_css_classes(&classes);
            }
            label.set_parent(self);
            labels.push(label);
        }
        for (label, line) in labels.iter().zip(lines) {
            if label.uses_markup() != markup || label.label() != *line {
                label.set_use_markup(markup);
                label.set_label(line);
            }
        }
    }

    /// The line shown whole, as plain text.
    pub(crate) fn set_text(&self, text: &str) {
        self.set_lines(&[text.to_string()], false);
    }

    /// The classes every line wears (the sender's weight).
    pub(crate) fn set_line_classes(&self, classes: &[&str]) {
        for label in self.imp().labels.borrow().iter() {
            label.set_css_classes(classes);
        }
    }

    pub(crate) fn set_xalign(&self, xalign: f32) {
        for label in self.imp().labels.borrow().iter() {
            label.set_xalign(xalign);
        }
    }
}
