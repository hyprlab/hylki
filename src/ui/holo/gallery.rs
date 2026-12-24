//! The themes to pick from, in the drawer at the top edge: the place behind
//! the messages changes while it stays out, so one can be tried after another.

use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, glib};

use crate::config::HoloTheme;
use crate::i18n::i18n;

use super::drawer::Drawer;

/// How wide it is where there is room, and what it leaves at each side for
/// the button that ends the mode.
const WIDE: i32 = 640;
const BESIDE: i32 = 118;
/// With less room than this between those it goes over them.
const NARROW: i32 = 420;

/// A small picture of `theme`.
pub(crate) fn theme_picture(theme: HoloTheme) -> Option<gdk::Texture> {
    let file: &'static [u8] = match theme {
        HoloTheme::Space => include_bytes!("../../../data/holo/space-small.jpg"),
        HoloTheme::Bliss => include_bytes!("../../../data/holo/bliss-small.jpg"),
        HoloTheme::Vacation => include_bytes!("../../../data/holo/vacation-small.jpg"),
    };
    gdk::Texture::from_bytes(&glib::Bytes::from_static(file)).ok()
}

pub(super) struct Gallery {
    drawer: Drawer,
    cards: Vec<(HoloTheme, gtk::ToggleButton)>,
}

impl Gallery {
    /// `pick` is told the theme clicked, and its card.
    pub(super) fn new(pick: impl Fn(HoloTheme, &gtk::ToggleButton) + 'static) -> Self {
        let pick = Rc::new(pick);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        row.set_homogeneous(true);
        row.add_css_class("holo-gallery-drawer");
        let cards = HoloTheme::ALL.map(|theme| {
            let name = i18n(theme.label());
            let picture = gtk::Picture::new();
            picture.set_paintable(theme_picture(theme).as_ref());
            picture.set_content_fit(gtk::ContentFit::Cover);
            picture.set_overflow(gtk::Overflow::Hidden);
            picture.add_css_class("holo-scene");
            let label = gtk::Label::new(Some(&name));
            let cell = gtk::Box::new(gtk::Orientation::Vertical, 7);
            cell.append(&picture);
            cell.append(&label);
            let card = gtk::ToggleButton::new();
            card.set_child(Some(&cell));
            card.add_css_class("flat");
            card.set_hexpand(true);
            card.set_focus_on_click(false);
            card.update_property(&[gtk::accessible::Property::Label(&name)]);
            let pick = pick.clone();
            card.connect_clicked(move |card| pick(theme, card));
            row.append(&card);
            (theme, card)
        });
        Self { drawer: Drawer::new(&row, gtk::PositionType::Top), cards: cards.into() }
    }

    pub(super) fn drawer(&self) -> &Drawer {
        &self.drawer
    }

    /// Slide out. `by_keys` puts the keyboard on the theme there is.
    pub(super) fn show(&self, by_keys: bool) {
        if !by_keys {
            self.drawer.open();
            return;
        }
        let card = self.cards.iter().find(|(_, c)| c.is_active()).or(self.cards.first());
        let card = card.map(|(_, c)| c.downgrade());
        self.drawer.open_for_keys(move || {
            if let Some(card) = card.as_ref().and_then(glib::WeakRef::upgrade) {
                card.grab_focus();
            }
        });
    }

    /// Mark the theme that shows, if one does. A card clicked again is let
    /// go of by GTK, so all are set each time.
    pub(super) fn mark(&self, shows: Option<HoloTheme>) {
        for (theme, card) in &self.cards {
            card.set_active(Some(*theme) == shows);
        }
    }

    /// Where it goes in a window `w` wide.
    pub(super) fn place(&self, w: i32) -> gdk::Rectangle {
        let room = w - 2 * BESIDE;
        let wide = if room >= NARROW { room.min(WIDE) } else { (w - 16).clamp(1, NARROW) };
        let (_, high, _, _) = self.drawer.widget().measure(gtk::Orientation::Vertical, wide);
        gdk::Rectangle::new((w - wide) / 2, 0, wide, high)
    }
}
