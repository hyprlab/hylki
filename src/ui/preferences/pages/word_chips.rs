//! A list of words as chips, each with its own remove button, folded away
//! below the row that adds one (Settings → Composing: the attachment reminder and
//! the spelling's added words).

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use super::super::search::NOT_SEARCHED;
use crate::i18n::{i18n, ni18n_f};

/// How long the chip of a word that is in the list already stands out when
/// it is added again.
const FOUND_MS: u64 = 1200;

/// What the user did to the list, already shown.
pub(super) enum Change {
    /// The words put before the others, in the order shown.
    Added(Vec<String>),
    Removed(String),
}

/// Told of each change by hand, to save it.
type OnChange = Rc<dyn Fn(&WordChips, Change)>;

#[derive(Clone)]
pub(super) struct WordChips {
    group: adw::PreferencesGroup,
    add: adw::EntryRow,
    chips: adw::WrapBox,
    /// Holds the chips, named by how many there are; hidden without any.
    fold: adw::ExpanderRow,
    /// The words in the order shown, each with its chip.
    list: Rc<RefCell<Vec<(String, gtk::Box)>>>,
    /// Whether two words are the same one, which is listed once.
    same: fn(&str, &str) -> bool,
    changed: OnChange,
}

impl WordChips {
    /// An empty list. `split` takes apart what is typed into the row;
    /// `changed` is told of each change by hand, to save it.
    pub(super) fn build(
        title: &str,
        description: &str,
        split: fn(&str) -> Vec<String>,
        same: fn(&str, &str) -> bool,
        changed: impl Fn(&WordChips, Change) + 'static,
    ) -> Self {
        relm4::view! {
            group = adw::PreferencesGroup {
                set_title: title,
                set_description: Some(description),

                #[name = "add"]
                adw::EntryRow {
                    set_title: &i18n("Add a word"),
                    set_show_apply_button: true,
                },

                #[name = "fold"]
                adw::ExpanderRow {
                    // Its title is a count, not a setting to be found.
                    add_css_class: NOT_SEARCHED,

                    add_row = &adw::PreferencesRow {
                        set_activatable: false,
                        set_focusable: false,

                        #[wrap(Some)]
                        #[name = "chips"]
                        set_child = &adw::WrapBox {
                            set_child_spacing: 6,
                            set_line_spacing: 6,
                            set_margin_top: 12,
                            set_margin_bottom: 12,
                            set_margin_start: 12,
                            set_margin_end: 12,
                        },
                    },
                },
            }
        }
        let this = Self {
            group,
            add,
            chips,
            fold,
            list: Rc::default(),
            same,
            changed: Rc::new(changed),
        };
        let w = this.clone();
        this.add.connect_apply(move |row| {
            let typed = split(&row.text());
            super::composing::set_quietly(row, "");
            w.add(&typed);
        });
        this.refresh();
        this
    }

    pub(super) fn group(&self) -> &adw::PreferencesGroup {
        &self.group
    }

    /// Give the keyboard to the row that adds a word.
    pub(super) fn focus_add(&self) {
        self.add.grab_focus();
    }

    /// The words, in the order shown.
    pub(super) fn words(&self) -> Vec<String> {
        self.list.borrow().iter().map(|(w, _)| w.clone()).collect()
    }

    /// Show `words` in place of the list. Not reported as a change.
    pub(super) fn show(&self, words: Vec<String>) {
        if words == self.words() {
            return;
        }
        for (_, chip) in self.list.take() {
            self.chips.remove(&chip);
        }
        for word in words {
            let chip = self.chip(&word);
            self.chips.append(&chip);
            self.list.borrow_mut().push((word, chip));
        }
        self.refresh();
    }

    /// Put the `typed` words before the others, next to the row they were
    /// typed in. One that is there already is pointed out instead.
    fn add(&self, typed: &[String]) {
        let mut added = Vec::new();
        for word in typed.iter().rev() {
            let known = self
                .list
                .borrow()
                .iter()
                .find(|(w, _)| (self.same)(w, word))
                .map(|(_, chip)| chip.clone());
            if let Some(chip) = known {
                self.fold.set_expanded(true);
                chip.add_css_class("found");
                gtk::glib::timeout_add_local_once(
                    std::time::Duration::from_millis(FOUND_MS),
                    move || chip.remove_css_class("found"),
                );
                continue;
            }
            let chip = self.chip(word);
            self.chips.prepend(&chip);
            self.list.borrow_mut().insert(0, (word.clone(), chip));
            added.insert(0, word.clone());
        }
        if !added.is_empty() {
            self.refresh();
            (self.changed)(self, Change::Added(added));
        }
    }

    fn remove(&self, chip: &gtk::Box) {
        // Taking away the widget with the keyboard focus would lose the
        // place: the next word's button gets it, or the row above.
        if chip.focus_child().is_some() {
            let next = chip.next_sibling().or_else(|| chip.prev_sibling());
            match next.and_then(|c| c.last_child()) {
                Some(button) => button.grab_focus(),
                None => self.add.grab_focus(),
            };
        }
        self.chips.remove(chip);
        let at = self.list.borrow().iter().position(|(_, c)| c == chip);
        let Some(at) = at else { return };
        let (word, _) = self.list.borrow_mut().remove(at);
        self.refresh();
        (self.changed)(self, Change::Removed(word));
    }

    fn chip(&self, word: &str) -> gtk::Box {
        let chip = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        chip.add_css_class("word-chip");
        let label = gtk::Label::new(Some(word));
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.set_max_width_chars(40);
        chip.append(&label);
        let remove = gtk::Button::from_icon_name("window-close-symbolic");
        remove.add_css_class("flat");
        remove.add_css_class("circular");
        remove.set_valign(gtk::Align::Center);
        remove.set_tooltip_text(Some(i18n("Remove").as_str()));
        // A screen reader says which word the button removes.
        remove.update_relation(&[gtk::accessible::Relation::DescribedBy(&[
            label.upcast_ref()
        ])]);
        let (w, c) = (self.clone(), chip.downgrade());
        remove.connect_clicked(move |_| {
            if let Some(chip) = c.upgrade() {
                w.remove(&chip);
            }
        });
        chip.append(&remove);
        chip
    }

    fn refresh(&self) {
        let n = self.list.borrow().len();
        self.fold.set_visible(n > 0);
        self.fold.set_title(&ni18n_f(
            "{n} word",
            "{n} words",
            n as u32,
            &[("n", &n.to_string())],
        ));
    }
}
