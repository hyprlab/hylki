//! Drawing the wall of all messages: the sheets of the stack on their way to
//! their tiles, and the tiles that come out of the depth.

use std::collections::HashSet;

use gtk::gdk;

use super::{Dress, Painter, View};
use crate::ui::holo::camera::smooth;
use crate::ui::holo::gl::Picture;
use crate::ui::holo::relax::{drifts, sink};
use crate::ui::holo::scene::{Key, Placed};
use crate::ui::holo::wall::{Plan, Wall};

/// How long a tile's page takes to come up on its paper.
const COME_MS: f32 = 200.0;

/// The page on a tile.
pub(in crate::ui::holo) struct Thumb {
    picture: Picture,
    /// What it had before, while that fades.
    was: Option<Picture>,
    /// The width it was set for, in window pixels.
    width: f32,
    come: f32,
}

/// The wall as a frame shows it.
#[derive(Clone, Copy)]
pub(in crate::ui::holo) struct WallView<'a> {
    pub(in crate::ui::holo) wall: &'a Wall,
    pub(in crate::ui::holo) plan: &'a Plan,
}

impl Painter {
    /// `seen` is a tile already in view: its page fades in.
    pub(in crate::ui::holo) fn set_thumb(&mut self, key: Key, texture: &gdk::Texture, width: f32, seen: bool) -> Result<(), String> {
        let picture = self.gl.upload(texture)?;
        let mut thumb = Thumb { picture, was: None, width, come: if seen { 0.0 } else { 1.0 } };
        if let Some(old) = self.thumbs.remove(&key) {
            // One set again for another width takes the last one's place at
            // once.
            if seen && old.width == width {
                thumb.was = Some(old.picture);
            } else {
                self.gl.drop_picture(old.picture);
                thumb.come = 1.0;
            }
            if let Some(was) = old.was {
                self.gl.drop_picture(was);
            }
        }
        self.thumbs.insert(key, thumb);
        Ok(())
    }

    pub(in crate::ui::holo) fn has_thumb(&self, key: Key, width: f32) -> bool {
        self.thumbs.get(&key).is_some_and(|t| t.width == width)
    }

    pub(in crate::ui::holo) fn keep_thumbs(&mut self, keep: impl Fn(Key) -> bool) {
        let gl = &self.gl;
        self.thumbs.retain(|key, thumb| {
            let stays = keep(*key);
            if !stays {
                gl.drop_picture(thumb.picture);
                if let Some(was) = thumb.was.take() {
                    gl.drop_picture(was);
                }
            }
            stays
        });
    }

    /// Let the pages that come up come up. Whether any still does.
    pub(in crate::ui::holo) fn bring_thumbs(&mut self, ms: f32) -> bool {
        let mut coming = false;
        for thumb in self.thumbs.values_mut().filter(|t| t.come < 1.0) {
            thumb.come = (thumb.come + ms / COME_MS).min(1.0);
            coming = true;
            if let Some(was) = thumb.was.take_if(|_| thumb.come >= 1.0) {
                self.gl.drop_picture(was);
            }
        }
        coming
    }

    /// The stack's sheets and the tiles, those farthest from the eye first
    /// and the one pointed at last.
    pub(super) fn draw_tiles(&self, view: &View, shown: WallView) {
        let WallView { wall, plan } = shown;
        let small = (plan.tile.0 / view.layout.paper.w).min(1.0);
        let mut all: Vec<(f32, Placed, Dress)> = Vec::new();
        let mut flown: HashSet<usize> = HashSet::new();
        for (sheet, placed) in view.scene.placed(view.layout) {
            // With the list up the others are its slips, which go by
            // themselves.
            if view.reel.is_some() && !sheet.is_front() {
                continue;
            }
            let index = if sheet.is_front() { Some(wall.open) } else { wall.place_of(sheet.key) };
            let leaf = self.pages.get(&sheet.key);
            let mut dress = Dress {
                page: leaf.map(|l| &l.page),
                turned: 1.0,
                name: self.names.get(&sheet.key),
                named: smooth(0.08, 0.62, sheet.slot + view.layout.back),
                paper: true,
                glass: 1.0,
                ..Dress::default()
            };
            // Off the list or not known to it: it goes where it stands.
            let Some(index) = index.filter(|_| !sheet.is_leaving()) else {
                let mut placed = placed;
                placed.pose.alpha *= 1.0 - wall.shown();
                all.push((0.0, placed, dress));
                continue;
            };
            flown.insert(index);
            let come = wall.come(index, plan);
            let mut at = wall.fly(&placed, index, plan);
            // One that has sunk away in the stack has done so already.
            if come >= 1.0 {
                at = wall.hangs(index, plan);
                sink(&mut at, view.scene.calm.tile(Some(index), plan.columns), 0.5 * drifts(index), view.layout);
            }
            // The page as the reader has it turns into the smaller one that
            // can be read at the size of a tile.
            let key = wall.tile(index).map_or(sheet.key, |t| t.key);
            if let Some(thumb) = self.thumbs.get(&key) {
                let way = smooth(0.30, 0.85, come);
                if thumb.was.is_some() && way >= 1.0 {
                    (dress.was, dress.turned) = (thumb.was.as_ref(), thumb.come);
                } else if leaf.is_some() {
                    let there = if thumb.was.is_some() { 1.0 } else { thumb.come };
                    (dress.was, dress.turned) = (dress.page, way * there);
                }
                dress.page = Some(&thumb.picture);
            }
            dress.named *= 1.0 - smooth(0.0, 0.5, come);
            dress.small = come * (1.0 - small);
            dress.glass = 1.0 - smooth(0.0, 0.5, come);
            let lit = wall.light(index);
            all.push((1.0 + come * lit * 2.0, at, dress));
        }
        for index in plan.showing(wall.scroll, wall.total).filter(|i| !flown.contains(i)) {
            let Some(tile) = wall.tile(index) else { continue };
            let thumb = self.thumbs.get(&tile.key);
            let lit = wall.light(index);
            let dress = Dress {
                page: thumb.map(|t| &t.picture),
                was: thumb.and_then(|t| t.was.as_ref()),
                turned: thumb.map_or(1.0, |t| t.come),
                paper: true,
                small: 1.0 - small,
                ..Dress::default()
            };
            let mut at = wall.rise(index, plan);
            sink(&mut at, view.scene.calm.tile(Some(index), plan.columns), 0.5 * drifts(index), view.layout);
            all.push((lit * 3.0, at, dress));
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, placed, dress) in all.iter().filter(|(_, p, _)| p.pose.alpha > 0.002) {
            self.draw_whole(view, placed, dress);
        }
    }
}
