//! What a smart folder shows in place of its folder icon (#821): an emoji,
//! in color or in one color, or a symbol; and the editor row that picks it.

use std::cell::RefCell;
use std::rc::Rc;

use crate::i18n::i18n;
use adw::prelude::*;

/// A folder's own mark. Empty means its usual icon.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Mark {
    /// In one color when it carries the text-presentation selector
    /// ([`super::plain_emoji::styled`]).
    pub(crate) emoji: Option<String>,
    /// One of [`super::symbol_chooser::SYMBOLS`].
    pub(crate) icon: Option<String>,
}

impl Mark {
    pub(crate) fn of(f: &crate::config::SmartFolder) -> Self {
        let emoji = match &f.emoji {
            Some(e) if f.emoji_plain => Some(super::plain_emoji::styled(e, true)),
            e => e.clone(),
        };
        Self {
            emoji,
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
/// emoji wins over a symbol; the editor keeps only one. A one-color emoji
/// takes the row's text color, as the icons do.
pub(crate) fn widget(mark: &Mark, fallback: &str) -> gtk::Widget {
    if let Some(e) = mark.emoji() {
        if super::plain_emoji::is_one_color(e) {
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

/// The editor's Icon row, added to `group`. The row's prefix shows the
/// mark as the sidebar will; the emoji chooser's Color / One Color decides
/// the emoji's look. Returns the mark as it stands, read when the folder is
/// saved.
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

    let show = {
        let (chosen, prefix, remove) = (chosen.clone(), prefix.clone(), remove.clone());
        Rc::new(move || {
            while let Some(child) = prefix.first_child() {
                prefix.remove(&child);
            }
            let mark = chosen.borrow();
            prefix.append(&widget(&mark, fallback));
            remove.set_visible(!mark.is_empty());
        })
    };
    show();
    {
        let current = {
            let chosen = chosen.clone();
            move || {
                chosen
                    .borrow()
                    .emoji()
                    .map(super::plain_emoji::is_one_color)
            }
        };
        let (pick_chosen, pick_show) = (chosen.clone(), show.clone());
        let (style_chosen, style_show) = (chosen.clone(), show.clone());
        super::emoji::lazy_button(
            &emoji_btn,
            current,
            move |emoji| {
                {
                    let mut mark = pick_chosen.borrow_mut();
                    mark.emoji = Some(emoji.to_string());
                    mark.icon = None;
                }
                pick_show();
            },
            move |one| {
                {
                    let mut mark = style_chosen.borrow_mut();
                    let Some(e) = mark.emoji.take() else { return };
                    mark.emoji = Some(super::plain_emoji::styled(&e, one));
                }
                style_show();
            },
        );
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
    // Leaving the editor is done with choosing: let the emoji chooser and
    // its glyphs go soon rather than after the usual wait.
    row.connect_unmap(|_| super::emoji::done());
    chosen
}
