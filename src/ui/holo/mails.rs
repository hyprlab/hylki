//! The mails on the tiles of the wall, as the reader draws them: the readers
//! that nobody sees which do so, and what they drew.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

use gtk::prelude::*;
use gtk::gdk;

use super::browse::PAPER;
use super::scene::Key;
use super::{film, HoloEvent, HoloStage};

/// How high the readers are, and how much of the mail a tile has room for.
const HIGH: i32 = 620;
pub(crate) const SHOWN: f32 = 330.0;
/// The most that is kept of what was drawn, in bytes.
const ROOM: usize = 96 << 20;

struct Mail {
    picture: gdk::Texture,
    /// What it was drawn from.
    mark: u64,
    /// When it was last put on a tile.
    used: u64,
}

pub(super) struct Mails {
    seat: gtk::Overlay,
    all: RefCell<HashMap<Key, Mail>>,
    /// Those not on their tiles yet.
    new: RefCell<HashSet<Key>>,
    clock: Cell<u64>,
    /// The tiles in view when the app last looked.
    looked: RefCell<Range<usize>>,
}

impl Mails {
    pub(super) fn new() -> Self {
        let seat = gtk::Overlay::new();
        seat.set_opacity(film::UNSEEN);
        seat.set_can_target(false);
        seat.set_can_focus(false);
        seat.set_overflow(gtk::Overflow::Hidden);
        seat.update_state(&[gtk::accessible::State::Hidden(true)]);
        Self {
            seat,
            all: RefCell::default(),
            new: RefCell::default(),
            clock: Cell::new(0),
            looked: RefCell::default(),
        }
    }

    pub(super) fn seat(&self) -> &gtk::Overlay {
        &self.seat
    }

    /// As wide as the paper of a tile, so that text has the size it can be
    /// read at there and wide mail is fitted in.
    pub(super) fn place(&self) -> gdk::Rectangle {
        let (least, ..) = self.seat.measure(gtk::Orientation::Horizontal, -1);
        gdk::Rectangle::new(0, 0, least.max(PAPER as i32), HIGH)
    }

    pub(super) fn is_new(&self, key: Key) -> bool {
        self.new.borrow().contains(&key)
    }

    /// The mail to be put on `key`'s tile.
    pub(super) fn take(&self, key: Key) -> Option<gdk::Texture> {
        self.new.borrow_mut().remove(&key);
        let now = self.clock.get() + 1;
        self.clock.set(now);
        self.all.borrow_mut().get_mut(&key).map(|mail| {
            mail.used = now;
            mail.picture.clone()
        })
    }

    /// Let go of those longest out of use once there are too many, but for
    /// the ones that are `wanted`.
    fn trim(&self, wanted: &HashSet<Key>) {
        let mut all = self.all.borrow_mut();
        let size = |m: &Mail| (m.picture.width() * m.picture.height() * 4) as usize;
        let mut sum: usize = all.values().map(size).sum();
        while sum > ROOM {
            let spare = all.iter().filter(|(k, _)| !wanted.contains(k));
            let Some(oldest) = spare.min_by_key(|(_, m)| m.used).map(|(k, _)| *k) else { return };
            self.new.borrow_mut().remove(&oldest);
            sum -= all.remove(&oldest).as_ref().map_or(0, size);
        }
    }
}

impl HoloStage {
    /// Seat a reader that draws mails for the wall.
    pub(crate) fn seat_mails(&self, reader: &impl IsA<gtk::Widget>) {
        self.0.mails.seat.add_overlay(reader);
    }

    pub(crate) fn unseat_mails(&self, reader: &impl IsA<gtk::Widget>) {
        self.0.mails.seat.remove_overlay(reader);
    }

    /// Whether a mail can be drawn without the wall stuttering on its way.
    pub(crate) fn wall_rests(&self) -> bool {
        let wall = self.0.wall.borrow();
        wall.told && !wall.moving()
    }

    /// The tiles that are known, those in view first and of these the ones
    /// nearest to the open message, and whether each is in view.
    pub(crate) fn tiles(&self) -> Vec<(usize, Key, bool)> {
        // A list of slips has no use for the mails themselves.
        if !self.0.wall.borrow().shows() && self.0.browse.on_cubes.get().is_none() {
            return Vec::new();
        }
        let (seen, all) = self.wanted(&self.plan());
        let wall = self.0.wall.borrow();
        let near = wall.over.unwrap_or(wall.open);
        let mut order: Vec<usize> = all.collect();
        order.sort_by_key(|i| (!seen.contains(i), i.abs_diff(near)));
        order.into_iter().filter_map(|i| Some((i, wall.tile(i)?.key, seen.contains(&i)))).collect()
    }

    /// What the mail on `key`'s tile was drawn from.
    pub(crate) fn mail_mark(&self, key: Key) -> Option<u64> {
        self.0.mails.all.borrow().get(&key).map(|m| m.mark)
    }

    pub(crate) fn set_mail(&self, key: Key, mark: u64, picture: gdk::Texture) {
        let mails = &self.0.mails;
        mails.all.borrow_mut().insert(key, Mail { picture, mark, used: mails.clock.get() });
        mails.new.borrow_mut().insert(key);
        mails.trim(&self.tiles().into_iter().map(|(_, key, _)| key).collect());
        self.wake();
    }

    /// Those there are were drawn in other colors, or as the reader was set
    /// up before.
    pub(crate) fn forget_mails(&self) {
        let mails = &self.0.mails;
        mails.all.borrow_mut().clear();
        mails.new.borrow_mut().clear();
        mails.looked.replace(0..0);
    }

    /// Have the app look at the tiles in view once those are others.
    pub(super) fn ask_mails(&self, seen: &Range<usize>) {
        if self.wall_rests() && *self.0.mails.looked.borrow() != *seen {
            self.0.mails.looked.replace(seen.clone());
            self.emit(HoloEvent::Mails);
        }
    }
}
