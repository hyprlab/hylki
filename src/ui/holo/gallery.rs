//! The themes to pick from, in the drawer at the top edge: the place behind
//! the messages changes while it stays out, so one can be tried after another.

use std::rc::Rc;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib};

use crate::config::HoloTheme;
use crate::i18n::i18n;

use super::drawer::{Drawer, EDGE};

/// How wide it is where there is room, and what it leaves at each side for
/// the button that ends the mode.
const WIDE: i32 = 1040;
const BESIDE: i32 = 118;
/// With less room than this between those it goes over them.
const NARROW: i32 = 420;
/// Between two cards.
const GAP: i32 = 6;

/// How many cards stand side by side in `w`: the wider it is, the less far
/// down it comes. Every row is a full one.
fn across(w: i32) -> i32 {
    match w {
        ..480 => 3,
        480..880 => 4,
        _ => 6,
    }
}

/// How wide a card is then.
fn card_wide(w: i32) -> i32 {
    ((w - GAP * (across(w) - 1)) / across(w)).max(1)
}

fn cards_of(row: &gtk::Widget) -> impl Iterator<Item = gtk::Widget> {
    std::iter::successors(row.first_child(), gtk::Widget::next_sibling)
}

/// How high every row is: as the highest card.
fn row_high(all: &gtk::Widget, w: i32) -> i32 {
    let wide = card_wide(w);
    cards_of(all).map(|c| c.measure(gtk::Orientation::Vertical, wide).1).max().unwrap_or(0)
}

mod imp {
    use super::*;

    /// The cards in rows.
    #[derive(Default)]
    pub struct Rows;

    #[glib::object_subclass]
    impl ObjectSubclass for Rows {
        const NAME: &'static str = "HylkiHoloRows";
        type Type = super::Rows;
        type ParentType = gtk::LayoutManager;
    }

    impl ObjectImpl for Rows {}

    impl LayoutManagerImpl for Rows {
        fn request_mode(&self, _: &gtk::Widget) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, all: &gtk::Widget, orientation: gtk::Orientation, w: i32) -> (i32, i32, i32, i32) {
            if orientation == gtk::Orientation::Horizontal {
                let card = cards_of(all).map(|c| c.measure(orientation, -1).0).max().unwrap_or(0);
                let least = card * across(0) + GAP * (across(0) - 1);
                return (least, least.max(NARROW), -1, -1);
            }
            let w = if w < 0 { NARROW } else { w };
            let rows = (cards_of(all).count() as i32 + across(w) - 1) / across(w);
            let whole = rows * row_high(all, w) + GAP * (rows - 1).max(0);
            (whole, whole, -1, -1)
        }

        fn allocate(&self, all: &gtk::Widget, w: i32, _: i32, _: i32) {
            let (wide, high, across) = (card_wide(w), row_high(all, w), across(w));
            let mirrored = all.direction() == gtk::TextDirection::Rtl;
            for (i, card) in (0..).zip(cards_of(all)) {
                let (x, y) = (i % across, i / across);
                let x = if mirrored { across - 1 - x } else { x };
                card.size_allocate(&gdk::Rectangle::new(x * (wide + GAP), y * (high + GAP), wide, high), -1);
            }
        }
    }
}

glib::wrapper! {
    pub struct Rows(ObjectSubclass<imp::Rows>) @extends gtk::LayoutManager;
}

/// A small picture of `theme`.
pub(crate) fn theme_picture(theme: HoloTheme) -> Option<gdk::Texture> {
    let file: &'static [u8] = match theme {
        HoloTheme::Space => include_bytes!("../../../data/holo/space-small.jpg"),
        HoloTheme::Bliss => include_bytes!("../../../data/holo/bliss-small.jpg"),
        HoloTheme::Vacation => include_bytes!("../../../data/holo/vacation-small.jpg"),
        HoloTheme::Lodge => include_bytes!("../../../data/holo/lodge-small.jpg"),
        HoloTheme::Aurora => include_bytes!("../../../data/holo/aurora-small.jpg"),
        HoloTheme::Snowfall => include_bytes!("../../../data/holo/snowfall-small.jpg"),
        HoloTheme::Vaporwave => include_bytes!("../../../data/holo/vaporwave-small.jpg"),
        HoloTheme::Rain => include_bytes!("../../../data/holo/rain-small.jpg"),
        HoloTheme::Forest => include_bytes!("../../../data/holo/forest-small.jpg"),
        HoloTheme::Harbor => include_bytes!("../../../data/holo/harbor-small.jpg"),
        HoloTheme::Reef => include_bytes!("../../../data/holo/reef-small.jpg"),
        HoloTheme::Starship => include_bytes!("../../../data/holo/starship-small.jpg"),
    };
    gdk::Texture::from_bytes(&glib::Bytes::from_static(file)).ok()
}

pub(super) struct Gallery {
    drawer: Drawer,
    all: gtk::Box,
    cards: Vec<(HoloTheme, gtk::ToggleButton)>,
}

impl Gallery {
    /// `pick` is told the theme clicked, and its card.
    pub(super) fn new(pick: impl Fn(HoloTheme, &gtk::ToggleButton) + 'static) -> Self {
        let pick = Rc::new(pick);
        let all = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        all.set_layout_manager(Some(glib::Object::new::<Rows>()));
        let cards = HoloTheme::ALL.map(|theme| {
            let name = i18n(theme.label());
            let picture = gtk::Picture::new();
            picture.set_paintable(theme_picture(theme).as_ref());
            picture.set_content_fit(gtk::ContentFit::Cover);
            picture.set_overflow(gtk::Overflow::Hidden);
            picture.add_css_class("holo-scene");
            let label = gtk::Label::new(Some(&name));
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let cell = gtk::Box::new(gtk::Orientation::Vertical, 7);
            cell.append(&picture);
            cell.append(&label);
            let card = gtk::ToggleButton::new();
            card.set_child(Some(&cell));
            card.add_css_class("flat");
            card.set_focus_on_click(false);
            card.update_property(&[gtk::accessible::Property::Label(&name)]);
            let pick = pick.clone();
            card.connect_clicked(move |card| pick(theme, card));
            all.append(&card);
            (theme, card)
        });
        let scroller = gtk::ScrolledWindow::new();
        scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroller.set_child(Some(&all));
        scroller.add_css_class("holo-gallery-drawer");
        Self { drawer: Drawer::new(&scroller, gtk::PositionType::Top), all, cards: cards.into() }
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

    /// Where it goes in a window of `w` by `h`. One too low for all the cards
    /// has them scroll.
    pub(super) fn place(&self, w: i32, h: i32) -> gdk::Rectangle {
        let room = w - 2 * BESIDE;
        let wide = if room >= NARROW { room.min(WIDE) } else { (w - 16).clamp(1, NARROW) };
        let (_, high, _, _) = self.all.measure(gtk::Orientation::Vertical, wide);
        gdk::Rectangle::new((w - wide) / 2, 0, wide, high.min(h - EDGE).max(1))
    }
}
