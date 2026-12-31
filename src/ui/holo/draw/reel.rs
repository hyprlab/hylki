//! Drawing the list of messages: the sheets of the stack on their way to
//! their slips, the slips, and the messages that come out of them.

use std::collections::HashSet;

use gtk::gdk;

use super::{Dress, Leaf, Painter, View};
use crate::ui::holo::camera::{smooth, Pose};
use crate::ui::holo::gl::Picture;
use crate::ui::holo::column::Column;
use crate::ui::holo::reel::Reel;
use crate::ui::holo::relax::{drifts, sink};
use crate::ui::holo::scene::{Key, Placed};
use crate::ui::holo::wall::Wall;

/// How long what is on a slip takes to change.
const COME_MS: f32 = 180.0;
/// How much finer a slip's corners are than a sheet's, and how much nearer
/// under it its shadow lies.
const SMALL: f32 = 0.55;
/// How much of the room shows through a dark slip and through a light one,
/// whose pale print is lost sooner.
const SEE: (f32, f32) = (0.18, 0.09);

/// What is on a slip.
pub(in crate::ui::holo) struct Slip {
    pub(super) picture: Picture,
    was: Option<Picture>,
    mark: u64,
    come: f32,
}

/// The list as a frame shows it.
#[derive(Clone, Copy)]
pub(in crate::ui::holo) struct ReelView<'a> {
    pub(in crate::ui::holo) reel: &'a Reel,
    pub(in crate::ui::holo) column: &'a Column,
    pub(in crate::ui::holo) list: &'a Wall,
}

impl Painter {
    pub(in crate::ui::holo) fn set_slip(&mut self, key: Key, texture: &gdk::Texture, mark: u64) -> Result<(), String> {
        let picture = self.gl.upload(texture)?;
        let mut slip = Slip { picture, was: None, mark, come: 1.0 };
        if let Some(old) = self.slips.remove(&key) {
            (slip.was, slip.come) = (Some(old.picture), 0.0);
            if let Some(was) = old.was {
                self.gl.drop_picture(was);
            }
        }
        self.slips.insert(key, slip);
        Ok(())
    }

    pub(in crate::ui::holo) fn has_slip(&self, key: Key, mark: u64) -> bool {
        self.slips.get(&key).is_some_and(|s| s.mark == mark)
    }

    pub(in crate::ui::holo) fn keep_slips(&mut self, keep: impl Fn(Key) -> bool) {
        let gl = &self.gl;
        self.slips.retain(|key, slip| {
            let stays = keep(*key);
            if !stays {
                gl.drop_picture(slip.picture);
                if let Some(was) = slip.was.take() {
                    gl.drop_picture(was);
                }
            }
            stays
        });
    }

    /// Let what is new on the slips come up. Whether any still does.
    pub(in crate::ui::holo) fn bring_slips(&mut self, ms: f32) -> bool {
        let mut coming = false;
        for slip in self.slips.values_mut().filter(|s| s.come < 1.0) {
            slip.come = (slip.come + ms / COME_MS).min(1.0);
            coming = true;
            if let Some(was) = slip.was.take_if(|_| slip.come >= 1.0) {
                self.gl.drop_picture(was);
            }
        }
        coming
    }

    /// The page of `leaf`, or the strip and the page of a sheet, as a dress.
    fn paged(leaf: Option<&Leaf>) -> Dress<'_> {
        Dress {
            page: leaf.map(|l| &l.page),
            was: leaf.and_then(|l| l.was.as_ref()),
            turned: leaf.map_or(1.0, |l| l.turned),
            paper: true,
            ..Dress::default()
        }
    }

    /// The list, what is left of the stack on its way there, and last the
    /// messages out of their slips, which lie over both.
    pub(super) fn draw_reel(&self, view: &View, shown: ReelView) {
        let ReelView { reel, column, list } = shown;
        let layout = view.layout;
        // The wall of all messages takes the open one along, and the list
        // makes way for it.
        let walled = view.wall.map_or(0.0, |w| w.wall.shown());
        let pale = smooth(0.4, 0.9, view.look.paper[1]);
        let see = SEE.0 + (SEE.1 - SEE.0) * pale;
        let calm = |i: usize| view.scene.calm.tile(Some(i), 1);
        let mut front = None;
        let mut flown: HashSet<Key> = HashSet::new();
        for (sheet, placed) in view.scene.placed(layout) {
            if sheet.is_front() {
                front = Some(placed);
                continue;
            }
            if reel.is_out(sheet.key) || view.wall.is_some() {
                continue;
            }
            let leaf = self.pages.get(&sheet.key);
            let mut dress = Dress {
                name: self.names.get(&sheet.key),
                named: smooth(0.08, 0.62, sheet.slot + layout.back),
                from: sheet.origin.and_then(|r| self.cut(&r)),
                glass: 1.0,
                ..Self::paged(leaf)
            };
            let index = list.place_of(sheet.key).filter(|_| !sheet.is_leaving());
            let Some(index) = index.filter(|i| column.visible(reel.scroll, list.total, 0.0).contains(i)) else {
                let mut placed = placed;
                placed.pose.alpha *= 1.0 - smooth(0.0, 0.7, reel.shown());
                if placed.pose.alpha > 0.002 {
                    self.draw_whole(view, &placed, &dress);
                }
                continue;
            };
            let come = reel.come(index);
            if come >= 1.0 {
                continue;
            }
            flown.insert(sheet.key);
            if let Some(slip) = self.slips.get(&sheet.key) {
                (dress.was, dress.turned) = (dress.page, smooth(0.20, 0.70, come));
                dress.page = Some(&slip.picture);
            }
            let gone = 1.0 - smooth(0.0, 0.4, come);
            dress.named *= gone;
            dress.glass = gone;
            (dress.small, dress.low, dress.see) = (come * SMALL, come, come * see);
            self.draw_whole(view, &reel.fly(&placed, index, sheet.key, column), &dress);
        }

        let mut slips: Vec<(f32, Placed, Dress)> = Vec::new();
        for index in column.visible(reel.scroll, list.total, 0.0) {
            let Some(tile) = list.tile(index).filter(|t| !flown.contains(&t.key)) else { continue };
            let slip = self.slips.get(&tile.key);
            let mut at = reel.rise(index, tile.key, column);
            at.rect.x -= 120.0 * walled;
            at.pose.z -= 300.0 * walled;
            at.pose.alpha *= 1.0 - smooth(0.0, 0.6, walled);
            let deep = reel.deep(index, tile.key, column);
            // One whose words are still to come stays away until then, but on
            // a pile none are missed.
            if (slip.is_none() && deep < 0.5) || at.pose.alpha <= 0.002 {
                continue;
            }
            sink(&mut at, calm(index), 0.4 * drifts(index), layout);
            let nearer = reel.light(tile.key) + 2.0 * reel.openness(tile.key);
            let dress = Dress {
                page: slip.map(|s| &s.picture),
                was: slip.and_then(|s| s.was.as_ref()),
                turned: slip.map_or(1.0, |s| s.come),
                paper: true,
                small: SMALL,
                low: 1.0,
                see: see * (1.0 - nearer.min(1.0)),
                ..Dress::default()
            };
            // The deeper on its pile, the sooner.
            slips.push((if deep > 0.0 { -deep } else { nearer }, at, dress));
        }
        slips.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, placed, dress) in &slips {
            self.draw_whole(view, placed, dress);
        }

        if view.wall.is_some() {
            return;
        }
        // What the stack's front sheet goes through on the way into the list,
        // such as unrolling from the reader, it still does. Once that is up
        // it only lies there.
        let mut lying = Placed { rect: layout.paper, pose: Pose { alpha: 1.0, ..Pose::default() }, paper: 1.0 };
        sink(&mut lying, view.scene.front_away(), drifts(0), layout);
        let paper = front.map_or(lying, |f| super::super::reel::between(&f, &lying, reel.shown()));
        for u in reel.unfolded() {
            let at = reel.unfold(&u, &paper, column);
            if at.pose.alpha <= 0.002 {
                continue;
            }
            let leaf = self.pages.get(&u.key);
            let mut dress = Self::paged(leaf);
            if let Some(slip) = self.slips.get(&u.key).filter(|_| u.out < 0.62) {
                (dress.was, dress.turned) = (Some(&slip.picture), if leaf.is_some() { smooth(0.10, 0.62, u.out) } else { 0.0 });
            }
            if reel.is_open(u.key) {
                dress.from = view.scene.front_origin().and_then(|r| self.cut(&r));
            }
            (dress.small, dress.low) = (SMALL * (1.0 - u.out), 1.0 - u.out);
            self.draw_whole(view, &at, &dress);
        }
    }
}
