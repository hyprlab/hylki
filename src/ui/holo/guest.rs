//! What lives on the front sheet: the reader, or, with another view of the
//! window up, what that has in the reader's place. The stage takes the
//! contacts, the files and the pages of the calendar as it takes messages:
//! each is a key, a page to draw while it stands in the stack or hangs on the
//! wall, and one live widget for whichever is in front.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{glib, graphene};

use super::camera::{Layout, Rect};
use super::page::Page;
use super::panel::ActionGroup;
use super::scene::{ease, toward, Key};
use super::beside::Beside;
use super::{HoloStage, State};
use crate::ui::context_menu::MenuEntry;
use crate::ui::reader_swap::ReaderSwap;

/// How long the front sheet takes to its place in another view.
const HANDS_MS: f32 = 620.0;

/// One view takes over from another, which had its front sheet elsewhere,
/// such as beside a list.
#[derive(Clone, Copy)]
pub(super) struct Hands {
    /// How much of the way is left, 1 to 0.
    left: f32,
    /// That sheet, and where the lines of depth met behind it.
    paper: Rect,
    vanish: (f32, f32),
}

impl Hands {
    /// `layout` with its sheet still on the way there. How wide each one is
    /// it knows itself.
    pub(super) fn over(&self, mut layout: Layout) -> Layout {
        let (t, to, from) = (ease(self.left), layout.paper, self.paper);
        let middle = from.x + from.w / 2.0 - to.x - to.w / 2.0;
        layout.paper = Rect::new(to.x + middle * t, to.y + (from.y - to.y) * t, to.w, to.h + (from.h - to.h) * t);
        layout.vanish.0 += (self.vanish.0 - layout.vanish.0) * t;
        layout.vanish.1 += (self.vanish.1 - layout.vanish.1) * t;
        layout
    }
}

/// A view of the window, for as long as the stage shows what is in it.
#[derive(Clone)]
pub(crate) struct Lives {
    /// Holds the live widget, and the box in the window it is taken from.
    pub(crate) swap: ReaderSwap,
    pub(crate) home: gtk::Box,
    /// How wide its sheets get.
    pub(crate) most: f32,
    /// What the arrows lead to: the next one, and the one before.
    pub(crate) words: [String; 2],
    /// What the handle at the right is called.
    pub(crate) actions: String,
    /// The list beside its sheet is of cards that show them, some abreast.
    pub(crate) cards: bool,
    /// What it has beside its sheet in the list's place, if not that.
    pub(crate) beside: Option<Beside>,
    /// Which of them the list beside it has on screen, and where across a
    /// widget.
    pub(crate) rows: Rc<dyn Fn(&gtk::Widget) -> Vec<(Key, graphene::Rect)>>,
    /// The panes that the rest of the window is cut along.
    pub(crate) cuts: Vec<glib::WeakRef<gtk::Widget>>,
}

impl Lives {
    /// Where in `within` its live widget is.
    pub(super) fn place(&self, within: &gtk::Widget) -> Option<graphene::Rect> {
        Some(self.swap.host()).filter(|h| h.is_mapped())?.compute_bounds(within)
    }

    pub(super) fn panes(&self, within: &gtk::Widget) -> Vec<graphene::Rect> {
        self.cuts
            .iter()
            .filter_map(|w| w.upgrade().filter(|w| w.is_mapped())?.compute_bounds(within))
            .collect()
    }

    pub(super) fn move_to(&self, to: &gtk::Box) {
        let host = self.swap.host();
        if host.parent().as_ref() == Some(to.upcast_ref()) {
            return;
        }
        if let Some(from) = host.parent().and_downcast::<gtk::Box>() {
            from.remove(host);
        }
        to.append(host);
    }
}

/// What a view tells the stage of the things in it, in the order it lists
/// them in.
pub(crate) trait Shelved {
    /// What the stage takes from the window for them.
    fn lives(&self) -> Lives;
    fn count(&self) -> usize;
    /// Which of them the view has open.
    fn front(&self) -> Option<usize>;
    fn key_at(&self, index: usize) -> Option<Key>;
    /// Stands for all its page says, and changes with that.
    fn mark_at(&self, index: usize) -> u64;
    fn page_at(&self, index: usize) -> Option<Page>;
    /// What is said under the one in front, or of there being none.
    fn caption(&self) -> String;
    /// What is in front without being on the list, such as a contact still to
    /// be made.
    fn loose(&self) -> Option<(Key, Page)> {
        None
    }
    /// What is in front is for now, a form or what a search found: it is to be
    /// seen, whatever was looked at.
    fn is_up_front(&self) -> bool {
        self.loose().is_some()
    }
    /// More of them are still being read.
    fn awaited(&self) -> bool {
        false
    }
    /// Their live widget went onto the front sheet, or leaves it, `seen` if it
    /// was in front of everything.
    fn staged(&self, _on: bool, _seen: bool) {}
    /// The live widget shows all of what is open.
    fn is_ready(&self) -> bool {
        true
    }
    /// The pane beside the sheet has something to say that this does not.
    fn has_beside(&self) -> bool {
        false
    }
    /// The end of the list is near.
    fn want_more(&self) {}
    /// These are in view, on the wall or in the list.
    fn in_view(&self, _seen: Range<usize>) {}
    /// What the panel at the right offers for the one in front.
    fn actions(&self) -> Vec<ActionGroup>;
    /// The menu of one of them.
    fn menu(&self, index: usize) -> Vec<Vec<MenuEntry>>;
    /// Open one of them.
    fn pick(&self, index: usize);

    /// Open the one so many further on, or back.
    fn step(&self, by: i32) {
        let last = self.count() as i32 - 1;
        let to = match self.front().filter(|_| self.loose().is_none()) {
            Some(open) => (open as i32 + by).clamp(0, last.max(0)),
            None => 0,
        };
        if last >= 0 && Some(to as usize) != self.front() {
            self.pick(to as usize);
        }
    }

    /// What is in front, at place 0, with as many `before` and `after` it as
    /// there are, and which of the list each is.
    fn stack(&self, before: usize, after: usize) -> Vec<(Key, i32, Option<usize>)> {
        let count = self.count();
        let loose = self.loose().map(|(key, _)| (key, 0, None));
        let from = match self.front() {
            _ if loose.is_some() => 0,
            Some(open) => open.saturating_sub(before),
            None => return Vec::new(),
        };
        // Behind a loose one all the others follow.
        let zero = if loose.is_some() { -1 } else { self.front().unwrap_or(0) as i32 };
        let to = (zero + 1 + after as i32).max(0) as usize;
        let listed = (from..to.min(count)).filter_map(|i| Some((self.key_at(i)?, i as i32 - zero, Some(i))));
        loose.into_iter().chain(listed).collect()
    }

    fn index_of(&self, key: Key) -> Option<usize> {
        (0..self.count()).find(|i| self.key_at(*i) == Some(key))
    }
}

/// The key of a thing that is told from others by `what`. No account has a
/// number as high as these begin with.
pub(crate) fn key_of(what: impl Hash) -> Key {
    let mut hash = DefaultHasher::new();
    what.hash(&mut hash);
    let hash = hash.finish();
    (0x8000_0000 | (hash >> 33) as u32, hash as u32)
}

/// Stands for all of `what`, as a mark does.
pub(crate) fn mark_of(what: impl Hash) -> u64 {
    let mut hash = DefaultHasher::new();
    what.hash(&mut hash);
    hash.finish()
}

impl HoloStage {
    /// Say when what is held in `swap` can be seen, if that is what is on the
    /// front sheet then.
    pub(crate) fn listen(&self, swap: &ReaderSwap) {
        let weak = Rc::downgrade(&self.0);
        let host = swap.host().downgrade();
        swap.connect_revealed(move |ready, _| {
            let Some(inner) = weak.upgrade().filter(|i| ready && i.state.get() == State::On) else { return };
            let here = host.upgrade().is_some_and(|h| h == *inner.lives.borrow().swap.host());
            if here {
                HoloStage(inner).reader_ready();
            }
        });
    }

    /// Have what `lives` in another view on the front sheet. The sheets of the
    /// last one keep what they wear, and go once the stack is told what is
    /// there instead.
    pub(crate) fn house(&self, lives: Lives) {
        let inner = &self.0;
        if inner.lives.borrow().swap.host() == lives.swap.host() {
            return;
        }
        let on = inner.state.get() == State::On;
        let was = self.layout_to().paper.w;
        let before = self.layout();
        if on {
            let front = inner.scene.borrow().front();
            if let Some(front) = front {
                self.keep_face(front, false, super::draw::Lay::Now);
            }
            self.hide_face();
            self.move_reader(false);
        }
        inner.over.set(None);
        inner.browse.forget_pick();
        inner.browse.seen.replace(0..0);
        self.forget_ahead();
        inner.deeper.update_property(&[gtk::accessible::Property::Label(&lives.words[0])]);
        inner.nearer.update_property(&[gtk::accessible::Property::Label(&lives.words[1])]);
        inner.actions.set_tooltip_text(Some(&lives.actions));
        let most = lives.most;
        inner.beside.strike();
        inner.beside.hold(lives.beside.as_ref().map(|b| &b.pane));
        if lives.beside.is_some() || !self.wants_list() {
            // There is no list to leave as it came, or what is in the stack
            // would be on it first.
            self.strike_reel();
        }
        if lives.beside.is_some() {
            // What would lie over the sheet does so when it is asked for.
            inner.listing.stow(true);
        }
        // Nor a stack to go back to from the pane.
        inner.sheaf.button.set_visible(lives.beside.is_none());
        if inner.state.get() == State::Off {
            inner.beside.settle_pair(lives.beside.is_some());
        }
        inner.lives.replace(lives);
        inner.slabs.button.update_property(&[gtk::accessible::Property::Label(&self.list_name())]);
        let paper = self.layout_to().paper;
        inner.scene.borrow_mut().cut(most, paper.w / was.max(1.0));
        inner.empty.set(false);
        if on && !self.still_life() {
            inner.hands.set(Some(Hands { left: 1.0, paper: before.paper, vanish: before.vanish }));
        }
        if on {
            // What is on the sheets to come is set for them to begin with.
            inner.set_for.set((paper.w, paper.h));
            self.move_reader(true);
            self.touch();
            inner.stage.queue_allocate();
            self.wake();
        }
    }

    /// Whether the front sheet was still on its way over.
    pub(super) fn tick_hands(&self, ms: f32) -> bool {
        let Some(mut hands) = self.0.hands.get() else { return false };
        toward(&mut hands.left, 0.0, ms / HANDS_MS);
        self.0.hands.set(Some(hands).filter(|h| h.left > 0.0));
        true
    }

    /// Whether what is in front is looked at, and not all of it on the wall.
    pub(crate) fn shows_front(&self) -> bool {
        !self.wall_up()
    }

    /// All of it comes up on the wall, or in the stack or the list, as it was
    /// left when it was last there.
    pub(crate) fn hang(&self) {
        if self.wants_wall() {
            self.raise_wall();
        } else {
            self.lower_wall();
        }
    }

    /// The same as the window comes apart: its parts fly straight to where
    /// they hang.
    pub(super) fn begin_wall(&self) {
        if self.wants_wall() && !self.writing() {
            self.raise_wall();
        }
    }

    /// So that the wall is known by the time it comes up.
    pub(super) fn foresee_wall(&self) {
        if self.wants_wall() {
            self.look_at_list();
        }
    }

    /// The tiles there are, each with what it stood for when it was told.
    pub(crate) fn known_tiles(&self) -> Vec<(usize, Key, u64)> {
        self.known_marks().into_iter().map(|(i, key, marks, _)| (i, key, marks.words)).collect()
    }

    /// Tiles that say something else by now.
    pub(crate) fn renew_tiles(&self, tiles: Vec<(usize, Key, Page)>) {
        self.0.renewed.borrow_mut().extend(tiles.iter().map(|t| t.1));
        self.add_tiles(tiles);
    }

    /// What the page of `key` stood for when it was told.
    pub(crate) fn page_mark(&self, key: Key) -> Option<u64> {
        self.0.pages.borrow().get(&key).map(|p| p.marks.words)
    }

    /// Sheets that say something else by now. The one in front shows that
    /// itself, but its name is what is left to see of it behind the next.
    pub(crate) fn renew_pages(&self, pages: Vec<(Key, Page)>) {
        self.0.stale.borrow_mut().extend(pages.iter().map(|p| p.0));
        self.add_pages(pages);
        self.wake();
    }

    /// What is on the front sheet has all it needs by now, or as good as: it
    /// comes up over that once it has been laid out.
    pub(crate) fn guest_ready(&self) {
        let swap = self.0.swap();
        if !swap.held() {
            return;
        }
        let (generation, left) = (swap.generation(), std::cell::Cell::new(3));
        self.0.face.add_tick_callback(move |_, _| {
            left.set(left.get() - 1);
            if left.get() > 0 {
                return glib::ControlFlow::Continue;
            }
            swap.reveal(generation, "guest");
            glib::ControlFlow::Break
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Some5 {
        open: Option<usize>,
        loose: bool,
    }

    impl Shelved for Some5 {
        fn lives(&self) -> Lives {
            unreachable!("nothing is shown")
        }
        fn menu(&self, _: usize) -> Vec<Vec<MenuEntry>> {
            Vec::new()
        }
        fn pick(&self, _: usize) {}
        fn count(&self) -> usize {
            5
        }
        fn front(&self) -> Option<usize> {
            self.open
        }
        fn key_at(&self, index: usize) -> Option<Key> {
            (index < 5).then_some((1, index as u32))
        }
        fn mark_at(&self, _: usize) -> u64 {
            0
        }
        fn page_at(&self, _: usize) -> Option<Page> {
            None
        }
        fn caption(&self) -> String {
            String::new()
        }
        fn loose(&self) -> Option<(Key, Page)> {
            self.loose.then(|| ((9, 9), Page::default()))
        }
        fn actions(&self) -> Vec<ActionGroup> {
            Vec::new()
        }
    }

    fn places(open: Option<usize>, loose: bool) -> Vec<(u32, i32)> {
        Some5 { open, loose }.stack(2, 3).into_iter().map(|((_, k), place, _)| (k, place)).collect()
    }

    #[test]
    fn a_stack_is_what_there_is_around_the_open_one() {
        assert_eq!(places(Some(0), false), [(0, 0), (1, 1), (2, 2), (3, 3)]);
        assert_eq!(places(Some(3), false), [(1, -2), (2, -1), (3, 0), (4, 1)]);
        assert!(places(None, false).is_empty());
    }

    #[test]
    fn a_loose_sheet_has_the_whole_list_behind_it() {
        assert_eq!(places(None, true), [(9, 0), (0, 1), (1, 2), (2, 3)]);
        assert_eq!(places(Some(3), true), [(9, 0), (0, 1), (1, 2), (2, 3)]);
    }

    #[test]
    fn a_key_is_no_account_s() {
        assert!(key_of("a").0 >= 0x8000_0000);
        assert_ne!(key_of(("a", "bc")), key_of(("ab", "c")));
    }
}
