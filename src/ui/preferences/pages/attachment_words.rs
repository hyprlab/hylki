//! Settings → Composing → Attachment Reminder: the words that make Send ask
//! when nothing is attached, each a chip with its own remove button, below
//! the row that adds one. Every change is saved at once.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use super::super::{PrefOutput, ViewSender};
use crate::i18n::i18n;
use crate::mail::attachment_reminder::{is_default, words, DEFAULT_KEYWORDS};

/// How long the chip of a word that is in the list already stands out when
/// it is added again.
const FOUND_MS: u64 = 1200;

#[derive(Clone)]
pub(super) struct AttachmentWords {
    group: adw::PreferencesGroup,
    add: adw::EntryRow,
    reset: gtk::Button,
    chips: adw::WrapBox,
    empty: gtk::Label,
    /// The words in the order shown, each with its chip.
    list: Rc<RefCell<Vec<(String, gtk::Box)>>>,
    sender: ViewSender,
}

impl std::fmt::Debug for AttachmentWords {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AttachmentWords").finish_non_exhaustive()
    }
}

impl AttachmentWords {
    pub(super) fn build(sender: &ViewSender) -> Self {
        relm4::view! {
            group = adw::PreferencesGroup {
                set_title: &i18n("Attachment Reminder"),
                set_description: Some(&i18n("Send asks first when the message mentions one of these words and nothing is attached.")),

                #[wrap(Some)]
                #[name = "reset"]
                set_header_suffix = &gtk::Button {
                    set_icon_name: "edit-undo-symbolic",
                    set_valign: gtk::Align::Center,
                    set_tooltip_text: Some(i18n("Restore Default").as_str()),
                    add_css_class: "flat",
                },

                #[name = "add"]
                adw::EntryRow {
                    set_title: &i18n("Add a word"),
                    set_show_apply_button: true,
                },

                adw::PreferencesRow {
                    set_activatable: false,
                    set_focusable: false,

                    #[wrap(Some)]
                    set_child = &gtk::Box {
                        set_margin_top: 12,
                        set_margin_bottom: 12,
                        set_margin_start: 12,
                        set_margin_end: 12,

                        #[name = "chips"]
                        adw::WrapBox {
                            set_child_spacing: 6,
                            set_line_spacing: 6,
                            set_hexpand: true,
                        },

                        #[name = "empty"]
                        gtk::Label {
                            set_label: &i18n("Empty"),
                            set_hexpand: true,
                            add_css_class: "dim-label",
                        },
                    },
                },
            }
        }
        let this = Self {
            group,
            add,
            reset,
            chips,
            empty,
            list: Rc::default(),
            sender: sender.clone(),
        };
        let w = this.clone();
        this.add.connect_apply(move |row| {
            let typed = words(&row.text());
            super::composing::set_quietly(row, "");
            w.add(&typed);
        });
        let w = this.clone();
        this.reset.connect_clicked(move |_| {
            // The button is hidden by this: the keyboard goes to the row.
            w.add.grab_focus();
            w.show(DEFAULT_KEYWORDS);
            w.save();
        });
        this
    }

    pub(super) fn group(&self) -> &adw::PreferencesGroup {
        &self.group
    }

    /// Show the words of a comma-separated `stored`.
    pub(super) fn show(&self, stored: &str) {
        for (_, chip) in self.list.take() {
            self.chips.remove(&chip);
        }
        for word in words(stored) {
            let chip = self.chip(&word);
            self.chips.append(&chip);
            self.list.borrow_mut().push((word, chip));
        }
        self.refresh();
    }

    /// Put the `typed` words before the others, next to the row they were
    /// typed in. One that is there already is pointed out instead.
    fn add(&self, typed: &[String]) {
        let mut added = false;
        for word in typed.iter().rev() {
            let lower = word.to_lowercase();
            let known = self
                .list
                .borrow()
                .iter()
                .find(|(w, _)| w.to_lowercase() == lower)
                .map(|(_, chip)| chip.clone());
            if let Some(chip) = known {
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
            added = true;
        }
        if added {
            self.refresh();
            self.save();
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
        self.list.borrow_mut().retain(|(_, c)| c != chip);
        self.refresh();
        self.save();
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

    fn joined(&self) -> String {
        let list = self.list.borrow();
        let words: Vec<&str> = list.iter().map(|(w, _)| w.as_str()).collect();
        words.join(", ")
    }

    fn refresh(&self) {
        let none = self.list.borrow().is_empty();
        self.empty.set_visible(none);
        self.chips.set_visible(!none);
        self.reset.set_visible(!is_default(&self.joined()));
    }

    fn save(&self) {
        let _ = self
            .sender
            .output(PrefOutput::SetAttachmentKeywords(self.joined()));
    }
}
