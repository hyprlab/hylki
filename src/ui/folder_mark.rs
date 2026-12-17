//! What a smart folder shows in place of its folder icon (#821): an emoji,
//! in color or plain, or a symbol; and the editor row that picks it.

use std::cell::RefCell;
use std::rc::Rc;

use crate::i18n::i18n;
use adw::prelude::*;

/// A folder's own mark. Empty means its usual icon.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Mark {
    pub(crate) emoji: Option<String>,
    /// The emoji in one color, like the icons around it.
    pub(crate) plain: bool,
    /// One of [`super::symbol_chooser::SYMBOLS`].
    pub(crate) icon: Option<String>,
}

impl Mark {
    pub(crate) fn of(f: &crate::config::SmartFolder) -> Self {
        Self {
            emoji: f.emoji.clone(),
            plain: f.emoji_plain,
            icon: f.icon.clone(),
        }
    }

    fn emoji(&self) -> Option<&str> {
        self.emoji.as_deref().filter(|e| !e.is_empty())
    }

    fn icon(&self) -> Option<&str> {
        self.icon
            .as_deref()
            .filter(|i| super::symbol_chooser::known(i))
    }

    fn is_empty(&self) -> bool {
        self.emoji().is_none() && self.icon().is_none()
    }
}

/// A 16px row icon: the folder's mark, or `fallback` when it has none. An
/// emoji wins over a symbol; the editor keeps only one.
pub(crate) fn widget(mark: &Mark, fallback: &str) -> gtk::Widget {
    if let Some(e) = mark.emoji() {
        if mark.plain {
            if let Some(image) = super::plain_emoji::image(e, 16) {
                return image.upcast();
            }
        }
        return super::initials::emoji_picture(e, 16).upcast();
    }
    let image = gtk::Image::from_icon_name(mark.icon().unwrap_or(fallback));
    image.set_pixel_size(16);
    image.set_halign(gtk::Align::Center);
    image.set_valign(gtk::Align::Center);
    image.upcast()
}

/// The editor's Icon row and the Plain Emoji switch under it, added to
/// `group`. The row's prefix shows the mark as the sidebar will. Returns
/// the mark as it stands, read when the folder is saved.
pub(crate) fn editor_rows(
    group: &adw::PreferencesGroup,
    init: Mark,
    fallback: &'static str,
) -> Rc<RefCell<Mark>> {
    let chosen = Rc::new(RefCell::new(init));
    let row = adw::ActionRow::new();
    row.set_title(&i18n("Icon"));
    row.set_subtitle(&i18n("In place of the folder icon."));
    let prefix = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    row.add_prefix(&prefix);
    let emoji_btn = gtk::MenuButton::new();
    emoji_btn.set_valign(gtk::Align::Center);
    emoji_btn.set_label(&i18n("Emoji…"));
    row.add_suffix(&emoji_btn);
    let symbol_btn = gtk::MenuButton::new();
    symbol_btn.set_valign(gtk::Align::Center);
    symbol_btn.set_label(&i18n("Symbol…"));
    row.add_suffix(&symbol_btn);
    let remove = gtk::Button::with_label(&i18n("Remove"));
    remove.set_valign(gtk::Align::Center);
    row.add_suffix(&remove);
    group.add(&row);

    let plain_row = adw::SwitchRow::new();
    plain_row.set_title(&i18n("Plain Emoji"));
    group.add(&plain_row);

    let show = {
        let (chosen, prefix, remove, plain_row) = (
            chosen.clone(),
            prefix.clone(),
            remove.clone(),
            plain_row.clone(),
        );
        Rc::new(move || {
            while let Some(child) = prefix.first_child() {
                prefix.remove(&child);
            }
            let mark = chosen.borrow();
            prefix.append(&widget(&mark, fallback));
            remove.set_visible(!mark.is_empty());
            match mark.emoji() {
                Some(e) => {
                    let covered = super::plain_emoji::covers(e);
                    plain_row.set_visible(true);
                    plain_row.set_sensitive(covered);
                    plain_row.set_active(mark.plain && covered);
                    plain_row.set_subtitle(&if covered {
                        i18n("In one color, like the other icons.")
                    } else {
                        i18n("This emoji has no plain version.")
                    });
                }
                None => plain_row.set_visible(false),
            }
        })
    };
    show();
    {
        let (chosen, show) = (chosen.clone(), show.clone());
        super::emoji::lazy_button(&emoji_btn, move |emoji| {
            {
                let mut mark = chosen.borrow_mut();
                mark.emoji = Some(emoji.to_string());
                mark.icon = None;
            }
            show();
        });
    }
    {
        let (chosen, show) = (chosen.clone(), show.clone());
        super::symbol_chooser::lazy_button(&symbol_btn, move |name| {
            {
                let mut mark = chosen.borrow_mut();
                mark.icon = Some(name.to_string());
                mark.emoji = None;
            }
            show();
        });
    }
    {
        let (chosen, show) = (chosen.clone(), show.clone());
        remove.connect_clicked(move |_| {
            *chosen.borrow_mut() = Mark::default();
            show();
        });
    }
    {
        let (chosen, show) = (chosen.clone(), show.clone());
        plain_row.connect_active_notify(move |r| {
            // Only a change the user made: `show` sets the switch too.
            if !r.is_sensitive() || chosen.borrow().plain == r.is_active() {
                return;
            }
            chosen.borrow_mut().plain = r.is_active();
            show();
        });
    }
    // Leaving the editor is done with choosing: let the emoji chooser and
    // its glyphs go soon rather than after the usual wait.
    row.connect_unmap(|_| super::emoji::done());
    chosen
}
